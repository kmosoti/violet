# Violet experiment plan

The latest CPU audits expanded X-02 to 4,672 traces across three mechanisms and X-14 to a synthetic qualification test with 24/24 supported answers in each retrieval arm. Public capacity correlates with world partition, and the two exploratory model cases reached the accuracy ceiling with unequal realized costs. X-00 qualified the current Fedora boot at 1,792 MiB. Burn and Candle passed the X-01 CPU-reference comparison with CUDA 13.5. [Current results and gates](../workflow/ledger.json)

## Study sequence

The [ordered task ledger](../workflow/ledger.json) is the live queue. It carries the acceptance criterion and evidence for each of the 15 studies. The SQLite `study_plan` view exposes the same order together with the effective workstation policy. The 14 imported cards retain their original criteria and hardware assumptions in the `experiments` table. [Query guide](../knowledge/README.md)

- **Benchmark and research tooling.** X-02 develops the exact evaluator and family splits. X-14 independently compares retrieval on the imported corpus. Either can run on CPU while X-00 qualifies a GPU worker.
- **CPU research after corpus release.** X-09 distinguishes proved, tested, refuted and unknown properties. X-10 injects known telemetry loss and X-11 simulates incomplete observations. X-12 uses the scoped assurance fixtures from X-09 to compare simulated intent and admission.
- **Model comparisons.** X-00 precedes X-01 backend parity. X-03 compares JEPA with tabular and recurrent dynamics. X-04 compares masked editing with a deterministic fixer and tiny autoregressive control. Both require the qualified backend and released worlds.
- **Conditional follow-ups.** X-05 compares discrete flow with the X-04 decoder. X-06 and X-08 extend X-03 to candidate ranking and retention. X-07 requires both standalone model trials. X-13 tests one pairwise interface after its six constituent prerequisites pass.

## Next experiments

1. **X-02.** Separate public capacity from split identity before releasing the graded corpus. Maintain independent oracle and split checks across the intended conditions. [Family audit](X-02/families/README.md)
2. **X-14.** Retain the synthetic qualification and exploratory results. Use harder held-out cases and enforce the realized matching envelope for a confirmatory comparison. [Exploratory results](X-14/qualification/exploratory/README.md)
3. **X-00 and X-01.** The live allocation matrix and v2 parity pair passed on Fedora 7.3.4 with NVIDIA R620. Repeat qualification after a boot or relevant configuration change. X-03 and X-04 also require the full X-02 release. [Qualification protocol](X-00/README.md) · [Backend builds](X-01/README.md)

## Measurement on a shared machine

Freeze the workload, source revision, dataset and evaluator hashes, seeds, budget, primary endpoint, decision threshold and negative control before comparisons. Pair candidates on the same cases and seeds. Alternate execution order in small blocks within the same workstation profile. Record cold build time independently of warmed step time. Report compute-matched and elapsed-time-matched comparisons separately.

Save work at bounded checkpoints. Record an interrupted attempt with its reason and expose it in the run counts. Resume from a verified checkpoint with its RNG and split identity, or rerun the **whole paired block** under comparable conditions. Keep timing samples taken during contention in a labeled stratum. Retain correctness failures, OOMs and timeouts. A short pilot can establish feasibility. A promotion claim needs the card's frozen outcome, paired uncertainty interval and seed plan, including five seeds for X-03.

Store run receipts under `experiments/<study>/runs/<run-id>/`. Include the profile and effective limits, hardware and software versions, inputs, resource peaks, elapsed time, completion status, raw output identity, and the decision the evidence supports. Keep aggregate host-pressure readings sufficient for interpreting results. Email contents, browser sessions, work files, credentials and other harnesses' prompts are outside the research corpus.

## Roadmap correspondence

W-00 fixes ownership and falsifiers. W-01/W-02 prepare hardware and worlds. W-03/W-04 qualify a backend and freeze controls. W-05/W-07 cover separate model trials, ablations and retention. W-06/W-08 cover scoped evidence and simulated intent. W-09/W-10 review pairwise interfaces, replications and negative results. X-14 is a local research-methods pilot. Its results concern evidence retrieval and harness behavior. [Original roadmap and gates](../source/Post-AR%20Experiment%20Plan.md#8-dependency-aware-research-roadmap)
