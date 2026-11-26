//! Pure-Rust Study X-37 Contrastive `(Accept, ViolationReport)` Flywheel:
//! Candle CUDA/CPU Qwen2 + F32 LoRA trainer and native bounded gate-guided runner.
#![forbid(unsafe_code)]

pub mod http_client;
pub mod lora;
pub mod mistral_srv;
pub mod qwen2;
mod qwen2_merge;
pub mod runner;
mod runner_assets;
pub mod runner_x39;
pub mod runner_x41;
pub mod runner_x43;
pub mod runner_x44;
pub mod runner_x44_study;
pub mod runner_x45;
pub mod sys_metrics;
pub mod train;
pub mod train_data;
pub mod wsp;
pub mod x41_manifest;
pub mod x41_srv;

#[cfg(test)]
mod tests;
