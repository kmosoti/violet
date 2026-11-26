# Study X-47 Preregistered Protocol (Option C: `B.A.R.B. V0.2` JEPA-Native Colab Training, `<= 3.5 CU`)

> **Status:** `waiting` (`prerequisites: ["X-45", "X-46"]`). Funded Colab execution remains CLOSED until Study `X-46` passes all `0 CU` pre-flight parity, `L0–L3.5`, `jepa-core`/`jepa-burn` Gate-0, `AcceleratorProfile`, and `kmosoti/barb-experiences` custody gates.
> **PI Preparation & Subagent Dossier:** [astra-pi-preparation.md](astra-pi-preparation.md) · [astra-subagent-manifest.json](astra-subagent-manifest.json)

---

## 1. Study Objective & Dependency Chain

Study `X-47` trains and evaluates **Option C (`B.A.R.B. V0.2`)** — a first-party pure-Rust `Burn 0.22.1 + CubeCL 0.11.4` latent world-model & energy-relaxation core trained strictly on `Split::Train`-only `kmosoti/barb-experiences` inside a hard **`<= 3.50 CU`** Colab reservation (`3.20 CU` nominal ceiling + `0.30 CU` reserve on a single `L4` or `A100` assignment with verified `Active assignments: 0` teardown) and compares it end-to-end against `6` frozen competitors (`B1..B6`).

---

## 2. Core Architecture, `jepa-core`/`jepa-burn` Gate-0 & `L0–L3.5` Verification Stack

1. **Pure `Burn 0.22.1 + CubeCL 0.11.4` Core Stack (Zero `Candle` in Core `barb-infer` / `barb-train`):**
   - `barb-infer` and `barb-train` compile and execute purely on `Burn 0.22.1 + CubeCL 0.11.4` (`BF16` forward + `FP32` accumulators/optimizer/energy on Colab `L4`/`A100`/`H100`/`G4`; `FP16+FP32` adapter on `T4`), keeping any standalone `Candle 0.11.1` GGUF surface text decoder (`barb-candle`) strictly isolated at process/codec boundaries (`Gen-1` / `Gen-2` `32 x 1536` soft-prefix bridge).
   - Model geometry remains hardware-invariant (`ModernBERT-base 149M` chunk encoder `768 -> Perceiver 128 x 512`, shared `TRM` recurrence `k = 1..32` at `0 B` KV growth, `5`-dim `EnergyHead`, `Titans <= 32 MiB` contractive fast memory), while hardware adapters (`AcceleratorProfile` for `T4/L4/A100/H100/G4/Blade/G15`; Colab `TPU v5e1/v6e1` explicitly out of `CubeCL` scope) parameterize precision, SM tile geometry, CUDA Graph mask cardinality buckets, and micro-batch sufficient-statistic accumulation.

2. **`jepa-core` + `jepa-burn` Gate-0 & `L0–L3.5` Invariants:**
   - **`L0` (`CubeCL #[cube]` + Oracles + Sanitizer):** Fused kernels validated against pure-Rust `f64` scalar and finite-difference gradient oracles (`abs <= 1e-5`, `rel_L2 <= 1e-4` replay parity) + CUDA `compute-sanitizer` (`memcheck`, `racecheck`, `initcheck`, `synccheck`).
   - **`L1` (`cargo-kani` & `Miri`):** Verification of bitset mask packing, Q4 slab serialization, and IEEE-754 `NaN`/`Inf`/subnormal guards in $\sqrt{\operatorname{Var}(z) + \epsilon}$.
   - **`L2` (`Verus` `#![no_std]` in `jepa-core`):** Formal proof of context/target mask disjointness ($M_{\text{ctx}} \cap M_{\text{tgt}} = \emptyset$), non-empty targets, fixed-cardinality CUDA Graph buckets, EMA $\tau(s) = 0.99 + 0.009 \cdot [1 - \cos(\pi s / 96)]/2$, bounded energy relaxation with deterministic lowest-energy rollback, and replay slot conservation.
   - **`L3` (`Burn 0.22.1` Autodiff & Runtime):** `FrozenTargetEncoder` + `!target_emb.is_tracked()` / `context_emb.is_tracked()` assertions and `20`-step `.detach().require_grad()` latent relaxation proving flat `device.memory_pool_usage()`.
   - **`L3.5` (Representation & CUDA Graph Telemetry):** Fixed-seed `RankMe` effective-rank floor, participation ratio $\ge 8$, coordinate-anchor check (raw relative RMS $\le 0.05$, $\|Q^* - I\|_2 \le 0.10$), EBM energy-contrast margin, and `>= 95%` `X-17` near-miss probe ranking.

