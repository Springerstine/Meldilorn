// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Candle path. Loads the ModernBERT encoder from candle-transformers, then the decision head.

use std::path::Path;
use std::time::Instant;

use candle_core::{DType, Device, Tensor, D};
use candle_nn::VarBuilder;
use candle_transformers::models::modernbert;
use serde::Serialize;
use tokenizers::Tokenizer;

use crate::sequence::{build_sequence, render_options, temp_bucket, Question, Tok};

#[derive(Debug, Clone, Serialize)]
pub struct CandleAnswer {
    pub kind: String,
    pub probabilities: Vec<f32>,
    pub noul: Option<f32>,
    pub choice_index: Option<usize>,
    pub confidence: f32,
    pub act_probability: f32,
    pub input_tokens: usize,
    pub elapsed_ms: u128,
    pub vm_hwm_kib: Option<u64>,
}

struct HubTok {
    inner: Tokenizer,
    cls: u32,
    sep: u32,
    mask: u32,
}

impl HubTok {
    fn open(path: &Path) -> Result<Self, String> {
        let inner = Tokenizer::from_file(path).map_err(|err| err.to_string())?;
        let cls = inner.token_to_id("[CLS]").ok_or("tokenizer has no [CLS]")?;
        let sep = inner.token_to_id("[SEP]").ok_or("tokenizer has no [SEP]")?;
        let mask = inner
            .token_to_id("[MASK]")
            .ok_or("tokenizer has no [MASK]")?;
        Ok(Self {
            inner,
            cls,
            sep,
            mask,
        })
    }
}

impl Tok for HubTok {
    fn encode(&self, text: &str) -> Vec<u32> {
        self.inner
            .encode(text, false)
            .map(|enc| enc.get_ids().to_vec())
            .unwrap_or_default()
    }
    fn cls(&self) -> u32 {
        self.cls
    }
    fn sep(&self) -> u32 {
        self.sep
    }
    fn mask(&self) -> u32 {
        self.mask
    }
    fn mask_token(&self) -> &str {
        "[MASK]"
    }
}

pub fn run_candle(dir: &Path) -> Result<CandleAnswer, String> {
    check_local_dir(dir)?;
    infer_question(dir, DEMO_STATE, &demo_question())
}

pub(crate) fn check_local_dir(dir: &Path) -> Result<(), String> {
    let revision = std::fs::read_to_string(dir.join("revision.txt"))
        .map_err(|err| format!("local revision.txt: {err}"))?;
    crate::revision::check_revision_text(&revision)?;
    crate::revision::check_weight_file(&dir.join("model.safetensors"))?;
    Ok(())
}

pub(crate) fn infer_question(
    dir: &Path,
    state: &str,
    question: &Question,
) -> Result<CandleAnswer, String> {
    run_inner(dir, state, question).map_err(|err| err.to_string())
}

