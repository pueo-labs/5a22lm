//! Host arithmetic experiment. The stock cartridge always uses nearest-byte probabilities.
use crate::ref_model::{FloatTransformer, IntTransformer, Tokenizer};
use std::{fmt::Write, path::Path, time::Instant};

#[derive(Clone, Copy, Debug)]
pub(crate) enum Mode {
    Nearest,
    Apportioned,
    Wide,
}

#[derive(Default)]
struct Band {
    rows: usize,
    min: i32,
    max: i32,
    abs_error: u64,
    zero: usize,
    entries: usize,
}

pub(crate) struct Study {
    mode: Mode,
    bands: [Band; 4],
    worst: (i32, usize, usize, usize),
    peak_acc: u64,
    terms: [[u64; 6]; 5],
}

impl Study {
    fn new(mode: Mode) -> Self {
        Self {
            mode,
            bands: Default::default(),
            worst: (0, 0, 0, 0),
            peak_acc: 0,
            terms: [[0; 6]; 5],
        }
    }

    pub(crate) fn alternatives(
        &mut self,
        scores: &[i16],
        lut: &[u16],
        nearest: &[u8],
        layer: usize,
        head: usize,
    ) -> Option<Vec<u16>> {
        let pos = scores.len() - 1;
        let error = nearest.iter().map(|&p| i32::from(p)).sum::<i32>() - 255;
        let band = &mut self.bands[pos / 64];
        if band.rows == 0 {
            band.min = error;
            band.max = error;
        }
        band.rows += 1;
        band.min = band.min.min(error);
        band.max = band.max.max(error);
        band.abs_error += u64::from(error.unsigned_abs());
        band.zero += nearest.iter().filter(|&&p| p == 0).count();
        band.entries += scores.len();
        if error.abs() > self.worst.0.abs() {
            self.worst = (error, pos, layer, head);
        }
        if matches!(self.mode, Mode::Nearest) {
            return None;
        }
        let weights = crate::ref_model::softmax_weights(scores, lut);
        Some(match self.mode {
            Mode::Apportioned => apportioned(&weights),
            Mode::Wide => {
                let z: u64 = weights.iter().map(|&w| u64::from(w)).sum();
                weights
                    .iter()
                    .map(|&w| ((u64::from(w) * 65280 + z / 2) / z) as u16)
                    .collect()
            }
            Mode::Nearest => unreachable!(),
        })
    }

    pub(crate) fn fraction_bits(&self) -> i32 {
        if matches!(self.mode, Mode::Wide) {
            8
        } else {
            0
        }
    }

    pub(crate) fn observe_term(
        &mut self,
        layer: usize,
        p: i64,
        mantissa: u8,
        exponent: u8,
        min: u8,
        weight: i64,
    ) {
        if !matches!(self.mode, Mode::Nearest) {
            return;
        }
        let class = if p == 0 {
            0
        } else if mantissa == 0 {
            1
        } else if exponent - min >= 16 {
            2
        } else if exponent - min >= 9 {
            3
        } else if weight == 0 {
            4
        } else {
            5
        };
        self.terms[layer][class] += 1;
    }

    pub(crate) fn observe_acc(&mut self, acc: &[i64; 8]) {
        for value in acc {
            self.peak_acc = self.peak_acc.max(value.unsigned_abs());
        }
    }
}

fn apportioned(weights: &[u32]) -> Vec<u16> {
    let z: u32 = weights.iter().sum();
    let mut values = Vec::with_capacity(weights.len());
    let mut remainders = Vec::with_capacity(weights.len());
    for (index, &w) in weights.iter().enumerate() {
        let scaled = w * 255;
        values.push((scaled / z) as u16);
        remainders.push((std::cmp::Reverse(scaled % z), index));
    }
    let missing = 255 - values.iter().sum::<u16>();
    // On equal remainder the earlier causal position receives the unit.
    remainders.sort_unstable();
    for &(_, index) in remainders.iter().take(usize::from(missing)) {
        values[index] += 1;
    }
    values
}

