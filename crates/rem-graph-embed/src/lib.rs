//! Static Model2Vec encoder for `minishlab/potion-code-16M-v2` (the default) and
//! `minishlab/blink-code-16M` (an optional add-on the user downloads).
//!
//! The model directory holds `model.safetensors` (one tensor `embeddings`,
//! shape `[vocab, 256]`, F16 for potion, F32 for Blink), `tokenizer.json` (BertNormalizer + BertPreTokenizer +
//! WordPiece) and `config.json`. Everything is parsed by hand: no tokenizer or
//! tensor crate. Any malformed or unexpected file makes [`Model::load`] fail with
//! a reason; the caller turns semantic search off and keeps the graph-only output.

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use serde_json::Value;

pub mod bm25;
pub mod chunk;
mod mapped;
pub mod search;
pub mod segment;
mod tokenizer;
mod unicode_tables;

/// Embedding width of both supported models.
pub const DIM: usize = 256;

/// The models an index records as the maker of its vectors. An index that
/// records none was embedded by [`POTION`].
pub const POTION: &str = "potion-code-16M-v2";
pub const BLINK: &str = "blink-code-16M";

/// model2vec's default `max_length` for `encode`: what a query gets.
pub const QUERY_MAX_TOKENS: usize = 512;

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
    tok: TokenizerConfig,
    /// `model.safetensors`, memory-mapped where the platform allows, so every
    /// rem-graph process on the machine shares one copy of it in the page cache.
    file: mapped::FileBytes,
    /// Where the row-major `[vocab, DIM]` little-endian table starts in
    /// `file`.
    table_start: usize,
    /// The table holds F32 (Blink) rather than F16 (potion).
    f32_rows: bool,
    /// model2vec truncates query text to `max_length * median_token_length` chars.
    median_token_len: usize,
    normalize: bool,
}

impl Model {
    /// Token ids as model2vec's `StaticModel.tokenize(text, max_length)`:
    /// char-truncate to `max_length * median_token_len`, tokenize (the
    /// tokenizer's own truncation applies, before `[UNK]` removal), drop
    /// `[UNK]`, then keep at most `max_length` ids.
    pub fn tokenize(&self, text: &str, max_length: Option<usize>) -> Vec<u32> {
        let text = match max_length {
            // Python slices by code point.
            Some(m) => match text.char_indices().nth(m * self.median_token_len) {
                Some((cut, _)) => &text[..cut],
                None => text,
            },
            None => text,
        };
        let wp = tokenizer::WordPiece {
            vocab: &self.tok.vocab,
            unk_id: self.tok.unk_id,
            specials: &self.tok.specials,
            pad_id: self.tok.pad_id,
            max_input_chars_per_word: self.tok.max_input_chars_per_word,
        };
        let mut ids = wp.encode(text);
        if let Some(n) = self.tok.truncation {
            ids.truncate(n);
        }
        ids.retain(|&id| id != self.tok.unk_id);
        if let Some(m) = max_length {
            ids.truncate(m);
        }
        ids
    }

    /// Mean of the token rows, L2-normalized when `config.json` says so; all
    /// zeros when no token survives. Same as `model2vec.encode([text])` for a
    /// single text: no batch padding, so the vector never depends on what else
    /// is encoded alongside it.
    pub fn encode(&self, text: &str, max_length: Option<usize>) -> [f32; DIM] {
        let ids = self.tokenize(text, max_length);
        let mut v = [0f32; DIM];
        if ids.is_empty() {
            return v;
        }
        let table = &self.file[self.table_start..];
        let width = if self.f32_rows { 4 } else { 2 };
        for &id in &ids {
            let row = &table[id as usize * DIM * width..][..DIM * width];
            if self.f32_rows {
                for (acc, b) in v.iter_mut().zip(row.as_chunks::<4>().0) {
                    *acc += f32::from_le_bytes(*b);
                }
            } else {
                for (acc, h) in v.iter_mut().zip(row.as_chunks::<2>().0) {
                    *acc += f16_to_f32(u16::from_le_bytes(*h));
                }
            }
        }
        let n = ids.len() as f32;
        v.iter_mut().for_each(|x| *x /= n);
        if self.normalize {
            let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt() + 1e-32;
            v.iter_mut().for_each(|x| *x /= norm);
        }
        v
    }

