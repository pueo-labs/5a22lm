//! Host-only adjacent-head experiment. The source supplies canonical 68-byte
//! slots. Every fetch goes through the counted reader, including scale fields.
use super::{
    AttentionExperiment, IntTransformer, Q_RES, Tokenizer, av_pw, clamp_i16, qk_score_q6,
    rshift_round_signed,
};
use crate::{convert, scratch::Scratch};
use std::{fmt::Write, path::Path};

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Record {
    pub scores: Vec<i16>,
    pub probs: Vec<u8>,
    pub lanes: [i16; 8],
    pub clips: usize,
}

#[derive(Default)]
pub(super) struct Replay {
    pub paired: bool,
    pub heads: Vec<Record>,
    reads: [usize; 2],
    wram: Vec<u8>,
}

// Reuse each signed score word for its u16 LUT weight and then its byte
// probability. The two heads have separate maximums, denominators and ties.
fn normalize(slots: &mut [i16], lut: &[u16]) {
    let max = i32::from(*slots.iter().max().unwrap());
    let mut total = 0u32;
    for slot in slots.iter_mut() {
        let delta = (max - i32::from(*slot)) as usize;
        let w = lut.get(delta).copied().unwrap_or(0);
        total += u32::from(w);
        *slot = w as i16;
    }
    let Some(divisor) = std::num::NonZeroU32::new(total) else {
        slots.fill(0);
        slots[0] = 255;
        return;
    };
    for slot in slots {
        *slot = ((255 * u32::from(*slot as u16) + total / 2) / divisor) as i16;
    }
}

fn pair(
    keys: impl Iterator<Item = usize> + Clone,
    group: usize,
    query: (&[i8], u8, u8),
    lut: &[u16],
    mut read: impl FnMut(usize, usize) -> u8,
) -> [Record; 2] {
    let (q, mq, eq) = query;
    let count = keys.clone().count();
    let mut slots = std::array::from_fn::<_, 2, _>(|_| Vec::with_capacity(count));
    let mut scales = Vec::with_capacity(count);
    let mut min_ev = 255;
    let mut trace: [Record; 2] = Default::default();
    for pos in keys.clone() {
        let mk = read(pos, 32);
        let ek = read(pos, 33);
        let mv = read(pos, 66);
        let ev = read(pos, 67);
        scales.push((mv, ev));
        if mv != 0 {
            min_ev = min_ev.min(ev);
        }
        let mut dot = [0i64; 2];
        for lane in 0..8 {
            let k = i64::from(read(pos, 8 * group + lane) as i8);
            for side in 0..2 {
                dot[side] += k * i64::from(q[group * 16 + side * 8 + lane]);
            }
        }
        for side in 0..2 {
            slots[side].push(qk_score_q6(
                dot[side],
                mq,
                eq,
                mk,
                ek,
                &mut trace[side].clips,
            ));
        }
    }
    for (row, head) in slots.iter_mut().zip(&mut trace) {
        head.scores.clone_from(row);
        normalize(row, lut);
        head.probs.extend(row.iter().map(|&v| v as u8));
    }
    let mut acc = [[0i32; 8]; 2];
    for (i, pos) in keys.enumerate() {
        let (mv, ev) = scales[i];
        let weights = slots
            .each_ref()
            .map(|row| av_pw(i64::from(row[i]), mv, ev, min_ev) as i32);
        let [left, right] = &mut acc;
        for (lane, (a, b)) in left.iter_mut().zip(right).enumerate() {
            let v = i32::from(read(pos, 34 + group * 8 + lane) as i8);
            *a += weights[0] * v;
            *b += weights[1] * v;
        }
    }
    if min_ev != 255 {
        for (head, sums) in trace.iter_mut().zip(acc) {
            for (out, sum) in head.lanes.iter_mut().zip(sums) {
                *out = clamp_i16(
                    rshift_round_signed(i64::from(sum), i32::from(min_ev) - Q_RES),
                    &mut head.clips,
                );
            }
        }
    }
    trace
}

