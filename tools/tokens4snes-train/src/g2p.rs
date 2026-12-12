//! Speech front end, first cut (#77): letter-to-sound trees and a
//! frequency-ranked exception lexicon from CMUdict, measured against a
//! ROM byte budget. Host experiment only; nothing here is linked into a ROM.
//!
//! Method
//! - Parse: the first pronunciation of each word (alternates such as
//!   `word(2)` are dropped), spelling limited to a-z and apostrophe, stress
//!   digits moved into a separate field. A phone label is `phone * 4 +
//!   stress`, with stress 0, 1 or 2 on vowels and 3 on consonants.
//! - Split: bucket = first two bytes of SHA-256(word), big endian, mod 20.
//!   Bucket 0 is test, 1 is dev, 2 to 19 train (5%, 5%, 90%).
//! - Align: every letter takes exactly one unit: nothing (epsilon), one
//!   phone, or two phones (x to K S). Soft EM (forward-backward expected
//!   counts over every monotone alignment) on a dense table of unit
//!   probabilities per letter, from a flat start; the final alignment is the
//!   Viterbi path. Phones are aligned without stress; stress then rides on
//!   the aligned vowel, so a unit carries stress.
//! - Trees: one binary CART per letter over the symbols at offsets -3..+3
//!   (word edge is its own symbol). A question is "the symbol at offset p
//!   is c". Splits maximise entropy gain. All trees grow best first from one
//!   global queue, so the forest for any node budget is a prefix of one run.
//! - Lexicon: words the trees get wrong (phones or stress), ranked by a word
//!   count list, packed in rank order until the byte budget is spent.
//!
//! Byte accounting (what a 65816 table would hold)
//! - Internal node: 3 bytes (offset 3 bits and symbol 5 bits, then a 16-bit
//!   skip to the "no" child; the "yes" child follows in preorder).
//! - Leaf: 2 bytes (a marker byte, then a 1-byte unit index; 3 bytes if
//!   there are more than 256 units).
//! - Per tree: a 2-byte root pointer. Unit table: 2 bytes per unit (two
//!   phone-and-stress bytes, padded).
//! - Lexicon entry: 2-byte index offset, 1-byte letter count, 5 bits per
//!   letter, 1-byte phone count, 1 byte per phone (6-bit phone, 2-bit stress).

use crate::flag;
use sha2::{Digest, Sha256};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BinaryHeap, HashMap, HashSet};
use std::fmt::Write as _;
use std::time::Instant;

pub const PHONES: [&str; 39] = [
    "AA", "AE", "AH", "AO", "AW", "AY", "B", "CH", "D", "DH", "EH", "ER", "EY", "F", "G", "HH",
    "IH", "IY", "JH", "K", "L", "M", "N", "NG", "OW", "OY", "P", "R", "S", "SH", "T", "TH", "UH",
    "UW", "V", "W", "Y", "Z", "ZH",
];
pub const NO_STRESS: u8 = 3;
const APOS: u8 = 26;
const EDGE: u8 = 27;
const SYMS: usize = 28;
pub const LETTERS: usize = 27;
pub const OFFSETS: [isize; 6] = [-3, -2, -1, 1, 2, 3];
const NP: usize = PHONES.len();
const TWO: usize = NP;
const EPS: usize = NP + NP * NP;
const UNITS: usize = EPS + 1;
pub const BUDGETS_KIB: [usize; 5] = [8, 16, 24, 32, 40];

/// Training samples per letter: (context window, global unit index).
pub type Samples = Vec<Vec<([u8; 6], u16)>>;

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub word: String,
    pub letters: Vec<u8>,
    /// phone * 4 + stress
    pub labels: Vec<u8>,
}

fn sym(c: char) -> Option<u8> {
    match c {
        'a'..='z' => Some(c as u8 - b'a'),
        '\'' => Some(APOS),
        _ => None,
    }
}

fn phone_name(label: u8) -> String {
    let p = PHONES[(label >> 2) as usize];
    match label & 3 {
        NO_STRESS => p.to_string(),
        s => format!("{p}{s}"),
    }
}

