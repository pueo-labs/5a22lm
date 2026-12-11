//! Device checks share the entry points used by the standalone replays.
use crate::{
    convert, flag_path, flag_value,
    ref_model::{IntTransformer, Tokenizer},
    sfc,
};
use std::{fmt::Write, path::Path};

pub(crate) const CASES: &str = include_str!("../../../test/dialogue/fact-pairs.tsv");

pub(crate) fn run(repo: &Path, args: &[String]) -> Result<String, String> {
    let suite = flag_value(args, "--suite").ok_or(
        "choose --suite dialogue, inference, picture, comet, intermission, measure, turtle, stage, stage-policies, mac-nmi, radio-stack, radio-phases, radio-prefix, actions, controller, saves, voice or audio",
    )?;
    if suite == "intermission" { return crate::club::run(repo, args, true); }
    if suite == "turtle" {
        return crate::turtle::run(repo, args, true);
    }
    if !matches!(suite.as_str(), "inference" | "dialogue")
        && args
            .iter()
            .any(|a| matches!(a.as_str(), "--model" | "--model-sha256" | "--tokenizer"))
    {
        return Err(format!(
            "{suite} does not accept these model options for the selected cartridge"
        ));
    }
    if suite == "dialogue" && args.iter().any(|a| a == "--core" || a == "--tokenizer") {
        return Err("dialogue uses the stock tokenizer and host integer reference".into());
    }
    if suite == "measure" {
        return crate::measure::run(repo, args, true);
    }
    if suite == "comet" {
        return crate::comet::run(repo, args, true);
    }
    if suite == "stage" {
        return crate::stage::run(repo, args, true);
    }
    if suite == "picture" {
        return crate::picture::run(repo, args, true);
    }
    if suite == "dialogue" {
        return dialogue(repo, args);
    }
    if suite == "inference" {
        if flag_path(args, "--core").is_some() {
            return Err("inference uses --emu for the installed independent cores".into());
        }
        return crate::projection::sequence(repo, args);
    }
    let core = flag_path(args, "--core").ok_or("emulator suites require --core <libretro.so>")?;
    let detail = match suite.as_str() {
        "voice" => crate::voice::native_control(repo, args)?,
        "stage-policies" => {
            crate::stage::compare_volunteers(repo, &core, flag_path(args, "--playset").as_deref())?
        }
        "mac-nmi" => crate::macbench::vblank_interrupt(repo, &core)?,
        "radio-stack" | "radio-phases" | "radio-prefix" => crate::projection::radio_stack(repo, args, &core)?,
        "actions" => crate::projection::action_desk(repo, args, true)?,
        "controller" => crate::lifecycle::check(repo, Some(&core))?,
        "saves" => {
            crate::midnight::verify(repo, &core, crate::midnight::Language::parse(args)?, None)?
        }
        "audio" => crate::sound::check_capture(repo, &core, None)?,
        _ => return Err(format!("unknown console bench suite {suite}")),
    };
    Ok(format!("{suite} emulator {}\n{detail}", core.display()))
}

fn dialogue(repo: &Path, args: &[String]) -> Result<String, String> {
    let scratch = crate::scratch::Scratch::new("dialogue")?;
    let model = flag_path(args, "--model").unwrap_or_else(|| repo.join("models/stories260K.bin"));
    let expected =
        flag_value(args, "--model-sha256").unwrap_or_else(|| sfc::EXPECTED_MODEL_SHA256.into());
    let meta = convert::convert_candidate(
        &model,
        &repo.join("models/tok512.bin"),
        scratch.path(),
        &expected,
    )?;
    let tok = Tokenizer::load(&scratch.path().join("tokenizer.bin"))?;
    let mut model = IntTransformer::load(scratch.path())?;
    let custom;
    let cases = if let Some(path) = flag_path(args,"--cases") {
        custom = sfc::read_capped(&path, 1024*1024)?;
        std::str::from_utf8(&custom).map_err(|_|"invalid dialogue case text")?
    } else { CASES };
    if cases.is_empty() || cases.lines().count() > 256 {return Err("expected 1 to 256 dialogue pairs".into());}
    let mut names = std::collections::BTreeSet::new();
    let mut report = format!(
        "dialogue-v1 host integer reference; greedy; prompt cap 24 with BOS; reply cap 12 including EOS\nmodel {} tokenizer {} cases {}\n",
        meta.model_sha256,
        meta.tok_sha256,
        sfc::sha256_hex(cases.as_bytes())
    );
    let mut both = 0;
    let mut total = 0;
    for row in cases.lines() {
        let cols: Vec<_> = row.split('\t').collect();
        let [id, first, second, left, right] = cols.as_slice() else {
            return Err("invalid dialogue fixture".into());
        };
        if !names.insert(*id) || cols.iter().any(|v| v.trim().is_empty() || v.len() > 512) || first==second || left==right {
            return Err("empty, repeated or ambiguous dialogue pair".into());
        }
        let replies = [
            tok.encode(left, false, true),
            tok.encode(right, false, true),
        ];
        if replies.iter().any(|ids| ids.len() > 12) {
            return Err(format!("{id} reply exceeds budget"));
        }
        let mut wins = 0;
        for (side, prompt) in [first, second].into_iter().enumerate() {
            let ids = tok.encode(prompt, true, false);
            if ids.len() > 24 {
                return Err(format!("{id} prompt exceeds budget"));
            }
            let (mut logits, pos) = crate::tools::prefill(&mut model, &ids)?;
            let snap = model.snapshot_kv();
            let mut scores = [0.0; 2];
            for (i, reply) in replies.iter().enumerate() {
                scores[i] = crate::tools::mean_logp(&mut model, &snap, &logits, reply, pos)?;
            }
            wins += usize::from(scores[side] > scores[1 - side]);
            model.restore_kv(&snap)?;
            let mut generated = Vec::new();
            for i in 0..12 {
                let (token, _) = model.sample_next(&logits, 1, 16, 1, &[], false);
                generated.push(token);
                if token == 2 || i == 11 {
                    break;
                }
                logits = model.forward(token, pos + i);
            }
            writeln!(
                report,
                "{id}/{} margin {:+.4} nats/token, IDs {:?}, reply {:?}",
                side + 1,
                scores[side] - scores[1 - side],
                generated,
                tok.decode_ids(&generated)
            )
            .unwrap();
        }
        both += usize::from(wins == 2);
        total += 1;
    }
    write!(report, "Both facts preferred on {both}/{total} pairs.").unwrap();
    Ok(report)
}