    pub fn load(dir: &Path) -> Result<Self, ModelError> {
        let read = |file: &'static str| {
            std::fs::read(dir.join(file)).map_err(|source| ModelError::Io { file, source })
        };
        let json = |file: &'static str, bytes: &[u8]| {
            serde_json::from_slice::<Value>(bytes)
                .map_err(|source| ModelError::Json { file, source })
        };

        let tok = json("tokenizer.json", &read("tokenizer.json")?)?;
        let tok = parse_tokenizer(&tok)?;
        let file = mapped::FileBytes::open(&dir.join("model.safetensors")).map_err(|source| {
            ModelError::Io {
                file: "model.safetensors",
                source,
            }
        })?;
        let (table_start, f32_rows) = parse_safetensors(&file, tok.vocab.len())?;
        // A missing config.json means model2vec's default (no normalization);
        // any other read error is a broken model.
        let normalize = match std::fs::read(dir.join("config.json")) {
            Ok(bytes) => json("config.json", &bytes)?["normalize"]
                .as_bool()
                .unwrap_or(false),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
            Err(source) => {
                return Err(ModelError::Io {
                    file: "config.json",
                    source,
                });
            }
        };

        let mut lens: Vec<usize> = tok.vocab.keys().map(|t| t.chars().count()).collect();
        lens.sort_unstable();
        // numpy median of ints then int(): mean of the two middle values, floored.
        let n = lens.len();
        let median_token_len = if n % 2 == 1 {
            lens[n / 2]
        } else {
            (lens[n / 2 - 1] + lens[n / 2]) / 2
        };

        Ok(Self {
            tok,
            file,
            table_start,
            f32_rows,
            median_token_len,
            normalize,
        })
    }

    pub fn vocab_size(&self) -> usize {
        self.tok.vocab.len()
    }

    /// Which supported model this is: vectors of different models never mix.
    // ponytail: told apart by dtype, the two pinned models being the only
    // supported ones; hash the table if a third one of the same dtype appears.
    pub fn id(&self) -> &'static str {
        if self.f32_rows { BLINK } else { POTION }
    }
}

/// The Hugging Face revision the install scripts pin.
const MODEL_REV: &str = "e9d2a44ca6a05ac6685f3b23709ea57eb7352d5b";

/// Where the install scripts put the model, in the order they look:
/// `REM_GRAPH_MODEL_PATH`, else under the default model directory
/// (`${XDG_DATA_HOME:-~/.local/share}/rem-graph/models` from `install.sh`,
/// `%LOCALAPPDATA%\rem-graph\models` from `install.ps1`) the Blink add-on,
/// then potion; then the Hugging Face cache snapshot of potion's pinned
/// revision. The first that holds `model.safetensors` wins, so downloading the
/// add-on is what turns it on and deleting it turns it off.
pub fn find_model_dir() -> Option<PathBuf> {
    model_dir_candidates(cfg!(windows), |k| std::env::var_os(k))
        .into_iter()
        .find(|d| d.join("model.safetensors").is_file())
}

