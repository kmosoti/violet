# Violet experiment plan

Start with **X-02 on CPU**. Its exact transition worlds provide the reference answers for 11 imported studies that depend on it directly or transitively. In the same shared-work profile, X-14 can measure what ordinary text search and typed traversal recover from the existing research corpus. Run one Violet job at a time. These studies can progress independently of the GPU qualification.

**GPU qualification is open.** On 17 November 2026, a user-service worker on this Fedora workstation received CPU and host-RAM controls, but its NVIDIA namespace query returned `Not Supported`. The actual worker has yet to demonstrate a hard 4,096 MiB allocation ceiling. Reserve X-00 allocation testing for a quiet window with a credible enforcement mechanism. The next GPU experiment after a pass is backend numerical parity. [Host observations](../knowledge/workstation.json) · [Workstation limits and stop procedure](../research/workstation.md)

## Run order and decisions

The order below is a scheduling preference for one shared machine. The prerequisites column names scientific dependencies. A study can move ahead of an unrelated blocked row. Each imported card retains its control, treatment, metrics, and falsifier in the [knowledge base](../knowledge/README.md). X-14 was added locally.

| Study | Direct prerequisites | Work window | Current position | Deliverable that changes the decision |
| --- | --- | --- | --- | --- |
| [X-02](X-02/README.md) | None | Shared CPU | Design now | Freeze a tiny grammar and independent hand-worked oracle fixtures. Require exact replay, disjoint split keys, and candidate-visible leakage checks before releasing the corpus. |
| [X-14](X-14/README.md) | None | Shared CPU first | Baselines now | Freeze an independent question key. Compare BM25 over the same facts with typed traversal. Then test frozen-model harness adaptation at matched total cost if a bounded model is available. |
| [X-00](X-00/README.md) | None | Reserved GPU | Preflight incomplete | Read a concrete cap in the intended worker, demonstrate a valid allocation and a cap-specific over-limit failure, and release the worker cleanly. |
| X-09 | X-02 | Bounded CPU | Await corpus | Check scoped proof, refutation, tested, and unknown classifications on the same fixtures. Require replayable counterexamples and zero promotion of tests to proofs. |
| X-10 | X-02 | Shared CPU | Await corpus | Introduce known omissions and reorderings into synthetic traces. Require fewer false causal claims at matched coverage and bounded overhead. |
| X-11 | X-02 | Shared CPU | Await corpus | Replay partial observations and interruptions in a simulator. Require zero mutation from indeterminate cases and convergence on feasible cases. |
| X-12 | X-09 | Bounded CPU | Await assurance fixtures | Compare typed intent with a bounded scripted harness. Hold tasks and permissions fixed and measure accepted correct tasks and policy violations. |
| X-01 | X-00 | Reserved GPU | Await hard cap | Compare Burn/CubeCL and Candle on identical small kernels, gradients and a training step against the CPU oracle. Select only after parity and resource gates pass. |
| X-03 | X-00, X-01, X-02 | Reserved GPU | Await qualification and corpus | Compare action-conditioned JEPA with tabular and recurrent dynamics. Score held-out goal success at horizons 1, 3, 5 and 10. |
| X-04 | X-00, X-01, X-02 | Reserved GPU | Await qualification and corpus | Compare masked typed editing with a small autoregressive decoder and a grammar fixer. Measure functional pass and time to a valid edit. |
| X-05 | X-04 | Reserved GPU | Conditional | Advance discrete flow only if it improves the correctness–latency tradeoff over the matched masked baseline. |
| X-06 | X-02, X-03 | Reserved GPU | Conditional | Evaluate a learned energy ranker against a cheap ranker on the same feasible and impossible trajectories. |
| X-08 | X-02, X-03 | Reserved GPU | Conditional | Compare developmental replay with frozen and FIFO baselines under identical drift. Require retention, transfer and reproducible rollback. |
| X-07 | X-03, X-04 | Reserved GPU | Conditional | Compare a hybrid against both qualified constituents under matched budgets. Advance only for independently attributable gain. |
| X-13 | X-03, X-04, X-09, X-10, X-11, X-12 | Paired simulation | Await constituent evidence | Compare one versioned pairwise interface at a time with both standalone systems. Require an independently reproduced gain and preserved authority boundaries. |

## First working session

1. **X-02.** Hand-work one conditional world where two hidden states have the same observation and diverge after an action. Freeze the action semantics, expected final states, observation projection, and split grouping key. Generate a small audit corpus only after the fixtures are committed to a protocol revision.
2. **X-14.** Use the imported graph snapshot to develop direct and multi-hop queries. Reserve unseen question families and their paraphrases together. The knowledge-base guide contains worked examples suitable for development. Keep those examples, derived answer keys and scored outputs outside the held-out test. Retrieval and question preparation fit the daytime profile. Local CUDA inference requires X-00. A competing coding harness takes precedence over model calls.
3. **X-00.** The read-only inventory is available. The next decision is whether a worker-scoped limiter can cover the backend's actual allocation paths in a quiet window. If neither an existing per-client mechanism nor a dedicated namespace can be qualified, record the impediment and continue the CPU queue.

## Measurement on a shared machine

Freeze the workload, source revision, dataset and evaluator hashes, seeds, budget, primary endpoint, decision threshold and negative control before comparisons. Pair candidates on the same cases and seeds. Alternate execution order in small blocks within the same workstation profile. Record cold build time independently of warmed step time. Report compute-matched and elapsed-time-matched comparisons separately.

Save work at bounded checkpoints. Record an interrupted attempt with its reason and expose it in the run counts. Resume from a verified checkpoint with its RNG and split identity, or rerun the **whole paired block** under comparable conditions. Keep timing samples taken during contention in a labeled stratum. Retain correctness failures, OOMs and timeouts. A short pilot can establish feasibility. A promotion claim needs the card's frozen outcome, paired uncertainty interval and seed plan, including five seeds for X-03.

Store run receipts under `experiments/<study>/runs/<run-id>/`. Include the profile and effective limits, hardware and software versions, inputs, resource peaks, elapsed time, completion status, raw output identity, and the decision the evidence supports. Keep aggregate host-pressure readings sufficient for interpreting results. Email contents, browser sessions, work files, credentials and other harnesses' prompts are outside the research corpus.

## Roadmap correspondence

W-00 fixes ownership and falsifiers. W-01/W-02 prepare hardware and worlds. W-03/W-04 qualify a backend and freeze controls. W-05/W-07 cover separate model trials, ablations and retention. W-06/W-08 cover scoped evidence and simulated intent. W-09/W-10 review pairwise interfaces, replications and negative results. X-14 is a local research-methods pilot. Its results concern evidence retrieval and harness behavior. [Original roadmap and gates](../source/Post-AR%20Experiment%20Plan.md#8-dependency-aware-research-roadmap)
