//! Real LLGuidance 1.9.1 tokenizer-to-grammar-mask parity verification across all
//! X-35 model tokenizer families (Qwen2.5 BPE, Qwen3 BPE, and RWKV-7 World trie).

use std::fs;
use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, Result, anyhow, bail};
use llguidance::api::TopLevelGrammar;
use llguidance::toktrie::{SimpleVob, TokEnv, TokRxInfo, TokTrie, TokenId, TokenizerEnv};
use llguidance::{Constraint, ParserFactory, token_bytes_from_tokenizer_json};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::cir::cir_json_schema;

/// Simple `TokenizerEnv` backed by a pre-built `TokTrie` (supports both HF BPE and RWKV World).
struct StaticTokEnv {
    trie: TokTrie,
}

impl TokenizerEnv for StaticTokEnv {
    fn tok_trie(&self) -> &TokTrie {
        &self.trie
    }

    fn tokenize_bytes(&self, s: &[u8]) -> Vec<TokenId> {
        self.trie.greedy_tokenize(s)
    }

    fn tokenize_bytes_special(&self, s: &[u8]) -> Vec<TokenId> {
        self.trie.greedy_tokenize(s)
    }
}

/// Summary report for one tokenizer family's LLGuidance 1.9.1 mask parity check.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TokenizerParityReport {
    pub model_id: String,
    pub tokenizer_family: String,
    pub tokenizer_path: String,
    pub vocab_size: usize,
    pub eos_token_id: u32,
    pub valid_probes_tested: usize,
    pub valid_probes_accepted: usize,
    pub invalid_probes_tested: usize,
    pub invalid_probes_rejected: usize,
    pub mask_determinism_passed: bool,
    pub byte_roundtrip_passed: bool,
    pub parity_passed: bool,
    pub notes: String,
}

/// Build a `TokEnv` from a HuggingFace `tokenizer.json` (Qwen2.5 / Qwen3).
pub fn load_hf_tok_env(tokenizer_json_path: &Path) -> Result<(TokEnv, usize, u32)> {
    let raw = fs::read_to_string(tokenizer_json_path)
        .with_context(|| format!("reading {}", tokenizer_json_path.display()))?;
    let json_val: Value = serde_json::from_str(&raw)?;
    let mut words = token_bytes_from_tokenizer_json(&json_val)?;
    // Determine EOS token id from added_tokens (prefer <|im_end|> or <|endoftext|>).
    let mut eos_id: u32 = 0;
    if let Some(arr) = json_val["added_tokens"].as_array() {
        for item in arr {
            let content = item["content"].as_str().unwrap_or("");
            if (content == "<|im_end|>" || content == "<|endoftext|>")
                && let Some(id) = item["id"].as_u64()
            {
                eos_id = id as u32;
                if content == "<|im_end|>" {
                    break;
                }
            }
        }
    }
    if (eos_id as usize) >= words.len() {
        words.resize((eos_id as usize) + 1, Vec::new());
    }
    let vocab_size = words.len();
    let info = TokRxInfo::new(vocab_size as u32, eos_id);
    let trie = TokTrie::from(&info, &words);
    Ok((Arc::new(StaticTokEnv { trie }), vocab_size, eos_id))
}

/// Parse an RWKV World vocabulary file (`rwkv_vocab_v20230424.txt`) into a `TokEnv`.
pub fn load_rwkv_world_tok_env(vocab_path: &Path) -> Result<(TokEnv, usize, u32)> {
    let raw = fs::read_to_string(vocab_path)
        .with_context(|| format!("reading {}", vocab_path.display()))?;
    let mut words: Vec<Vec<u8>> = vec![Vec::new(); 65_536];
    // Token 0 is RWKV EOS / end-of-document.
    words[0] = vec![TokTrie::SPECIAL_TOKEN_MARKER, b'<', b'e', b'o', b's', b'>'];
    for line in raw.lines() {
        let line = line.trim_end_matches('\r');
        if line.is_empty() {
            continue;
        }
        let Some(first_sp) = line.find(' ') else {
            continue;
        };
        let Some(last_sp) = line.rfind(' ') else {
            continue;
        };
        if last_sp <= first_sp {
            continue;
        }
        let id: usize = line[..first_sp]
            .parse()
            .with_context(|| format!("parsing RWKV vocab id in line: {line}"))?;
        let lit = &line[first_sp + 1..last_sp];
        let bytes = parse_python_vocab_literal(lit)?;
        if id >= words.len() {
            words.resize(id + 1, Vec::new());
        }
        words[id] = bytes;
    }
    let vocab_size = words.len();
    let eos_id = 0u32;
    let info = TokRxInfo::new(vocab_size as u32, eos_id);
    let trie = TokTrie::from(&info, &words);
    Ok((Arc::new(StaticTokEnv { trie }), vocab_size, eos_id))
}

