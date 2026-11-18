# Violet experiment plan

**The first CPU pilots have been reproduced.** X-02 verified a one-family latch oracle. X-14 compared typed traversal and text retrieval on fresh structured questions after the first question set overlapped published worked examples. The next CPU studies need a wider benchmark and evidence for positive as well as missing qualifications. Both can be prepared while GPU qualification is open. [Latch results](X-02/README.md) · [Retrieval results](X-14/README.md) · [Independent replay](X-02/terra/reproduction.md)

**GPU qualification is open.** On 18 November 2026, the policy-v1 worker on this Fedora workstation received CPU and host-RAM controls, but its NVIDIA namespace query returned `Not Supported`. The actual worker has yet to demonstrate a hard 2,000,000,000-byte aggregate VRAM ceiling. Reserve X-00 allocation testing for a quiet window with a credible enforcement mechanism. The next GPU experiment after a pass is backend numerical parity. [Worker observations](X-00/runs/20261118-policy-v1/limit.json) · [Workstation limits and stop procedure](../research/workstation.md)

## Study sequence

The [ordered task ledger](../workflow/ledger.json) is the live queue. It carries the acceptance criterion and evidence for each of the 15 studies. The SQLite `study_plan` view exposes the same order together with the effective workstation policy. The 14 imported cards retain their original criteria and hardware assumptions in the `experiments` table. [Query guide](../knowledge/README.md)

- **Benchmark and research tooling.** X-02 develops the exact evaluator and family splits. X-14 independently compares retrieval on the imported corpus. Either can run on CPU while X-00 qualifies a GPU worker.
- **CPU research after corpus release.** X-09 distinguishes proved, tested, refuted and unknown properties. X-10 injects known telemetry loss and X-11 simulates incomplete observations. X-12 uses the scoped assurance fixtures from X-09 to compare simulated intent and admission.
- **Model comparisons.** X-00 precedes X-01 backend parity. X-03 compares JEPA with tabular and recurrent dynamics. X-04 compares masked editing with a deterministic fixer and tiny autoregressive control. Both require the qualified backend and released worlds.
- **Conditional follow-ups.** X-05 compares discrete flow with the X-04 decoder. X-06 and X-08 extend X-03 to candidate ranking and retention. X-07 requires both standalone model trials. X-13 tests one pairwise interface after its six constituent prerequisites pass.

## Next experiments

1. **X-02.** Freeze the next world families and their semantic equivalence rule before generating the graded corpus. Reserve entire families together with their equivalent encodings. Audit each intended condition separately, including novel objects, compositional variation, longer horizons and changed dynamics. The latch pilot can already check the evaluator interface. A full release requires independent oracle and split checks across those new conditions.
2. **X-14.** Build a new question family around known pass, fail and missing receipts. Test whether the system can support the conclusion it gives in each case. Separate natural-language interpretation from retrieval quality. Before frozen-model trials, preregister the worthwhile improvement and total inference budget for the fixed/adaptive × text/graph comparison. Preserve the fresh validation set as a finished measurement. [Validation protocol](X-14/validation/protocol.md)
3. **X-00.** The read-only preflight has run under the current policy. A concrete worker-level limit, scoped accounting, quiet window and bounded allocation trial are still required for GPU admission. On a pass, compare the same small forward, gradient and optimizer operations under Burn/CubeCL and Candle in X-01. [Qualification protocol](X-00/README.md)

## Measurement on a shared machine

Freeze the workload, source revision, dataset and evaluator hashes, seeds, budget, primary endpoint, decision threshold and negative control before comparisons. Pair candidates on the same cases and seeds. Alternate execution order in small blocks within the same workstation profile. Record cold build time independently of warmed step time. Report compute-matched and elapsed-time-matched comparisons separately.

Save work at bounded checkpoints. Record an interrupted attempt with its reason and expose it in the run counts. Resume from a verified checkpoint with its RNG and split identity, or rerun the **whole paired block** under comparable conditions. Keep timing samples taken during contention in a labeled stratum. Retain correctness failures, OOMs and timeouts. A short pilot can establish feasibility. A promotion claim needs the card's frozen outcome, paired uncertainty interval and seed plan, including five seeds for X-03.

Store run receipts under `experiments/<study>/runs/<run-id>/`. Include the profile and effective limits, hardware and software versions, inputs, resource peaks, elapsed time, completion status, raw output identity, and the decision the evidence supports. Keep aggregate host-pressure readings sufficient for interpreting results. Email contents, browser sessions, work files, credentials and other harnesses' prompts are outside the research corpus.

## Roadmap correspondence

W-00 fixes ownership and falsifiers. W-01/W-02 prepare hardware and worlds. W-03/W-04 qualify a backend and freeze controls. W-05/W-07 cover separate model trials, ablations and retention. W-06/W-08 cover scoped evidence and simulated intent. W-09/W-10 review pairwise interfaces, replications and negative results. X-14 is a local research-methods pilot. Its results concern evidence retrieval and harness behavior. [Original roadmap and gates](../source/Post-AR%20Experiment%20Plan.md#8-dependency-aware-research-roadmap)
