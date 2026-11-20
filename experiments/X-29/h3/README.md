# H3 correction and restart qualification

This prototype processes scoped, dated bindings and turns them into action proposals in a small controlled environment. It tests a supplied fact interface. The fact projector, source authentication and open-text reasoning are separate experimental questions. [H3 design](../../reasoning-expedition/planning-and-memory.md)

## Candidate protocol

Run the Rust binary with one arm argument `flat-off`, `flat-on`, `structured-off`, `structured-on`, `timestamp`, or `guarded-timestamp`. The process reads and emits one JSON object per line on standard input and output. The flat representation retains canonical event strings in order and scans them on lookup. The structured representation indexes events by entity and relation. Both eligible histories choose the greatest effective time up to the query's requested time, then observed time, then event ID. The timestamp control derives this result from an ordered flat history and does not interpret the supersession link. All arms reject conflicting event IDs and accept exact duplicate replays without mutation.

| Operation | Request fields | Reply |
| --- | --- | --- |
| Observe | `op: "observe"`, `event: {id, observed, effective, source, entity, relation, object, supersedes?}`. Times are unsigned integers. | `{status: "applied" | "duplicate" | "rejected", reason?}` |
| Query | `op: "query"`, `query: {entity, relation, at}`, optional `action: {verb, noun?, relation?}` and `evidence: [events]`. | `{status: "ok", value, evidence_ids, action}`. Absent bindings return null. A proposed action has `{verb, target, argument, secondary?}`. Omitted noun defaults to the queried entity. An optional second lookup follows the requested relation from the first selected object. |
| Save | `op: "snapshot"` | `{status: "ok", state}` |
| Load | `op: "restore"`, the opaque `state` returned on save | `{status: "restored" | "rejected", reason?}` |

Symbol-on validates a correction's supersession link before updating state. The predecessor must already exist, the source, entity and relation must match, observed time must increase, and effective time must not move backward. The guarded timestamp control applies the same admission predicates to its flat journal and independently selects by timestamp. Its comparison tests whether admission alone accounts for selective correction. The source string is an authoritative fixture identifier supplied by the environment. A deployment needs a separately authenticated transport. The ordinary model request, answer, serialized state and optional evidence-clamp caps are 32 KiB, 8 KiB, 32 KiB and 4 KiB respectively. Save/load are harness control messages. A clamp replays the supplied evidence in a scratch store and leaves the durable store intact.

Restart reopens the pinned candidate in a new process with only the serialized store plus the tested replay requests. The mechanism fixtures check current and historical beliefs, unchanged bindings, exact restart, duplicate correction replay, and selective sham followed by authentic rescue. The environment grades the chosen action separately.

## Replay

Use the study's pinned source revision and answer-free JSONL fixture. Build in the bounded CPU worker while holding the study queue lock, then run the candidate with the supplied fixture in Bubblewrap. Keep the predictions and scorer inputs in separate directories.

```bash
flock "$queue_lock" workflow/run-cpu --receipt "$archive/build.worker.json" -- \
  env CARGO_TARGET_DIR="$archive/target" cargo +1.100.0 build --locked --offline \
  --release --manifest-path experiments/X-29/h3/Cargo.toml --bin violet-h3-memory

flock "$queue_lock" workflow/run-cpu --receipt "$archive/probe.worker.json" -- \
  python3 -B experiments/X-29/h3/probe.py "$candidate_revision" \
  "$archive/target/release/violet-h3-memory" "$public_fixture" "$archive/probe"
```

The initial candidate source is `8c8e7f1e71a0e40bbc144accb75876f5cf848bff`. A two-case developer smoke exercised the five original arms. All ten serialized state digests survived restart and duplicate replay. All arms returned the historically valid value and the corrected current action in the main case. Both off arms and the unguarded timestamp journal admitted the cross-entity correction, changing the unrelated binding. Both guarded operator arms rejected it. That pattern tests correction admission. A timestamp journal equipped with the same predicates is the control for any additional benefit from representation or execution. The later guard comparison source is `e2a03e73b552c0d2d4b39423c6030d06aa4e3c50`. [Developer smoke canonical report](#developer-smoke-receipt)

The guarded timestamp journal matched structured/on on both developer cases. Both rejected the wrong-entity event, preserved the unrelated binding, selected the authentic corrected action, and preserved their historical read and serialized state across a fresh-process restart. The stored states were 720 bytes for the guarded flat journal and 663 bytes for structured/on on this fixture. This shows a result for the admission predicate and leaves broader representation benefits open. The guarded prediction digest is `4a2c3f05fabe7f241577d2dcb126a1d3cc9aa9140b69645ed16fd6e3fda6811b`. Its FabricO11y canonical row is 1049, report `7f8ad938-ea31-5ad1-baeb-e270076ee399`.

The independently authored public development cohort uses fixture commit `a4ce5cd624bc383bf7c4b977e76aa1a4e24d2f94`. Its case and root-map SHA-256 digests are `2a0b9f0b37d58f7c42ce03e8e375d444f4646700b42082a964dacdd17bf6ab6b` and `bad2a7ee5f718b8c112a5731282b3cc9a1234f70e856a3d4bafbe91cbce3c6f7`. Ten cases represent nine roots because the misbinding and unrelated-target readings share a history.

## Native development interfaces

The ScienceWorld policy receives the published goal plus its latest observation and previous action. It chooses a small set of text-grounded commands and retains a short list of attempted actions. The direct control uses the same parser and action ranking without the attempted-action list. The initial look-only floor requests a fresh observation. Each policy uses the same allowed observation interface. These are development controls for connecting a controller to a native environment. They do not qualify the published H3 comparison.

The LongMemEval references consume the selected histories through all chronological pages, keeping the newest complete records within 32 KiB. After the last page they serialize state, exit, restart from those bytes, then receive the question. The recent and lexical policies return a short literal excerpt or express uncertainty. Both formats unpack into the same journal. Flat and structured wire comparisons therefore check ingestion equivalence. LongMemEval correctness requires an independently blinded rubric assessment. [Native H3 design](../../reasoning-expedition/planning-and-memory.md)

### Developer smoke receipt

The candidate binary SHA-256 is `823af0b508b57fb63e732a10d0fc3535577c6b51217523c625c35b0d8d568b1c`. The public input and output SHA-256 digests are `b407c7c1f47de55d43b366ad492b3031bf799c3129ac7fa064765462a4524333` and `bc5979f94521e29d8f3decbaed9a2a6c0cc2001a62dee05a4a61428b3fb16216`. The terminal worker processed ten trajectories in 0.264 seconds with a 23,609,344-byte peak. The FabricO11y readback is canonical row 1048, report `4232205c-4f64-50d2-b28a-e96e262908eb`, run label `x29-h3-developer-smoke`.
