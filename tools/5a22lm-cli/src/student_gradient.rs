//! Centered differences on the stock float path against full-sequence autograd.
use super::{FloatTransformer, convert};
use crate::sfc;
use std::{fmt::Write, path::Path};

const IDS: [usize; 7] = [1, 410, 447, 343, 269, 410, 447];
const START: usize = 2;
const EMBED: usize = 410 * 64 + 15;

fn losses(model: &mut FloatTransformer, ids: &[usize]) -> Vec<f64> {
    model.reset_cache();
    ids.windows(2)
        .enumerate()
        .map(|(pos, pair)| {
            let logits = model.forward(pair[0], pos);
            let best = logits.iter().copied().fold(f32::NEG_INFINITY, f32::max) as f64;
            let sum: f64 = logits.iter().map(|&x| (f64::from(x) - best).exp()).sum();
            best + sum.ln() - f64::from(logits[pair[1]])
        })
        .collect()
}

#[derive(Clone, Copy, Debug)]
enum Parameter {
    Input,
    Output,
    Tied,
    AttentionNorm,
    Query,
    Down,
}

impl Parameter {
    fn cell(self, model: &mut FloatTransformer) -> &mut f32 {
        match self {
            Self::Input | Self::Tied => &mut model.emb[EMBED],
            Self::Output => &mut model.classifier.as_mut().unwrap()[EMBED],
            Self::AttentionNorm => &mut model.rms_att[34],
            Self::Query => &mut model.wq[3026],
            Self::Down => &mut model.w2[6258],
        }
    }
    fn difference(self, model: &FloatTransformer) -> f64 {
        let mut copy = model.clone();
        if matches!(self, Self::Input | Self::Output) {
            copy.classifier = Some(copy.emb.clone());
        }
        let initial = *self.cell(&mut copy);
        let mut ends = [0.; 2];
        let points = [initial - 0.001, initial + 0.001];
        for (loss, point) in ends.iter_mut().zip(points) {
            *self.cell(&mut copy) = point;
            let per_target = losses(&mut copy, &IDS);
            *loss = per_target[START..].iter().sum::<f64>() / 4.;
        }
        (ends[1] - ends[0]) / f64::from(points[1] - points[0])
    }
}

pub(crate) fn check(repo: &Path) -> Result<String, String> {
    let raw = sfc::read_capped(
        &repo.join("models/stories260K.bin"),
        convert::MODEL_READ_CAP,
    )?;
    if sfc::sha256_hex(&raw) != sfc::EXPECTED_MODEL_SHA256 {
        return Err("student gradient receipt requires the pinned stock parent".into());
    }
    let mut model = FloatTransformer::decode(&raw, [64, 172, 5, 8, 4, 512, 512])?;
    let loss = losses(&mut model, &IDS);
    let expected = [
        4.15899524, 1.01526803, 1.98476558, 0.73509358, 0.57422118, 0.25613318,
    ];
    if loss
        .iter()
        .zip(expected)
        .any(|(v, e)| !v.is_finite() || (v - e).abs() > 0.00003)
    {
        return Err(format!("stock float teacher-forced loss differs: {loss:?}"));
    }
    let mut changed = IDS;
    changed[5] = 17;
    if losses(&mut model, &changed)[..4] != loss[..4] {
        return Err("a later input changed an earlier stock loss".into());
    }
    let mut report = format!(
        "Stock float model; four completion targets, mean loss {:.8} nats.",
        loss[START..].iter().sum::<f64>() / 4.
    );
    let cases = [
        (Parameter::Input, -0.061761525),
        (Parameter::Output, 0.660431431),
        (Parameter::Tied, 0.598669906),
        (Parameter::AttentionNorm, 0.088886706),
        (Parameter::Query, 0.185136224),
        (Parameter::Down, 0.849055169),
    ];
    let mut measured = [0.; 6];
    for (out, (parameter, oracle)) in measured.iter_mut().zip(cases) {
        *out = parameter.difference(&model);
        if !out.is_finite() || (*out - oracle).abs() > 0.002 {
            return Err(format!(
                "{parameter:?} finite difference {out} vs independent gradient {oracle}"
            ));
        }
        write!(report, "\n{parameter:?}: {out:.8} vs {oracle:.8}.").unwrap();
    }
    if (measured[0] + measured[1] - measured[2]).abs() > 0.002 {
        return Err("tied vocabulary gradient lost a contribution".into());
    }
    Ok(report)
}
