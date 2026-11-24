//! CLI entry point for Study X-35 (`leonardo-lexical`).
#![forbid(unsafe_code)]

mod cli_ops;

use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand, ValueEnum};
use leonardo_lexical::admission::AdmissionMode;
use leonardo_lexical::benchmark::Split;

#[derive(Clone, Copy, ValueEnum)]
enum CliSplit {
    Dev,
    Confirm,
}

impl From<CliSplit> for Split {
    fn from(v: CliSplit) -> Self {
        match v {
            CliSplit::Dev => Split::Dev,
            CliSplit::Confirm => Split::Confirm,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum CliAdmissionMode {
    Direct,
    Witness,
}

impl From<CliAdmissionMode> for AdmissionMode {
    fn from(v: CliAdmissionMode) -> Self {
        match v {
            CliAdmissionMode::Direct => AdmissionMode::Direct,
            CliAdmissionMode::Witness => AdmissionMode::Witness,
        }
    }
}

#[derive(Parser)]
#[command(
    name = "leonardo-lexical",
    about = "Study X-35 Source-to-CIR Grounding harness"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Export strictly public prompt payloads (NO gold keys, NO strata) plus JSON Schema for inference.
    ExportPrompts {
        #[arg(long, value_enum)]
        split: CliSplit,
        #[arg(long)]
        out: PathBuf,
    },
    /// Verify real LLGuidance 1.9.1 tokenizer-to-grammar-mask parity across all staged model manifests.
    VerifyParity {
        #[arg(long, default_value = "models/manifests")]
        manifests_dir: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },
    /// Run deterministic `B0-lexical` baseline and write frozen drafts.
    RunB0 {
        #[arg(long, value_enum)]
        split: CliSplit,
        #[arg(long)]
        out: PathBuf,
    },
    /// Apply runtime admission gate (`direct` or `witness`) to frozen drafts, freeze decisions,
    /// then run independent post-freeze semantic scoring with Z3 + Varisat.
    AdmitAndScore {
        #[arg(long, value_enum)]
        split: CliSplit,
        #[arg(long)]
        drafts: PathBuf,
        #[arg(long, value_enum)]
        mode: CliAdmissionMode,
        #[arg(long, default_value_t = 10_000)]
        deadline_ms: u64,
        #[arg(long)]
        out_admissions: PathBuf,
        #[arg(long)]
        out_eval: PathBuf,
    },
    /// Compute paired cluster-mean delta, 95% bootstrap CI, and exact one-sided sign-test p-value.
    Compare {
        #[arg(long)]
        challenger: PathBuf,
        #[arg(long)]
        baseline: PathBuf,
        #[arg(long)]
        out: Option<PathBuf>,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.cmd {
        Cmd::ExportPrompts { split, out } => cli_ops::cmd_export_prompts(split.into(), out),
        Cmd::VerifyParity { manifests_dir, out } => cli_ops::cmd_verify_parity(manifests_dir, out),
        Cmd::RunB0 { split, out } => cli_ops::cmd_run_b0(split.into(), out),
        Cmd::AdmitAndScore {
            split,
            drafts,
            mode,
            deadline_ms,
            out_admissions,
            out_eval,
        } => cli_ops::cmd_admit_and_score(
            split.into(),
            drafts,
            mode.into(),
            deadline_ms,
            out_admissions,
            out_eval,
        ),
        Cmd::Compare {
            challenger,
            baseline,
            out,
        } => cli_ops::cmd_compare(challenger, baseline, out),
    }
}
