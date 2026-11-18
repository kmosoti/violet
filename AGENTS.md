# Working on Violet

Use Jujutsu in the colocated checkout. Start with `jj status` and the [study ledger](workflow/ledger.json). Keep fixture, candidate and evidence changes identifiable; use a named study bookmark. Record the immutable Git commit ID and the input hashes in each receipt. The private remote is `kmosoti/violet`. Store new hidden keys, model weights and raw campaign data on local disk.

GPT-6.2 Astra at **xhigh** is principal investigator. Astra freezes hypotheses, comparison budgets and decisions. Assign GPT-6 Luna independent specification or development fixtures, GPT-6.2 Sol implementation and experiments, and GPT-6.1 Terra independent scoring and replay. Use each model's explicit selector and distinguish provider-based research assistance from the offline candidate being measured. [Team and handoff](workflow/README.md)

Write new research implementations in Rust 1.100.0, edition 2024. Compile and run through the bounded Fedora worker. Use the offline benchmark runner for scored candidates; mount only their allowed inputs. Stage public dependencies separately. Freeze candidate output before independent grading. GPU runs require a current-boot gate. [Workstation procedures](research/workstation.md) · [Local benchmarks](experiments/local-benchmarks/)

Keep the Drive snapshot reproducible. Record new evidence with scope and provenance, retain failures, update the ledger, rebuild the index and run `workflow/run-cpu -- python3 -B knowledge/build.py --check`. Report terminal research attempts through `workflow/report-run`. For a needed FabricO11y change, open a sanitized issue and an issue-numbered bookmark against its develop branch. [Reporting procedure](workflow/README.md#fabrico11y-reporting)
