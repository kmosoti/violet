# Study X-50 Thesis & Protocol: Replacing the Frozen Small Autoregressive Decoder with a JEPA-Native Intelligence Workflow (Paths A / B / C on Google Colab)

**State:** `waiting` (prerequisites: `["X-47"]`; preregistered at `0.00 CU`)  
**Scope & Non-Goals:** Falsify three structurally distinct decoder/workflow alternatives (`Paths A, B, C`) against the `X-47` Option C `v5` baseline (`Path 0`) using Google Colab for training and `fedora-blade` (`RTX 3060`) / `g15-01` (`RTX 3050 Ti`) strictly for local evaluation (`0 CU`). Enforces pure Rust `1.100.0` Ed. 2024 (`#![forbid(unsafe_code)]`, `<= 350` LOC/file), `<= 3,072 MiB` app VRAM (`<= 3,584 MiB` Blade `dmem`/RSS, `0 B` swap, `0 B` retained VRAM), `0 B` recurrent KV growth, `Split::Train`-only cloud custody, and a strict staged Colab budget cap (`<= 178.00 CU` maximum across all stages, `<= 33.00 CU` across all Stage-1 gates).

---

## 1. Empirical Diagnosis Driving the Thesis (`v5` Baseline Evidence)

Live evaluation of `B.A.R.B.` V0.2 `v5` (`barb` commit `8978b923`, Colab L4 `kmosoti/barb:checkpoints/x47-optc-v5/final` `354730d6a2ac18beda387128ed3bbf46d1b99c08`) on `fedora-blade` (`v5_smoke_vram.json`, `v5_real_k32.json`, `v5_zero_k32.json`, `v5_shuffled_k32.json`, `v5_h46a_{real,zero}_k32.json`) established three discriminating facts:

1. **Fluency & Hardware Envelope Are Solved:** `v5` completely eliminated `v4`'s non-ASCII collapse (`22/22` multi-turn scenarios on `real_conversations_v1.json`, `0` errors across all `3` arms at `k=32`), measuring `1,768 MiB` peak GPU VRAM (`2,408 MiB` combined pool+Q4, `0 B` KV growth, `0 B` retained GPU delta, `60 MiB` idle after exit).
2. **Structured `H46a` Signal Is Real (`real` >> `zero`):** On `public_h46a_6.json`, `--prefix-mode real` (`tanh(gate)=0.0350`) detected `3/3` UNSAT contradictions vs `1/3` for `zero` (`zero` misclassified `risk_score >= 80 && <= 20` as `sat` and abstained on `unsat_2`, `sat_0`, `sat_2`), matching Colab `step=384` `prefix_5way` (`real32=0.1411` vs `shuf_pos=1.1801`).
3. **Freeform Reasoning Stays Trapped Inside Weak `1.5B` Autoregressive Priors:** Across `real_conversations_v1.json`, `real`, `zero`, and `shuffled` differed on `22/22` surface strings (`0/22` exact match) yet all three suffered bare `1.5B`-scale failures:
   - `policy_conflict_counterexample` Turn 0: all three arms declared an UNSAT rule system satisfiable in English prose (even though `v5 real` caught UNSAT contradictions in `H46a` JSON).
   - `rust_deadlock_refactor` Turn 1 (`real`): left the lock-order deadlock intact in `task2`.
   - `bounded_vram_streaming_arch` Turn 0 (`real`): confused `Fp16` vs `Int8` sizing (`"Fp16 uses half the memory"` of `Int8`) and budgeted KV cache at `"0 bytes"`.
   - `interval_merge_complexity` Turn 0 (`real`): emitted `[(1, 3), (2, 9), (10, 20)]` unmerged.
   - Matches Colab `step=384` `conv_sanity` (`real32=0.9600` vs `shuf_pos=0.9576`, `shuf_root=0.9724`).

### Central Thesis
> **Nudging a frozen `1.5B` autoregressive (AR) decoder through `16` Layer-0 prefix tokens scaled by `0.035` cannot transfer latent JEPA+TRM intelligence into open-ended reasoning, while spending the majority of training compute on a `151,936`-way AR token softmax. Moving intelligence into the JEPA workflow requires either replacing left-to-right AR decoding with a JEPA-native bidirectional/continuous generator or wiring deep multi-layer cross-attention to JEPA+Metron-verified latent plans before token rendering.**