/// Score the same complete stories for every arithmetic mode. Resetting KV at
/// each story preserves absolute positions and keeps unrelated contexts apart.
fn held_out(
    model: &Path,
    tables: &Path,
    tokenizer: &Tokenizer,
    records: &[&str],
) -> Result<String, String> {
    let mut float = FloatTransformer::load(model)?;
    let mut modes = Vec::new();
    for mode in [Mode::Nearest, Mode::Apportioned, Mode::Wide] {
        modes.push((IntTransformer::load(tables)?, Study::new(mode)));
    }
    let mut bits = [0.0; 3];
    let mut agree = [0usize; 3];
    let mut wins = [0usize; 3];
    let (mut stories, mut bytes, mut positions) = (0, 0, 0);
    for text in records {
        let ids = tokenizer.encode(text, true, false);
        if ids.len() > 257 {
            continue;
        }
        stories += 1;
        bytes += text.len();
        float.reset_cache();
        for (net, _) in &mut modes {
            net.reset_cache();
        }
        let mut losses = [0.0; 3];
        for (pos, pair) in ids.windows(2).enumerate() {
            positions += 1;
            let logits = float.forward(pair[0], pos);
            let best = (0..logits.len())
                .max_by(|&a, &b| logits[a].total_cmp(&logits[b]).then(b.cmp(&a)))
                .unwrap();
            for (idx, (net, study)) in modes.iter_mut().enumerate() {
                let values = net.forward_mass(pair[0], pos, study);
                let id = net.sample_next(&values, 1, 16, 0, &[], false).0;
                agree[idx] += usize::from(id == best);
                let scores: Vec<_> = values.iter().map(|&v| f64::from(v) / 512.0).collect();
                losses[idx] -= crate::ref_model::softmax_f64(&scores)[pair[1]].log2();
            }
        }
        for i in 0..3 {
            bits[i] += losses[i];
            wins[i] += usize::from(losses[i] < losses[0]);
        }
    }
    if (stories, bytes, positions) != (296, 139756, 65241) || bits.iter().any(|x| !x.is_finite()) {
        return Err("unexpected held-out attention geometry or loss".into());
    }
    let mut out = format!(
        "Host integer arithmetic, {stories}/{} complete excerpts, {bytes} bytes and {positions} teacher-forced positions; BOS, no EOS.",
        records.len()
    );
    for (i, (_, study)) in modes.iter().enumerate() {
        write!(out, "\n{:?}: {:.8} bits/byte; {}/{} float top-one; {wins_count}/{stories} excerpts with strictly lower loss than nearest; peak absolute AV accumulator {}.",study.mode,bits[i] / bytes as f64,agree[i],positions,study.peak_acc,wins_count=wins[i]).unwrap();
    }
    Ok(out)
}

const FACT_DISTANCES: [usize; 3] = [0, 10, 20];

fn fact_prompt(tok: &Tokenizer, prompt: &str, filler: &str) -> Result<Vec<usize>, String> {
    let (fact, question) = prompt.rsplit_once(". ").ok_or("missing fact boundary")?;
    Ok(tok.encode(&format!("{fact}.{filler} {question}"), true, false))
}

