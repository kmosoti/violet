# Run and resume Violet research

Use the ordered [study ledger](ledger.json) to choose the next decision. Each row names the scientific prerequisites, accountable model, current state, acceptance criterion, evidence on disk, scoped outcome when measured, and next action. An empty evidence list means that the study has no recorded result. The directory for new receipts is `experiments/<study>/runs/<run-id>/`. The Git revision pins the plan and input hashes identify the dataset. [Workstation policy](policy.json) · [Experiment design](../experiments/README.md)

## Handoff

| Role | Responsibility | Output |
| --- | --- | --- |
| GPT-6.2 Sol · implementation coordinator | Select the first eligible task, freeze the question and comparison, implement, pair the independent work and reconcile disagreements against the source. | Tested revision, receipt, scoped decision and updated ledger |
| GPT-6 Luna · independent specification and research | Derive expected behavior and development questions from the named sources before candidate implementation. Name ambiguities and cite supporting IDs. | Frozen fixture or development key with its inputs and model identity |
| GPT-6.1 Terra · independent verification | Own the held-out retrieval key, inspect a pinned implementation, replay the fixtures and resource readback, and report counterexamples or limits. | Independent verification tied to the exact revision and fixture hashes |

1. Select an eligible row. Record the hypothesis, control, falsifier, corpus and scoring revision before running the comparison. A blocked GPU study may be skipped in favor of an eligible CPU study.
2. Commit independent fixtures before writing the candidate. Keep grading keys and hidden state outside the candidate inputs. Apply fixes in a fresh revision and identify which checks need repeating.
3. Use one foreground worker for research commands, including builds. Give each attempt a fresh receipt path. The unit can be stopped between checkpoints. On a stop or handoff, record the last valid artifact, interrupted attempt and next action.
4. Sol records a scoped outcome after Terra checks it against the acceptance criterion. Use `pilot_verified` for a replayed increment, `complete` when the study's criterion is met and `not_promoted` when a finished comparison misses its decision threshold. Use `inconclusive` when the evidence cannot support the decision. A blocked study names its impediment and a waiting study names the unmet prerequisite. Update the ledger, rebuild the knowledge index and commit the evidence together.

A run record identifies the study and run ID, input revision and hashes, exact working directory and arguments, effective resource controls, elapsed time, resource peaks when measured, exit status, raw results and the verifier. Record the scope of each measurement. Save a failure, interruption or inconclusive observation as an outcome. Keep timing taken under different workstation loads separate. A clean checkout and a fresh output directory should suffice to replay a published CPU result.

## FabricO11y reporting

After the worker closes its receipt, report the attempt with its human-readable study name and unique run ID. For comparisons, use the frozen dataset and evaluator SHA-256 digests and identify the arm and seed. Reuse the same metadata when retrying an attempt.

```sh
./workflow/report-run "$receipt" --study 'Multi-step planning' --run-id "$run_id" \
    --arm "$arm" --seed "$seed" --dataset-sha256 "$dataset_hash" --evaluator-sha256 "$evaluator_hash" \
    --result-sha256 "$prediction_hash"
```

The reporter distinguishes Spindle custody from Fabric query visibility. The collector normally flushes projected logs every minute. Exit status 2 means the attempt is pending. Retry the same command after the service recovers. Use `./workflow/report-run --summary --since 1h` for a distinct run view. Raw receipts, predictions, checkpoints, grading keys and datasets stay in Violet's run archives. Use a fresh output directory under `/data/tmp` to check the live path with `./workflow/verify-fabric-reporting "$output"`. [Live reporting checks](../experiments/fabric-reporting/runs/live-local-20261118/verification.json)

When a run exposes a needed FabricO11y change, open an issue with the observation, a minimal synthetic reproduction and a check for the fix. Use the issue number in a local Jujutsu bookmark under `stack/`, based on the current `develop` branch. Follow FabricO11y's development checks and independent review procedure. Public reports use synthetic examples and aggregate results that contain no Violet artifacts or workstation identifiers. [FabricO11y contribution workflow](https://github.com/kmosoti/FabricO11y/blob/develop/AGENTS.md)

## Workstation command

From the project root, this checks the knowledge base under the aggregate RAM ceiling. Add `--receipt PATH` before `--` to retain the worker readback. Paths must be fresh for each attempt.

```sh
./workflow/run-cpu -- python3 -B knowledge/build.py --check
```

The exact clean-checkout replay of the first two pilots is recorded with their [independent verification](../experiments/X-02/terra/reproduction.md).

Press Ctrl+C in the launching terminal or run `systemctl --user stop violet-research.service` to stop the worker and its children. The [worker regression test](test_worker.py) checks interrupt handling, concurrent launch refusal and receipt preservation. Run it with `python3 -B workflow/test_worker.py` while the worker slot is free. Use `run-cpu` for CPU-only workloads. The GPU launcher uses the same manually launched user service by default. [Workstation limits and measurements](../research/workstation.md)

## GPU qualification and parity

The [signed Fedora maintenance procedure](fedora/README.md) covers driver, toolkit and one-time helper installation. GPU runs use the helper without a password prompt. In a quiet window, run the qualification matrix with a fresh ID, then pass its gate and the same CUDA 13.5 SDK path to X-01.

```sh
./workflow/qualify-gpu X-00 <fresh-id> --toolkit "$toolkit"
./workflow/qualify-gpu X-01 <fresh-parity-id> --gate experiments/X-00/runs/<fresh-id>/gate.json --toolkit "$toolkit"
```

Set `toolkit` to the verified CUDA SDK root printed by the Fedora stage command or `/usr/local/cuda-13.5` for a system installation. The X-01 v2 build receipts are the default. Use the preregistered CUDA 13.4.3 fallback for both X-01 backends only after a demonstrated 13.5 toolkit compatibility failure. [X-01 component and build evidence](../experiments/X-01/README.md)