fn run_inner(
    dir: &Path,
    state: &str,
    question: &Question,
) -> Result<CandleAnswer, Box<dyn std::error::Error>> {
    let started = Instant::now();
    let device = Device::Cpu;
    let enc_cfg_text = std::fs::read_to_string(dir.join("encoder/config.json"))?;
    let agent_cfg_text = std::fs::read_to_string(dir.join("rl_agent_config.json"))?;
    let enc_cfg: serde_json::Value = serde_json::from_str(&enc_cfg_text)?;
    let agent_cfg: serde_json::Value = serde_json::from_str(&agent_cfg_text)?;
    let config =
        map_config(&enc_cfg).map_err(|err| -> Box<dyn std::error::Error> { err.into() })?;
    let weights = dir.join("model.safetensors");
    if !weights.is_file() {
        return Err("local model.safetensors is missing".into());
    }
    // SAFETY: the weight file is read-only for the rest of this process.
    let vb = unsafe { VarBuilder::from_mmaped_safetensors(&[weights], DType::F32, &device)? };
    let vb = vb.rename_f(|name: &str| {
        if let Some(rest) = name.strip_prefix("model.") {
            format!("encoder.{rest}")
        } else {
            name.to_string()
        }
    });
    let model = modernbert::ModernBert::load(vb.clone(), &config)?;
    let tok = HubTok::open(&dir.join("tokenizer/tokenizer.json"))?;
    let max_len = agent_cfg["max_len"].as_u64().unwrap_or(512) as usize;
    let head_max_len = agent_cfg["head_max_len"].as_u64().unwrap_or(192) as usize;
    let (ids, markers) = build_sequence(&tok, state, question, max_len, head_max_len);
    let expect = render_options(question).len();
    if markers.len() != expect {
        return Err(format!("expected {expect} option markers, got {}", markers.len()).into());
    }
    let seq = ids.len();
    let input = Tensor::from_vec(ids.clone(), (1, seq), &device)?;
    let mask = Tensor::ones((1, seq), DType::F32, &device)?;
    let hidden = model.forward(&input, &mask)?;
    let hidden = hidden.squeeze(0)?;
    let qtype = question.kind.index();
    let type_row = vb.get((3, config.hidden_size), "type_emb.weight")?;
    let type_row = type_row.narrow(0, qtype, 1)?;
    let mut h = hidden.broadcast_add(&type_row)?;
    for layer in 0..2 {
        h = encoder_layer(&vb, layer, &h, config.hidden_size)?;
    }
    let mut rows = Vec::with_capacity(markers.len());
    for pos in &markers {
        rows.push(h.narrow(0, *pos, 1)?);
    }
    let refs: Vec<&Tensor> = rows.iter().collect();
    let marked = Tensor::cat(&refs, 0)?;
    let logits = score_markers(&vb, &marked, config.hidden_size)?;
    let logit_vec = logits.to_vec1::<f32>()?;
    let temp = temperature(&agent_cfg, question.kind, logit_vec.len());
    let scaled: Vec<f32> = logit_vec.iter().map(|z| z / temp).collect();
    let probs = softmax(&scaled);
    let feats = act_features(&probs);
    let pooled = h.narrow(0, 0, 1)?;
    let feat_t = Tensor::from_vec(feats.to_vec(), (1, 4), &device)?;
    let joined = Tensor::cat(&[&pooled, &feat_t], 1)?;
    let act = act_logits(&vb, &joined)?;
    let act_probs = softmax(&act);
    let confidence = confidence_entropy_v1(&probs);
    let noul = probs.get(1).copied();
    Ok(CandleAnswer {
        kind: question.kind.as_str().to_string(),
        probabilities: probs,
        noul,
        choice_index: None,
        confidence,
        act_probability: act_probs.first().copied().unwrap_or(0.0),
        input_tokens: seq,
        elapsed_ms: started.elapsed().as_millis(),
        vm_hwm_kib: vm_hwm_kib(),
    })
}

const DEMO_STATE: &str = "I was charged twice. Please refund me.";

fn demo_question() -> Question {
    Question {
        kind: crate::sequence::QKind::Noul,
        instructions: "Is this request about billing?".to_string(),
        choice_labels: Vec::new(),
        score_levels: Vec::new(),
        noul_false: None,
        noul_true: None,
    }
}

fn map_config(v: &serde_json::Value) -> Result<modernbert::Config, String> {
    let global = v["rope_parameters"]["full_attention"]["rope_theta"]
        .as_f64()
        .ok_or("missing full rope theta")?;
    let local = v["rope_parameters"]["sliding_attention"]["rope_theta"]
        .as_f64()
        .ok_or("missing local rope theta")?;
    let num = |key: &str| -> Result<usize, String> {
        v[key]
            .as_u64()
            .map(|n| n as usize)
            .ok_or_else(|| format!("missing {key}"))
    };
    Ok(modernbert::Config {
        vocab_size: num("vocab_size")?,
        hidden_size: num("hidden_size")?,
        num_hidden_layers: num("num_hidden_layers")?,
        num_attention_heads: num("num_attention_heads")?,
        intermediate_size: num("intermediate_size")?,
        max_position_embeddings: num("max_position_embeddings")?,
        layer_norm_eps: v["layer_norm_eps"].as_f64().unwrap_or(1e-5),
        pad_token_id: v["pad_token_id"].as_u64().unwrap_or(0) as u32,
        global_attn_every_n_layers: num("global_attn_every_n_layers")?,
        global_rope_theta: global,
        local_attention: num("local_attention")?,
        local_rope_theta: local,
        classifier_config: None,
    })
}

