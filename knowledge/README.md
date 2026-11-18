# Violet knowledge base

X-02 supplies the exact evaluator needed by 11 of the 14 imported studies through direct or transitive prerequisites. Its first pilot reproduced every transition across 156 short traces in one world family. X-14 used a different dataset, the frozen research index, to compare two ways of finding evidence. A strict scorer accepted 8/10 answers from typed traversal and 4/10 from BM25. The larger benchmark release, harness adaptation and GPU worker qualification remain open. [Latch-world scope](../experiments/X-02/README.md) · [Retrieval validation](../experiments/X-14/validation/protocol.md) · [GPU readback](../experiments/X-00/runs/20261118-policy-v1/limit.json)

**Open the index** in any SQLite client with FTS5. It includes the graph, claim assessments, complete experiment cards, source caveats, current study queue, and a dated evidence review. On this Fedora host, from the Violet directory, use `python3 -m sqlite3 knowledge/violet.sqlite3`. [SQLite database](violet.sqlite3)

## What the evidence supports

| Question | Current reading | Consequence for Violet |
| --- | --- | --- |
| What does training on execution traces show? | CWM uses interpreter trajectories with a dense decoder-only model. The source motivates execution supervision. Model factorization is a separate choice. | X-02 fixes the exact transitions. X-03 and X-04 compare architectures on common semantics. [CWM, S-P01](https://arxiv.org/abs/2510.02387) |
| What makes a useful world model? | A study on three continuous-control environments found that one-step fidelity and planning success can diverge. Action-conditioned video planning provides a different domain of evidence. | Use held-out multi-step goal success, replay of proposed actions, and a matched recurrent or tabular control. [S-P05](https://arxiv.org/abs/2610.19375) · [S-P11](https://arxiv.org/abs/2506.09985) |
| Which decoder earns more compute? | Iterative denoising supports constraint feedback. Discrete flow matching offers a different refinement schedule. Laptop advantage remains an empirical question. | Compare with a deterministic fixer and tiny AR decoder on functional pass and time to a valid edit. Defer the hybrid until its parts earn their place. [S-P06](https://arxiv.org/abs/2605.16829) · [S-P07](https://arxiv.org/abs/2407.15595) |
| How should evidence change behavior? | Proofs carry properties, assumptions, versions and bounds. Incremental views depend on which events arrived. Replay may help learning under a specific regime. | X-09 keeps proof, test, refutation and unknown distinct. X-10 injects known omissions. X-11 simulates host actions. X-08 requires retention and reversible revisions. [S-P08](https://arxiv.org/abs/2605.03822) · [S-P10](https://arxiv.org/abs/2203.16684) · [S-P04](https://arxiv.org/abs/2609.36952) |
| When would retrieval or harness adaptation earn its cost? | Typed paths can answer dependency questions exactly. Harness² refines execution guidance around a frozen model. Their interaction on Violet remains open. | Score answers and supporting records together. Compare each mechanism alone and together against equally budgeted controls. [X-14 research card](../experiments/X-14/README.md) |
| What can the workstation support today? | The v1 worker exposed the 3,999,997,952-byte RAM ceiling, zero swap and unlimited CPU bandwidth. The GPU namespace limit query returned `Not Supported`; actual allocation-time enforcement is unresolved. | Daily work starts on CPU. X-00 qualifies one specific worker configuration before X-01 compares backends. [CPU readback](../experiments/X-00/runs/20261118-policy-v1/worker.json) · [NVIDIA R615 documentation](https://docs.nvidia.com/deploy/mps/615/mpsv3-memory-partitioning.html) |

## How the data was reconciled

1. **Identify the snapshot.** Match byte counts and SHA-256 digests for all six payloads in the Drive manifest. Record the manifest's own digest alongside the working inputs in `files`. The combined JSON carries the full graph and detail tables.
2. **Cross-check representations.** The JSONL node and edge records and GraphML properties agree with the combined JSON by ID. All eight workbook data tabs agree cell by cell with their corresponding fields, after normalizing numeric display and blanks. The Overview counts match. The 414 detail rows across those tabs include 151 nodes, 179 edges, 16 claim assessments, 14 experiments, 11 work packages, eight hardware entries, ten decisions and 25 source records. These are related projections of one import.
3. **Resolve meaning before retrieval.** Edge endpoints and source IDs resolve. Source nodes use the field named `source_ids` to store their own URL. For other records, the field holds citation IDs. The `citations` table normalizes the latter. For all 16 claims, the node proposition, verdict, assessment and linked sources agree with the claim table. Use `claim_register` to read the verdict and assessment alongside the proposition under review. For example, C-002's proposition claims that better one-step error guarantees better planning. Its imported verdict is **contradicted**.
4. **Sequence the studies.** Prerequisites in both the experiment and work-package tables agree with the Markdown cards and directed graph. Both dependency graphs are acyclic. `prerequisites` gives one-hop study links. `prerequisite_closure` also includes indirect requirements. Neither view claims a prerequisite passed.
5. **Add current evidence with provenance.** The working layer adds X-14, dated source records and findings with explicit scope and limitations. It preserves earlier observations as dated records. The literature review includes the primary abstracts of S-P01 through S-P12. Imported repository descriptions retain their snapshot status. Cite a revision and inspect it before making current implementation claims. Of the 179 imported edges, 127 have no attached source ID. All 127 are labeled `proposed`. They can describe a design or prerequisite without establishing an empirical outcome. [Review records](review.json)

## Queries worth keeping

Run these in the SQLite prompt. IDs remain stable across the original plan, graph, workbook and database.

```sql
-- What can move forward, in which window, and what would settle it?
SELECT position, id, work_window, current_position, outcome, next_decision
FROM study_plan ORDER BY position;

-- What are the effective limits, and what evidence supports the current decision?
SELECT question, decision_gate, policy_revision, ram_bytes, vram_bytes, cpu_quota
FROM study_plan WHERE id='X-00';
SELECT path FROM study_evidence WHERE study='X-00' ORDER BY path;

-- Which studies does X-12 depend on, including through X-09?
SELECT prerequisite FROM prerequisite_closure
WHERE study = 'X-12' ORDER BY prerequisite;

-- What did we actually learn about the hard cap, and from where?
SELECT f.as_of, f.basis, f.statement, f.limitation, s.id, s.url
FROM finding_subjects a JOIN findings f ON f.id = a.finding_id
JOIN citations c ON c.record_id = f.id JOIN sources s ON s.id = c.source_id
WHERE a.subject_id = 'X-00' ORDER BY f.id, s.id;

-- Read the assessed claim, its disposition, and its citations together.
SELECT imported_verdict, assessment, source_ids, proposition_assessed
FROM claim_register WHERE id = 'C-002';

-- Full-text results include the evidence label and scope in their body.
SELECT id, kind, body FROM search
WHERE search MATCH 'worker AND supported' ORDER BY rank LIMIT 5;
```

The X-12 dependency query returns X-02 and X-09. For X-00, the sources distinguish NVIDIA's documented mechanism, the local readback failure, and the owner's sharing requirement. Use the original imported projection for X-14 retrieval comparisons and keep worked examples out of the held-out evaluation.

## Updating the index

Full-text findings carry their observation date, and imported graph entries identify the Drive snapshot. The active `study_plan` and study search records expose the current 2 GB VRAM and 4 GB RAM policy. SQL NULL in `cpu_quota` means unlimited CPU bandwidth. For the original Drive assumptions, including its 4,096 MiB proposal, query `experiments` and `hardware`. For current run evidence, join `study_evidence.path` to `files.path` to obtain the file hash.

The index combines the seven-file snapshot with the [task ledger](../workflow/ledger.json), [policy revision](../workflow/policy.json), dated [review records](review.json), [host observation](workstation.json), study cards and the current plan. Preserve the imported snapshot as a versioned unit. The review also pins the digest of the local host receipt. Add later observations with their date, source, scope, subject and limitation. Update the current decision when the evidence changes. The database is a derived artifact. From the project directory:

```sh
./workflow/run-cpu -- python3 -B knowledge/build.py
./workflow/run-cpu -- python3 -B knowledge/build.py --check
```

The rebuild uses the Python standard library and SQLite FTS5. It runs offline, checks the inputs and publishes the database by atomic replacement. The check rebuilds the expected index in memory, verifies the existing database read-only, and compares the relational content and representative search results. Primary-paper readings establish what those authors report. Violet-specific performance, GPU enforcement and promotion require local experiment receipts.
