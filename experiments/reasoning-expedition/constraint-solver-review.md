# A checked handoff for experimental constraint solvers

The two strongest changes are an independent check of what Violet understood
and a fast discrete reduction before invoking any approximate solver.
The evidence supports a role for phase dynamics as a bounded candidate
generator. Its contribution still needs to beat a strong discrete
control at the same cost and objective.

## Check what the constraints mean

A constraint intermediate representation (CIR) is a typed account of what
must hold, what the system may optimize, and which parts of the source
support each rule. Freeze variable identities, types, units, domains,
initial state, permissions, and objectives before comparing interpretations.
Structural diffs help locate a suspicious rule. Semantic comparison
queries what behavior actually differs under the same declared domain.
Two equivalent formulas may have entirely different graph structure.

Independent examples are evidence for particular inputs. Give the
examples their own source spans and native observations. If there are
two independently compiled predicates on a shared domain, ask an exact
solver for a witness in either direction of disagreement. Project away
private helper variables before the comparison. A minimal witness
requires a registered cost and deterministic tie order, with evidence
that no smaller witness exists. For example, the interpretations
`distance < 10` and `distance <= 10` differ at distance 10. Check the
original code or environment for that input. Where there is no
authority, ask a targeted question and preserve the ambiguity. Shared
omissions need independent spec-derived tests or source validation.
[Bounded translation validation in Alive2](https://users.cs.utah.edu/~regehr/alive2-pldi21.pdf)

The existing Violet lifecycle binds exact proposal and verifier effects
to content hashes and distinguishes pass, failure, and unknown. In one
reuse of native Rust checks it reproduced 24 verdicts and 12 selections
from the stateless route. The fresh video transfer arm admitted zero
claims, so the effect of successful fresh grounding remains unmeasured.
This supports reusing the orchestration boundary for a trial.
[Violet lifecycle and transfer results](../X-32/result.md)

## Bound what phase dynamics can promise

For an uncapped update `dλ/dt = η V(z)` with `η > 0`, every finite
equilibrium of the complete `(z, λ)` state has zero measured violation.
This necessary condition does not guarantee any equilibrium is reached,
that the phase variables move, or that the discrete projection is valid.
For a two-color edge in Tesseract, place both angles at zero. Every
weighted sine of the phase difference is zero, and so is the locking
force. Increasing the edge weight cannot move those phases. The
rounded assignment remains invalid as tension grows. A finite ceiling
for the tension makes it possible for the complete state to stop there.
Perturbations and restarts can help empirical convergence. Use verified
progress stalls and bounded escape budgets as a testable mechanism.
[Tesseract run](../../../metron/reliability/tesseract-constraints/REPORT.md) · [Continuous SAT dynamics](https://arxiv.org/abs/1208.0526) · [Oscillator injection locking](https://arxiv.org/abs/1903.07163)

Report continuous residual and discrete hard violations separately.
Use thresholding plus exact verification to establish valid witnesses.
For weighted optimization preserve the original soft costs. For example,
a soft request for `x=true` with cost 2 and a request for `x=false`
with cost 1 cannot both be satisfied, and the optimum pays cost 1.
Increasing the failing soft constraint's multiplier indefinitely can
change the optimization problem. A solver may report its best valid
candidate and bound. Optimality or infeasibility requires a checked
certificate or exhaustive verification in the declared scope.
[Public MaxSAT benchmarks and tracks](https://maxsat-evaluations.github.io/)

## Route using a real cost comparison

Metron already accepts typed CNF for Varisat and a linear integer
fragment for Z3. Its adapters check positive assignments. The tested
interfaces return typed solver verdicts without publishing proof-checked
portable conflict clauses or a weighted optimization contract. Tesseract
already has graph-coloring, phase relaxation and CUDA batching evidence.
It is an appropriate location for a new phase heuristic trial.

Pre-reduce hard constraints and lift the final assignment to the
original problem. Return closure cases early. On a forced chain,
profiling, moving data and worker launches are extra work after the
baseline has finished. If a discrete proof establishes that a base
formula `H` is inconsistent under `a` and `b` together, the reusable
consequence is the clause `¬a ∨ ¬b` under `H`. Keep the clause's
scope, source revision and mapping to the original variables. A checked
clause may constrain the exact solver. A finite continuous penalty
offers search guidance and can still be crossed. Partitioning across a
separator requires preserving every shared constraint and objective
term. Start with a whole residual problem and exact checks. Density,
approximate width and spectral features may help predict cost. They are
empirical routing inputs. A sparse grid can have growing treewidth and
a clique of equality constraints can collapse cheaply. On the same cycle
of binary variables, requiring equality or inequality on each edge gives
a satisfiable instance for even parity of inequalities and an
unsatisfiable instance for odd parity. The unsigned graph is identical,
and both options survive local arc consistency.

The pinned Tesseract graph-coloring run found 63 of 64 valid both for
tabu and for phase-initialized tabu, at CPU medians of 0.039 and
0.824 ms respectively. Phase alone found four. In the largest reported
queen batch the GPU made that phase kernel about 6.1 times faster and
returned the same zero valid witnesses. A candidate generator and a
GPU kernel need independent quality and cost tests.

## Stage the next comparison

First use a small set of executable source specifications and private
boundary mutations. Compare one lowering, a language-model self-check,
and separately sourced boundary probes with semantic
disagreement. Freeze the authority per case and include shared omissions,
irrelevant structural changes, strict-versus-inclusive boundaries, and
inputs whose intended meaning is genuinely unresolved. Measure incorrect
rules admitted, correct rules deferred, oracle calls, and total time.

Separately, start solver testing with canonical instances and common
pre-reduction. Keep the pinned DIMACS coloring cohort for historical
regression. Use a fresh published coloring set and a hard/soft MaxSAT
set for claims specific to those objectives. Include unit-propagation
chains and easy closure controls. Freeze development and held splits
by instance family, and use the same budgets and independent verifiers.
For coloring compare discrete tabu, the fixed phase implementation,
the same phase update with tension, and a tuned local-search control.
Compare phase and cheap initialization at the same tabu budget.
For a weighted task use a strong weighted solver and objective-specific
local search. Keep cycle kicks and tensor rank changes as separate
treatments with their own budget and invariant checks. Collect time to
first independently valid solution, objective at a common deadline,
open proof cases, end-to-end cold and warm times, and measured memory.
Failure to improve a frozen quality–time frontier leaves the existing
discrete path in place.
