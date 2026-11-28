# Study X-49 Protocol (`Q-B.A.R.B.` / `Q-JEPA`): Factorized Tensor-Network & Interference-Capable Probabilistic Latent World Model

**State:** `waiting` (prerequisites: `["X-47"]`; research vector preregistered at `0.00 CU`)  
**Scope & Non-Goals:** Investigate whether quantum-inspired mathematical structure — specifically **Tensor-Network Matrix Product States (MPS)** and optional **complex-valued phase interference** combined with JEPA latent prediction, Tiny Recursive Model (`TRM`) refinement, 5-axis energy critique, and `Metron` symbolic measurement — enables `B.A.R.B.` to maintain and refine correlated distributions over possible latent futures without expanding every future in language, within the hard local deployment envelope (`<= 3,072 MiB` app VRAM on `g15-01` 4 GiB RTX 3050 Ti / `fedora-blade` `3,584 MiB` `dmem`, `<= 3,584 MiB` RSS, `0 B` swap, `0 B` retained VRAM). Explicitly **excludes** quantum circuit simulation and makes **zero** quantum hardware or exponential speedup claims.

---

## 1. Central Research Question

> *Can a continually adaptive reasoning and engineering model reason over a structured, correlated distribution of possible futures in latent space — maintaining, refining, and evaluating competing hypotheses before committing — without generating every candidate future as natural language tokens, and beat a matched-budget classical probabilistic mixture JEPA within the `<= 3,072 MiB` local VRAM envelope?*

Conventional deterministic JEPA predicts a single latent state ($\hat{z}_{t+1} = P_\theta(z_t, a_t)$). **`Q-B.A.R.B.` (`Q-JEPA`)** replaces single-trajectory prediction with a factorized probability representation over competing latent hypotheses so incompatible candidates can be weighed, refined, or suppressed in latent space prior to symbolic verification.

---

## 2. Six Computational Principles & Architecture Mapping

