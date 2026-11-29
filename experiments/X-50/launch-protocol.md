# X-50 Colab launch protocol

T1 and T2 train their outbound adapters on Colab against the same frozen Phase 0 JEPA brain. Fedora Blade runs qualification, inference, scoring, and the two-step CUDA preflight. Phase 0 must have passing, digest-bound receipts for session memory, verification, trajectory custody and stability, and matched controls before a paid allocation.

## Funding limits

| Stage | Maximum CU |
|---|---:|
| T1a pilot | 12 |
| T2a pilot | 15 |
| T1b full run | 40 |
| T2b full run | 50 |
| Continuation across both arms | 78 |
| Shutdown and billing reserve | 5 |
| Campaign | 200 |

The per-stage totals include retries and transfers. Continuation is a distinct allocation after the full runs. T3 and downstream studies retain their separate protocols. Custodian1024 stays sealed during the campaign.

## Data and evaluation

Freeze the exact production Train shard and its outbound targets. Its custody receipt covers all nine reference groups, including the stateful confirmation reference. The held Train-only probe shares neither episode IDs nor near-miss families with optimizer inputs. Freeze the train-input manifest, model and tokenizer hashes, seeds, step schedule, and checkpoint selection rule before the first allocation. Pick the last completed checkpoint at or before the scheduled stage limit, before running the grader.

Use seed 50, learning rate `0.0001`, an absolute schedule limit of 16,384 optimizer steps, and checkpoints every four steps. The continuation probe runs every eight steps on one fixed episode per probe family. Bound prompts at 3,840 tokens and replies at 256 tokens. Every slice resumes the same schedule and data order. The first metered slice for each pilot targets four optimizer steps with an eight-minute workload timeout. Later slices use measured initialization, update, probe, checkpoint, and transfer durations to reserve CU and choose the absolute step limit before provisioning.

Calibrate the Phase 0 shared deadline from the warm `k=32` run, then freeze candidate, cohort, and rubric hashes. The Stage A funding family compares each arm to C0a and C0b on Dev and SansIO and evaluates its state ordering on the Dev episodes with registered wrong-state donors. Dev uses all-turn episode passes and SansIO uses task passes. Count timeouts and missing outputs as failures. Report paired effects and 95% intervals from 10,000 deterministic paired resamples. Diagnostic turn scores are descriptive.

Each pilot must beat both baselines on both suites. The operational superiority margin is zero percentage points, with ties failing the superiority gate. T1 also requires real > wrong-episode > zero. T2 requires real ≥ wrong-episode, coherent multi-turn English and Rust under the frozen rubric, and warm p95 ≤2,500 ms. Both require verification fidelity and Blade resource qualification. This screen authorizes further development training. Confirmatory claims require their own preregistration.

## Execution and continuation

Cross-build on Blade in the Ubuntu 24.04 rootless container and pass the ELF ABI checks. Verify the CUDA smoke and live Colab balance. Use a pinned private input bundle. Train-only inputs and model artifacts may enter that bundle. Keep candidate evaluations, grader materials, and held-out references local.

Run T1a then T2a, starting each with a metered slice within its cap. Use measured `k=32` time per step and checkpoint transfer time to size subsequent slices. Run one owned VM at a time with a deadline covering allocation through teardown. Reserve conservative cost before every attempt, including fallback. Verify the resulting charge, zero active assignments, and zero burn before starting the next allocation. An unresolved charge or runtime blocks the next allocation.

Resume each qualifying pilot for its full run. For continuation, require its full-run checkpoint to clear the pilot gates and meet or exceed pilot pass rates on both suites. On the frozen Train-only probe, require at least 1% relative loss reduction in each of the last two equal-step windows. Project the next window using measured steps per CU and the smaller of the two observed relative gains. Release up to 10 CU at a time to the eligible arm with the larger projected relative gain per CU. T1 wins ties. Repeat local gate checks after each tranche and stop on a failed gate, insufficient projected improvement, or exhausted allowance.

Archive the verified checkpoints, score and resource receipts, and campaign ledger locally. Record the final observed CU and zero-runtime check.

## Operator entry points

`barb-train --x50-stage-production-trajectories` emits the Train candidate for custody. After the audit, the `--x50-trajectories` and `--x50-stage-verification` path validates custody and stages Metron receipts. `--x50-qualify-brain` reads the pinned train manifest and stability policy and reports the frozen brain's sampled bounds for all 32 recurrent depths on CPU.

Keep the qualified local Phase 0 result at `verification/phase0-qualified.json` and the aggregate pinned gate envelope at `verification/phase0-launch.json` under `/data/violet/x50-runs`. The aggregate pin anchors both dispatch and scoring. Its four gate receipts bind the CUDA session, verifier regression, exact Train audit and stability, and independently graded controls evidence.

From `/home/kmosoti/Development/colab-rust-ml`, cross-build the BARB training binary with `xtask build --workspace-root /home/kmosoti/Projects/labs/barb -p barb-train --features cuda --builder youki --jobs 8`. Retain the build manifest's `elf_report` and verify each arm on Blade using the same binary. The reviewed `workflow/x50-train-smoke-gpu.json` profile uses schema `violet-x50-blade-train-smoke-v1` and SHA-256 pins named `trainer`, `train_manifest`, `phase0`, and `libdevice` in `artifacts`. It admits only two-step, fresh-start runs against the audited manifest and writes the GPU readback beside the checkpoint directory.

Use `x50-bundle stage` to prepare the verified assets and `x50-bundle publish` to write them to an existing private repository. Retain the immutable commit and preflight receipt. Use `x50-bundle preflight` for readback of an existing immutable bundle. The local HF credential is read from the keyring through the private token file.

Use Violet's `x50-launch check --job PATH --sha256 SHA` to validate each reviewed job against the campaign ledger, then `x50-launch run` with the same pin. Use `status` and `reconcile` to inspect attempts and resolve usage after a failed teardown or missing billing readback. Run `leonardo-flywheel x50 translator-run` once per registered state variant and `x50 translator-score` against frozen predictions, worker receipts, and independent grades. The score receipt is the promotion input for the next stage.
