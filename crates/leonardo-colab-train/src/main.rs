//! CLI entry point for `leonardo-colab-train` (Colab L4/A100/H100 Pure-Rust LoRA trainer).
#![forbid(unsafe_code)]

use std::path::PathBuf;

use anyhow::Result;
use clap::Parser;
use leonardo_colab_train::train::{TrainConfig, run_colab_train};

#[derive(Parser)]
#[command(
    name = "leonardo-colab-train",
    about = "Study X-39 pure-Rust Candle CUDA Contrastive Flywheel LoRA trainer for Colab L4"
)]
struct Args {
    #[arg(long, default_value = "Qwen/Qwen2.5-Coder-0.5B-Instruct")]
    base_repo: String,
    #[arg(long, default_value = "main")]
    base_revision: String,
    #[arg(long)]
    local_base_dir: Option<PathBuf>,
    #[arg(long, default_value = "kmosoti/colab-weights")]
    dataset_repo: String,
    #[arg(long, default_value = "violet/x39/train_flywheel_v2.json")]
    dataset_file: String,
    #[arg(long, default_value = "main")]
    dataset_revision: String,
    #[arg(long)]
    expected_dataset_sha256: Option<String>,
    #[arg(long)]
    local_dataset: Option<PathBuf>,
    #[arg(long)]
    out_dir: PathBuf,
    #[arg(long, default_value = "/tmp/hf-cache")]
    cache_dir: PathBuf,
    #[arg(long, default_value_t = 0)]
    lora_start_layer: usize,
    #[arg(long, default_value_t = 16)]
    lora_r: usize,
    #[arg(long, default_value_t = 32.0)]
    lora_alpha: f64,
    #[arg(long, default_value_t = 3)]
    epochs: usize,
    #[arg(long, default_value_t = 8)]
    grad_accum: usize,
    #[arg(long, default_value_t = 256)]
    max_repairs_per_epoch: usize,
    #[arg(long, default_value_t = 2.0e-4)]
    lr: f64,
    #[arg(long, default_value_t = 1.0e-5)]
    lr_min: f64,
    #[arg(long, default_value_t = 0.25)]
    contrastive_weight: f64,
    #[arg(long, default_value_t = 1)]
    contrastive_every: usize,
    #[arg(long, default_value_t = 2.0)]
    margin_beta: f64,
    #[arg(long, default_value_t = 0.35)]
    margin_gamma: f64,
    #[arg(long, default_value_t = 32)]
    chunk_tokens: usize,
    #[arg(long, default_value_t = 1024)]
    max_seq_cap: usize,
    #[arg(long, default_value_t = 42)]
    seed: u64,
    #[arg(long)]
    cpu_only: bool,
}

fn main() -> Result<()> {
    let a = Args::parse();
    let cfg = TrainConfig {
        base_repo: a.base_repo,
        base_revision: a.base_revision,
        local_base_dir: a.local_base_dir,
        dataset_repo: a.dataset_repo,
        dataset_file: a.dataset_file,
        dataset_revision: a.dataset_revision,
        expected_dataset_sha256: a.expected_dataset_sha256,
        local_dataset: a.local_dataset,
        out_dir: a.out_dir,
        cache_dir: a.cache_dir,
        lora_start_layer: a.lora_start_layer,
        lora_r: a.lora_r,
        lora_alpha: a.lora_alpha,
        epochs: a.epochs,
        grad_accum: a.grad_accum,
        max_repairs_per_epoch: a.max_repairs_per_epoch,
        lr_max: a.lr,
        lr_min: a.lr_min,
        contrastive_weight: a.contrastive_weight,
        contrastive_every: a.contrastive_every,
        margin_beta: a.margin_beta,
        margin_gamma: a.margin_gamma,
        chunk_tokens: a.chunk_tokens,
        max_seq_cap: a.max_seq_cap,
        seed: a.seed,
        cpu_only: a.cpu_only,
    };
    let _ = run_colab_train(&cfg)?;
    Ok(())
}
