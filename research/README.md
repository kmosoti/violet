# Research boundaries and decision records

## Ownership

| Area | Owns | Shares with other studies |
| --- | --- | --- |
| Hardware qualification | Worker isolation, hard-cap enforcement, backend parity, and resource accounting | Qualification evidence tied to a device, driver, CUDA environment, and worker configuration |
| Transition-world benchmark | Exact semantics, generator, observation projection, and split assignment | Versioned task and observation artifacts for candidates, and replay evidence for evaluators |
| Tesseract | Model training, inference, replay, and representation revisions | Candidate outputs and results against frozen evaluators |
| CEGAR | Property checks, counterexamples, and assurance scope | Scoped outcomes distinguishing `Proved`, `Refuted`, `Tested`, and `Unknown` |
| FabricO11y | Collection bounds, corrections, and scoped completeness | Evidence with provenance and explicit gaps |
| Nomos | Simulated convergence under partial observations | Simulation traces and outcomes, with indeterminate cases recorded separately |
| Metron | Typed intent, bounded plans, and simulated admission | Proposed intents, provenance, and admission outcomes |

Track interfaces are versioned research artifacts. Keep each track’s internal design with its experiments. Put a method here once two studies need the same definition or evaluation rule. The evaluator owns hidden simulator truth. Candidate models receive their declared observations and submit proposals for independent scoring. Evidence and model output carry no execution authority. Cross-track integrations use simulated or read-only boundaries as specified in the [source plan](../source/Post-AR%20Experiment%20Plan.md#6-project-specific-research-boundaries-and-contracts).

## Evidence and decisions

- Cite the source ID and its scope for each externally reported finding. Record local measurements with the run ID and exact inputs. Keep hypotheses and unresolved interpretations explicit.
- Link design decisions to the experiment IDs and evidence that bear on them. Record the selected approach, a credible alternative, and the observation that would reopen the decision.
- Keep negative and inconclusive results with the study that produced them. A change to an acceptance criterion or evaluator gets a new protocol revision.
- Match workload, evaluator, and budget before comparing treatments. Report matched-parameter and matched-compute results separately. Include per-seed outcomes, uncertainty, and failed attempts when making a comparative claim.

## Open decisions

| Decision | Status | Evidence needed |
| --- | --- | --- |
| Shared-host operation | Daytime CPU and host-RAM limits read back in a transient worker | Confirm foreground responsiveness under representative co-use before increasing the proposed budgets |
| Hard GPU enforcement | User-service namespace readback returned `Not Supported` | X-00 demonstrates an enforceable 4,096 MiB limit for the actual worker |
| Training backend | Burn/CubeCL and Candle remain candidates | X-01 records CPU parity and resource behavior under the qualified limit |
| Benchmark readiness | Initial world and split protocol in design | X-02 demonstrates exact replay and split disjointness on the frozen audit corpus |
| Model architecture | JEPA and masked editing remain independent candidates | X-03 and X-04 establish their results before X-07 evaluates a hybrid |
| Harness refinement and symbolic retrieval | X-14 is qualified for a bounded pilot | Independent questions, matched-budget ablations and supported answers determine which method to retain |

The [knowledge base](../knowledge/README.md) links each reviewed finding to its source and scope. The [active plan](../experiments/README.md) applies those findings to the shared workstation.