/// Compare both sides of the public dialogue pairs after identical intervening
/// text. Use whole repeated sentences so every history decodes to ordinary text.
fn fact_retention(tables: &Path, tok: &Tokenizer) -> Result<String, String> {
    let mut net = IntTransformer::load(tables)?;
    let mut out = String::from(
        "Host integer fact retention. Signed margins are mean correct minus foil log probability including EOS.",
    );
    for mode in [Mode::Nearest, Mode::Apportioned, Mode::Wide] {
        let mut study = Study::new(mode);
        for repeats in FACT_DISTANCES {
            let filler = " The room was quiet.".repeat(repeats);
            let mut pairs = 0;
            let mut sides = 0;
            let mut lengths = Vec::new();
            let mut margins = Vec::new();
            for row in crate::console_bench::CASES.lines() {
                let cols: Vec<_> = row.split('\t').collect();
                let [case, first, second, a, b] = cols.as_slice() else {
                    return Err("invalid dialogue fixture".into());
                };
                let replies = [tok.encode(a, false, true), tok.encode(b, false, true)];
                let mut matched = 0;
                for (side, prompt) in [first, second].into_iter().enumerate() {
                    let ids = fact_prompt(tok, prompt, &filler)?;
                    if ids.is_empty()
                        || replies
                            .iter()
                            .any(|r| r.is_empty() || ids.len() + r.len() - 1 > 256)
                    {
                        return Err(format!(
                            "fact study exceeds the stock context in {case} after {repeats} filler sentences"
                        ));
                    }
                    lengths.push(ids.len());
                    net.reset_cache();
                    let mut base = Vec::new();
                    for (pos, &id) in ids.iter().enumerate() {
                        base = net.forward_mass(id, pos, &mut study);
                    }
                    let snap = net.snapshot_kv();
                    let mut score = [0.0; 2];
                    for (i, reply) in replies.iter().enumerate() {
                        net.restore_kv(&snap)?;
                        let mut logits = base.clone();
                        for (j, &id) in reply.iter().enumerate() {
                            score[i] += crate::tools::token_logp(&logits, id)?;
                            if j + 1 < reply.len() {
                                logits = net.forward_mass(id, ids.len() + j, &mut study);
                            }
                        }
                        score[i] /= reply.len() as f64;
                    }
                    let margin = score[side] - score[1 - side];
                    matched += usize::from(margin > 0.0);
                    margins.push(format!("{case}/{} {margin:+.4}", side + 1));
                }
                pairs += usize::from(matched == 2);
                sides += matched;
            }
            let (min, max) = (lengths.iter().min().unwrap(), lengths.iter().max().unwrap());
            write!(out, "\n{mode:?}, {repeats} filler sentences, {min}..{max} prompt positions: {pairs}/4 pairs, {sides}/8 facts. {}", margins.join(", ")).unwrap();
        }
    }
    Ok(out)
}

