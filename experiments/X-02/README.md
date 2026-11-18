# X-02 · Exact transition worlds

**Status.** The CPU latch pilot passed deterministic replay and split checks. The full benchmark release remains open.

The question is whether small, exact transition worlds can yield reproducible, nonleaky traces with graded difficulty. The binary world has a visible state bit and a hidden latch. `arm` sets the latch, `clear` clears it, and `pulse` flips visibility only when latched, then clears the latch. Each candidate observation is the visible bit. With visible 0, the armed and unarmed worlds present the same initial observation and diverge after one pulse.

The [frozen protocol](fixtures/protocol.md) specifies the full alphabet, exhaustive generator, equivalence rule, and split assignment. Its inputs include Luna’s [12 hand-derived transitions](fixtures/transitions.tsv) and two separately worked replays. The generator exhausts every program of one to three actions from all four states.

The [pilot run](runs/latch-v1/run.log) replayed all 156 traces and all 408 transitions exactly against the frozen fixture table. Two emissions were byte-identical. The audit found 16 equivalence groups across 39 programs and zero cross-split overlaps among groups or candidate payloads. The test suite also deliberately assigned two equivalent programs to different splits and verified rejection.

| Split | Evaluator traces | Distinct candidate payloads |
| --- | ---: | ---: |
| Train | 136 | 94 |
| Development | 8 | 4 |
| Test | 12 | 6 |

The evaluator export includes both state bits and split metadata. Candidate payloads contain the action sequence and visible observations, sorted and deduplicated. A candidate interface should deliver individually selected payloads from the evaluator’s partition. The one-family pilot can serve as an oracle and interface smoke test for dependent studies. Release for dependent experiments requires a larger audit corpus and explicit IID, compositional, novel-object, long-horizon and shifted-environment conditions. [Source evaluation discipline](../../source/Post-AR%20Experiment%20Plan.md#5-data-generating-process-and-evaluation-discipline)

From the repository root, run the pilot under the CPU worker and verify the generated artifacts against the saved manifest.

```bash
root=$PWD
out=$(mktemp -d)
cd "$root/experiments/X-02"
"$root/workflow/run-cpu" --receipt "$out/worker.json" -- bash -eu -c '
    cargo test --locked --offline
    cargo run --locked --offline -- "$1/corpus"
' bash "$out"
(cd "$out/corpus" && sha256sum -c "$root/experiments/X-02/runs/latch-v1/generated.sha256")
```

The [worker receipt](runs/latch-v1/worker.json) and [input hashes](runs/latch-v1/inputs.sha256) bind the run to the source and CPU policy. Terra independently reconstructed every trace, checked both exports and compared the repeated output bytes. [Independent verification](terra/verification.md) It used Rust and Cargo 1.100.0 with edition 2024. [Reproduce the independent audit](terra/reproduction.md)