/// Parse CMUdict text. Returns entries plus (alternates, unusable) counts.
pub fn parse_dict(text: &str) -> (Vec<Entry>, usize, usize) {
    let index: HashMap<&str, u8> = PHONES.iter().enumerate().map(|(i, p)| (*p, i as u8)).collect();
    let (mut out, mut seen, mut alternates, mut unusable) = (Vec::new(), HashSet::new(), 0, 0);
    for line in text.lines() {
        let line = line.split('#').next().unwrap().trim();
        let mut parts = line.split_whitespace();
        let Some(word) = parts.next() else { continue };
        if word.contains('(') {
            alternates += 1;
            continue;
        }
        let word = word.to_lowercase();
        let letters: Option<Vec<u8>> = word.chars().map(sym).collect();
        let labels: Option<Vec<u8>> = parts
            .map(|t| {
                let (name, stress) = match t.chars().last()? {
                    d @ '0'..='2' => (&t[..t.len() - 1], d as u8 - b'0'),
                    _ => (t, NO_STRESS),
                };
                Some(index.get(name)? * 4 + stress)
            })
            .collect();
        match (letters, labels) {
            (Some(l), Some(p)) if !l.is_empty() && !p.is_empty() => {
                if seen.insert(word.clone()) {
                    out.push(Entry { word, letters: l, labels: p });
                }
            }
            _ => unusable += 1,
        }
    }
    (out, alternates, unusable)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Split {
    Train,
    Dev,
    Test,
}

pub fn bucket(text: &str) -> u16 {
    let d = Sha256::digest(text.as_bytes());
    u16::from_be_bytes([d[0], d[1]]) % 20
}

pub fn split_of(text: &str) -> Split {
    match bucket(text) {
        0 => Split::Test,
        1 => Split::Dev,
        _ => Split::Train,
    }
}

/// Unit probabilities per letter, as costs (negative log probability).
pub struct Aligner {
    cost: Vec<f64>,
}

/// Unit index for a letter ending at phone `j` (1-based) having taken `t`.
fn unit_at(ph: &[usize], j: usize, t: usize) -> usize {
    match t {
        0 => EPS,
        1 => ph[j - 1],
        _ => TWO + ph[j - 2] * NP + ph[j - 1],
    }
}

impl Aligner {
    /// Flat start: per letter, epsilon 0.2, any one phone 0.75 / 39 and any
    /// phone pair 0.05 / 39^2. The first E step then spreads counts over
    /// every monotone alignment, which favours the diagonal by itself.
    fn start() -> Self {
        let mut cost = vec![0.0; LETTERS * UNITS];
        for c in 0..LETTERS {
            for u in 0..UNITS {
                cost[c * UNITS + u] = -match u {
                    EPS => 0.2f64,
                    u if u < TWO => 0.75 / NP as f64,
                    _ => 0.05 / (NP * NP) as f64,
                }
                .ln();
            }
        }
        Aligner { cost }
    }

    fn from_counts(counts: &[f64]) -> Self {
        let mut cost = vec![0.0; LETTERS * UNITS];
        for c in 0..LETTERS {
            let row = &counts[c * UNITS..(c + 1) * UNITS];
            let alpha = |u: usize| if u < TWO || u == EPS { 0.5 } else { 0.01 };
            let total: f64 = row.iter().enumerate().map(|(u, &k)| k + alpha(u)).sum();
            for (u, &k) in row.iter().enumerate() {
                cost[c * UNITS + u] = -((k + alpha(u)) / total).ln();
            }
        }
        Aligner { cost }
    }

    /// Forward-backward over the alignment lattice: add each unit's
    /// posterior count for this word into `counts`.
    fn expect(&self, letters: &[u8], labels: &[u8], counts: &mut [f64]) {
        let (l, p) = (letters.len(), labels.len());
        if p > 2 * l {
            return;
        }
        let ph: Vec<usize> = labels.iter().map(|&x| (x >> 2) as usize).collect();
        let w = p + 1;
        let prob = |i: usize, j: usize, t: usize| -> f64 {
            // Letter i (0-based) ending at phone j having taken t phones.
            (-self.cost[letters[i] as usize * UNITS + unit_at(&ph, j, t)]).exp()
        };
        let mut fwd = vec![0.0; (l + 1) * w];
        let mut bwd = vec![0.0; (l + 1) * w];
        fwd[0] = 1.0;
        for i in 1..=l {
            for j in 0..=p {
                let mut s = 0.0;
                for t in 0..=2usize.min(j) {
                    s += fwd[(i - 1) * w + j - t] * prob(i - 1, j, t);
                }
                fwd[i * w + j] = s;
            }
        }
        let z = fwd[l * w + p];
        if !(z > 0.0 && z.is_finite()) {
            return;
        }
        bwd[l * w + p] = 1.0;
        for i in (0..l).rev() {
            for j in 0..=p {
                let mut s = 0.0;
                for t in 0..=2usize.min(p - j) {
                    s += prob(i, j + t, t) * bwd[(i + 1) * w + j + t];
                }
                bwd[i * w + j] = s;
            }
        }
        for i in 1..=l {
            let row = letters[i - 1] as usize * UNITS;
            for j in 0..=p {
                for t in 0..=2usize.min(j) {
                    let post = fwd[(i - 1) * w + j - t] * prob(i - 1, j, t) * bwd[i * w + j] / z;
                    counts[row + unit_at(&ph, j, t)] += post;
                }
            }
        }
    }

    /// Best alignment as the number of phones (0, 1 or 2) each letter takes.
    pub fn align(&self, letters: &[u8], labels: &[u8]) -> Option<Vec<u8>> {
        let (l, p) = (letters.len(), labels.len());
        if p > 2 * l {
            return None;
        }
        let ph: Vec<usize> = labels.iter().map(|&x| (x >> 2) as usize).collect();
        let w = p + 1;
        let mut dp = vec![f64::INFINITY; (l + 1) * w];
        let mut back = vec![0u8; (l + 1) * w];
        dp[0] = 0.0;
        for i in 1..=l {
            let row = letters[i - 1] as usize * UNITS;
            for j in 0..=p {
                let mut best = (f64::INFINITY, 0u8);
                // Order of trial fixes ties: one phone, then epsilon, then two.
                if j >= 1 {
                    let v = dp[(i - 1) * w + j - 1] + self.cost[row + ph[j - 1]];
                    if v < best.0 {
                        best = (v, 1);
                    }
                }
                let v = dp[(i - 1) * w + j] + self.cost[row + EPS];
                if v < best.0 {
                    best = (v, 0);
                }
                if j >= 2 {
                    let v = dp[(i - 1) * w + j - 2] + self.cost[row + TWO + ph[j - 2] * NP + ph[j - 1]];
                    if v < best.0 {
                        best = (v, 2);
                    }
                }
                dp[i * w + j] = best.0;
                back[i * w + j] = best.1;
            }
        }
        if !dp[l * w + p].is_finite() {
            return None;
        }
        let (mut take, mut j) = (vec![0u8; l], p);
        for i in (1..=l).rev() {
            take[i - 1] = back[i * w + j];
            j -= take[i - 1] as usize;
        }
        Some(take)
    }
}

/// Soft EM: expected unit counts over every alignment, re-estimate, repeat.
/// Words are visited in input order, so the float sums are deterministic.
pub fn train_aligner(entries: &[&Entry], iters: usize) -> Aligner {
    let mut a = Aligner::start();
    for _ in 0..iters {
        let mut counts = vec![0.0f64; LETTERS * UNITS];
        for e in entries {
            a.expect(&e.letters, &e.labels, &mut counts);
        }
        a = Aligner::from_counts(&counts);
    }
    a
}

/// Split labels into per-letter units by an alignment.
pub fn units_of(labels: &[u8], take: &[u8]) -> Vec<Vec<u8>> {
    let mut j = 0;
    take.iter()
        .map(|&t| {
            let u = labels[j..j + t as usize].to_vec();
            j += t as usize;
            u
        })
        .collect()
}

pub fn context(letters: &[u8], i: usize) -> [u8; 6] {
    let mut ctx = [EDGE; 6];
    for (k, off) in OFFSETS.iter().enumerate() {
        let at = i as isize + off;
        if at >= 0 && (at as usize) < letters.len() {
            ctx[k] = letters[at as usize];
        }
    }
    ctx
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    /// Majority unit (global index) of the training samples here.
    pub maj: u16,
    pub pos: u8,
    pub sym: u8,
    pub yes: u32,
    pub no: u32,
    /// Expansion order; u32::MAX while a leaf.
    pub seq: u32,
}

#[derive(Debug, PartialEq)]
pub struct Forest {
    pub trees: Vec<Vec<Node>>,
    pub grown: usize,
}

impl Forest {
    pub fn predict(&self, letter: u8, ctx: &[u8; 6], cap: usize) -> u16 {
        let t = &self.trees[letter as usize];
        let mut n = 0;
        loop {
            let nd = &t[n];
            if (nd.seq as usize) >= cap {
                return nd.maj;
            }
            n = if ctx[nd.pos as usize] == nd.sym { nd.yes } else { nd.no } as usize;
        }
    }

    pub fn word(&self, letters: &[u8], units: &[Vec<u8>], cap: usize) -> Vec<u8> {
        (0..letters.len())
            .flat_map(|i| units[self.predict(letters[i], &context(letters, i), cap) as usize].iter().copied())
            .collect()
    }
}

fn xlogx(x: u32) -> f64 {
    if x == 0 { 0.0 } else { x as f64 * (x as f64).ln() }
}

struct Cand {
    gain: f64,
    letter: usize,
    node: u32,
    pos: u8,
    sym: u8,
}

impl PartialEq for Cand {
    fn eq(&self, o: &Self) -> bool {
        self.cmp(o) == Ordering::Equal
    }
}
impl Eq for Cand {}
impl PartialOrd for Cand {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Cand {
    fn cmp(&self, o: &Self) -> Ordering {
        self.gain
            .total_cmp(&o.gain)
            .then(o.letter.cmp(&self.letter))
            .then(o.node.cmp(&self.node))
    }
}

/// Majority class and best question for samples `idx` (local class IDs).
fn best_split(
    ctx: &[[u8; 6]],
    cls: &[u16],
    idx: &[u32],
    nc: usize,
    min_leaf: usize,
) -> (u16, Option<(f64, u8, u8)>) {
    let mut parent = vec![0u32; nc];
    for &i in idx {
        parent[cls[i as usize] as usize] += 1;
    }
    let maj = (0..nc).fold(0, |b, c| if parent[c] > parent[b] { c } else { b }) as u16;
    let n = idx.len();
    if n < 2 * min_leaf || parent[maj as usize] as usize == n {
        return (maj, None);
    }
    let mut hist = vec![0u32; 6 * SYMS * nc];
    for &i in idx {
        let c = cls[i as usize] as usize;
        for (p, &s) in ctx[i as usize].iter().enumerate() {
            hist[(p * SYMS + s as usize) * nc + c] += 1;
        }
    }
    let pf = xlogx(n as u32) - parent.iter().map(|&c| xlogx(c)).sum::<f64>();
    let mut best: Option<(f64, u8, u8)> = None;
    for p in 0..6 {
        for s in 0..SYMS {
            let yes = &hist[(p * SYMS + s) * nc..(p * SYMS + s + 1) * nc];
            let ny: u32 = yes.iter().sum();
            if (ny as usize) < min_leaf || n - (ny as usize) < min_leaf {
                continue;
            }
            let fy = xlogx(ny) - yes.iter().map(|&c| xlogx(c)).sum::<f64>();
            let fno = xlogx(n as u32 - ny) - yes.iter().zip(&parent).map(|(&y, &t)| xlogx(t - y)).sum::<f64>();
            let gain = pf - fy - fno;
            if gain > 1e-9 && best.is_none_or(|b| gain > b.0 + 1e-12) {
                best = Some((gain, p as u8, s as u8));
            }
        }
    }
    (maj, best)
}

/// Grow every letter's tree best first from one queue, up to `max_internal`
/// expansions in total. Samples are (context, global unit) per letter.
pub fn grow(samples: &[Vec<([u8; 6], u16)>], max_internal: usize, min_leaf: usize) -> Forest {
    struct Work {
        ctx: Vec<[u8; 6]>,
        cls: Vec<u16>,
        classes: Vec<u16>,
        idx: Vec<u32>,
        range: Vec<(usize, usize)>,
    }
    let mut heap = BinaryHeap::new();
    let mut trees = Vec::new();
    let mut work = Vec::new();
    for (letter, s) in samples.iter().enumerate() {
        let mut classes: Vec<u16> = s.iter().map(|x| x.1).collect();
        classes.sort_unstable();
        classes.dedup();
        let local: HashMap<u16, u16> = classes.iter().enumerate().map(|(i, &c)| (c, i as u16)).collect();
        let w = Work {
            ctx: s.iter().map(|x| x.0).collect(),
            cls: s.iter().map(|x| local[&x.1]).collect(),
            idx: (0..s.len() as u32).collect(),
            range: vec![(0, s.len())],
            classes,
        };
        let root = if s.is_empty() {
            Node { maj: 0, pos: 0, sym: 0, yes: 0, no: 0, seq: u32::MAX }
        } else {
            let (maj, split) = best_split(&w.ctx, &w.cls, &w.idx, w.classes.len(), min_leaf);
            if let Some((gain, pos, sym)) = split {
                heap.push(Cand { gain, letter, node: 0, pos, sym });
            }
            Node { maj: w.classes[maj as usize], pos: 0, sym: 0, yes: 0, no: 0, seq: u32::MAX }
        };
        trees.push(vec![root]);
        work.push(w);
    }
    let mut grown = 0;
    while grown < max_internal {
        let Some(c) = heap.pop() else { break };
        let w = &mut work[c.letter];
        let (a, b) = w.range[c.node as usize];
        let (yes, no): (Vec<u32>, Vec<u32>) =
            w.idx[a..b].iter().partition(|&&i| w.ctx[i as usize][c.pos as usize] == c.sym);
        let mid = a + yes.len();
        w.idx[a..mid].copy_from_slice(&yes);
        w.idx[mid..b].copy_from_slice(&no);
        let t = &mut trees[c.letter];
        let mut kids = [0u32; 2];
        for (k, (lo, hi)) in [(a, mid), (mid, b)].into_iter().enumerate() {
            let id = t.len() as u32;
            let (maj, split) = best_split(&w.ctx, &w.cls, &w.idx[lo..hi], w.classes.len(), min_leaf);
            t.push(Node { maj: w.classes[maj as usize], pos: 0, sym: 0, yes: 0, no: 0, seq: u32::MAX });
            w.range.push((lo, hi));
            if let Some((gain, pos, sym)) = split {
                heap.push(Cand { gain, letter: c.letter, node: id, pos, sym });
            }
            kids[k] = id;
        }
        let nd = &mut t[c.node as usize];
        (nd.pos, nd.sym, nd.yes, nd.no, nd.seq) = (c.pos, c.sym, kids[0], kids[1], grown as u32);
        grown += 1;
    }
    Forest { trees, grown }
}

/// Bytes for a forest of `internal` expansions over `trees` trees and
/// `units` distinct units, in the packed layout in the module notes.
pub fn tree_bytes(internal: usize, trees: usize, units: usize) -> usize {
    let leaf = if units <= 256 { 2 } else { 3 };
    3 * internal + leaf * (internal + trees) + 2 * trees + 2 * units
}

/// Largest expansion count whose forest fits in `budget` bytes.
pub fn max_internal(budget: usize, trees: usize, units: usize) -> usize {
    let leaf = if units <= 256 { 2 } else { 3 };
    let fixed = leaf * trees + 2 * trees + 2 * units;
    budget.saturating_sub(fixed) / (3 + leaf)
}

pub fn lexicon_entry_bytes(letters: usize, phones: usize) -> usize {
    2 + 1 + (5 * letters).div_ceil(8) + 1 + phones
}

fn edit_distance(a: &[u8], b: &[u8]) -> usize {
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut cur = vec![i + 1; b.len() + 1];
        for (j, y) in b.iter().enumerate() {
            cur[j + 1] = (prev[j] + usize::from(x != y)).min(prev[j + 1] + 1).min(cur[j] + 1);
        }
        prev = cur;
    }
    prev[b.len()]
}

fn stress_pattern(labels: &[u8]) -> Vec<u8> {
    labels.iter().map(|l| l & 3).filter(|&s| s != NO_STRESS).collect()
}

#[derive(Clone, Copy, Default)]
pub struct Score {
    pub phones_ok: bool,
    pub stress_ok: bool,
    pub edits: u32,
    pub len: u32,
}

impl Score {
    pub fn of(pred: &[u8], gold: &[u8]) -> Self {
        let (p, g): (Vec<u8>, Vec<u8>) = (pred.iter().map(|x| x >> 2).collect(), gold.iter().map(|x| x >> 2).collect());
        let edits = edit_distance(&p, &g) as u32;
        Score { phones_ok: edits == 0, stress_ok: stress_pattern(pred) == stress_pattern(gold), edits, len: g.len() as u32 }
    }
    fn perfect(len: u32) -> Self {
        Score { phones_ok: true, stress_ok: true, edits: 0, len }
    }
}

#[derive(Clone, Copy, Default)]
pub struct Tally {
    pub weight: u64,
    pub full: u64,
    pub phones: u64,
    pub stress: u64,
    pub edits: u64,
    pub len: u64,
}

impl Tally {
    pub fn add(&mut self, s: Score, w: u64) {
        self.weight += w;
        self.full += w * u64::from(s.phones_ok && s.stress_ok);
        self.phones += w * u64::from(s.phones_ok);
        self.stress += w * u64::from(s.stress_ok);
        self.edits += w * s.edits as u64;
        self.len += w * s.len as u64;
    }
    fn pct(a: u64, b: u64) -> f64 {
        if b == 0 { 0.0 } else { 100.0 * a as f64 / b as f64 }
    }
    pub fn word(&self) -> f64 {
        Self::pct(self.full, self.weight)
    }
    pub fn cells(&self) -> String {
        format!(
            "{:.2} | {:.2} | {:.2} | {:.2}",
            self.word(),
            Self::pct(self.phones, self.weight),
            100.0 - Self::pct(self.edits, self.len),
            Self::pct(self.stress, self.weight)
        )
    }
}

/// Word counts per split of a raw text, documents split on `<|endoftext|>`.
/// Documents in bucket 0 are test, 1 dev, the rest rank the lexicon.
pub struct TextCounts {
    pub rank: BTreeMap<String, u64>,
    pub dev: BTreeMap<String, u64>,
    pub test: BTreeMap<String, u64>,
    pub docs: [usize; 3],
}

pub fn count_text(text: &str, known: &HashMap<String, usize>) -> TextCounts {
    let mut t = TextCounts { rank: BTreeMap::new(), dev: BTreeMap::new(), test: BTreeMap::new(), docs: [0; 3] };
    for doc in text.split("<|endoftext|>") {
        let doc = doc.trim();
        if doc.is_empty() {
            continue;
        }
        let (map, slot) = match split_of(doc) {
            Split::Train => (&mut t.rank, 0),
            Split::Dev => (&mut t.dev, 1),
            Split::Test => (&mut t.test, 2),
        };
        t.docs[slot] += 1;
        let lower = doc.to_lowercase().replace('\u{2019}', "'");
        for raw in lower.split(|c: char| !(c.is_ascii_lowercase() || c == '\'')) {
            let word = if known.contains_key(raw) { raw } else { raw.trim_matches('\'') };
            if !word.is_empty() {
                *map.entry(word.to_string()).or_insert(0) += 1;
            }
        }
    }
    t
}

/// `word count` per line (tab or space separated), lowercased.
pub fn read_freq(text: &str) -> Result<BTreeMap<String, u64>, String> {
    let mut out = BTreeMap::new();
    for (n, line) in text.lines().enumerate() {
        let mut parts = line.split_whitespace();
        let (Some(w), Some(c)) = (parts.next(), parts.next()) else { continue };
        let c: u64 = c.parse().map_err(|_| format!("--freq line {}: bad count {c:?}", n + 1))?;
        *out.entry(w.to_lowercase()).or_insert(0) += c;
    }
    Ok(out)
}

/// Rank order of dictionary entries: count descending, then the proxy
/// (shorter words first, then SHA-256 of the word) for ties and zeros.
pub fn rank_order(entries: &[Entry], freq: &BTreeMap<String, u64>) -> Vec<usize> {
    let mut keyed: Vec<(u64, usize, [u8; 8], usize)> = entries
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let d = Sha256::digest(e.word.as_bytes());
            (freq.get(&e.word).copied().unwrap_or(0), e.letters.len(), d[..8].try_into().unwrap(), i)
        })
        .collect();
    keyed.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    keyed.into_iter().map(|k| k.3).collect()
}

