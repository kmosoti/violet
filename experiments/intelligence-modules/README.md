# Standalone intelligence modules

A checkpoint is a saved set of numerical weights. An adapter speaks the model's native language on one side and exposes a small, typed operation on the other. An XSum article can go into several summarizers. A Sudoku board can go into a board solver. A search process, a hidden vector and a natural-language summary each keep their own meaning at this boundary. [Interface contracts](core/contracts.json)

Study X-26 uses released checkpoints, the native test inputs available for each one, and independent scoring. Its leading question is whether NCM's ability to generate language gives Violet a faithful summarizer. A second question is whether a summary can preserve a small change to a Rust requirement. The published XSum benchmark and the six hand-written Rust controls answer different questions. [Frozen comparisons and decisions](protocol.md)

## How to read a measurement

* **Adapter parity** means the native program and Violet's adapter produced the same output under matched settings. A wrong answer can have perfect parity.
* **ROUGE-L** measures how much of the reference's word sequence appears in a candidate summary, allowing words in between. The reported number is the mean F1 score multiplied by 100. One invented number can change a story while leaving most words intact. A separate auditor checked every material claim against the exact text the models saw.
* **A native result** uses the task that the model can actually perform. Scoring two supplied puzzle solutions measures discrimination. Producing a complete valid board from clues measures solving. Predicting a future image embedding measures a different skill from planning a successful action in a simulator.
* **A calculation trace** records a chosen execution on an input. Weight identities tell which checkpoint was loaded. Numbers such as norms, log losses and iteration counts require both the input and the measurement definition. [Observation protocol](observability.md)

## Run a module

The Rust library owns the port and case-ID checks. Its CLI handles files and starts operator-selected processes. Model weights, random seeds, devices and internal tensors stay with the model's own adapter. A completed batch contains exactly one validated reply for each request. Routing checks the producer's output port against the next module's input port. Grid validity checks rows, columns and boxes. The separate Sudoku grader also checks that the input clues survived.

Build the CLI on the CPU worker. Set `archive` to the private campaign path and choose a new attempt directory for each inference. Current projection and result identities are recorded alongside each run.

```sh
archive=/data/violet/public-models/module-survey-01
module=experiments/intelligence-modules
flock "$archive/cpu.lock" workflow/run-cpu -- env CARGO_TARGET_DIR="$archive/core/target" \
  cargo +1.100.0 build --offline --locked --manifest-path "$module/core/Cargo.toml" --bin violet-modules
flock "$archive/cpu.lock" workflow/run-cpu -- "$archive/core/target/debug/violet-modules" \
  invoke ncm-tinystories "$archive/public/tinystories-42.jsonl" "$archive/core/story-attempt-new" \
  -- python3 -B "$module/ncm/sandbox.py" adapter tinystories
```
