# Native development readbacks

The [protocol](protocol.md) fixes the public development fixtures and comparisons. Raw predictions and worker receipts are under `/data/violet/x29-runs/coverage`. [Readback manifest](development-receipts.json)

## Next-Concept Modeling Sudoku

The Medium and Hard generator/tokenizer pairs each contain 162,376,412 weight bytes. The fixtures use rows 16–23 of the official matching difficulty. Both models received only the 81-cell inputs. A separate Rust 1.100.0 solver read the same inputs. The scorer checked shape, given cells, the Sudoku constraints and the published solution.

| Checkpoint | Given cells preserved | Valid and exact | Exact solver valid and exact | Worker wall time | Peak RAM |
| --- | ---: | ---: | ---: | ---: | ---: |
| Medium | 8/8 | 8/8 | 8/8 | 6.52 s | 479 MB |
| Hard | 8/8 | 7/8 | 8/8 | 6.77 s | 830 MB |

Hard case `sudoku-hard-0019` preserved every clue while violating at least one Sudoku constraint. It matched 77 of 81 published cells. The Hard replay reproduced the native prediction file byte for byte. The first Medium attempt stopped at the X-27 adapter's Easy-only guard. The retry explicitly selected the official Medium task identity; model weights, sampling and scorer followed the frozen protocol. These 16 rows measure native behavior on the named development fixtures. The difference between Medium and Hard combines model and input difficulty.

[Official weights](https://huggingface.co/hazyresearch/ncm-checkpoints/tree/d342ce8aaea58830eef3b8ad473664673e41f692/sudoku) · [Official data](https://huggingface.co/datasets/hazyresearch/ncm-datasets/tree/6580ba41a4b0a976dde876fbe84d25327617b0e6) · [Runner](ncm_sudoku.py)

## THRML Ising

All five original Ising tests passed under the bounded two-core CPU worker. The clamped five-spin chain's sampled distribution met the authored accuracy threshold against enumeration. Both streaming-moment checks and both gradient checks passed. Total worker time was 35.34 seconds and peak RAM was 704 MB. JAX 0.12.1 warned that one small bit-index enumeration used 32-bit integers in place of the requested 64-bit type. Physical device energy, throughput and full-task image quality require device or generation evidence.

[Official test source](https://github.com/extropic-ai/thrml/blob/429577c7da92d2c9f6482aca17becde735759a6d/tests/test_ising.py) · [Runner](thrml_ising.py)