/// Fill the lexicon in rank order with entries the trees get wrong.
/// Returns membership flags, entry count and bytes used.
pub fn fill_lexicon(entries: &[Entry], order: &[usize], wrong: &[bool], budget: usize) -> (Vec<bool>, usize, usize) {
    let (mut inside, mut n, mut used) = (vec![false; entries.len()], 0, 0);
    for &i in order {
        if !wrong[i] {
            continue;
        }
        let b = lexicon_entry_bytes(entries[i].letters.len(), entries[i].labels.len());
        if used + b <= budget {
            inside[i] = true;
            used += b;
            n += 1;
        }
    }
    (inside, n, used)
}

fn text_tally(counts: &BTreeMap<String, u64>, index: &HashMap<String, usize>, scores: &[Score], lex: &[bool]) -> (Tally, u64, u64) {
    let (mut t, mut oov, mut via_lex) = (Tally::default(), 0, 0);
    for (w, &c) in counts {
        match index.get(w) {
            None => oov += c,
            Some(&i) if lex[i] => {
                via_lex += c;
                t.add(Score::perfect(scores[i].len), c);
            }
            Some(&i) => t.add(scores[i], c),
        }
    }
    (t, oov, via_lex)
}

struct Best {
    k: usize,
    tree: usize,
    lex_n: usize,
    lex_bytes: usize,
    dev: Tally,
    test: Tally,
    dev_lex: u64,
    test_lex: u64,
}

