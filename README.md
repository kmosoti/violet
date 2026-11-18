# Violet

Violet studies whether post-autoregressive models improve exact multi-step behavior on small, independently checkable tasks. It also tests how reliably a research harness can answer questions about its own evidence. On the shared Fedora workstation, Violet has an aggregate **2 GB VRAM** and **4 GB system RAM** budget and **no CPU quota**. CPU experiments can proceed while GPU enforcement is being qualified.

| Start here | What it answers |
| --- | --- |
| [Workflow and handoff](workflow/README.md) · [Task ledger](workflow/ledger.json) | Which decision comes next, who owns it, and how to resume from evidence |
| [Knowledge base](knowledge/README.md) | What the corpus supports, which claims were challenged, and how to query them |
| [Experiment plan](experiments/README.md) | How the 15 studies fit together and what results would advance them |
| [Workstation](research/workstation.md) | How to run a bounded job alongside daily work and stop it |
| [Research boundaries](research/README.md) | Ownership across Tesseract, CEGAR, FabricO11y, Nomos and Metron |
| [Drive snapshot](source/) | The original plan, graph exports, workbook and integrity manifest |

The finite-world audit replayed 4,672 traces across three new mechanisms. The synthetic qualification retrieval audit scored 24/24 in both arms. On Fedora kernel 7.3.4 and NVIDIA R620, X-00 passed the six CUDA allocation trials. Both X-01 backends passed numerical parity against the CPU reference. [Current decisions and evidence](workflow/ledger.json)
