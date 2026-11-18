# Working on Violet

Resume from the first eligible study in the [ledger](workflow/ledger.json). The [workflow](workflow/README.md) names the acceptance criteria, evidence format and handoff responsibilities. GPT-6.2 Sol coordinates implementation, GPT-6 Luna derives independent fixtures, and GPT-6.1 Terra verifies the pinned revision.

Run local research and compilation through `workflow/run-cpu` on Fedora. The [active policy](workflow/policy.json) applies across the entire worker. GPU trials require the X-00 evidence gate.

Keep the Drive snapshot in `source/` reproducible. Add new findings with provenance under `knowledge/` and store measured evidence under the study's `runs/` directory. Freeze evaluation inputs before a comparison and keep candidate retrieval inputs separate from grading material. At handoff, update the ledger, rebuild the index and run `workflow/run-cpu -- python3 -B knowledge/build.py --check`.
