# Review one translated rule against the source

This development screen measures a requirement-interpretation failure
before solver execution. The same Qwen2.5-1.5B-Instruct checkpoint
produces an initial reading and two extra review opportunities.
Its output is a bounded rule expression and a few expected break bits.
The native Rust evaluator does all executable matching and uses
the current Unicode rules for the surrounding context.
[Qualified reference and benchmark](result.md)

## Freeze the inputs

Use the SHA-bound Unicode 18 suite and independently projected
property signatures. All 1,351 distinct interior offsets score
every well-formed rule replacement. The model never receives the
published answers, winning-rule tags, original scalars or row numbers.
Each of the 14 model jobs targets one published rule and inherits
the rest of the verified Unicode rules. A job sees an unlabeled
shortlist of eight offsets from the release. There are two
independently selected anchors for each rule, with 28 distinct
source sequences across the anchors. Mixed controls on each shortlist
test what happens when a translated rule reaches beyond its scope.
The same eight labeled-position aliases and source description
reach both reviewers. They submit at most four point labels without
oracle feedback. The evaluator grades all release offsets after sealing.

This screen uses one native release as development evidence.
The exact release was previously used to verify the reference.
Published benchmark contamination is possible. Distinct input
strings can have the same property signatures. Report results by
replaced rule and retain underlying error counts. An eventual held
test needs a separate disjoint input set and frozen implementation.

## Compare four decisions

- Single lowering runs the shared syntax and execution gate.
- Self-review sees the frozen draft alongside the source and predicts
  expected final break bits at its chosen offsets.
- Independent review sees the same source and shortlist and predicts
  expected final break bits without seeing the draft.
- The native direct reference checks the same rule against all 1,351
  release offsets using the published rules. This comparator can use
  the complete formal authority, which sets the engineering threshold
  when such an authority exists.

Both model reviews use the same response schema and decision logic.
A valid predicted bit that disagrees with the candidate holds the
commitment. Only independent scoring can establish that a held
proposal had an error at an offset and the proposed correction was
true. Record unparseable compiler output and reviewer output as
typed holds, with their denominator. No model repairs or repeated
attempts are allowed in this screen.

The pinned Qwen release uses greedy FP32 generation, up to 1,536 input
tokens and up to 64 generated tokens per request. Run in batches of up
to four in the existing offline CPU sandbox. Reverse arm order on
alternating cases so that each matched pair shares a common worker
and prompt budget. Use Rust 1.100.0 for the isolated finite evaluator.
The full worker timing includes model setup and prompt handling.

## Seeded controls and decision

Use three separate controls, excluded from the native counts. An
equivalent rephrasing of a rule should commit. A known stale Indic rule
should receive a valid distinguishing witness. Its dedicated shortlist
contains two independently located discriminating offsets. A requirement
that explicitly leaves the Unicode profile open should hold for the
profile decision. The native comparator resolves explicit scope
and checks final bits, while publication of the official oracle
comes later during independent grading.

The independent arm advances only with at least two fewer wrong
commits and at least two more independently supported catches than
self-review, at most one additional hold of a correct rule, and
successful control handling. Supported catches require a label
that agrees with the authority and differs from the draft at the
same offset. This guards against a spurious improvement from format
failures and blanket holds. Completion caps, missing outputs and
parse failures remain in the denominator.
