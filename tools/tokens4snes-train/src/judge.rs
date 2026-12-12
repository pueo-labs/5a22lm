//! Judge pass over a teach run: a local model scores every kept document
//! against the spec that produced it, so a prompt or teacher change is
//! measured before it feeds a corpus.
//!
//! `judge --run DIR --judge NAME --judge-revision REV --judge-license LIC
//! --runtime TEXT --quant TEXT [--server 127.0.0.1:1234] [--parallel 8]`
//! appends `judge.tsv` (index, kind, coherence, adherence, consistency,
//! craft, reason) and writes `judge-manifest.tsv`. A resume with different
//! settings is refused. `judge-report --runs DIR...` prints the means per
//! kind and run. Scores are 1 to 5; a reply that does not follow the score
//! format is recorded as unparsed, never guessed.

use crate::flag;
use crate::teach::{self, Server};
use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

pub const RUBRIC: &str = "t4s-judge-1";
const AXES: [&str; 4] = ["coherence", "adherence", "consistency", "craft"];

fn judge_prompt(spec: &str, text: &str) -> String {
    format!(
        "You are a strict editor for the text of a 1990s console adventure game and its storybook. A writer was \
         given this brief:\n<brief>\n{spec}\n</brief>\nThe writer produced:\n<text>\n{text}\n</text>\nScore the \
         text from 1 (bad) to 5 (excellent) on four axes. coherence: every event follows from earlier ones and \
         the whole reads as one piece. adherence: it does everything the brief asked, with the stated counts, \
         formats and length. consistency: no fact, object position, number or name contradicts another. craft: \
         the prose is natural, specific and worth reading, as good as the text of a well loved commercial game; \
         choppy, padded or generic writing scores low. Most texts deserve a 2 or 3 somewhere; give 5 only when \
         nothing could be improved. Reply with exactly two lines and nothing else:\nSCORES: C A S K\nWHY: one \
         sentence naming the biggest flaw\nwhere C A S K are the four integers in the order above."
    )
}

/// Parses the judge reply into four scores and a reason.
pub fn parse(reply: &str) -> Option<([u8; 4], String)> {
    let mut scores = None;
    let mut why = String::new();
    for line in reply.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("SCORES:") {
            let v: Vec<u8> = rest.split_whitespace().filter_map(|x| x.trim_matches(',').parse().ok()).collect();
            if v.len() == 4 && v.iter().all(|x| (1..=5).contains(x)) {
                scores = Some([v[0], v[1], v[2], v[3]]);
            }
        } else if let Some(rest) = line.strip_prefix("WHY:") {
            why = rest.trim().replace(['\t', '\n'], " ");
        }
    }
    scores.map(|s| (s, why))
}

fn read_manifest(run: &Path) -> Result<BTreeMap<String, String>, String> {
    let text = std::fs::read_to_string(run.join("manifest.tsv")).map_err(|e| format!("{}: {e}", run.display()))?;
    Ok(text.lines().filter_map(|l| l.split_once('\t')).map(|(k, v)| (k.to_string(), v.to_string())).collect())
}

