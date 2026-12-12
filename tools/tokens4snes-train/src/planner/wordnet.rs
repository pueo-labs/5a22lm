//! Word-to-concept fallback from Open English WordNet (CC BY 4.0).
//!
//! Only the noun sense lists in `entries-*.yaml` and the hypernym lists in
//! `noun.*.yaml` are read, with a line parser that understands just those
//! two shapes. A word maps to a kit concept when one of its noun senses, in
//! WordNet's sense order, reaches an anchor synset by walking hypernyms;
//! the nearest anchor wins. Anchor synset IDs are pinned to the checkout
//! the report fingerprints, so a different WordNet release is visible.
use super::*;
use std::collections::{HashMap, VecDeque};
use std::path::Path;

/// (synset offset, concept). Offsets from Open English WordNet at the
/// revision recorded in the report.
const ANCHORS: &[(u32, u8)] = &[
    (2_817_995, K_LIGHTHOUSE), // lighthouse, beacon
    (4_467_365, K_LIGHTHOUSE), // tower
    (3_334_608, K_FERRY),      // ferry
    (4_201_332, K_FERRY),      // ship
    (3_939_805, K_PIER),       // pier, wharf
    (2_861_626, K_BOAT),       // boat
    (4_135_600, K_SAILBOAT),   // sailboat
    (4_135_920, K_SAILBOAT),   // sailing vessel
    (13_124_818, K_PINE),      // tree (fallback for any tree)
    (13_129_600, K_PINE),      // conifer
    (11_628_701, K_PINE),      // pine
    (9_381_123, K_MOON),       // natural satellite
    (9_381_447, K_MOON),       // moon-like object
    (9_473_603, K_SUN),        // star with planets
    (1_665_425, K_TURTLE),     // turtle
    (14_966_900, K_LOG),       // log
    (1_505_702, K_BIRD),       // bird
    (12_745_702, K_WILLOW),    // willow
    (3_618_023, K_KETTLE),     // kettle
    (3_996_832, K_KETTLE),     // cooking pot
    (3_641_539, K_LAMP),       // lamp (light source)
    (3_641_940, K_LAMP),       // lamp (furniture)
    (4_386_330, K_TABLE),      // table
    (3_184_367, K_TABLE),      // desk
    (2_827_590, K_BELL),       // bell
    (3_646_302, K_LANTERN),    // lantern
    (3_618_503, K_KEY),        // key
    (2_978_671, K_CASE),       // display case
    (2_936_496, K_CASE),       // cabinet
    (4_594_951, K_WINDOW),     // window
    (3_226_423, K_DOOR),       // door
    (2_919_884, K_BOARD),      // bulletin board
    (2_120_985, K_FOX),        // fox
    (2_077_948, K_FOX),        // carnivore: the kit's only small land animal
];

/// Hypernym steps searched above each sense.
const DEPTH: usize = 12;

pub(crate) struct WordNet {
    lemmas: HashMap<String, Vec<u32>>,
    hyper: HashMap<u32, Vec<u32>>,
    pub digest: String,
    pub files: usize,
}

fn synset_id(s: &str) -> Option<u32> {
    let s = s.trim().trim_matches('\'');
    s.strip_suffix("-n")?.parse().ok()
}

