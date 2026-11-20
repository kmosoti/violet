# Sequence projection replication on WikiText-2

The same GPT-2 and Mamba-130M checkpoints scored 16 distinct Wikipedia
article prefixes from the published WikiText-2 raw test split. Each article
contributed 256 bytes, for the same 4,096 UTF-8 bytes per model. The
[prospective protocol](protocol.md) fixed the following directional
threshold before scoring. The signed byte-weighted difference had to be
positive and at least 12 article deltas had to exceed 0.000001 bits/byte.
The comparison was sham minus zeroed for GPT-2 and zeroed minus sham
for Mamba. [Input manifest](inputs.json)

| Model | Baseline | Zeroed | Sham | Zeroed − sham | Oriented signs +/0/− | Directional rule |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| GPT-2 | 1.360708 | 1.380524 | 1.392654 | -0.012130 | 13/0/3 | Met |
| Mamba-130M | 1.306182 | 1.339908 | 1.336834 | +0.003074 | 9/0/7 | Missed |

Scores and differences are in bits per UTF-8 byte. The Rust readback
matched the original, sham, zeroed and restored matrix hashes against
the XSum study. Restoration reproduced all native scores exactly. The bounded workers took 10.41 seconds
for GPT-2 and 23.98 seconds for Mamba, including preparation
and all four model states. The report records separate forward wall and
process CPU time for each state.
[Per-article results, controls and costs](result.json)

These 256-byte Wikipedia prefixes test transfer to a different benchmark
source at a single short context length. The main XSum panel covered
256 to 1,536 bytes. Pretraining overlap is unknown. The transfer reports
its own descriptive decision and leaves the registered XSum contrasts
and their atlas-wide significance decisions unchanged.
[Main XSum study](../README.md) · [Replay](replay.md)

Raw source-only fixtures, predictions and worker receipts are under
`/data/violet/public-models/capability-atlas-01/sequence/transfer`.