---

## 3. Option C Two-Phase Colab Training Protocol (`<= 3.50 CU`)

- **Strict `Split::Train`-Only Custody Lease (`kmosoti/barb-experiences`):** Zero non-Train rows, zero `dev`/`calib`/`confirm`/`Legacy-Confirm`/`SansIO-Holdout`/`SansIO-Bench-48` leakage (`overlap_audit == 0`). Stratified mixture across `S1..S5`:
  - **Phase 1 (`steps 1..=64`, representation + coordinate anchoring + `X-17` contrast):** `S1=25%, S2=35%, S3=20%, S4=15%, S5=5%`; `G = 128` roots (`B_micro = 4` x `32` microbatches), `M = 128` spherical `SIGReg` projections (`8` Epps–Pulley frequencies), `L_p1 = L_pred + 0.10 L_sig + 0.25 L_frame + 0.50 L_nm` (`tau = 0.07`, margin `0.20`), immutable `1,024`-root anchor frozen at update `16`, peak LR `3e-4` (`W = 8`). Gate to Phase 2: `>= 85%` on `128`-root Train monitor beating both lexical controls.
  - **Phase 2 (`steps 1..=32`, `TRM k=1..32` recurrence + `5`-dim `EnergyHead` + Gen-2 `32x1536` bridge):** `S1=15%, S2=20%, S3=30%, S4=25%, S5=10%`; AdamW moment reset at phase boundary, gradient window `4`, `k = 1..=32` monotonic adjacent depth & semantic-margin checks every `8` updates, peak LR `2e-4` (`core/energy/bridge`, `W = 4`) / `3e-5` (`encoder`, decoupled from anchor).
  - **Deterministic Checkpointing & Fail-Closed Abort:** Checksums (`barb.x47.train.v1` `train_receipt.json`) every `8` effective updates; instant abort on nonfinite tensors, `L_sig > 0.25`, anchor drift (`> 0.05` RMS or `||Q* - I||_2 > 0.10`), non-monotonic depth regression (`>= 2` roots), Titans norm breach, or projected CU overshoot; verified `Active assignments: 0` on teardown.

---

## 4. Independent Evaluation & Promotion Gates

- **Panel:** `N = 1,024` fresh independent world roots + `Legacy-Confirm` (`N = 64`) + `SansIO-Bench-48` (`N = 48` freshly authored tasks) + `X-17` replay (`192`) & fresh (`384`) operator probes, compared simultaneously against all `6` frozen competitors (`B1: x45-direct-dnf-sft1/hybrid`, `B2: x45-compact-sir-sft1/hybrid`, `B3: x45-grad-ctrl/hybrid`, `B4: x45-wsp-tuned/hybrid`, `B5: Qwen2.5-Coder-0.5B-Instruct`, `B6: open-dcoder-0.5B`).
- **Simultaneous Promotion Thresholds:** All `6` net gains `> 0` with one-sided exact McNemar `p < 0.05` after `6`-way Holm correction (`>= 88.1%` joint power at `N = 1,024`), `>= 95%` `X-17` near-miss (`>= 183/192` replay & `>= 365/384` fresh), non-negative monotonicity across all `31` adjacent `k = 1..32` depths with `0 B` KV growth, `0` new control failures (`ctrl0`), no wrong-admission increase, `<= 1 pp` legacy stratum loss, symbolic `p95 <= 2,500 ms` (`k = 32`), SansIO-Bench-48 `p95 <= 5,000 ms`, `M_peak <= 3,072 MiB` VRAM, host `VmRSS <= 3,584 MiB`, and `0 B` retained VRAM post-teardown on qualified hosts (`fedora-blade`, plus public-only workload check on `Dell G15` if reachable).