impl WordNet {
    pub fn load(dir: &Path) -> Result<WordNet, String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .map_err(|e| format!("read {}: {e}", dir.display()))?
            .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned()))
            .filter(|n| (n.starts_with("entries-") && !n.contains("-name")) || n.starts_with("noun."))
            .collect();
        names.sort();
        if names.is_empty() {
            return Err(format!("{} holds no WordNet YAML", dir.display()));
        }
        let mut sha = Sha256::new();
        let mut wn = WordNet { lemmas: HashMap::new(), hyper: HashMap::new(), digest: String::new(), files: names.len() };
        for name in &names {
            let text = std::fs::read_to_string(dir.join(name)).map_err(|e| format!("read {name}: {e}"))?;
            sha.update(name.as_bytes());
            sha.update(text.as_bytes());
            if name.starts_with("entries-") {
                wn.entries(&text);
            } else {
                wn.synsets(&text);
            }
        }
        wn.digest = sha.finalize().iter().map(|b| format!("{b:02x}")).collect();
        Ok(wn)
    }

    /// `lemma:` then `  n:` (or `  n-1:`) then `      synset: 01234567-n`.
    fn entries(&mut self, text: &str) {
        let mut lemma: Option<String> = None;
        let mut noun = false;
        for line in text.lines() {
            if !line.starts_with(' ') {
                lemma = line.strip_suffix(':').map(|l| l.trim_matches(|c| c == '\'' || c == '"').to_uppercase());
                noun = false;
            } else if line.starts_with("  ") && !line.starts_with("   ") {
                let key = line.trim();
                noun = key == "n:" || key.starts_with("n-");
            } else if noun
                && let Some(rest) = line.trim().strip_prefix("synset:")
                && let (Some(l), Some(id)) = (&lemma, synset_id(rest))
            {
                self.lemmas.entry(l.clone()).or_default().push(id);
            }
        }
    }

    /// `01234567-n:` then `  hypernym:` then `  - 07654321-n`.
    fn synsets(&mut self, text: &str) {
        let mut cur: Option<u32> = None;
        let mut field = false;
        for line in text.lines() {
            if !line.starts_with(' ') {
                cur = line.strip_suffix(':').and_then(synset_id);
                field = false;
            } else if let Some(item) = line.strip_prefix("  - ") {
                if field && let (Some(c), Some(h)) = (cur, synset_id(item)) {
                    self.hyper.entry(c).or_default().push(h);
                }
            } else if line.starts_with("  ") && !line.starts_with("   ") {
                let key = line.trim();
                field = key == "hypernym:" || key == "instance_hypernym:";
            }
        }
    }

    fn senses(&self, word: &str) -> Option<&Vec<u32>> {
        let w = word.to_uppercase();
        let mut forms = vec![w.clone()];
        if let Some(s) = w.strip_suffix("IES") {
            forms.push(format!("{s}Y"));
        }
        if let Some(s) = w.strip_suffix("VES") {
            forms.push(format!("{s}F"));
            forms.push(format!("{s}FE"));
        }
        if let Some(s) = w.strip_suffix("ES") {
            forms.push(s.to_string());
        }
        if let Some(s) = w.strip_suffix('S') {
            forms.push(s.to_string());
        }
        forms.iter().find_map(|f| self.lemmas.get(f))
    }

    fn nearest(&self, start: u32) -> Option<(u8, Vec<u32>)> {
        let mut seen = HashMap::new();
        let mut q = VecDeque::from([(start, 0usize)]);
        seen.insert(start, start);
        while let Some((s, d)) = q.pop_front() {
            if let Some(&(_, c)) = ANCHORS.iter().find(|a| a.0 == s) {
                let mut path = vec![s];
                let mut at = s;
                while at != start {
                    at = seen[&at];
                    path.push(at);
                }
                path.reverse();
                return Some((c, path));
            }
            if d == DEPTH {
                continue;
            }
            for &h in self.hyper.get(&s).into_iter().flatten() {
                if let std::collections::hash_map::Entry::Vacant(v) = seen.entry(h) {
                    v.insert(s);
                    q.push_back((h, d + 1));
                }
            }
        }
        None
    }

    /// Kit concept of a caption word, or None.
    pub fn class_of(&self, word: &str) -> Option<u8> {
        self.senses(word)?.iter().find_map(|&s| self.nearest(s)).map(|r| r.0)
    }

    /// The hypernym path that decided a word, for the probe report.
    pub fn explain(&self, word: &str) -> String {
        let Some(senses) = self.senses(word) else { return format!("{word}: not a WordNet noun") };
        for &s in senses {
            if let Some((c, path)) = self.nearest(s) {
                let p: Vec<String> = path.iter().map(|x| format!("{x:08}")).collect();
                return format!("{word} -> {} via {}", NAMES[usize::from(c)], p.join(" > "));
            }
        }
        format!("{word}: {} noun senses, no anchor within {DEPTH} steps", senses.len())
    }

    /// Single-word noun lemmas that map to some concept: the size of a
    /// word-to-concept ROM table built from this release.
    pub fn table_size(&self) -> (usize, [usize; 23]) {
        let mut per = [0usize; 23];
        let mut n = 0;
        for (lemma, senses) in &self.lemmas {
            if !lemma.bytes().all(|b| b.is_ascii_uppercase()) {
                continue;
            }
            if let Some(c) = senses.iter().find_map(|&s| self.nearest(s)).map(|r| r.0) {
                per[usize::from(c)] += 1;
                n += 1;
            }
        }
        (n, per)
    }
}