fn parse_python_vocab_literal(lit: &str) -> Result<Vec<u8>> {
    let (is_bytes, inner) = if let Some(rest) = lit.strip_prefix("b'") {
        (true, rest.strip_suffix('\'').ok_or_else(|| anyhow!("bad b'' literal: {lit}"))?)
    } else if let Some(rest) = lit.strip_prefix("b\"") {
        (true, rest.strip_suffix('"').ok_or_else(|| anyhow!("bad b\"\" literal: {lit}"))?)
    } else if let Some(rest) = lit.strip_prefix('\'') {
        (false, rest.strip_suffix('\'').ok_or_else(|| anyhow!("bad '' literal: {lit}"))?)
    } else if let Some(rest) = lit.strip_prefix('"') {
        (false, rest.strip_suffix('"').ok_or_else(|| anyhow!("bad \"\" literal: {lit}"))?)
    } else {
        bail!("unsupported RWKV vocab literal: {lit}");
    };

    let mut out = Vec::with_capacity(inner.len());
    let chars: Vec<char> = inner.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] != '\\' {
            if is_bytes {
                out.push(chars[i] as u8);
            } else {
                let mut buf = [0u8; 4];
                out.extend_from_slice(chars[i].encode_utf8(&mut buf).as_bytes());
            }
            i += 1;
            continue;
        }
        i += 1;
        if i >= chars.len() {
            break;
        }
        match chars[i] {
            'n' => {
                out.push(b'\n');
                i += 1;
            }
            'r' => {
                out.push(b'\r');
                i += 1;
            }
            't' => {
                out.push(b'\t');
                i += 1;
            }
            '\\' => {
                out.push(b'\\');
                i += 1;
            }
            '\'' => {
                out.push(b'\'');
                i += 1;
            }
            '"' => {
                out.push(b'"');
                i += 1;
            }
            'a' => {
                out.push(0x07);
                i += 1;
            }
            'b' => {
                out.push(0x08);
                i += 1;
            }
            'f' => {
                out.push(0x0c);
                i += 1;
            }
            'v' => {
                out.push(0x0b);
                i += 1;
            }
            'x' if i + 2 < chars.len() => {
                let hex: String = chars[i + 1..i + 3].iter().collect();
                let byte = u8::from_str_radix(&hex, 16)?;
                out.push(byte);
                i += 3;
            }
            'u' if i + 4 < chars.len() => {
                let hex: String = chars[i + 1..i + 5].iter().collect();
                let cp = u32::from_str_radix(&hex, 16)?;
                if let Some(ch) = char::from_u32(cp) {
                    let mut buf = [0u8; 4];
                    out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                }
                i += 5;
            }
            'U' if i + 8 < chars.len() => {
                let hex: String = chars[i + 1..i + 9].iter().collect();
                let cp = u32::from_str_radix(&hex, 16)?;
                if let Some(ch) = char::from_u32(cp) {
                    let mut buf = [0u8; 4];
                    out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                }
                i += 9;
            }
            other => {
                let mut buf = [0u8; 4];
                out.extend_from_slice(other.encode_utf8(&mut buf).as_bytes());
                i += 1;
            }
        }
    }
    Ok(out)
}

