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

The first CPU pilots have been independently replayed. X-02 reproduced all 408 transitions in a single latch-world family. X-14 produced 8/10 answers with sufficient evidence using typed traversal and 4/10 using BM25 on ten fresh structured queries. The next work is to expand the world families and test qualification questions against both positive and missing evidence. GPU backend comparison awaits X-00. [X-02 results](experiments/X-02/README.md) · [X-14 results](experiments/X-14/README.md) · [GPU qualification](experiments/X-00/README.md)