pub fn run(args: &[String]) -> Result<String, String> {
    let dir = PathBuf::from(flag(args, "--run").ok_or("--run <dir> is required")?);
    let host = flag(args, "--server").unwrap_or("127.0.0.1:1234".into());
    let ip = host.rsplit_once(':').map(|(h, _)| h).unwrap_or(&host);
    if !matches!(ip, "127.0.0.1" | "localhost" | "[::1]") {
        return Err("the judge server must be on loopback; no remote services".into());
    }
    let parallel: usize = flag(args, "--parallel").unwrap_or("8".into()).parse().map_err(|_| "bad --parallel")?;
    let man = read_manifest(&dir)?;
    if man.get("grammar").map(String::as_str) != Some(teach::GRAMMAR) {
        return Err(format!("{} was made with another grammar; judge it with the matching build", dir.display()));
    }
    let seed: u64 = man.get("seed").and_then(|s| s.parse().ok()).ok_or("manifest has no seed")?;
    let get = |name: &str| flag(args, name).ok_or(format!("missing {name} (judge provenance is required)"));
    let srv = Arc::new(Server { host, model: flag(args, "--model").unwrap_or("default".into()), temperature: 0.0, top_p: 1.0, max_tokens: 120 });
    let jman = format!(
        "rubric\t{RUBRIC}\nrubric_sha256\t{}\njudge\t{}\njudge_revision\t{}\njudge_license\t{}\nruntime\t{}\nquantization\t{}\n\
         temperature\t0\nmax_tokens\t120\nthinking\toff\n",
        crate::ckpt::sha256_hex(judge_prompt("", "").as_bytes()),
        get("--judge")?,
        get("--judge-revision")?,
        get("--judge-license")?,
        get("--runtime")?,
        get("--quant")?,
    );
    let jman_path = dir.join("judge-manifest.tsv");
    match std::fs::read_to_string(&jman_path) {
        Ok(old) if old != jman => return Err(format!("{} differs from this judge's settings", jman_path.display())),
        Ok(_) => {}
        Err(_) => std::fs::write(&jman_path, &jman).map_err(|e| e.to_string())?,
    }
    let out_path = dir.join("judge.tsv");
    let done = teach::done_indices(&out_path);
    let kept = std::fs::File::open(dir.join("gen.tsv")).map_err(|e| e.to_string())?;
    let mut todo = Vec::new();
    for line in BufReader::new(kept).lines().map_while(Result::ok) {
        let f: Vec<&str> = line.splitn(5, '\t').collect();
        if f.len() == 5 {
            let index: u64 = f[0].parse().map_err(|_| "bad gen.tsv index")?;
            if crate::ckpt::sha256_hex(teach::spec(seed, index).prompt.as_bytes()) != f[3] {
                return Err(format!("index {index}: the spec this build makes differs from the one recorded in gen.tsv"));
            }
            if !done.contains(&index) {
                todo.push((index, f[1].to_string(), teach::unescape(f[4])));
            }
        }
    }
    let total = todo.len();
    let todo = Arc::new(todo);
    let next = Arc::new(AtomicUsize::new(0));
    let sink = Arc::new(Mutex::new(OpenOptions::new().create(true).append(true).open(&out_path).map_err(|e| e.to_string())?));
    let count = Arc::new(Mutex::new((0usize, 0usize)));
    let mut handles = Vec::new();
    for _ in 0..parallel.max(1) {
        let (todo, next, sink, count, srv) = (todo.clone(), next.clone(), sink.clone(), count.clone(), srv.clone());
        handles.push(std::thread::spawn(move || -> Result<(), String> {
            loop {
                let k = next.fetch_add(1, Ordering::SeqCst);
                let Some((index, kind, text)) = todo.get(k) else { return Ok(()) };
                let sp = teach::spec(seed, *index);
                let reply = match srv.complete(&judge_prompt(&sp.prompt, text), *index) {
                    Ok((r, _)) => r,
                    Err(e) if e == "length" => String::new(),
                    Err(e) => return Err(format!("index {index}: {e}")),
                };
                let row = match parse(&reply) {
                    Some((s, why)) => format!("{index}\t{kind}\t{}\t{}\t{}\t{}\t{why}\n", s[0], s[1], s[2], s[3]),
                    None => format!("{index}\t{kind}\t-\t-\t-\t-\tunparsed: {}\n", teach::escape(&reply)),
                };
                sink.lock().unwrap().write_all(row.as_bytes()).map_err(|e| e.to_string())?;
                let mut c = count.lock().unwrap();
                c.0 += 1;
                if row.contains("\t-\t") {
                    c.1 += 1;
                }
                if c.0 % 25 == 0 || c.0 == total {
                    eprintln!("judged {}/{total} ({} unparsed)", c.0, c.1);
                }
            }
        }));
    }
    for h in handles {
        h.join().map_err(|_| "judge worker panicked")??;
    }
    let c = count.lock().unwrap();
    Ok(format!("{}: judged {} ({} unparsed)", out_path.display(), c.0, c.1))
}

/// Means of each axis per kind for each run, plus the run's overall mean.
pub fn report(args: &[String]) -> Result<String, String> {
    let at = args.iter().position(|a| a == "--runs").ok_or("--runs <dir>... is required")?;
    let mut out = format!("{:<28} {:<9} {:>4} {}\n", "run", "kind", "n", AXES.map(|a| format!("{a:>11}")).join(""));
    for run in &args[at + 1..] {
        let f = std::fs::File::open(Path::new(run).join("judge.tsv")).map_err(|e| format!("{run}: {e}"))?;
        let mut by: BTreeMap<String, (usize, [f64; 4])> = BTreeMap::new();
        for line in BufReader::new(f).lines().map_while(Result::ok) {
            let c: Vec<&str> = line.split('\t').collect();
            let Some(s) = c.get(2..6).and_then(|v| v.iter().map(|x| x.parse::<f64>().ok()).collect::<Option<Vec<_>>>()) else { continue };
            for key in [c[1].to_string(), "ALL".to_string()] {
                let e = by.entry(key).or_insert((0, [0.0; 4]));
                e.0 += 1;
                for (a, v) in e.1.iter_mut().zip(&s) {
                    *a += v;
                }
            }
        }
        let name = Path::new(run).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        for (kind, (n, sum)) in by {
            let means: String = sum.iter().map(|v| format!("{:>11.2}", v / n as f64)).collect();
            out.push_str(&format!("{name:<28} {kind:<9} {n:>4} {means}\n"));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_reads_scores_and_refuses_bad_replies() {
        let (s, why) = parse("SCORES: 4 3 5 2\nWHY: The middle drags.").unwrap();
        assert_eq!(s, [4, 3, 5, 2]);
        assert_eq!(why, "The middle drags.");
        assert_eq!(parse("SCORES: 4, 3, 5, 2").unwrap().0, [4, 3, 5, 2]);
        assert!(parse("SCORES: 4 3 5").is_none());
        assert!(parse("SCORES: 4 3 9 2").is_none());
        assert!(parse("I think it is good.").is_none());
    }
}
