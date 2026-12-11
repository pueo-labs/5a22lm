//! The llama2.c v0 float checkpoint used by stories260K, read and written
//! in place: a student keeps its parent's header and legacy RoPE tables.

pub const HEADER: [i32; 7] = [64, 172, 5, 8, 4, 512, 512];
pub const DIM: usize = 64;
pub const HIDDEN: usize = 172;
pub const LAYERS: usize = 5;
pub const HEADS: usize = 8;
pub const KV_HEADS: usize = 4;
pub const VOCAB: usize = 512;
pub const CONTEXT: usize = 512;
pub const HEAD: usize = DIM / HEADS;
pub const KV: usize = HEAD * KV_HEADS;

/// Float counts of each tensor family in file order. The final entry is the
/// legacy RoPE block, which training never changes.
pub const FAMILIES: [(&str, usize); 12] = [
    ("emb", VOCAB * DIM),
    ("rms_att", LAYERS * DIM),
    ("wq", LAYERS * DIM * DIM),
    ("wk", LAYERS * KV * DIM),
    ("wv", LAYERS * KV * DIM),
    ("wo", LAYERS * DIM * DIM),
    ("rms_ffn", LAYERS * DIM),
    ("w1", LAYERS * HIDDEN * DIM),
    ("w2", LAYERS * DIM * HIDDEN),
    ("w3", LAYERS * HIDDEN * DIM),
    ("rms_final", DIM),
    ("rope", CONTEXT * HEAD),
];

/// Every trainable scalar: everything except the legacy RoPE block.
pub const TRAINABLE: usize = 260_032;

pub struct Checkpoint {
    pub raw: Vec<u8>,
}

impl Checkpoint {
    pub fn parse(raw: Vec<u8>) -> Result<Self, String> {
        let words: usize = FAMILIES.iter().map(|f| f.1).sum();
        if raw.len() != 28 + 4 * words {
            return Err(format!("expected {} bytes, read {}", 28 + 4 * words, raw.len()));
        }
        let header: Vec<i32> =
            raw[..28].chunks_exact(4).map(|b| i32::from_le_bytes(b.try_into().unwrap())).collect();
        if header != HEADER {
            return Err(format!("unsupported header {header:?}"));
        }
        Ok(Self { raw })
    }

    pub fn floats(&self) -> Vec<f32> {
        self.raw[28..].chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect()
    }

    /// The trainable families, split in file order.
    pub fn families(&self) -> Vec<Vec<f32>> {
        let all = self.floats();
        let mut at = 0;
        FAMILIES[..11]
            .iter()
            .map(|&(_, n)| {
                let v = all[at..at + n].to_vec();
                at += n;
                v
            })
            .collect()
    }

    /// Replace the trainable families and keep the header and RoPE block.
    pub fn with_families(&self, families: &[Vec<f32>]) -> Result<Vec<u8>, String> {
        let mut raw = self.raw.clone();
        let mut at = 28;
        for (values, &(name, n)) in families.iter().zip(&FAMILIES[..11]) {
            if values.len() != n {
                return Err(format!("{name}: {} values, expected {n}", values.len()));
            }
            for v in values {
                if !v.is_finite() {
                    return Err(format!("nonfinite {name}"));
                }
                raw[at..at + 4].copy_from_slice(&v.to_le_bytes());
                at += 4;
            }
        }
        Ok(raw)
    }
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn trainable_count_matches_the_documented_total() {
        assert_eq!(FAMILIES[..11].iter().map(|f| f.1).sum::<usize>(), TRAINABLE);
    }
}
