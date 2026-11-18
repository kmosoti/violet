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
| Shared-host operation | One low-priority worker, 4 GB aggregate host RAM, zero swap and unlimited CPU bandwidth | Record actual controls with each run and yield to foreground work |
| Hard GPU enforcement | R615 admission refused before CUDA. R620 activation is pending. | X-00 demonstrates an enforceable 2 GB aggregate ceiling for the actual worker and its attributable overhead |
| Training backend | Both v2 CUDA 13.5 builds linked under the CPU policy | X-01 records GPU parity against the CPU reference and resource behavior under the qualified limit |
| Benchmark readiness | Three new mechanisms replayed 4,672 traces, public capacities correlate with splits | X-02 separates partition identity from capacity before the graded release |
| Model architecture | JEPA and masked editing remain independent candidates | X-03 and X-04 establish their results before X-07 evaluates a hybrid |
| Harness refinement and symbolic retrieval | Synthetic qualification scored 24/24 in both arms. Exploratory adaptation reached 2/2 in all arms with unequal realized cost. | Independent questions, matched-budget ablations and supported answers determine which method to retain |

The [knowledge base](../knowledge/README.md) links each reviewed finding to its source and scope. The [active plan](../experiments/README.md) applies those findings to the shared workstation.
