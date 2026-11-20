# Structured capability evidence

The structured panel links released CRAM, EBR, TRM and HRM weights to native
energy calculations, descent gradients and recurrent activations. Each link
resolves to a stored tensor with a byte digest, a named execution site and a
controlled runtime edit. The [protocol](protocol.md) specifies the task,
intervention, observation depths and acceptance checks. The
[fixture lock](fixture-lock.json) identifies the public cases, inputs and keys.

[Results](result.json) joins the frozen predictions and compact measurements
to the checkpoint revision and weight atlas. [Claims](claims.json) provides
the module and stored tensor names for lookup. Case-level prediction and
stage traces stay in the local archive referenced by the results.

## Replay

Use the corresponding immutable candidate revision from the results. A fresh
attempt stem keeps previous evidence available.

```bash
survey=/data/violet/public-models/module-survey-01
archive=/data/violet/public-models/capability-atlas-01/structured
key=cram/sudoku
attempt=cram-sudoku-replay-01
flock "$survey/cpu.lock" workflow/run-cpu --physical-cores 1 \
  --receipt "$archive/$attempt.worker.json" -- \
  /usr/bin/python3 -B experiments/capability-atlas/structured/launch.py \
  "$key" "$archive/fixture-01" "$archive/$attempt"
```

Repeat with a distinct stem and its design key for each checkpoint. A checkout
containing the grading source can aggregate any completed subset by listing
the corresponding stems. The analyzer records pending checkpoints and preserves
failure receipts supplied alongside completed attempts.

```bash
flock "$survey/cpu.lock" workflow/run-cpu --physical-cores 1 \
  --receipt "$archive/grade-replay-01.worker.json" -- \
  /usr/bin/python3 -B experiments/capability-atlas/structured/analyze.py \
  "$archive" "$archive/grade-replay-01" "$attempt"
```
