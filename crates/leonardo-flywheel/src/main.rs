//! CLI entry point for pure-Rust Study X-37 (`leonardo-flywheel`).
#![forbid(unsafe_code)]

use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "leonardo-flywheel",
    about = "Pure-Rust Study X-37 Contrastive Flywheel trainer and bounded GPU slot runner"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Execute one preregistered Study X-37 GPU slot (`train-lora`, `dev-*`, or `confirm`).
    RunSlot {
        slot: String,
        out_dir: PathBuf,
    },
    /// Run pure-Rust Candle CUDA LoRA training directly on a verified train_flywheel.json.
    TrainLora {
        #[arg(long)]
        flywheel: PathBuf,
        #[arg(long)]
        expected_sha: String,
        #[arg(long)]
        merged_dir: PathBuf,
        #[arg(long)]
        receipt: PathBuf,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.cmd {
        Cmd::RunSlot { slot, out_dir } => leonardo_flywheel::runner::run_slot(&slot, &out_dir),
        Cmd::TrainLora {
            flywheel,
            expected_sha,
            merged_dir,
            receipt,
        } => {
            let tr = leonardo_flywheel::train::run_train_lora(
                &flywheel,
                &expected_sha,
                &merged_dir,
                &receipt,
            )?;
            println!("{}", serde_json::to_string_pretty(&tr)?);
            Ok(())
        }
    }
}
