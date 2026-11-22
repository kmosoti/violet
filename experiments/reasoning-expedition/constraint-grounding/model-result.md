# Native rules and model review of Unicode boundaries

Qwen2.5-1.5B-Instruct returned no executable rule expressions in
14 open-response requests. This exposed a failure at the boundary
between the language model and the native evaluator. A second screen
gave the same checkpoint a typed choice of executable patterns.
The two screens have different response and search constraints.
[Protocol](model-protocol.md) · [Qualified Unicode reference](result.md)

## Open-response screen

All 14 model drafts began with explanatory prose. Twelve reached
the 64-token cap. The native syntax gate held all 14 drafts before
they could affect a boundary. The two review routes returned 34
responses across the native drafts and seeded controls. Twenty-nine
reached the cap. One response fit the declared schema. It requested
a profile on the stale-rule control, which specified the extended
profile. The reviewers produced zero independently supported
catches, and both held the equivalent control due to invalid output.
The intended natural-error comparison had zero executable drafts.

The direct native comparison accepted the equivalent rewrite, found
the stale rule wrong at ten release offsets, and held the deliberately
underspecified profile. Its baseline matched the registry's literal
labels on all 1,351 interior offsets. The six-core FP32 workers took
227.87 seconds for the first translations and 551.10 seconds for
review. These are end-to-end worker measurements for the frozen
request and output budgets.