fn encoder_layer(
    vb: &VarBuilder,
    index: usize,
    h: &Tensor,
    hidden: usize,
) -> candle_core::Result<Tensor> {
    let layer = vb.pp(format!("head.layers.{index}"));
    let n_heads = hidden / 64;
    let n1 = layer_norm(
        h,
        &layer.get(hidden, "norm1.weight")?,
        &layer.get(hidden, "norm1.bias")?,
        1e-5,
    )?;
    let attn = attention(
        &n1,
        &layer.get((hidden * 3, hidden), "self_attn.in_proj_weight")?,
        &layer.get(hidden * 3, "self_attn.in_proj_bias")?,
        &layer.get((hidden, hidden), "self_attn.out_proj.weight")?,
        &layer.get(hidden, "self_attn.out_proj.bias")?,
        n_heads,
    )?;
    let h = (h + attn)?;
    let n2 = layer_norm(
        &h,
        &layer.get(hidden, "norm2.weight")?,
        &layer.get(hidden, "norm2.bias")?,
        1e-5,
    )?;
    let ff = apply_linear(
        &n2,
        &layer.get((hidden * 4, hidden), "linear1.weight")?,
        &layer.get(hidden * 4, "linear1.bias")?,
    )?
    .relu()?;
    let ff = apply_linear(
        &ff,
        &layer.get((hidden, hidden * 4), "linear2.weight")?,
        &layer.get(hidden, "linear2.bias")?,
    )?;
    h + ff
}

fn attention(
    x: &Tensor,
    in_w: &Tensor,
    in_b: &Tensor,
    out_w: &Tensor,
    out_b: &Tensor,
    n_heads: usize,
) -> candle_core::Result<Tensor> {
    let (seq, dim) = x.dims2()?;
    let head_dim = dim / n_heads;
    let qkv = apply_linear(x, in_w, in_b)?;
    let q = qkv.narrow(1, 0, dim)?;
    let k = qkv.narrow(1, dim, dim)?;
    let v = qkv.narrow(1, dim * 2, dim)?;
    let q = q.reshape((seq, n_heads, head_dim))?.transpose(0, 1)?;
    let k = k.reshape((seq, n_heads, head_dim))?.transpose(0, 1)?;
    let v = v.reshape((seq, n_heads, head_dim))?.transpose(0, 1)?;
    let scale = (head_dim as f64).sqrt();
    let scores = q
        .matmul(&k.transpose(D::Minus2, D::Minus1)?)?
        .affine(1.0 / scale, 0.0)?;
    let scores = candle_nn::ops::softmax(&scores, D::Minus1)?;
    let ctx = scores.matmul(&v)?;
    let ctx = ctx.transpose(0, 1)?.reshape((seq, dim))?;
    apply_linear(&ctx, out_w, out_b)
}

fn score_markers(vb: &VarBuilder, marked: &Tensor, hidden: usize) -> candle_core::Result<Tensor> {
    let normed = layer_norm(
        marked,
        &vb.get(hidden, "scorer.0.weight")?,
        &vb.get(hidden, "scorer.0.bias")?,
        1e-5,
    )?;
    let hidden_h = apply_linear(
        &normed,
        &vb.get((hidden, hidden), "scorer.1.weight")?,
        &vb.get(hidden, "scorer.1.bias")?,
    )?
    .gelu_erf()?;
    let logits = apply_linear(
        &hidden_h,
        &vb.get((1, hidden), "scorer.3.weight")?,
        &vb.get(1, "scorer.3.bias")?,
    )?;
    logits.squeeze(1)
}

