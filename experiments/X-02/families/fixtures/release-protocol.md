# Transition-world benchmark release

The release uses the reservoir, escrow, and rotor rules in [the world specification](worlds.json), with public capacities 3, 5, and 7 in every partition. The original structural audit remains a separate corpus. The frozen reference and its six worked boundary traces are in [the independent derivation](luna-response.json).

| Partition | Condition |
| --- | --- |
| Train, validation, matched holdout | Same mechanism, capacity, regular rule, standard object spelling, and two-action templates `aa ab ba bb cc`. Match the count of normalized public groups exactly for every mechanism, capacity, and action template. Validation is open for tuning. The matched holdout is reserved for evaluation. |
| New combinations | Two-action templates `ac bc ca cb`, made from the same available primitives. |
| Unseen objects | Novel object spellings and a disjoint set of normalized public groups from the standard templates. |
| Longer sequences | Eight-action templates `abccabaa caabcbab bcaacabb`. |
| Changed rules | Standard templates under the changed rule with a visible difference from the regular rule using the same capacity, initial state, and actions. |

The letters `a`, `b`, and `c` index each mechanism's declared action alphabet. Use every legal hidden state when generating regular traces. A normalized public group is the SHA-256 of the compact UTF-8 JSON array `[mechanism, capacity, canonical_actions, visible_observations]` without a trailing newline. Normalizing collapses action and object aliases, and groups any hidden starts that generate the same public trace. Canonical actions remain part of the task. Assign each group to at most one partition.

Select up to three distinct changed-rule witness groups per mechanism and capacity, preferring groups absent from all regular standard, composition, and longer programs. Within each preference order, rank by SHA-256 of the literal prefix `violet-transition-release-v1:` followed by the group digest in lowercase hex. For regular standard templates, remove those witness groups, reserve the first ranked group in each mechanism/capacity/template stratum for unseen objects, then select an equal count for train, validation, and matched holdout in that order. Each gets one third of the remaining groups rounded down. Leave unused groups unassigned. Publish the stratum counts and unused count. The matching claim covers these predeclared strata. Public histories differ by construction. Assign all remaining new combinations and longer sequences to their own partitions. Export two object spellings crossed with two action spelling sets for each selected group.

The candidate JSON Lines files contain only mechanism, limit, object, actions, and visible observations. They are complete public traces intended for training or evaluator construction. When scoring a prediction, the evaluator gives the model only the available prefix and declared task inputs. It keeps unseen suffixes, hidden states, partition metadata, group identities, and expected outcomes outside the model inputs. File names are `train.jsonl`, `validation.jsonl`, `iid.jsonl` for the matched holdout, and one file for each named challenge. The evaluator file stores the row's partition, family (mechanism, limit, and rule variant), group, canonical actions, full state replay, and public payload.

Compare every legal one-step transition at the three capacities against the frozen independent reference. Independently replay every exported row and audit normalized group disjointness, capacity and template balance, candidate schema, and per-condition witnesses. Generate into two fresh directories and compare the complete outputs byte for byte. Record the audit and content hashes with the worker receipt.