fn address(layer: usize, pos: usize, field: usize) -> usize {
    let offset = (if layer < 2 { layer } else { layer - 2 }) * 256 * 68 + pos * 68 + field;
    if layer < 2 {
        0x4000 + offset
    } else {
        0x10000 + offset
    }
}

impl Replay {
    pub(super) fn layer(
        &mut self,
        model: &IntTransformer,
        layer: usize,
        keys: impl Iterator<Item = usize> + Clone,
        query: (&[i8], u8, u8),
    ) -> ([i16; 64], usize) {
        let stride = model.v_cache_m.len() / 5;
        // Populate just this newly projected slot in the reference mirror.
        // The paired reader below can only access this stock WRAM image.
        let current = keys.clone().last().unwrap();
        let slot = layer * stride + current;
        let mut record = Vec::with_capacity(68);
        super::push_slot(
            &mut record,
            &model.k_cache_q,
            &model.k_cache_m,
            &model.k_cache_e,
            slot,
        );
        super::push_slot(
            &mut record,
            &model.v_cache_q,
            &model.v_cache_m,
            &model.v_cache_e,
            slot,
        );
        let at = [0x4000, 0x8400, 0x10000, 0x14400, 0x18800][layer] + current * 68;
        self.wram[at..at + 68].copy_from_slice(&record);
        let mut out = [0; 64];
        let mut clips = 0;
        for group in 0..4 {
            let heads = pair(keys.clone(), group, query, &model.exp_lut, |pos, field| {
                let at = address(layer, pos, field);
                self.reads[at >> 16] += 1;
                self.wram[at]
            });
            for (side, head) in heads.into_iter().enumerate() {
                let start = group * 16 + side * 8;
                out[start..start + 8].copy_from_slice(&head.lanes);
                clips += head.clips;
                self.heads.push(head);
            }
        }
        (out, clips)
    }
}

