//! Static Model2Vec encoder for `minishlab/potion-code-16M-v2`.
//!
//! The model directory holds `model.safetensors` (one F16 tensor `embeddings`,
//! shape `[vocab, 256]`), `tokenizer.json` (BertNormalizer + BertPreTokenizer +
//! WordPiece) and `config.json`. Everything is parsed by hand: no tokenizer or
//! tensor crate. Any malformed or unexpected file makes [`Model::load`] fail with
//! a reason; the caller turns semantic search off and keeps CodeGraph output.

use std::collections::HashMap;
use std::path::Path;

use serde_json::Value;

/// Embedding width of potion-code-16M-v2.
pub const DIM: usize = 256;

#[derive(Debug, thiserror::Error)]
pub enum ModelError {
    #[error("cannot read {file}: {source}")]
    Io {
        file: &'static str,
        source: std::io::Error,
    },
    #[error("{file}: invalid JSON: {source}")]
    Json {
        file: &'static str,
        source: serde_json::Error,
    },
    #[error("model.safetensors: {0}")]
    Safetensors(String),
    #[error("tokenizer.json: {0}")]
    Tokenizer(String),
}

pub struct Model {
    vocab: HashMap<String, u32>,
    /// Row-major `[vocab, DIM]` F16 bit patterns.
    embeddings: Vec<u16>,
    unk_id: u32,
    max_input_chars_per_word: usize,
    /// model2vec truncates query text to `max_length * median_token_length` chars.
    median_token_len: usize,
    normalize: bool,
}

impl Model {
    pub fn load(dir: &Path) -> Result<Self, ModelError> {
        let read = |file: &'static str| {
            std::fs::read(dir.join(file)).map_err(|source| ModelError::Io { file, source })
        };
        let json = |file: &'static str, bytes: &[u8]| {
            serde_json::from_slice::<Value>(bytes)
                .map_err(|source| ModelError::Json { file, source })
        };

        let tok = json("tokenizer.json", &read("tokenizer.json")?)?;
        let (vocab, unk_id, max_input_chars_per_word) = parse_tokenizer(&tok)?;
        let embeddings = parse_safetensors(&read("model.safetensors")?, vocab.len())?;
        let normalize = match read("config.json") {
            Ok(bytes) => json("config.json", &bytes)?["normalize"]
                .as_bool()
                .unwrap_or(false),
            Err(_) => false,
        };

        let mut lens: Vec<usize> = vocab.keys().map(|t| t.chars().count()).collect();
        lens.sort_unstable();
        // numpy median of ints then int(): mean of the two middle values, floored.
        let n = lens.len();
        let median_token_len = if n % 2 == 1 {
            lens[n / 2]
        } else {
            (lens[n / 2 - 1] + lens[n / 2]) / 2
        };

        Ok(Self {
            vocab,
            embeddings,
            unk_id,
            max_input_chars_per_word,
            median_token_len,
            normalize,
        })
    }

    pub fn vocab_size(&self) -> usize {
        self.vocab.len()
    }
}

fn parse_tokenizer(tok: &Value) -> Result<(HashMap<String, u32>, u32, usize), ModelError> {
    let bad = |m: String| ModelError::Tokenizer(m);
    let n = &tok["normalizer"];
    if n["type"] != "BertNormalizer" {
        return Err(bad(format!(
            "normalizer must be BertNormalizer, got {}",
            n["type"]
        )));
    }
    // The hand-written normalizer implements exactly this configuration.
    let accents_follow_lowercase = n["strip_accents"].is_null() || n["strip_accents"] == true;
    if n["lowercase"] != true
        || n["clean_text"] != true
        || n["handle_chinese_chars"] != true
        || !accents_follow_lowercase
    {
        return Err(bad(format!("unsupported BertNormalizer options: {n}")));
    }
    if tok["pre_tokenizer"]["type"] != "BertPreTokenizer" {
        return Err(bad(format!(
            "pre_tokenizer must be BertPreTokenizer, got {}",
            tok["pre_tokenizer"]["type"]
        )));
    }
    let m = &tok["model"];
    if m["type"] != "WordPiece" || m["continuing_subword_prefix"] != "##" {
        return Err(bad(format!(
            "model must be WordPiece with prefix ##, got {} / {}",
            m["type"], m["continuing_subword_prefix"]
        )));
    }
    let vocab: HashMap<String, u32> = m["vocab"]
        .as_object()
        .ok_or_else(|| bad("model.vocab is not an object".into()))?
        .iter()
        .map(|(k, v)| {
            v.as_u64()
                .and_then(|id| u32::try_from(id).ok())
                .map(|id| (k.clone(), id))
                .ok_or_else(|| bad(format!("vocab id for {k:?} is not an integer")))
        })
        .collect::<Result<_, _>>()?;
    // Ids index embedding rows, so they must be exactly 0..len.
    let mut seen = vec![false; vocab.len()];
    for &id in vocab.values() {
        match seen.get_mut(id as usize) {
            Some(s) if !*s => *s = true,
            _ => {
                return Err(bad(format!(
                    "vocab ids are not a permutation of 0..{}",
                    vocab.len()
                )));
            }
        }
    }
    let unk = m["unk_token"]
        .as_str()
        .ok_or_else(|| bad("missing unk_token".into()))?;
    let unk_id = *vocab
        .get(unk)
        .ok_or_else(|| bad(format!("unk_token {unk:?} not in vocab")))?;
    let max_chars = m["max_input_chars_per_word"].as_u64().unwrap_or(100) as usize;
    Ok((vocab, unk_id, max_chars))
}

