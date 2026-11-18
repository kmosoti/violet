# X-02 · Exact transition worlds

**Status:** Protocol design. The grammar, generator, and audit corpus are open.

The question is whether small, exact transition worlds can yield reproducible, nonleaky traces with graded difficulty. Freeze the action alphabet, transition semantics, generator revision, seeds, difficulty rules, and split identity before candidate training.

- Start with hand-authored cases whose expected transitions can be checked independently. Cover conditional actions, ordered effects, and at least one case where identical visible observations conceal different underlying states.
- Define the candidate observation separately from evaluator-only truth. Audit candidate-visible artifacts for fields or encodings that disclose hidden state or held-out membership.
- Specify the grouping key that prevents equivalent worlds from straddling splits, then test disjointness on the frozen audit corpus. Record IID, compositional, novel-object, long-horizon, and shifted-environment splits as distinct evaluation conditions.
- Require exact deterministic replay and split uniqueness throughout the frozen audit corpus. Report coverage and any replay or leakage failure before dependent studies use the data.

See the [source evaluation discipline and experiment cards](../../source/Post-AR%20Experiment%20Plan.md#5-data-generating-process-and-evaluation-discipline).

## First increment on Fedora

Use the daily CPU profile for the hand-derived fixtures, deterministic replay and split audit. Keep hidden-state annotations with the evaluator. Freeze the equivalence key before split assignment and test both exact duplicates and semantically equivalent traces. The first receipt should name the grammar revision, fixture and split hashes, replay failures, leakage findings, and the conditions under which dependent studies may use the corpus. [Shared-workstation plan](../../research/workstation.md)
