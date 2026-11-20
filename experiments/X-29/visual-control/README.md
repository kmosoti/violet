# X-29 compact raw-pixel direct control

SmolVLM-256M-Instruct receives the official CoGenT PNG and the exact official
question with a fixed short-answer instruction. The native Idefics3 processor
decodes RGB, forms image patches and inserts image tokens; the candidate
generates at most twelve new tokens once, greedily. The candidate view
contains only the question, original image and an opaque case ID plus image
integrity digest. The answer key, source strata, metadata and label prior stay
outside the candidate namespace. The diagnostic output records the source PNG,
question and pixel-tensor hashes as well as text and image byte budgets.
[Official model revision](https://huggingface.co/HuggingFaceTB/SmolVLM-256M-Instruct/tree/d039ab0d4b9311b617e8ffec1d06c8464364aeb3)

The public qualification panel uses the first four valA and first four valB
development scenes reserved separately from confirmation. The first question
by official ID is selected for each image before scoring. Each case has one
original image, one question and one generation. Exact-match scoring trims
outer whitespace, case-folds, and removes at most one trailing period. The
answer must be in the official trainA answer vocabulary. The frozen comparator
prior predicts the unconditional mode from official trainA questions with a
lexical tie break. Outputs are frozen before grade; an invalid answer scores
zero. A launcher failure receives a terminal worker receipt before an
infrastructure retry. Measure separately startup and batch-one per-case wall
time, peak candidate RSS and worker cgroup peak.

Admission requires at least seven valid outputs, at least six correct, at
least three correct in each split, and more exact matches than the prior.
If those requirements hold, run two preselected public same-question pairs
with image changes requiring separate answers as an additional admission
check. Those intervention calls are reported separately. This qualification
includes public valB exposure and remains scoped to the stated panel. Any later
confirmation request belongs to the independent custodian, with source roots
and shared templates from development excluded as required by the frozen
protocol.

For the second gate, the public valA image range reserved by the independent
custodian is supplied to `stage_pairs.py`. The sealed selection sorts exact
question strings by functional program signature and then text, choosing the
lexically earliest available pair of image indices with different answers.
The second pair uses a distinct signature and different image indices. Each
candidate input keeps the exact source question in both members of the pair.
Case IDs, image digests and question files remain separate from key files.
Admission requires four exact predictions, two within each pair, and distinct
preprocessed pixel-tensor digests per pair. The four decisions form a separate
intervention result.