fn act_logits(vb: &VarBuilder, joined: &Tensor) -> candle_core::Result<Vec<f32>> {
    let hidden = apply_linear(
        joined,
        &vb.get((256, 1028), "act_head.0.weight")?,
        &vb.get(256, "act_head.0.bias")?,
    )?
    .gelu_erf()?;
    let logits = apply_linear(
        &hidden,
        &vb.get((2, 256), "act_head.2.weight")?,
        &vb.get(2, "act_head.2.bias")?,
    )?;
    logits.squeeze(0)?.to_vec1::<f32>()
}

fn apply_linear(x: &Tensor, w: &Tensor, b: &Tensor) -> candle_core::Result<Tensor> {
    x.matmul(&w.t()?)?.broadcast_add(b)
}

fn layer_norm(x: &Tensor, w: &Tensor, b: &Tensor, eps: f64) -> candle_core::Result<Tensor> {
    let mean = x.mean_keepdim(D::Minus1)?;
    let centered = x.broadcast_sub(&mean)?;
    let var = centered.sqr()?.mean_keepdim(D::Minus1)?;
    let denom = var.affine(1.0, eps)?.sqrt()?;
    let normed = centered.broadcast_div(&denom)?;
    normed.broadcast_mul(w)?.broadcast_add(b)
}

fn temperature(cfg: &serde_json::Value, kind: crate::sequence::QKind, k: usize) -> f32 {
    let bucket = temp_bucket(kind, k);
    if let Some(v) = cfg["temperature_by_options"][&bucket].as_f64() {
        return v as f32;
    }
    cfg["temperature"][kind.index()].as_f64().unwrap_or(1.0) as f32
}

fn softmax(values: &[f32]) -> Vec<f32> {
    let max = values.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let exps: Vec<f32> = values.iter().map(|v| (v - max).exp()).collect();
    let sum: f32 = exps.iter().sum();
    if sum == 0.0 {
        return vec![0.0; values.len()];
    }
    exps.into_iter().map(|v| v / sum).collect()
}

fn act_features(probs: &[f32]) -> [f32; 4] {
    let k = probs.len().max(2) as f32;
    let ent: f32 = probs
        .iter()
        .map(|p| {
            let c = p.clamp(1e-9, 1.0);
            -c * c.ln()
        })
        .sum();
    let ent = ent / k.ln();
    let mut top = probs.to_vec();
    top.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
    let first = top.first().copied().unwrap_or(0.0);
    let second = top.get(1).copied().unwrap_or(0.0);
    [first, first - second, ent, (probs.len() as f32) / 255.0]
}

/// `confidence_entropy_v1` is `1 - H(p) / ln(k)`.
/// Each probability is clamped to at least `1e-12` before the log.
/// Thresholds for this measure are not the same as Laya's.
pub const CONFIDENCE_MEASURE: &str = "confidence_entropy_v1";

fn confidence_entropy_v1(probs: &[f32]) -> f32 {
    let k = probs.len();
    if k < 2 {
        return 1.0;
    }
    let ent: f32 = probs
        .iter()
        .map(|p| {
            let c = p.clamp(1e-12, 1.0);
            -c * c.ln()
        })
        .sum();
    1.0 - ent / (k as f32).ln()
}

fn vm_hwm_kib() -> Option<u64> {
    let text = std::fs::read_to_string("/proc/self/status").ok()?;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            let n = rest.split_whitespace().next()?;
            return n.parse().ok();
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confidence_measure_name_is_entropy_v1() {
        assert_eq!(CONFIDENCE_MEASURE, "confidence_entropy_v1");
        let even = confidence_entropy_v1(&[0.5, 0.5]);
        assert!(even.abs() < 1e-5);
    }

    #[test]
    fn softmax_is_a_distribution() {
        let p = softmax(&[0.0, 0.0]);
        assert!((p[0] - 0.5).abs() < 1e-6);
        assert!((p.iter().sum::<f32>() - 1.0).abs() < 1e-5);
    }
}
