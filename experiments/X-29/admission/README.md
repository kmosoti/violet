# X-29 admission and public H3 development fixture

This directory owns public development inputs and the local hosted-call admission harness. It does not contain a candidate implementation, confirmation examples, hidden labels, or benchmark results. The H3 fixture tests mechanism classes only; it is not a held-out-family result. Private answer keys and raw hosted responses belong under `/data/violet/x29-runs/admission/`.

## Public H3 fixture

`public-h3-dev/cases.jsonl` contains declarative rows in this exact shape:

```json
{"id":"case-id","events":[{"id":"event-id","observed":1,"effective":1,"source":"source-id","entity":"entity-id","relation":"relation-id","object":"object-id"}],"query":{"entity":"entity-id","relation":"relation-id","at":1}}
```

Optional `supersedes` is a predecessor event ID. Optional input `action` has the source-adapter form `{verb,noun?,relation?}`. The candidate output action is `{verb,target,argument,secondary?}`. The reference semantics are supplied by the X-29 H3 protocol and Sol’s frozen adapter: current lookup selects the maximum `(effective, observed, event_id)` among records whose `effective <= query.at` and whose entity/relation match. A valid correction in the symbol-on path names an existing predecessor with the same source/entity/relation, later observation, and nondecreasing effective time. Invalid correction records are no-ops. Flat/off and timestamped lookup retain otherwise valid events without interpreting `supersedes`; all arms reject reuse of an event ID with conflicting fields. Exact duplicate replay is idempotent.

The fixture includes a baseline, exact-ID replay, valid correction, stale lower-effective reassertion, misbound and wrong-source correction attempts, an unrelated-target check, event-ID conflict, a two-relation action lookup, and a deterministic competing-choice tie. `roots.tsv` groups the two questions over the same misbinding history; they are one development root and must not be counted as independent evidence. All fixture cases are public, artificial, and development-only.

## Hosted admission boundary

Use Codex CLI 0.167.1 through the authenticated ChatGPT sign-in route, with `gpt-6-luna`, reasoning effort `low`, one fresh ephemeral session per call, and a newly created empty working directory. Pass no `OPENAI_API_KEY`, API key, or paid API endpoint. Before inference, verify `codex login status` reports ChatGPT authentication and that the child environment has no API-key variable; failure means admission is unavailable. Record a redacted provider/model report, CLI version, request configuration, exact input digest, response usage and status. Do not copy authentication state into the repo or run archive.

The CLI itself does not expose a hard final-token cap. Enforce the registered submitted-answer byte limit after receipt and score overlength responses as invalid. Disable shell, browser, computer-use and app/MCP features where supported by the pinned CLI; run in read-only mode in the empty directory; inspect every JSON event. Any tool invocation, extra context, filesystem request, unexpected MCP, image omission, provider mismatch, or inability to verify the exact model/effort invalidates that attempt and leaves the relevant admission dimension pending. Do not repair or retry it. The image admission call uses a synthetic fixture image with no external content. The interactive admission check is a tiny three-step synthetic action loop where the offline controller reveals one new observation per fresh model call; it does not use real task state.

These calls consume the signed-in ChatGPT plan quota. The harness must not fall back to API-key billing, increase spend, or automatically retry. A rejected or indeterminate attempt is journaled and its planned call reservation is retained. A quota response stops the block; resume only after the same subscription window is available, using only previously unattempted call IDs and preserving completed paired rows. The source/candidate comparison remains blocked until the PI freezes the panel, budget, and independent key custody.
