# Programming a Rust operator preference in Qwen

Violet X-25 asks whether a direct change to a small public language model can improve a specific coding decision. A complete Rust example has one operator hidden. The model sees the surrounding code and chooses between `+` and `-`, or between `==` and `!=`. The independent grader fills in its choice and checks the program against the upstream tests. The exact input construction, two control models and promotion threshold are recorded in the [frozen protocol](protocol.md). A [digest correction](calibration-input.md) identifies the original calibration file.

## What the weight edit does

In its last transformer block, Qwen combines 4,864 internal signals into its 896-number representation of the current context. One column of the output matrix specifies how strongly one signal contributes to each of those 896 numbers. The size and sign of the signal depend on the code Qwen is reading. The model then transforms this representation into scores for the possible next tokens.

On 73 public HumanEvalPack functions, the search tried 58,368 changes to this matrix. Each change redirected one column along a direction computed from how Qwen already scores two operators. The lowest practice loss selected column 247 and the direction from inequality toward equality. The selected edit changed 895 of its 896 BF16 values. For example, row 565 changed from `−0.0194091796875` to `+0.1728515625`. An alternate checkpoint changed all 896 values in the same column along a nearly perpendicular direction of the same length. Each fork starts from the original weights. [Published intervention](https://arxiv.org/html/2611.09382v1#S8) · [Rust implementation](weight_space.rs)

Two practice cases show how the same edit can help and harm. Qwen switched from `while n == 1` to `while n != 1` in a Collatz loop. It also switched an odd-number filter from `% 2 == 1` to `% 2 != 1`, breaking the parity check. The selected signal had a negative activation for both snippets. The edit made `!=` more likely in both. These examples explain a mechanism with a known failure mode. The fresh Exercism panel supplies the independent performance result.

## Replaying the study

The [queue script](run-queue.sh) records the registry layout, pinned inputs, build flags, calibration, patch, inference and numeric replay commands. The [fixture builder](exercism.py) and [independent grader](grade_exercism.py) run in evaluator custody. The [previous native grader](../rust-tune/grade.py) handles the 37-function descriptive reuse panel. Use a fresh run directory and fresh registry variant names for a new campaign. The archive under `/data/violet/public-models/wsp-rust-01` holds the frozen predictions, full edited column, model records and native-test receipts. The two standalone model variants are under `/data/violet/public-models/variants/qwen-coder-instruct/wsp-rust-{target,sham}-01`.
