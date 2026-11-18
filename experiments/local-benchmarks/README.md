# Offline benchmark replay

These two original Violet tasks exercise the local runner with public development fixtures. The checked-in expected results were derived independently of the reference implementations. The replay makes no claim about official benchmark scores, hidden evaluation, or model performance. [Fixture provenance](../../research/local-development-fixtures/README.md)

| Task | Submission | Expected output |
| --- | --- | --- |
| `graph-reachability` | Rust source defining `fn solve(input: &str) -> String`. Input starts with vertex, edge, set-query and endpoint-query counts. It lists directed edges as `from to`, set queries as `start`, and endpoint queries as `start end`. Vertex identifiers start at zero. | One comma-separated ascending reachable set per set query, including the start. One lowercase `true` or `false` per endpoint query. A vertex can reach itself. |
| `rust-streak` | Rust source defining `fn longest_streak(values: &[i64], max_gap: u64) -> usize`. | The length of the longest contiguous run where every adjacent absolute difference is at most `max_gap`. An empty input returns zero. |

The graph output uses one line per query, including a newline after the last line. The streak harness reads a case count and then `max_gap length values...` for each case, printing one answer per line. The scorer compares exact output bytes.

Use Fedora with Bubblewrap, working unprivileged user namespaces, and Rust 1.100.0 installed through rustup for `x86_64-unknown-linux-gnu`. The bounded CPU worker compiles with Rust edition 2024 and the pinned toolchain’s bundled linker. From the Violet root, supply new paths for the worker receipt and result directory.

```sh
./workflow/run-offline /data/violet/worker.json replay /data/violet/replay
./workflow/run-offline /data/violet/assessment-worker.json assess rust-streak \
  /path/to/submission.rs /data/violet/assessment
```

`replay` checks host file and network isolation, runs each reference twice and requires identical frozen predictions, then requires a successful execution with a mismatched score from each control. `assess` scores a supplied source file against the same public fixture. It exits with 0 for a match, 1 for a mismatch, or 2 for a runner error.

Compilation, candidate execution and scoring run in separate Bubblewrap sandboxes. Each has a private network namespace, a cleared environment, a read-only root and a writable ephemeral output directory. Compilation receives the pinned compiler and runtime files, the selected harness and submission. Runtime receives the compiled program and test input through standard input. The scorer receives the frozen prediction and expected output in its own mounts. The runner stores the prediction by SHA-256 before scoring and verifies its digest before and after grading. The runtime probe checks that host home and repository sentinels, the grading sentinel and the host environment are absent, and that a reachable host loopback listener and external routes are unavailable inside the sandbox. The host worker and pinned toolchain are trusted.
