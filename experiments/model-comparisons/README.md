# Planning and structured editing campaigns

The planning study compares an empirical table, a gated recurrent predictor and a recurrent
predictor with a stop-gradient latent prediction objective. All three select from the same
deterministically generated action programs, then an independent transition function checks
terminal goal success at 1, 3, 5 and 10 actions. The two neural planners have the same parameters.
They fit 32 and 26 epochs respectively so the dense training forward work differs by less
than 1%. The operation estimate counts dense multiply-accumulates. Activation, memory,
optimizer, compilation and launch effects still require measured resource and timing receipts.

The editing study compares an empirical grammar repairer with two equal-width learners.
The left-to-right control fills one slot at a time in program order. The masked editor
ranks all remaining positions by confidence and uses the chosen token when filling later
slots. Programs must keep their length, grammar and immutable tokens. The independent
transition model checks behavior from the hidden initial states. The current campaign
scores one proposed edit per arm and reports fit and inference time separately.

## Freeze, run and score

Use the capacity-matched transition release and a private disk directory. Prepare runs
from the project root. The Rust binary only opens its public configuration. The scoring
command separately opens the evaluator data. Matching cases are grouped within partitions.
Train and development inputs are excluded from held-out use after the model transformations.
Object and action names are canonicalized before modeling. Novel object names exercise that
canonicalization under the same mechanism family.

```sh
study=experiments/model-comparisons
release=/data/violet/corpora/capacity-matched-v1/first
campaign=/data/violet/campaigns/planning-editing-development
receipts=/data/violet/campaigns/planning-editing-development-runs
target=/data/cargo-target/violet-model-study-cpu

./workflow/run-cpu -- python3 -B "$study/campaign.py" prepare "$release" "$campaign"
./workflow/run-cpu -- cargo build --jobs 2 --locked --offline \
    --manifest-path "$study/Cargo.toml" --target-dir "$target"
"$study/run-campaign" "$campaign" "$receipts" "$target/debug/violet-model-study" \
    --label planning-editing-dev
./workflow/run-cpu -- python3 -B "$study/campaign.py" score "$campaign" \
    "$receipts/predictions" "$receipts/score.json"
```

A full development score freezes the strongest control for each study. Pass that score as
`--controls` to another preparation with `--stage heldout`. A short `--pilot` uses one seed and
one epoch and cannot freeze controls. For CUDA, build under the CPU worker using
`build-cuda TOOLKIT_ROOT NEW_RECEIPT_DIR CARGO_TARGET_DIR`. Use a current GPU gate,
the tracked build receipt, and the committed configurations from the matching campaign.
Give the runner `--gpu-gate`, `--gpu-toolkit` and `--build-receipt`. Keep mutable attempts in
a separate directory.

Every seed and study forms one block. The runner retains failed or interrupted attempts,
restarts their whole block, and skips only a completed block with matching file and binary
hashes. It submits each terminal receipt to FabricO11y with the run, arm, seed, dataset
and evaluator identifiers. Delivery readback and failures remain beside each receipt.
`--no-report` is available for offline replay.

The scoring output preserves paired accuracy, safety violations, training update counts,
parameters, arithmetic estimates and timing. GPU promotion requires the selected backend
and comparable workstation conditions. Editing requires a frozen elapsed-time or compute
comparison including behavioral validation and any additional attempts. The current
accuracy scorer labels held-out results accordingly until the complete budget evidence
can be checked. A one-seed pilot establishes execution feasibility.