fn parse_safetensors(bytes: &[u8], vocab_len: usize) -> Result<Vec<u16>, ModelError> {
    let bad = |m: String| ModelError::Safetensors(m);
    let header_len = bytes
        .get(..8)
        .map(|b| u64::from_le_bytes(b.try_into().unwrap()))
        .ok_or_else(|| bad("file shorter than the 8-byte header length".into()))?;
    let data_start = usize::try_from(header_len)
        .ok()
        .and_then(|n| n.checked_add(8))
        .filter(|&end| end <= bytes.len())
        .ok_or_else(|| {
            bad(format!(
                "header length {header_len} exceeds file size {}",
                bytes.len()
            ))
        })?;
    let header: Value = serde_json::from_slice(&bytes[8..data_start])
        .map_err(|e| bad(format!("header is not valid JSON: {e}")))?;
    let t = header
        .get("embeddings")
        .ok_or_else(|| bad("no tensor named embeddings".into()))?;
    if t["dtype"] != "F16" {
        return Err(bad(format!(
            "embeddings dtype must be F16, got {}",
            t["dtype"]
        )));
    }
    let shape: Vec<u64> = t["shape"]
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_u64).collect())
        .unwrap_or_default();
    if shape != [vocab_len as u64, DIM as u64] {
        return Err(bad(format!(
            "embeddings shape {shape:?} does not match [{vocab_len}, {DIM}] from tokenizer.json"
        )));
    }
    let off: Vec<usize> = t["data_offsets"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_u64().map(|x| x as usize))
                .collect()
        })
        .unwrap_or_default();
    let want = vocab_len * DIM * 2;
    let (s, e) = match off[..] {
        [s, e] if e >= s && e - s == want && data_start.saturating_add(e) <= bytes.len() => (s, e),
        _ => {
            return Err(bad(format!(
                "data_offsets {off:?} do not hold {want} bytes inside the file"
            )));
        }
    };
    Ok(bytes[data_start + s..data_start + e]
        .chunks_exact(2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
        .collect())
}

/// IEEE 754 half → single. Exact for every finite, subnormal and special value.
fn f16_to_f32(h: u16) -> f32 {
    let sign = if h & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exp = (h >> 10) & 0x1f;
    let mant = (h & 0x3ff) as f32;
    match exp {
        0 => sign * mant * (2f32).powi(-24),
        31 if mant == 0.0 => sign * f32::INFINITY,
        31 => f32::NAN,
        _ => sign * (1.0 + mant / 1024.0) * (2f32).powi(exp as i32 - 15),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn f16_known_values() {
        assert_eq!(f16_to_f32(0x3c00), 1.0);
        assert_eq!(f16_to_f32(0xc000), -2.0);
        assert_eq!(f16_to_f32(0x0001), 2f32.powi(-24));
        assert_eq!(f16_to_f32(0x7bff), 65504.0);
        assert_eq!(f16_to_f32(0x7c00), f32::INFINITY);
        assert!(f16_to_f32(0x7e00).is_nan());
    }
}
