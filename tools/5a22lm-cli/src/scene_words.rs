//! Two-step constrained decoding for live stock scenes.
use super::{IntTransformer, Path, Scratch, convert, flag_path, sfc};
use crate::ref_model::Tokenizer;
pub(super) fn tables(repo: &Path, args: &[String]) -> Result<Scratch, String> {
    let dir = Scratch::new("scene-model")?;
    let model = flag_path(args, "--model").unwrap_or_else(|| repo.join("models/stories260K.bin"));
    let vocab = flag_path(args, "--tokenizer").unwrap_or_else(|| repo.join("models/tok512.bin"));
    convert::convert_stock(&model, &vocab, dir.path(), false, false)?;
    Ok(dir)
}

pub(super) struct Words {
    pub(super) prompts: [Vec<usize>; 2],
    pub(super) allowed: [usize; 4],
}
impl Words {
    pub(super) fn from_labels(
        tok: &Tokenizer,
        inputs: [&str; 2],
        choices: [&str; 4],
    ) -> Result<Self, String> {
        let prompts = inputs.map(|text| tok.encode(text, true, false));
        for (i, ids) in prompts.iter().enumerate() {
            if ids.len() > 15 || ids.first() != Some(&1) {
                return Err(format!(
                    "game prompt {} uses {} tokens, expected BOS and at most 15 tokens including BOS",
                    i + 1, ids.len()
                ));
            }
        }
        let mut allowed = [0; 4];
        for (index, text) in choices.iter().enumerate() {
            let ids = tok.encode(text, false, false);
            let [id] = ids.as_slice() else {
                return Err(format!("game word {text:?} is not one token"));
            };
            if tok.decode(0, *id).trim() != *text {
                return Err("game word does not match its vocabulary piece".into());
            }
            allowed[index] = *id;
        }
        Ok(Self { prompts, allowed })
    }
    pub(super) fn install_marked(&self, game: &mut [u8], marker: &[u8]) -> Result<(), String> {
        let program = game
            .get_mut(..sfc::LOROM_HEADER)
            .ok_or("truncated game bank")?;
        let at = program
            .windows(marker.len())
            .position(|w| w == marker)
            .ok_or("missing game prompt slot")?
            + marker.len();
        let data = program
            .get_mut(at..at + 76)
            .ok_or("truncated game prompt slot")?;
        for (slot, ids) in data[..68]
            .as_chunks_mut::<34>()
            .0
            .iter_mut()
            .zip(&self.prompts)
        {
            for (dest, value) in slot
                .as_chunks_mut::<2>()
                .0
                .iter_mut()
                .zip(std::iter::once(&ids.len()).chain(ids.iter()))
            {
                *dest = (*value as u16).to_le_bytes();
            }
        }
        for (dest, id) in data[68..]
            .as_chunks_mut::<2>()
            .0
            .iter_mut()
            .zip(self.allowed)
        {
            *dest = (id as u16).to_le_bytes();
        }
        Ok(())
    }
}

pub(super) struct Expected {
    pub(super) ids: Vec<usize>,
    pub(super) scores: Vec<i16>,
    kv: Vec<u8>,
    logits: Vec<i16>,
}

pub(super) fn expected(
    dir: &Path,
    prompt: &[usize],
    allowed: &[usize; 4],
) -> Result<Expected, String> {
    expected_chain(dir, prompt, allowed.as_chunks::<2>().0)
}
pub(super) fn expected_chain(
    dir: &Path,
    prompt: &[usize],
    allowed: &[[usize; 2]],
) -> Result<Expected, String> {
    if prompt.is_empty() || allowed.is_empty() {
        return Err("empty scene prefix or decoder".into());
    }
    let mut model = IntTransformer::load(dir)?;
    let mut logits = Vec::new();
    for (pos, &id) in prompt.iter().enumerate() {
        logits = model.forward(id, pos);
    }
    let mut ids = Vec::new();
    let mut scores = Vec::new();
    for (step, row) in allowed.iter().enumerate() {
        let values = [logits[row[0]], logits[row[1]]];
        scores.extend(values);
        let id = row[usize::from(values[1] > values[0])];
        ids.push(id);
        if step + 1 < allowed.len() {
            logits = model.forward(id, prompt.len() + step);
        }
    }
    Ok(Expected {
        ids,
        scores,
        kv: model.pack_prefix_kv(prompt.len() + allowed.len() - 1)?,
        logits,
    })
}

impl Expected {
    pub(super) fn verify(&self, ram: &[u8]) -> Result<(), String> {
        self.verify_at(ram, 0x352a, 0x3530)
    }
    pub(super) fn verify_at(
        &self,
        ram: &[u8],
        ids_at: usize,
        scores_at: usize,
    ) -> Result<(), String> {
        let word = |i: usize| i16::from_le_bytes([ram[i], ram[i + 1]]);
        for (i, &id) in self.ids.iter().enumerate() {
            if word(ids_at + 2 * i) as usize != id {
                return Err(format!("scene chose wrong word {i}"));
            }
        }
        for (i, &score) in self.scores.iter().enumerate() {
            if word(scores_at + 2 * i) != score {
                return Err(format!("scene score differs at {i}"));
            }
        }
        for (i, &score) in self.logits.iter().enumerate() {
            if word(0x1800 + 2 * i) != score {
                return Err(format!("scene classifier differs at {i}"));
            }
        }
        for (pos, record) in self.kv.as_chunks::<340>().0.iter().enumerate() {
            for (layer, base) in [0x4000, 0x8400, 0x10000, 0x14400, 0x18800]
                .into_iter()
                .enumerate()
            {
                if ram[base + pos * 68..base + (pos + 1) * 68]
                    != record[layer * 68..(layer + 1) * 68]
                {
                    return Err(format!("scene KV differs at position {pos}, layer {layer}"));
                }
            }
        }
        Ok(())
    }
}
