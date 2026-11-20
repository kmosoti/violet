# CPU development checks for recurrent dynamics

These checks use public development inputs. Each comparison has eight units.
They measure behavior of a pinned implementation under one narrow condition.
Do not rank architectures across tasks, characterize training exposure from
the public split labels, or interpret this check as independent confirmation.

## CTM Maze Large

Use SakanaAI/ctm-maze-large revision `dbe870b6f78b04288c65084c9c2ed5d221a362ae`
and the official implementation at `4a6c9c3a7fb5dc4bca6381cc7883a3b9252c6466`.
Use the first eight byte-lexicographic PNG paths under
`mazes 2/large/test/0/` in the author's archive. Replace the blue route with
white before serialization, as in the upstream test loader. The model gets
only these visible pixels. Seal the independently decoded colored path before
execution. Compare the most-certain tick under the checkpoint's full 75-tick
budget with the first tick of that same trace. Exact route equality includes
all 100 action slots and trailing Wait actions. Breadth-first search on
visible pixels gives the shortest-route reference and checks whether the
candidate reaches the goal without wall crossings in the minimum number of
steps. Report the two metrics separately. Incremental ticks help here only if
the full trace wins on more mazes than it loses. This is a within-checkpoint
comparison of output checkpoints, without a separate early-exit cost estimate.

## RWKV-4 Pile

Use official RWKV/rwkv-4-169m-pile revision
`46bdc280eb97b6141d5d51a935e0c4870ecaefcc`, with PyTorch and the Rwkv
implementation from Transformers 4.51.3. Use the first row in each of the
first eight distinct WikiText-2 raw test articles with at least 97 tokens.
Recognize article titles with exactly one leading/trailing equals sign. Use
64 prefix tokens, hold the following 32 suffix tokens fixed, and seal the
97th token. Compare state carried from the prefix against resetting before
the suffix. Both execute the prefix pass. Retain an unchunked pass as a
state-transfer numerical control. Report exact top-1 and mean target negative
log probability. Report carried-versus-unchunked maximum logit difference
and top-1 agreement. A mean NLL benefit with per-item wins exceeding losses
supports useful context on this cohort. Treat cache transfer as verified
numerically only if maximum absolute logit difference is at most 0.001 and
all top-1 tokens match.

## CfC and LTC

Run the authors' PyTorch cells from `raminmh/CfC` at
`3ebaa0307a280c5a9ee8261fdf733ad9bd5636ad` on a prescribed scalar pure-leak
special case. These hand-set coefficients specify one ODE and constitute
no trained checkpoint. Set equilibrium 0.75, state 0.375, conductance 1
and capacitance 0.5, disconnect other conductances, and use physical durations
1, 1.125, 1.25, 1.5, 2, 3, 4, 8. The independently scored analytical solution
is `0.75 - 0.375 * exp(-2 * duration)`. The upstream CfC minimal mode receives
duration directly with constant ff1=0.5, w_tau=1.5 and A=0.75. For LTC, pass
`duration - 1` because this upstream solver adds a unit offset. Compare the
native float64 elapsed-time values against a same-cell fixed-duration control,
and report absolute error for six and 96 LTC unfolds. The closed-form claim
for this case requires 1e-12 maximum absolute CfC error. The solver refinement
qualifies if 96 unfolds are at least as accurate as six for all eight points.
This check covers one linear limit, leaving learned and nonlinear behavior open.

## Execution

Register immutable code, staged data, scorer and model SHA-256 identities
before inference. Use one serial lock and the Violet CPU worker. Separately
namespace candidate execution, mount only its projection and public runtime,
and freeze its output before running the grader. Development caps are four
physical CPU cores, 180 seconds inference per checkpoint and 30 seconds per
grading command. Retain terminal receipts, raw stdout, logs and Fabric records.