pub(crate) fn run(repo: &Path, args: &[String]) -> Result<String, String> {
    let model =
        crate::flag_path(args, "--model").unwrap_or_else(|| repo.join("models/stories260K.bin"));
    let tok =
        crate::flag_path(args, "--tokenizer").unwrap_or_else(|| repo.join("models/tok512.bin"));
    let temp = crate::scratch::Scratch::new("mass-study")?;
    crate::convert::convert_stock(&model, &tok, temp.path(), false, false)?;
    let tokenizer = Tokenizer::load(&tok)?;
    if args.iter().any(|arg| arg == "--facts") {
        if args
            .iter()
            .any(|arg| arg == "--corpus" || arg == "--prompt")
        {
            return Err("choose one fact, prompt or corpus study".into());
        }
        return fact_retention(temp.path(), &tokenizer);
    }
    if let Some(corpus) = crate::flag_path(args, "--corpus") {
        if args.iter().any(|arg| arg == "--prompt") {
            return Err("choose either --prompt or --corpus".into());
        }
        let raw = crate::sfc::read_capped(&corpus, 20_000_000)?;
        let records = crate::corpus_eval::stories(&raw)?;
        return held_out(&model, temp.path(), &tokenizer, &records);
    }
    let prompt = crate::flag_value(args, "--prompt").unwrap_or_else(|| "Once upon a time".into());
    let prefix = tokenizer.encode(&prompt, true, false);
    if prefix.len() > 256 {
        return Err("study prompt exceeds 256 positions".into());
    }
    let mut float = FloatTransformer::load(&model)?;
    let mut forced = Vec::new();
    let mut float_ids = Vec::new();
    let mut next = 1;
    for pos in 0..256 {
        let id = prefix.get(pos).copied().unwrap_or(next);
        forced.push(id);
        let logits = float.forward(id, pos);
        next = (0..logits.len())
            .max_by(|&i, &j| logits[i].total_cmp(&logits[j]).then(j.cmp(&i)))
            .ok_or("empty logits")?;
        float_ids.push(next);
    }
    let mut stock = IntTransformer::load(temp.path())?;
    let baseline: Vec<_> = forced
        .iter()
        .enumerate()
        .map(|(pos, &id)| stock.forward(id, pos))
        .collect();
    let stock_cache = stock.pack_prefix_kv(256)?;
    let mut out = format!(
        "Host checkpoint study, float-greedy continuation after {prompt:?}. All three arithmetic modes receive the same 256 input IDs."
    );
    for mode in [Mode::Nearest, Mode::Apportioned, Mode::Wide] {
        let mut model = IntTransformer::load(temp.path())?;
        let mut study = Study::new(mode);
        let mut float_agree = 0;
        let mut ids = Vec::new();
        let mut max_logit_drift = 0;
        let timer = Instant::now();
        for (pos, &id) in forced.iter().enumerate() {
            let logits = model.forward_mass(id, pos, &mut study);
            let selected = model.sample_next(&logits, 1, 16, 0, &[], false).0;
            float_agree += usize::from(selected == float_ids[pos]);
            ids.push(selected);
            for (&a, &b) in logits.iter().zip(&baseline[pos]) {
                max_logit_drift = max_logit_drift.max((i32::from(a) - i32::from(b)).abs());
            }
        }
        let millis = timer.elapsed().as_millis();
        if matches!(mode, Mode::Nearest)
            && (max_logit_drift != 0 || model.pack_prefix_kv(256)? != stock_cache)
        {
            return Err("instrumentation changed stock logits or cache".into());
        }
        let mut stock_agree = 0;
        for (scores, &id) in baseline.iter().zip(&ids) {
            stock_agree += usize::from(model.sample_next(scores, 1, 16, 0, &[], false).0 == id);
        }
        write!(out,"\n{mode:?}: float top-1 {float_agree}/256, stock top-1 {stock_agree}/256, max logit drift {max_logit_drift} Q9, residual saturations {}, other saturations {}, peak absolute AV accumulator {}, instrumented host {millis} ms.",model.residual_sat,model.other_sat,study.peak_acc).unwrap();
        if matches!(mode, Mode::Nearest) {
            writeln!(out,"\nAV terms by layer (zero probability, zero mantissa, gap >=16, gap 9..15, other rounded zero, live):").unwrap();
            for (layer, classes) in study.terms.iter().enumerate() {
                writeln!(out, "Layer {layer}: {classes:?}").unwrap();
            }
            for (i, b) in study.bands.iter().enumerate() {
                write!(out,"\nPositions {}..{}: {} rows, mass error {}..{}, mean absolute {:.3}, zero bytes {}/{}.",i*64,i*64+63,b.rows,b.min,b.max,b.abs_error as f64/b.rows as f64,b.zero,b.entries).unwrap();
            }
            write!(
                out,
                "\nWorst (mass error, position, layer, head): {:?}.",
                study.worst
            )
            .unwrap();
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paired_prompts_and_scored_replies_fit_the_stock_context() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../models/tok512.bin");
        if !path.exists() {
            return;
        }
        let tok = Tokenizer::load(&path).unwrap();
        for repeats in FACT_DISTANCES {
            let filler = " The room was quiet.".repeat(repeats);
            for row in crate::console_bench::CASES.lines() {
                let cols: Vec<_> = row.split('\t').collect();
                for prompt in &cols[1..3] {
                    let ids = fact_prompt(&tok, prompt, &filler).unwrap();
                    if repeats == 0 {
                        assert_eq!(ids, tok.encode(prompt, true, false));
                    }
                    for reply in &cols[3..5] {
                        assert!(ids.len() + tok.encode(reply, false, true).len() <= 257);
                    }
                }
            }
        }
    }

    #[test]
    fn uniform_cliff_and_remainder_ties() {
        for (n, mass) in [(169, 338), (170, 340), (171, 171), (256, 256)] {
            let probabilities = crate::ref_model::softmax_u8_lut(&vec![0; n], &[1]);
            assert_eq!(
                probabilities.iter().map(|&v| u32::from(v)).sum::<u32>(),
                mass
            );
            let p = apportioned(&vec![1; n]);
            assert_eq!(p.iter().sum::<u16>(), 255);
            assert!(p.windows(2).all(|w| w[0] >= w[1]));
            if n == 256 {
                assert_eq!(p[255], 0);
                assert!(p[..255].iter().all(|&v| v == 1));
            }
        }
    }
}
