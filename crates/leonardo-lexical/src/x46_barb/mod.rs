//! Study X-46/X-47 pre-flight & B.A.R.B. V0.2 modules (`SansIO-Bench-48` + experience harvester).
#![forbid(unsafe_code)]

mod bench48_01;
mod bench48_02;
mod bench48_03;
mod bench48_04;
mod bench48_05;
mod bench48_06;
mod bench48_07;
mod bench48_08;
mod bench48_09;
mod bench48_10;
mod bench48_11;
mod bench48_12;
pub mod experience_harvest;
pub mod harvest_audit;
pub mod harvest_disk;
pub mod harvest_exercism;
pub mod harvest_sources;
pub mod sansio_bench48;

pub use experience_harvest::{BarbArtifactFile, BarbExperienceManifest, harvest_barb_experiences};
pub use harvest_audit::{BarbOverlapAudit, ExperienceRecordV0, audit_experiences_zero_overlap};
pub use sansio_bench48::{
    Bench48GoldReport, Bench48OverlapReport, audit_bench48_zero_overlap, sansio_bench48_tasks,
    verify_bench48_gold_offline,
};