fn model_dir_candidates(windows: bool, env: impl Fn(&str) -> Option<OsString>) -> Vec<PathBuf> {
    let set = |k: &str| env(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let home = set(if windows { "USERPROFILE" } else { "HOME" });
    let installed = match set("REM_GRAPH_MODEL_PATH") {
        Some(dir) => vec![dir],
        None => {
            let data = if windows {
                set("LOCALAPPDATA")
            } else {
                set("XDG_DATA_HOME")
                    .or_else(|| home.as_ref().map(|h| h.join(".local").join("share")))
            };
            data.map_or_else(Vec::new, |data| {
                let models = data.join("rem-graph").join("models");
                vec![models.join(BLINK), models.join(POTION)]
            })
        }
    };
    let hub = set("HF_HUB_CACHE").or_else(|| {
        let hf = set("HF_HOME")
            .or_else(|| home.as_ref().map(|h| h.join(".cache").join("huggingface")))?;
        Some(hf.join("hub"))
    });
    let snapshot = hub.map(|h| {
        h.join("models--minishlab--potion-code-16M-v2")
            .join("snapshots")
            .join(MODEL_REV)
    });
    installed.into_iter().chain(snapshot).collect()
}

#[cfg(test)]
mod locate_tests {
    use super::*;

    fn candidates(vars: &[(&str, &str)]) -> Vec<PathBuf> {
        candidates_on(false, vars)
    }

    fn candidates_on(windows: bool, vars: &[(&str, &str)]) -> Vec<PathBuf> {
        model_dir_candidates(windows, |k| {
            vars.iter()
                .find(|(n, _)| *n == k)
                .map(|(_, v)| OsString::from(v))
        })
    }

    #[test]
    fn defaults_follow_the_install_script() {
        assert_eq!(
            candidates(&[("HOME", "/h")]),
            [
                PathBuf::from("/h/.local/share/rem-graph/models/blink-code-16M"),
                PathBuf::from("/h/.local/share/rem-graph/models/potion-code-16M-v2"),
                PathBuf::from(format!(
                    "/h/.cache/huggingface/hub/models--minishlab--potion-code-16M-v2/snapshots/{MODEL_REV}"
                )),
            ]
        );
    }

    #[test]
    fn overrides_replace_their_default() {
        let dirs = candidates(&[
            ("HOME", "/h"),
            ("REM_GRAPH_MODEL_PATH", "/m"),
            ("XDG_DATA_HOME", "/x"),
            ("HF_HUB_CACHE", "/hub"),
        ]);
        assert_eq!(dirs[0], PathBuf::from("/m"));
        assert!(dirs[1].starts_with("/hub/models--minishlab--potion-code-16M-v2"));
        let dirs = candidates(&[
            ("XDG_DATA_HOME", "/x"),
            ("HF_HOME", "/hf"),
            ("REM_GRAPH_MODEL_PATH", ""),
        ]);
        assert_eq!(dirs[0], PathBuf::from("/x/rem-graph/models/blink-code-16M"));
        assert_eq!(
            dirs[1],
            PathBuf::from("/x/rem-graph/models/potion-code-16M-v2")
        );
        assert!(dirs[2].starts_with("/hf/hub/"));
    }

    #[test]
    fn windows_defaults_follow_install_ps1() {
        // HOME and XDG_DATA_HOME are not what install.ps1 reads.
        let vars = [
            ("HOME", "/h"),
            ("XDG_DATA_HOME", "/x"),
            ("USERPROFILE", "/u"),
            ("LOCALAPPDATA", "/l"),
        ];
        assert_eq!(
            candidates_on(true, &vars),
            [
                PathBuf::from("/l/rem-graph/models/blink-code-16M"),
                PathBuf::from("/l/rem-graph/models/potion-code-16M-v2"),
                PathBuf::from(format!(
                    "/u/.cache/huggingface/hub/models--minishlab--potion-code-16M-v2/snapshots/{MODEL_REV}"
                )),
            ]
        );
        // Without LOCALAPPDATA only the Hugging Face copy is left to look at.
        let dirs = candidates_on(true, &[("USERPROFILE", "/u")]);
        assert_eq!(dirs.len(), 1);
        assert!(dirs[0].starts_with("/u/.cache/huggingface/hub/"));
    }
}

fn parse_tokenizer(tok: &Value) -> Result<TokenizerConfig, ModelError> {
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
    let max_input_chars_per_word = m["max_input_chars_per_word"].as_u64().unwrap_or(100) as usize;

    // Only the added tokens these two models ship are implemented, with exactly
    // the matching flags `tokenizer.rs` reproduces; fail closed on anything else
    // rather than tokenize differently from Python.
    let flags = |t: &Value, normalized: bool, single_word: bool, strip: bool| {
        t["normalized"] == normalized
            && t["single_word"] == single_word
            && t["lstrip"] == strip
            && t["rstrip"] == strip
    };
    let mut pad_id = None;
    // Matched in the raw text, even inside words: potion's [UNK], and all four
    // of Blink's.
    let mut specials = vec![("[UNK]", unk_id)];
    for t in tok["added_tokens"].as_array().into_iter().flatten() {
        let id = t["id"].as_u64().map(|i| i as u32);
        let ok = match t["content"].as_str() {
            Some(c) if c == unk => id == Some(unk_id) && flags(t, false, false, false),
            Some(c) if flags(t, false, false, false) => {
                let name = ["[PAD]", "[CLS]", "[SEP]"].into_iter().find(|&s| s == c);
                match name.zip(id.filter(|i| vocab.get(c) == Some(i))) {
                    Some(special) => {
                        specials.push(special);
                        true
                    }
                    None => false,
                }
            }
            // lstrip/rstrip only eat whitespace the pre-tokenizer drops anyway.
            Some("[PAD]") => {
                pad_id = id.filter(|i| vocab.get("[PAD]") == Some(i));
                pad_id.is_some() && flags(t, true, true, true)
            }
            _ => false,
        };
        if !ok {
            return Err(bad(format!("unsupported added token {t}")));
        }
    }
    let truncation = match &tok["truncation"] {
        Value::Null => None,
        t if t["direction"] == "Right" => t["max_length"].as_u64().map(|n| n as usize),
        t => return Err(bad(format!("unsupported truncation {t}"))),
    };
    Ok(TokenizerConfig {
        vocab,
        unk_id,
        specials,
        pad_id,
        max_input_chars_per_word,
        truncation,
    })
}

struct TokenizerConfig {
    vocab: HashMap<String, u32>,
    unk_id: u32,
    specials: Vec<(&'static str, u32)>,
    pad_id: Option<u32>,
    max_input_chars_per_word: usize,
    truncation: Option<usize>,
}

/// Validate the safetensors file and return the byte offset of its
/// `[vocab_len, DIM]` `embeddings` table and whether it is F32 rather than F16.
fn parse_safetensors(bytes: &[u8], vocab_len: usize) -> Result<(usize, bool), ModelError> {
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
    // model2vec also reads optional `weights` and `mapping` tensors that change
    // the vector; the encoder implements neither, so refuse them.
    if let Some(k) = header.as_object().and_then(|o| {
        o.keys()
            .find(|k| !matches!(k.as_str(), "embeddings" | "__metadata__"))
    }) {
        return Err(bad(format!("unsupported tensor {k:?}")));
    }
    let t = header
        .get("embeddings")
        .ok_or_else(|| bad("no tensor named embeddings".into()))?;
    let f32_rows = match t["dtype"].as_str() {
        Some("F16") => false,
        Some("F32") => true,
        _ => {
            return Err(bad(format!(
                "embeddings dtype must be F16 or F32, got {}",
                t["dtype"]
            )));
        }
    };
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
    let want = vocab_len * DIM * if f32_rows { 4 } else { 2 };
    let s = match off[..] {
        [s, e] if e >= s && e - s == want && data_start.saturating_add(e) <= bytes.len() => s,
        _ => {
            return Err(bad(format!(
                "data_offsets {off:?} do not hold {want} bytes inside the file"
            )));
        }
    };
    Ok((data_start + s, f32_rows))
}

/// IEEE 754 half → single by bit rebasing (no float math on the hot path).
/// Exact for every finite, subnormal and special value.
fn f16_to_f32(h: u16) -> f32 {
    let sign = u32::from(h & 0x8000) << 16;
    let exp = u32::from((h >> 10) & 0x1f);
    let mant = u32::from(h & 0x3ff);
    let bits = match exp {
        // Subnormal (or zero): mant * 2^-24, exact in f32.
        0 => {
            let v = mant as f32 * (1.0 / 16_777_216.0);
            return f32::from_bits(sign | v.to_bits());
        }
        31 => sign | 0x7f80_0000 | (mant << 13),
        _ => sign | ((exp + 112) << 23) | (mant << 13),
    };
    f32::from_bits(bits)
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
        assert_eq!(f16_to_f32(0x8000).to_bits(), (-0.0f32).to_bits());
    }

    /// Every half value against the arithmetic definition.
    #[test]
    fn f16_exhaustive() {
        for h in 0..=u16::MAX {
            let sign = if h & 0x8000 != 0 { -1.0f64 } else { 1.0 };
            let exp = i32::from((h >> 10) & 0x1f);
            let mant = f64::from(h & 0x3ff);
            let want = match exp {
                0 => sign * mant * 2f64.powi(-24),
                31 if mant == 0.0 => sign * f64::INFINITY,
                31 => f64::NAN,
                _ => sign * (1.0 + mant / 1024.0) * 2f64.powi(exp - 15),
            };
            let got = f64::from(f16_to_f32(h));
            assert!(got == want || (got.is_nan() && want.is_nan()), "{h:#06x}");
        }
    }
}