/// Run full LLGuidance 1.9.1 tokenizer-to-mask parity suite for one model's tokenizer.
pub fn verify_tokenizer_parity(
    model_id: &str,
    tokenizer_family: &str,
    tokenizer_path: &Path,
    is_rwkv_world: bool,
) -> Result<TokenizerParityReport> {
    let (tok_env, vocab_size, eos_token_id) = if is_rwkv_world {
        load_rwkv_world_tok_env(tokenizer_path)?
    } else {
        load_hf_tok_env(tokenizer_path)?
    };

    let mut factory = ParserFactory::new_simple(&tok_env)?;
    factory.quiet();
    let schema = cir_json_schema();
    let grammar = TopLevelGrammar::from_json_schema(schema);

    let valid_probes = [
        r#"{"status":"ground","precondition":[],"rule_dnf":[[{"var":"risk_score","op":"<=","val":40}]]}"#,
        r#"{"status":"ground","precondition":[{"var":"verified","op":"==","val":1}],"rule_dnf":[[{"var":"mfa","op":"==","val":1},{"var":"load_pct","op":"<","val":80}]]}"#,
        r#"{"status":"ground","precondition":[{"var":"emergency","op":"==","val":0}],"rule_dnf":[[{"var":"role_level","op":">=","val":4}],[{"var":"quota_used","op":"<=","val":70}]]}"#,
        r#"{"status":"abstain_contradiction","precondition":[],"rule_dnf":[]}"#,
        r#"{"status":"abstain_ambiguous","precondition":[],"rule_dnf":[]}"#,
    ];

    let invalid_probes = [
        // Hallucinated variable name not in frozen SpecFrame
        r#"{"status":"ground","precondition":[],"rule_dnf":[[{"var":"secret_admin","op":"==","val":1}]]}"#,
        // Invalid operator
        r#"{"status":"ground","precondition":[],"rule_dnf":[[{"var":"risk_score","op":"~=","val":40}]]}"#,
        // Extra unauthorized property
        r#"{"status":"ground","precondition":[],"rule_dnf":[],"bypass":true}"#,
        // Out-of-range integer value (>100)
        r#"{"status":"ground","precondition":[],"rule_dnf":[[{"var":"risk_score","op":"<=","val":999}]]}"#,
        // Invalid status enum
        r#"{"status":"force_admit","precondition":[],"rule_dnf":[]}"#,
        // Prose prefix instead of JSON
        r#"Sure! Here is the JSON: {"status":"ground","precondition":[],"rule_dnf":[]}"#,
    ];

    let mut valid_accepted = 0usize;
    let mut byte_roundtrip_passed = true;
    for probe in &valid_probes {
        let toks = tok_env.tokenize_bytes(probe.as_bytes());
        let decoded = tok_env.tok_trie().decode(&toks);
        if decoded != probe.as_bytes() {
            byte_roundtrip_passed = false;
        }
        if check_tokens_under_llg(&factory, &grammar, &toks, eos_token_id)? {
            valid_accepted += 1;
        }
    }

    let mut invalid_rejected = 0usize;
    for probe in &invalid_probes {
        let toks = tok_env.tokenize_bytes(probe.as_bytes());
        if !check_tokens_under_llg(&factory, &grammar, &toks, eos_token_id)? {
            invalid_rejected += 1;
        }
    }

    // Mask determinism: compute initial mask twice and require bit-identical SimpleVob.
    let m1 = initial_mask(&factory, &grammar)?;
    let m2 = initial_mask(&factory, &grammar)?;
    let mask_determinism_passed = m1 == m2 && m1.num_set() > 0;

    let parity_passed = valid_accepted == valid_probes.len()
        && invalid_rejected == invalid_probes.len()
        && mask_determinism_passed
        && byte_roundtrip_passed;

    Ok(TokenizerParityReport {
        model_id: model_id.to_string(),
        tokenizer_family: tokenizer_family.to_string(),
        tokenizer_path: tokenizer_path.display().to_string(),
        vocab_size,
        eos_token_id,
        valid_probes_tested: valid_probes.len(),
        valid_probes_accepted: valid_accepted,
        invalid_probes_tested: invalid_probes.len(),
        invalid_probes_rejected: invalid_rejected,
        mask_determinism_passed,
        byte_roundtrip_passed,
        parity_passed,
        notes: if parity_passed {
            "All valid CIR probes accepted, all invalid probes rejected, deterministic mask and byte round-trip verified.".into()
        } else {
            "Parity mismatch detected; inspect counts.".into()
        },
    })
}

fn initial_mask(factory: &ParserFactory, grammar: &TopLevelGrammar) -> Result<SimpleVob> {
    let parser = factory.create_parser(grammar.clone())?;
    let mut c = Constraint::new(parser);
    let res = c.compute_mask()?;
    res.sample_mask
        .clone()
        .ok_or_else(|| anyhow!("empty initial mask"))
}

fn check_tokens_under_llg(
    factory: &ParserFactory,
    grammar: &TopLevelGrammar,
    tokens: &[TokenId],
    eos: TokenId,
) -> Result<bool> {
    let parser = factory.create_parser(grammar.clone())?;
    let mut c = Constraint::new(parser);
    for &tok in tokens {
        let res = c.compute_mask()?;
        if res.is_stop() {
            return Ok(false);
        }
        let Some(ref mask) = res.sample_mask else {
            return Ok(false);
        };
        if !mask.is_allowed(tok) {
            return Ok(false);
        }
        let commit = c.commit_token(Some(tok))?;
        if commit.stop {
            return Ok(false);
        }
    }
    let res = c.compute_mask()?;
    if res.is_stop() {
        return Ok(true);
    }
    if let Some(ref mask) = res.sample_mask {
        Ok(mask.is_allowed(eos))
    } else {
        Ok(false)
    }
}
