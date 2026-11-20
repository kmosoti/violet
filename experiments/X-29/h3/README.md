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