### Explicitly Rejected Family (`LCM` / `SONAR`, `arXiv:2412.08821`)
Sentence-level continuous pooling (`SONAR`-style `Large Concept Models`) is **excluded upfront**: 2025–2026 fragility analyses show code blocks, exact identifiers, and mathematical expressions sit in the top `5%` most fragile embeddings under sentence pooling, directly conflicting with `X-17` 1-bit operator sensitivity (`<` vs `<=`) and Rust syntax fidelity.

---

## 2. Controlled Four-Arm Experimental Matrix (`Path 0` Control + `Paths A / B / C`)

| Arm | Core Architecture | Primary Literature Donors | Stage-1 Gate (Colab) | Stage-2 Full (Colab) | Hard Kill Switch |
| :--- | :--- | :--- | :---: | :---: | :--- |
| **`Path 0`** *(Control)* | Frozen `Qwen2.5-Coder-1.5B` + Layer-0 `SoftPrefix` (`gate=0.0350`) | `v5` `X-47` Option C (`mskusykt 8978b923`) | `0.00 CU` *(complete)* | `0.00 CU` *(complete)* | Baseline reference across all metrics |
| **`Path A`** *(True AR Replacement)* | **Cross-attended Bidirectional Block-Diffusion Decoder (`BD3-LM` + `DLLM-JEPA`)** (`block_size=16..32`, initialized from open bidirectional/MDLM/diffusion weights) + `Energy`/`Metron`-guided unmasking | `DLLM-JEPA` (`arXiv:2606.00091`), `BD3-LM` (`arXiv:2503.09573`), Violet `B6` diffusion (`1,649 MiB`, `X-46b`) | **`<= 15.00 CU`** (`A1`) | **`<= 60.00 CU`** (`A2`) | Kill if `A1` fails coherent multi-turn prose or `real > shuffled` causal lift, or exceeds `3,072 MiB` VRAM |
| **`Path B`** *(Hybrid JEPA-First Workflow)* | **Multi-layer `Gen-3` `GatedWorkspaceCrossAttn`** (injecting `W_K 128x512` across spaced decoder layers `4,8,12,16,20,24`) + **JEPA+TRM -> Typed IR Plan -> `Metron` Verification -> Verbalizer** (`1.5B` vs optional `<= 3B` Q4) | `JEPA-Reasoner` (`arXiv:2512.19171`), `barb-codec::cross_attn` (`SPEC_V02.md`) | **`<= 12.00 CU`** (`B1`) | **`<= 45.00 CU`** (`B2`) | Kill if `B1` fails statistically significant `real > shuffled > zero` lift on `real_conversations_v1` & `Custodian1024`/`SansIO-Bench-48` |
| **`Path C`** *(Pure Continuous Latent)* | **`K=4` Continuous Chunk Autoencoder (`30–80M`) + Likelihood-Free Energy-Head JEPA World Model** (reasoning over `[B, T/4, d]` continuous vectors without `151,936`-way softmax) + `research-kb`/`Metron` grounding | `CALM` (`arXiv:2510.27688`), `VL-JEPA` (`arXiv:2512.10942`), `JEPA-Reasoner` (`arXiv:2512.19171`) | **`<= 6.00 CU`** (`C1`: exact `K=4` Rust/EN round-trip) | **`<= 40.00 CU`** (`C2`) | **Immediate kill after `C1`** if exact token round-trip `< 99.5%`; kill after `C2` if OOD Rust/logic trails `Path 0` / `Path B` |

### Why Each Path Tests a Distinct Architectural Hypothesis
- **`Path A` (`DLLM-JEPA` + `BD3-LM`)**: Tests whether aligning a **bidirectional block-diffusion** renderer with `ModernBERT`+`TRM` JEPA in a single bidirectional pass (`-33%` training FLOPs vs causal `LLM-JEPA`) removes the AR next-token monopoly and enables constraint-first unmasking (and composes naturally with `X-49` `Q-B.A.R.B.` MPS distributions).
- **`Path B` (`Gen-3` Cross-Attention + `Metron`-First Plan Routing)**: Tests whether Layer-0 `SoftPrefix` (`v5`) failed purely from shallow depth/routing rather than AR weights — i.e., if deep multi-layer `GatedWorkspaceCrossAttn` plus executing **JEPA -> IR -> Metron (`Z3`/`Varisat`/`rustc`)** *before* prose rendering eliminates `policy_conflict_counterexample` / `rust_deadlock` errors while preserving open-domain fluency.
- **`Path C` (`CALM` `K=4` Chunk AE + Energy World Model)**: Tests whether removing the `151,936`-vocab softmax bottleneck completely (`K=4` continuous vector steps) concentrates Colab CU into latent JEPA+TRM reasoning when grounded via `research-kb` + `Metron`.