Priority order: **Tensor-Network MPS (#1, starting real-valued)** -> **Complex-valued phase interference (#2, empirical ablation)** -> Simulated quantum circuits (#3, out of scope unless a clear bottleneck demands it).

| Principle | Research Donor | Responsibility | B.A.R.B. / Metron Component Mapping |
| --- | --- | --- | --- |
| **1. Latent prediction** | `JEPA`, `LeJEPA`, `V-JEPA 2`, `LeVJEPA` | Encode states and predict action-conditioned latent consequences | `barb-encoder` (`ModernBERT` + `GraphJepaAdapter`) + `PerceiverWorkspace` (`128x512`) + `SIGReg`/`IsoCovReg` |
| **2. Superposition-inspired representation** | Tensor-network Born machines / MPS (`Generator-Enhanced Optimization`, `Enhancing Generative Models via Quantum Correlations`) | Compress correlated joint distributions over discrete/hypothesis variables in $O(n d \chi^2)$ instead of $O(d^n)$ | Prospective `barb-core` real-valued MPS workspace module (Priority #1; optional complex ablation in Arm `E`) |
| **3. Interference** | Complex-valued neural networks ($\psi_i = r_i e^{i\phi_i}$) | Encode reinforcement vs cancellation via relative phase $\Delta\phi$ alongside magnitude $r_i$ | Experimental phase-coupled latent channels (Priority #2; logical contradiction mapping must be learned and verified, never assumed) |
| **4. Recursive refinement** | Tiny Recursive Models (`TRM`) | Iterative latent reasoning refinement across depths `k = 1..32` at `0 B` recurrent KV growth | `barb-core::RecurrentCognitiveCell` |
| **5. Energy minimization** | Energy-based models (`EBM`) | Score candidate actions/hypotheses across `5` calibrated axes (`goal_discrepancy`, `consistency`, `uncertainty`, `risk`, `compute_cost`) | `barb-core::EnergyHead` + `CandidateMenuAdapter` |
| **6. Measurement-inspired selection & continual loop** | Symbolic solvers, compilers, proofs, reality feedback | Collapse latent proposals into verified admissible actions; feed prediction discrepancy back to JEPA | `Metron` (`Z3`/`Varisat`/`rustc`, `VerifiedToken`) + `Nomos` execution + `FabricO11y` telemetry (`g15-01` / `fedora-blade` tuning loops) |

### Tensor-Network Scaling Example (Why MPS First)
For $n$ local discrete variables of dimension $d$ and bond dimension $\chi$, dense amplitude storage scales as $O(d^n)$ whereas an MPS scales as $O(n d \chi^2)$:
- Example ($n = 30$ binary variables, $d = 2$, $\chi = 54$): dense storage needs $2^{30} = 1,073,741,824$ complex FP32 amplitudes (`8,192 MiB`, exceeding local GPUs by >`2x`), whereas an MPS needs `163,512` complex FP32 parameters (`1.247 MiB` excluding runtime scratch), trading full arbitrary-entanglement expressivity for bounded bond-dimension efficiency.
- **Practical engineering bias:** Start with **real-valued MPS** kernels in pure Rust (`Burn` + `CubeCL`), since complex arithmetic doubles storage/FLOPs on RTX 3050 Ti / 3060 vs real GEMM/contractions; isolate complex interference in Arm `E`.

---

## 3. Deployment Memory Budget & Envelope Reconciliation

Heavy pretraining/sweeps run in the cloud (Colab); only the smallest experimentally validated architecture deploys locally. The user's exploratory `Q-JEPA` allocation vs the hard `B.A.R.B.` deployment ceiling (`<= 3,072 MiB`):

| Subsystem | Exploratory Draft Budget (`MiB`) | Target Sealed Local Target (`MiB`) | Notes |
| --- | ---: | ---: | --- |
| Quantized lexical codec (`Q4_0` `Qwen2.5-Coder` + `SoftPrefix`) | `800` | `~850–1,000` | Aligned with measured `X-46b` `Q4_0` footprint |
| JEPA encoder + predictor (`ModernBERT` / compact encoder) | `400` | `<= 400` | FP16 weights; `no_grad` at deployment |
| Recursive reasoning core (`TRM` + `EnergyHead`) | `200` | `<= 32` | Ping-pong fixed state (`0 B` KV growth) |
| Tensor-network workspace (real-valued MPS) | `200` | `<= 200` | Scaled by bond dimension $\chi$ & horizon |
| Activations and KV caches | `800` | `<= 310` | Gen-2 KV ring + transient buffers |
| CUDA runtime / context & scratch buffers | `1,000` | `<= 480` | Pooled CubeCL buffers, **`0 B` retained at teardown** |
| **Planned Total / Headroom** | **`3,400` (`696` < `4,096`)** | **`<= 3,072 MiB` hard cap** | Must satisfy `<= 3,072 MiB` peak app VRAM on `g15-01` & `fedora-blade` (`3,584 MiB` `dmem`, `<= 3,584 MiB` RSS, `0 B` swap) before promotion |

---

## 4. Six-Arm Controlled Falsification Design (`Arms A–F`)

Before building an unconstrained conversational model, evaluate **six matched-parameter / matched-training-budget / matched-inference-compute** variants on structured engineering reasoning benchmarks (dependency graphs, resource allocation, infrastructure state transitions via `Nomos`/`FabricO11y` — e.g. optimizing `g15-01` GPU/CPU/quantization/thermal node configurations — and offline Rust program repair on `Custodian1024` / `SansIO-Bench-48`):

| Arm | Architecture | Primary Question Isolated |
| --- | --- | --- |
| **`A`** | Standard deterministic JEPA | Deterministic point-prediction baseline |
| **`B`** | JEPA + classical probabilistic mixture | **Primary kill-switch control** (non-quantum multi-hypothesis distribution) |
| **`C`** | JEPA + recursive refinement (`X-47` `B.A.R.B. V0.2` baseline) | Effect of deterministic recursion without factorized superposition |
| **`D`** | JEPA + real-valued MPS tensor network | Pure value of $O(nd\chi^2)$ correlated factorization on RTX 3050 Ti / 3060 |
| **`E`** | JEPA + complex-valued MPS tensor network | Incremental value & overhead of complex phase interference ($\psi_i = r_i e^{i\phi_i}$) |
| **`F`** | JEPA + tensor network + recursive refinement (`Q-B.A.R.B.`) | Full multi-hypothesis latent superposition + `TRM` refinement + `Metron` verification |

### Mandatory Eight Evaluation Metrics
1. Unseen dependency/problem-structure accuracy (paired exact McNemar vs Arms `B` and `C`)
2. Verified valid solutions per second (end-to-end wall clock incl. `Metron` / `rustc` / solver check)
3. Reasoning accuracy per watt (power/thermal telemetry on `g15-01` / `fedora-blade`)
4. Peak VRAM consumption (`M_peak <= 3,072 MiB`, `0 B` retained at teardown)
5. Uncertainty calibration (`ECE` / `RMS-ECE`, selective coverage)
6. Constraint violation rates (caught pre- vs post-admission by `Metron`)
7. Out-of-distribution generalization to longer reasoning horizons (`k` & variable count $n$)
8. Continual adaptation without catastrophic forgetting (protected legacy strata / `AnchorAudit` invariance)

### Explicit Kill Switch (Discard Condition)
If matched-parameter, matched-budget classical **probabilistic mixture JEPA (`Arm B`)** or deterministic **`JEPA + TRM` (`Arm C`, `B.A.R.B. V0.2`)** matches or outperforms the tensor-network / complex-valued arms (`D`, `E`, `F`) on the structured benchmark suite (or tensor-network overhead violates the `<= 3,072 MiB` / throughput envelope without statistically significant accuracy/calibration gains), **discard the quantum-inspired machinery**. Intelligence under constraint is the objective, never mathematical novelty for its own sake.
