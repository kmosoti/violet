# Working on Violet

Resume from the first eligible study in the [ledger](workflow/ledger.json). The [workflow](workflow/README.md) names the acceptance criteria, evidence format and handoff responsibilities. GPT-6.2 Sol coordinates implementation, GPT-6 Luna derives independent fixtures, and GPT-6.1 Terra verifies the pinned revision.

Run local research and compilation through `workflow/run-cpu` on Fedora. The [active policy](workflow/policy.json) applies across the entire worker. Use `workflow/qualify-gpu` for the X-00 allocation matrix and X-01 trials. GPU trials require a current-boot gate. Follow the approved signed Fedora maintenance procedure when host activation is needed. [Workstation procedures](research/workstation.md)

Keep the Drive snapshot in `source/` reproducible. Add new findings with provenance under `knowledge/` and store measured evidence under the study's `runs/` directory. Freeze evaluation inputs before a comparison and keep candidate retrieval inputs separate from grading material. At handoff, update the ledger, rebuild the index and run `workflow/run-cpu -- python3 -B knowledge/build.py --check`.

Report terminal research attempts through `workflow/report-run`. Use human-readable study names and preserve the raw evidence in Violet. For a FabricO11y change, file a sanitized issue and open an issue-numbered local branch from FabricO11y's `develop`. Follow the [reporting and maintenance workflow](workflow/README.md#fabrico11y-reporting).
