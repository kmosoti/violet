# X-30 architecture decisions

```text
Source window
  ↓
Module reports and timecoded observations
  ↓
Proposed claims with evidence
  ↓ independent review
Accepted fact, conflict, or unknown
  ↓
Evidence-bound view for a specialist
```

The journal is the canonical record. Rust reduces that record to a bounded view for a particular query and time. It distinguishes the time a claim concerns from the time its supporting review became available. A corrected view of an earlier scene can coexist with an exact replay of what Violet knew then. The SQLite host commits content digests and source-window membership with the journal. The Rust projection command exports graph, causal, text, code, or SVG inputs with provenance. A projection can abstain if information is incomplete or the output budget is exhausted.

## Memory and corrections

Retain the guarded journal scan as the incumbent for this workload. It and the typed index each matched all 32 correction pairs across eight fixture templates, including provenance, rejection, and fresh-process replay. The historical X-29 adapter answered 24/32 after correction under its own chronology and conflict contract. The two matched arms share validation and review semantics. This workload supplied no index accuracy or latency advantage. [Independent state result](state/result.md)

The final SQLite host proof, `state-host-proof-02`, covers exact retries, atomic window admission, missing event and window entries, and edited source objects. It rebuilt the identical read after restoring a missing window record.
