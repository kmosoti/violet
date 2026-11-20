# Complete Rust function generation

The [protocol](protocol.md) and [cohort manifest](cohort.json) freeze eight MultiPL-E HumanEval Rust tasks, their published function stubs and the original assertions. Both released models receive the same public source. Qwen uses its instruct chat format and Open-dCoder continues the source with its released diffusion decoder. Both emit a single bounded completion on each task.

## Replay

Use a fresh private archive with unique worker receipts under `/data/violet/public-models/`. Run each step through `workflow/run-cpu` while holding `/data/violet/public-models/module-survey-01/cpu.lock`. The stage starts from the exact official Parquet bytes and an isolated interpreter with DuckDB. The models receive only the public projection through the offline sandbox. The grader checks every frozen input hash before reading native completions and has access to the private assertion projection separately.

1. Run `stage.py DATASET OUTPUT` and check its new `cohort.json` against the repository manifest.
2. Run `infer.py` once for each native emitter, saving predictions below `ARCHIVE/qwen-coder-instruct` and `ARCHIVE/opendcoder`. The terminal worker receipts preserve the exact arguments and environment readback.
3. Run `grade.py --archive ARCHIVE --output OUTPUT` after both predictions are frozen. The native grader compiles the reconstructed Rust with the original assertion tail and runs the binary in a separate offline sandbox. A trusted wrapper records that the published assertion function returned.