pub fn run(args: &[String]) -> Result<String, String> {
    let start = Instant::now();
    let dict = flag(args, "--dict").ok_or("g2p needs --dict <cmudict.dict>")?;
    let min_leaf: usize = flag(args, "--min-leaf").map_or(Ok(2), |v| v.parse()).map_err(|_| "--min-leaf")?;
    let iters: usize = flag(args, "--iters").map_or(Ok(8), |v| v.parse()).map_err(|_| "--iters")?;
    let step: usize = flag(args, "--step").map_or(Ok(250), |v| v.parse()).map_err(|_| "--step")?;
    let show_test = args.iter().any(|a| a == "--test");
    let raw = std::fs::read(&dict).map_err(|e| format!("read {dict}: {e}"))?;
    let text = String::from_utf8_lossy(&raw);
    let (entries, alternates, unusable) = parse_dict(&text);
    let mut out = String::new();
    writeln!(
        out,
        "dict {dict} sha256 {}\nentries {} (alternates dropped {alternates}, unusable spellings or phones {unusable})",
        crate::ckpt::sha256_hex(&raw),
        entries.len()
    )
    .unwrap();
    let split: Vec<Split> = entries.iter().map(|e| split_of(&e.word)).collect();
    let train: Vec<&Entry> = entries.iter().zip(&split).filter(|x| *x.1 == Split::Train).map(|x| x.0).collect();
    let count = |s: Split| split.iter().filter(|&&x| x == s).count();
    writeln!(out, "split by sha256(word)[0..2] mod 20: train {}, dev {}, test {}", train.len(), count(Split::Dev), count(Split::Test)).unwrap();

    let aligner = train_aligner(&train, iters);
    let mut registry: BTreeMap<Vec<u8>, u16> = BTreeMap::new();
    let mut aligned = Vec::new();
    for e in &train {
        if let Some(take) = aligner.align(&e.letters, &e.labels) {
            let us = units_of(&e.labels, &take);
            for u in &us {
                registry.entry(u.clone()).or_insert(0);
            }
            aligned.push((*e, us));
        }
    }
    registry.entry(Vec::new()).or_insert(0);
    let units: Vec<Vec<u8>> = registry.keys().cloned().collect();
    for (i, v) in registry.values_mut().enumerate() {
        *v = i as u16;
    }
    let mut samples: Samples = vec![Vec::new(); LETTERS];
    for (e, us) in &aligned {
        for (i, u) in us.iter().enumerate() {
            samples[e.letters[i] as usize].push((context(&e.letters, i), registry[u]));
        }
    }
    let n_samples: usize = samples.iter().map(Vec::len).sum();
    let per_letter = samples
        .iter()
        .map(|s| {
            let mut c: Vec<u16> = s.iter().map(|x| x.1).collect();
            c.sort_unstable();
            c.dedup();
            c.len()
        })
        .max()
        .unwrap_or(0);
    writeln!(
        out,
        "alignment: soft EM, {iters} iterations, Viterbi final; aligned {} of {} train words; {} units (most per letter {per_letter}); {n_samples} letter samples",
        aligned.len(),
        train.len(),
        units.len()
    )
    .unwrap();
    let doubles: Vec<String> = units
        .iter()
        .filter(|u| u.len() == 2)
        .map(|u| u.iter().map(|&l| phone_name(l)).collect::<Vec<_>>().join("_"))
        .take(12)
        .collect();
    writeln!(out, "two-phone units (first 12 of {}): {}", units.iter().filter(|u| u.len() == 2).count(), doubles.join(" ")).unwrap();

    let max_k = max_internal(40 * 1024, LETTERS, units.len());
    let forest = grow(&samples, max_k, min_leaf);
    writeln!(out, "trees: CART per letter over offsets -3..+3, min leaf {min_leaf}, grew {} of {max_k} expansions best first", forest.grown).unwrap();

    let index: HashMap<String, usize> = entries.iter().enumerate().map(|(i, e)| (e.word.clone(), i)).collect();
    let (freq, source, text_counts) = if let Some(f) = flag(args, "--freq") {
        let body = std::fs::read_to_string(&f).map_err(|e| format!("read {f}: {e}"))?;
        (read_freq(&body)?, format!("word counts from {f}"), None)
    } else {
        (BTreeMap::new(), "no frequency list: proxy rank (shorter words first, then SHA-256 of the word)".into(), None)
    };
    let (freq, source, text_counts) = match flag(args, "--text") {
        Some(f) => {
            let raw = std::fs::read(&f).map_err(|e| format!("read {f}: {e}"))?;
            let tc = count_text(&String::from_utf8_lossy(&raw), &index);
            let tokens = |m: &BTreeMap<String, u64>| m.values().sum::<u64>();
            writeln!(
                out,
                "text {f} sha256 {}: docs rank {} dev {} test {}; tokens rank {} dev {} test {}",
                crate::ckpt::sha256_hex(&raw),
                tc.docs[0],
                tc.docs[1],
                tc.docs[2],
                tokens(&tc.rank),
                tokens(&tc.dev),
                tokens(&tc.test)
            )
            .unwrap();
            if freq.is_empty() {
                (tc.rank.clone(), format!("word counts from the rank documents of {f}"), Some(tc))
            } else {
                (freq, source, Some(tc))
            }
        }
        None => (freq, source, text_counts),
    };
    writeln!(out, "lexicon rank: {source}").unwrap();
    let order = rank_order(&entries, &freq);

    let mut ks: Vec<usize> = (0..=forest.grown).step_by(step.max(1)).collect();
    let caps: Vec<usize> = BUDGETS_KIB.iter().map(|b| max_internal(b * 1024, LETTERS, units.len()).min(forest.grown)).collect();
    ks.extend(&caps);
    ks.sort_unstable();
    ks.dedup();

    let mut curve = String::from("\n| expansions | tree bytes | dict dev word % | phones-only word % | phone % | stress % |\n| ---: | ---: | ---: | ---: | ---: | ---: |\n");
    let mut trees_only: Vec<Option<(usize, Tally, Tally)>> = vec![None; BUDGETS_KIB.len()];
    let mut best: Vec<Option<Best>> = BUDGETS_KIB.iter().map(|_| None).collect();
    for &k in &ks {
        let scores: Vec<Score> = entries.iter().map(|e| Score::of(&forest.word(&e.letters, &units, k), &e.labels)).collect();
        let (mut dev, mut test) = (Tally::default(), Tally::default());
        for (s, sp) in scores.iter().zip(&split) {
            match sp {
                Split::Dev => dev.add(*s, 1),
                Split::Test => test.add(*s, 1),
                Split::Train => {}
            }
        }
        let tb = tree_bytes(k, LETTERS, units.len());
        if k % step.max(1) == 0 {
            writeln!(curve, "| {k} | {tb} | {} |", dev.cells()).unwrap();
        }
        for (bi, &cap) in caps.iter().enumerate() {
            if cap == k {
                trees_only[bi] = Some((tb, dev, test));
            }
        }
        let wrong: Vec<bool> = scores.iter().map(|s| !(s.phones_ok && s.stress_ok)).collect();
        for (bi, kib) in BUDGETS_KIB.iter().enumerate() {
            let budget = kib * 1024;
            if tb > budget {
                continue;
            }
            let (lex, lex_n, lex_bytes) = fill_lexicon(&entries, &order, &wrong, budget - tb);
            let (d, t, dl, tl) = match &text_counts {
                Some(tc) => {
                    let (d, _, dl) = text_tally(&tc.dev, &index, &scores, &lex);
                    let (t, _, tl) = text_tally(&tc.test, &index, &scores, &lex);
                    (d, t, dl, tl)
                }
                None => (dev, test, 0, 0),
            };
            if best[bi].as_ref().is_none_or(|b| d.full > b.dev.full) {
                best[bi] = Some(Best { k, tree: tb, lex_n, lex_bytes, dev: d, test: t, dev_lex: dl, test_lex: tl });
            }
        }
    }

    writeln!(out, "\nTrees only, held-out dictionary words (word % needs phones and stress right; phone % = 1 - edits / reference phones):").unwrap();
    let mut t1 = String::from("| budget | expansions | tree bytes | dev word % | dev phones-only word % | dev phone % | dev stress % |");
    if show_test {
        t1.push_str(" test word % | test phones-only word % | test phone % | test stress % |");
    }
    writeln!(out, "{t1}").unwrap();
    writeln!(out, "|{}", " ---: |".repeat(if show_test { 11 } else { 7 })).unwrap();
    for (bi, kib) in BUDGETS_KIB.iter().enumerate() {
        if let Some((tb, d, t)) = &trees_only[bi] {
            let mut row = format!("| {kib} KiB | {} | {tb} | {} |", caps[bi], d.cells());
            if show_test {
                write!(row, " {} |", t.cells()).unwrap();
            }
            writeln!(out, "{row}").unwrap();
        }
    }
    let label = if text_counts.is_some() { "running text, token weighted (dev picks the tree and lexicon split)" } else { "held-out dictionary words (no --text, so the lexicon cannot help)" };
    writeln!(out, "\nTrees plus exception lexicon, {label}:").unwrap();
    let mut t2 = String::from("| budget | expansions | tree bytes | lexicon words | lexicon bytes | dev tokens via lexicon % | dev word % | dev phones-only word % | dev phone % | dev stress % |");
    if show_test {
        t2.push_str(" test tokens via lexicon % | test word % | test phones-only word % | test phone % | test stress % |");
    }
    writeln!(out, "{t2}").unwrap();
    writeln!(out, "|{}", " ---: |".repeat(if show_test { 15 } else { 10 })).unwrap();
    for (bi, kib) in BUDGETS_KIB.iter().enumerate() {
        if let Some(b) = &best[bi] {
            let mut row = format!(
                "| {kib} KiB | {} | {} | {} | {} | {:.2} | {} |",
                b.k,
                b.tree,
                b.lex_n,
                b.lex_bytes,
                Tally::pct(b.dev_lex, b.dev.weight),
                b.dev.cells()
            );
            if show_test {
                write!(row, " {:.2} | {} |", Tally::pct(b.test_lex, b.test.weight), b.test.cells()).unwrap();
            }
            writeln!(out, "{row}").unwrap();
        }
    }
    if let Some(tc) = &text_counts {
        let oov = |m: &BTreeMap<String, u64>| {
            let all: u64 = m.values().sum();
            let miss: u64 = m.iter().filter(|(w, _)| !index.contains_key(*w)).map(|x| x.1).sum();
            let mut top: Vec<(&String, &u64)> = m.iter().filter(|(w, _)| !index.contains_key(*w)).collect();
            top.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
            let names: Vec<String> = top.iter().take(8).map(|(w, c)| format!("{w} {c}")).collect();
            format!("{miss} of {all} tokens ({:.3}%), top: {}", Tally::pct(miss, all), names.join(", "))
        };
        writeln!(out, "\nTokens with no CMUdict entry are left out of the text scores. dev: {}", oov(&tc.dev)).unwrap();
        if show_test {
            writeln!(out, "test: {}", oov(&tc.test)).unwrap();
        }
    }
    if !show_test {
        writeln!(out, "\n(test columns hidden; pass --test once for the final report)").unwrap();
    }
    writeln!(out, "\nTree-size curve, trees only, dictionary dev:{curve}").unwrap();
    writeln!(out, "elapsed {:.1}s", start.elapsed().as_secs_f64()).unwrap();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HAND: &str = "\
CAT  K AE1 T
BOX  B AA1 K S
MAKE  M EY1 K
PHONE  F OW1 N
TAX  T AE1 K S
FOX  F AA1 K S
CAKE  K EY1 K
LAKE  L EY1 K
BAKE  B EY1 K
TAKE  T EY1 K
BAT  B AE1 T
MAT  M AE1 T
TOP  T AA1 P
MOP  M AA1 P
FAT  F AE1 T
LAP  L AE1 P
CAP  K AE1 P
NOTE  N OW1 T
TONE  T OW1 N
BONE  B OW1 N
PHOTO  F OW1 T OW0
GRAPH  G R AE1 F
";

    fn hand() -> Vec<Entry> {
        parse_dict(HAND).0
    }

    fn take(words: &[Entry], a: &Aligner, w: &str) -> Vec<u8> {
        let e = words.iter().find(|e| e.word == w).unwrap();
        a.align(&e.letters, &e.labels).unwrap()
    }

    #[test]
    fn parses_stress_and_skips_alternates() {
        let (e, alt, bad) = parse_dict("A  AH0\nA(2)  EY1\nA.  EY1\nZOO  Z UW1 # note\n");
        assert_eq!((e.len(), alt, bad), (2, 1, 1));
        assert_eq!(e[1].word, "zoo");
        assert_eq!(e[1].labels, vec![37 * 4 + NO_STRESS, 33 * 4 + 1]);
        assert_eq!(phone_name(e[1].labels[1]), "UW1");
    }

    #[test]
    fn aligns_hand_words() {
        let words = hand();
        let refs: Vec<&Entry> = words.iter().collect();
        let a = train_aligner(&refs, 6);
        assert_eq!(take(&words, &a, "cat"), vec![1, 1, 1]);
        assert_eq!(take(&words, &a, "box"), vec![1, 1, 2], "x takes K S");
        assert_eq!(take(&words, &a, "make"), vec![1, 1, 1, 0], "silent final e");
        assert_eq!(take(&words, &a, "bone"), vec![1, 1, 1, 0]);
        let ph = take(&words, &a, "phone");
        assert_eq!(ph.iter().map(|&t| t as usize).sum::<usize>(), 3);
        assert_eq!(&ph[2..], &[1, 1, 0], "o to OW, n to N, e silent");
        let e = words.iter().find(|e| e.word == "box").unwrap();
        let us = units_of(&e.labels, &take(&words, &a, "box"));
        assert_eq!(us[2].iter().map(|&l| phone_name(l)).collect::<Vec<_>>(), ["K", "S"]);
    }

    fn hand_samples(words: &[Entry]) -> (Samples, Vec<Vec<u8>>) {
        let refs: Vec<&Entry> = words.iter().collect();
        let a = train_aligner(&refs, 6);
        let mut reg: BTreeMap<Vec<u8>, u16> = BTreeMap::new();
        let mut all = Vec::new();
        for e in words {
            let us = units_of(&e.labels, &a.align(&e.letters, &e.labels).unwrap());
            for u in &us {
                reg.entry(u.clone()).or_insert(0);
            }
            all.push((e, us));
        }
        let units: Vec<Vec<u8>> = reg.keys().cloned().collect();
        let id: HashMap<Vec<u8>, u16> = units.iter().enumerate().map(|(i, u)| (u.clone(), i as u16)).collect();
        let mut s = vec![Vec::new(); LETTERS];
        for (e, us) in all {
            for (i, u) in us.iter().enumerate() {
                s[e.letters[i] as usize].push((context(&e.letters, i), id[u]));
            }
        }
        (s, units)
    }

    #[test]
    fn trees_are_deterministic_and_prefix_consistent() {
        let words = hand();
        let (s, units) = hand_samples(&words);
        let a = grow(&s, 40, 1);
        let b = grow(&s, 40, 1);
        assert_eq!(a, b);
        // Fully grown trees reproduce the training words.
        for e in &words {
            assert_eq!(a.word(&e.letters, &units, a.grown), e.labels, "{}", e.word);
        }
        // A smaller run is the same as capping the larger one.
        let small = grow(&s, 3, 1);
        for e in &words {
            assert_eq!(small.word(&e.letters, &units, 3), a.word(&e.letters, &units, 3));
        }
    }

    #[test]
    fn split_is_fixed_by_the_word_hash() {
        // sha256("cat") starts 77 af, 0x77af = 30639, 30639 mod 20 = 19.
        assert_eq!(bucket("cat"), 19);
        assert_eq!(split_of("cat"), Split::Train);
        let a: Vec<Split> = ["the", "a", "lily", "dog", "ball"].iter().map(|w| split_of(w)).collect();
        let b: Vec<Split> = ["the", "a", "lily", "dog", "ball"].iter().map(|w| split_of(w)).collect();
        assert_eq!(a, b);
    }

    #[test]
    fn byte_accounting() {
        // 10 expansions, 27 trees, 100 units: 3*10 + 2*(10+27) + 2*27 + 2*100.
        assert_eq!(tree_bytes(10, 27, 100), 30 + 74 + 54 + 200);
        // Over 256 units a leaf needs a 2-byte unit index.
        assert_eq!(tree_bytes(0, 1, 300), 3 + 2 + 600);
        assert_eq!(max_internal(tree_bytes(10, 27, 100), 27, 100), 10);
        assert_eq!(max_internal(tree_bytes(10, 27, 100) + 4, 27, 100), 10);
        assert_eq!(max_internal(100, 27, 100), 0);
        // "cat": 2 index + 1 count + 15 bits (2 bytes) + 1 count + 3 phones.
        assert_eq!(lexicon_entry_bytes(3, 3), 9);
        assert_eq!(lexicon_entry_bytes(8, 6), 2 + 1 + 5 + 1 + 6);
        let e = parse_dict("CAT  K AE1 T\nDOG  D AO1 G\n").0;
        let (inside, n, used) = fill_lexicon(&e, &[1, 0], &[true, true], 9);
        assert_eq!((inside, n, used), (vec![false, true], 1, 9));
    }

    #[test]
    fn text_counts_and_scores() {
        let e = parse_dict("THE  DH AH0\nDOG  D AO1 G\nDON'T  D OW1 N T\n").0;
        let index: HashMap<String, usize> = e.iter().enumerate().map(|(i, x)| (x.word.clone(), i)).collect();
        let tc = count_text("The dog, the 'dog' don't Zork.", &index);
        let all: BTreeMap<String, u64> = [tc.rank, tc.dev, tc.test].into_iter().flatten().collect();
        assert_eq!(all.get("the"), Some(&2));
        assert_eq!(all.get("dog"), Some(&2));
        assert_eq!(all.get("don't"), Some(&1));
        assert_eq!(all.get("zork"), Some(&1));
        let s = Score::of(&e[1].labels, &e[1].labels);
        assert!(s.phones_ok && s.stress_ok);
        let mut wrong = e[1].labels.clone();
        wrong[1] &= !3;
        let s = Score::of(&wrong, &e[1].labels);
        assert!(s.phones_ok && !s.stress_ok);
    }
}