pub(crate) fn run(repo: &Path, args: &[String]) -> Result<String, String> {
    let temp = Scratch::new("paired-heads")?;
    let model =
        crate::flag_path(args, "--model").unwrap_or_else(|| repo.join("models/stories260K.bin"));
    let tok =
        crate::flag_path(args, "--tokenizer").unwrap_or_else(|| repo.join("models/tok512.bin"));
    convert::convert_stock(&model, &tok, temp.path(), false, false)?;
    let prompt = Tokenizer::load(&tok)?.encode("Once upon a time", true, false);
    let mut serial = IntTransformer::load(temp.path())?;
    let mut paired = IntTransformer::load(temp.path())?;
    let mut next = 1;
    let mut crc = 0xffff;
    let mut report = String::from("Host paired and serial full layers, 256 causal positions.");
    let mut b = Replay {
        paired: true,
        wram: vec![0; 128 * 1024],
        ..Default::default()
    };
    for pos in 0..256 {
        let token = prompt.get(pos).copied().unwrap_or(next);
        let mut a = Replay::default();
        b.heads.clear();
        b.reads = [0; 2];
        let mut residuals = Vec::new();
        let mut other = Vec::new();
        let logits = serial.forward_inner(
            token,
            pos,
            super::Classifier::Full,
            None,
            Some(&mut residuals),
            Some(AttentionExperiment::Pair(&mut a)),
        );
        let got = paired.forward_inner(
            token,
            pos,
            super::Classifier::Full,
            None,
            Some(&mut other),
            Some(AttentionExperiment::Pair(&mut b)),
        );
        if a.heads.len() != 40
            || a.heads != b.heads
            || residuals != other
            || logits != got
            || serial.residual_sat != paired.residual_sat
            || serial.other_sat != paired.other_sat
            || serial.max_abs_res_q11 != paired.max_abs_res_q11
            || serial.max_abs_qk_q9 != paired.max_abs_qk_q9
        {
            return Err(format!(
                "paired head, model output or telemetry differs at position {pos}"
            ));
        }
        next = serial.sample_next(&logits, 1, 16, 0, &[], false).0;
        if pos + 1 >= prompt.len() {
            crc = super::crc16_update_token(crc, next as u16);
        }
        let n = pos + 1;
        if b.reads != [160 * n, 240 * n] {
            return Err(format!("paired cache traffic differs at position {pos}"));
        }
        if matches!(pos, 0 | 50 | 255) {
            if serial.pack_prefix_kv(n)? != paired.pack_prefix_kv(n)? {
                return Err(format!("packed cache differs at position {pos}"));
            }
            write!(report,"\nPosition {pos}, ID {next}, CRC {crc:04X}: matched all 40 heads, 320 residual words, 512 logits, {} KV bytes; paired logical packed reads 7E/7F {:?}, {} score/scale workspace bytes plus 64 AV accumulator bytes.",n*340,b.reads,n*6).unwrap();
        }
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tied_scores_mask_zero_scales_and_round_before_multiplying_values() {
        let mut rows = [[0u8; 68]; 3];
        rows[0][66] = 1;
        rows[0][67] = 11;
        rows[0][34..42].fill(3);
        rows[1].fill(255); // Excluded by the causal selection.
        let heads = pair(
            [0, 2].into_iter(),
            0,
            (&[7; 64], 255, 12),
            &[65535],
            |p, f| rows[p][f],
        );
        for head in heads {
            assert_eq!(head.scores, [0, 0]);
            assert_eq!(head.probs, [128, 128]);
            assert_eq!(head.lanes, [3; 8]);
            assert_eq!(head.clips, 0);
            // Moving the V multiplication before weight rounding gives two.
            let misplaced_round = (128 * 3 + 128) >> 8;
            assert_ne!(i32::from(head.lanes[0]), misplaced_round);
        }
        rows[0][66] = 0;
        assert!(
            pair(
                [0, 2].into_iter(),
                0,
                (&[7; 64], 255, 12),
                &[65535],
                |p, f| rows[p][f]
            )
            .iter()
            .all(|v| v.lanes == [0; 8])
        );
    }

    #[test]
    fn two_distinct_heads_clip_and_keep_the_full_packed_record_bounds() {
        let mut q = [0; 64];
        q[..8].fill(127);
        q[8..16].fill(-127);
        let mut row = [127; 68];
        row[32] = 255;
        row[33] = 0;
        row[66] = 255;
        row[67] = 0;
        let mut access = [0; 68];
        let heads = pair(0..1, 0, (&q, 255, 0), &[65535], |_, f| {
            access[f] += 1;
            row[f]
        });
        assert_eq!(heads[0].scores, [32767]);
        assert_eq!(heads[1].scores, [-32768]);
        for head in heads {
            assert_eq!(head.probs, [255]);
            assert_eq!(head.lanes, [32767; 8]);
            assert_eq!(head.clips, 9);
        }
        for (field, n) in access.into_iter().enumerate() {
            assert_eq!(n, usize::from(matches!(field,0..8|32..42|66..68)));
        }
        assert_eq!(address(1, 255, 67), 0xc7ff);
        assert_eq!(address(2, 0, 0), 0x10000);
        assert_eq!(address(4, 255, 67), 0x1cbff);
    }
    #[test]
    fn maximum_depth_reuses_value_bytes_without_narrowing_the_sum() {
        let luts = convert::build_luts();
        let exp: Vec<u16> = luts[2048..2048 + 1536]
            .as_chunks::<2>()
            .0
            .iter()
            .copied()
            .map(u16::from_le_bytes)
            .collect();
        let mut q = [0; 64];
        q[0] = 1;
        q[8] = 1;
        let heads = pair(0..256, 0, (&q, 255, 6), &exp, |pos, field| match field {
            0 if pos != 0 => (-2i8) as u8,
            32 => 251,
            33 => 7,
            34..42 => 127,
            66 => 255,
            67 => 12,
            _ => 0,
        });
        for h in heads {
            assert_eq!(h.scores[0], 0);
            assert_eq!(h.scores[1..], [-354; 255]);
            assert_eq!(h.probs[0], 127);
            assert_eq!(h.probs[1..], [1; 255]);
            assert_eq!(h.lanes, [24257; 8]); // 48514 before the final shift.
        }
    }
}