---

## 3. Colab Execution Order, Staged CU Ceiling & Custody Rules

- **Total Cap:** `<= 178.00 CU` worst-case across all 6 stages (`<= 33.00 CU` Stage-1 total; Stage-2 runs strictly gated on passing Stage-1).
- **Recommended Run Order (Maximum Information per CU):**
  1. **`Stage C1` (`<= 6.00 CU`) & `Stage B1` (`<= 12.00 CU`) first:** `C1` is a fast binary kill-switch on exact `K=4` token reconstruction, and `B1` exercises the already-implemented `barb-codec::GatedWorkspaceCrossAttn` trait.
  2. **`Stage A1` (`<= 15.00 CU`):** Block-diffusion replacement feasibility run after confirming base bidirectional checkpoint licensing and pure-Rust `barb-infer` weight conversion.
  3. **`Stage 2` (`<= 40–60 CU` per winner):** Funded ONLY on the path(s) that beat `Path 0` in Stage 1 without breaching local VRAM or fluency.
- **Non-Negotiable Colab Custody (`colab-operator` skill):**
  - Cross-compile locally (`0 CU`) via rootless `youki` + `/data/oci-bundles/ubuntu2404` (`GLIBC <= 2.39`), pass local `fedora-blade` RTX 3060 CUDA unit/parity tests before Colab allocation (`CUDA_PATH=.../cuda-13.5`), apply `Burn 0.22.1` chunked host analytical CE whenever vocab softmax is used, cascade `a100 --high-mem -> h100 -> g4 -> l4` (`COLAB_CLI_ASSIGN_RETRIES=1` on contended tiers / `4` on `l4`), size `--max-minutes` from `k=32` wall-time measurements or staged `--resume-hf-subpath`, upload ONLY verified `Split::Train` corpora to private HF repos, and verify `Active assignments: 0` / `Usage rate: 0.00/hr` after every run.

---

## 4. Unified Local `fedora-blade` Evaluation & Promotion Gates (`0 CU`)

Every candidate is scored locally under identical prompt envelopes, `<= 3,072 MiB` peak app VRAM, `<= 3,584 MiB` `dmem`/RSS, `0 B` swap, `0 B` retained VRAM, and `0 B` recurrent KV growth (`k=1..32`):

1. **Multi-Turn Reasoning Causal Suite (`real_conversations_v1.json`, `6` scenarios / `22` turns):** Matched `real` vs `zero` vs `shuffled` arms graded on objective technical correctness (policy contradiction detection in English prose, deadlock-free lock hierarchy, KV byte math, exact interval merge, path canonicalization security, looped stabilization), requiring `real > shuffled` and `real > zero` AND strict improvement over `Path 0` (`v5_real_k32.json`).
2. **Formal & Rust Targets (`X-47`):** `public_h46a_6.json`, `Custodian1024` (`N=1,024`, paired 6-way Holm `p < 0.05` vs native baselines), `X-17` (`192 + 384`), and `SansIO-Bench-48` (`rustc`-verified offline).
3. **External Generalization (`X-48` — Winning Path Only):** Staged clean `ARC-AGI-1` (`396`), clean `ARC-AGI-2` (`116`), and text-only `HLE` (`2,158`) under `0700` physical grader separation (`overlap_audit == 0`).

### Promotion Rule
Replace `Qwen2.5-Coder-1.5B` (`Path 0`) **only** if a path demonstrably shifts reasoning accuracy into the JEPA+Metron workflow (`real > shuffled` & `real > Path 0` on multi-turn correctness *and* structured `Custodian1024`/`SansIO-Bench-48`) within the hard `<= 3,072 MiB` / `0 B` retained local VRAM ceiling.
