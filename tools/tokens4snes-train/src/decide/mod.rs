//! `decide`: first exact and learned decision policies (issue #78).
//!
//! Host experiment only. `decide stage` solves the Vanishing Act twin and
//! compiles volunteer tables; `decide station` fits the station intent
//! classifier. Both print Markdown; nothing is written to the repository.

pub mod stage;
pub mod station;

use crate::ckpt::sha256_hex;
use crate::flag;
use crate::tok::{EXPECTED_SHA256, Tokenizer};

fn tokenizer(args: &[String]) -> Result<Tokenizer, String> {
    let path = flag(args, "--tokenizer").unwrap_or("models/tok512.bin".into());
    let raw = std::fs::read(&path).map_err(|e| format!("read {path}: {e}"))?;
    if sha256_hex(&raw) != EXPECTED_SHA256 {
        return Err("tokenizer SHA-256 differs from the pinned tok512.bin".into());
    }
    Tokenizer::from_bytes(&raw)
}

pub fn run(args: &[String]) -> Result<String, String> {
    match args.get(1).map(String::as_str) {
        Some("stage") => Ok(stage::report()),
        Some("station") => station::report(&tokenizer(args)?),
        Some("all") => Ok(format!("{}\n{}", stage::report(), station::report(&tokenizer(args)?)?)),
        _ => Err("usage: tokens4snes-train decide stage|station|all [--tokenizer models/tok512.bin]".into()),
    }
}
