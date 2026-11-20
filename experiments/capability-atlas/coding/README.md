# Native Rust operator completion with released coding models

The [protocol](protocol.md) and [ordered cohort](cohort.json) predate candidate inference. Thirty published Exercism examples each supply one masked `+/-` or `==/!=` site. The cohort excludes exercises admitted by both earlier X-25 staging attempts and full-source matches to the retained HumanEvalPack references. These public tasks may appear in model training data.

The candidate sandboxes receive only the answer-free source projection, pinned checkpoint and runtime. The native grader executes both choices in the full original program with the published Rust tests. Multiple choices can receive native credit when the test suite accepts both. Model prompts and readout coordinates differ between the two released models, so cross-model counts describe the fixtures and these adapters.

## Replay

The immutable cohort manifest binds public rows, private cases and the admission audit. The staged data, checkpoint and runtime hashes, native scores and all worker receipts live under `/data/violet/public-models/capability-atlas-01/coding/`. The pinned checkpoints come from the public-models registry. The exact parameters are in the terminal worker receipts.

1. Run `stage.py` against the pinned clean Exercism checkout, the retained X-25 and HumanEvalPack manifests, and the Rust 1.100.0 toolchain. The new run must reproduce the question, grader and admission-audit hashes in `cohort.json`.
2. Run `infer.py` separately for `qwen` and `dcoder`, passing only the staged `cases.jsonl` path and the pinned registry and Python venv. Each model receives the projected cases on stdin inside the existing offline sandbox.
3. Run `grade.py` against the archive and toolchain after both prediction receipts are terminal. It verifies the content hashes and Qwen margin arithmetic before replaying both reconstructed source choices.

Use a fresh private output archive and unique worker receipts for each replay. Hold `/data/violet/public-models/module-survey-01/cpu.lock` around every `workflow/run-cpu` command.
