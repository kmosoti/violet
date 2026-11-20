# X-29 · Public Layer 6 development results

The [initial protocol](protocol.md) and [additional protocol](extension-protocol.md) freeze the inputs, matching rules and interpretation boundaries. Local receipts and detailed traces are under `/data/violet/x29-runs/agency`.

## Counterexample-guided abstraction refinement

The Rust explicit-state implementation and the concrete fixed-point control agreed with all three declared outcomes. A separate Python readback independently computed graph closure and tested the concrete violation certificate against the public input.

| Case | Coarse states | Refinements | Final quotient states | Property |
|---|---:|---:|---:|---|
| Published traffic light | 2 | 1 | 3 | true |
| Reachable yellow self-loop | 2 | 0 | 2 | false |
| Unreachable merged self-loop | 2 | 2 | 4 | true |

The published abstraction produced the spurious path from red into the combined green/yellow block and then around its self-loop. Splitting that block resolved the path. The reachable mutation retained a real violation with concrete prefix `red → green → yellow` and cycle `yellow → yellow`. The unreachable mutation produced two spurious coarse lassos before refinement established the property. The direct control and these graphs have only three or four concrete states. This check establishes the published behavior and two scoped controls.

- Worker `traffic-02` exited 0. Candidate logic was frozen at `f8fa7f46e7df453326d6e0d43cd72b86d7a121ba`; the worker checkout was `b71259e872da3d05314e928b247af0b9bb043e43`. It compiled with Rust 1.100.0 edition 2024 then executed in a network-disabled sandbox under two physical cores. The full invocation took 0.365 s including compilation and sandbox setup.
- Receipt SHA-256 `093b88ef33757b0e5bcabe6976c09f73c0b01416f763decf9ba1fd04107fba1d`. Frozen output SHA-256 `6a47485965cd4857988c04199da10905ee74a2b144079398e18252dcf2c9d31f`. Checked summary SHA-256 `6bd9c6d45903ced5fda569f68e8bb6b32fdb04b3f599750f60edfe1f851c110e`. Fixture SHA-256 `9420f0730974e9e3e31060eb152a170caa9f642a8be8fc0a8b4c119b23ab7e57`. Fabric custody and query visibility were observed.
- Attempt `traffic-01` timed out in the dispatcher queue with no worker start.

## T-maze attempt history

Queue attempt `tmaze-01` reached its wait limit before the worker started. Attempt `tmaze-02` exercised the native JAX rollout and reached result serialization on the first case; it failed on the adapter's indexing of discrete observations represented as floating-point values. The partial output contains environment metadata only. The bounded error receipt SHA-256 is `5154f7e997274ad12b6fbfd263b6d6aaec50b3c1d2863f772f13d8811974b328`, with Fabric custody and query visibility observed. Revision `a3d4a90d2d8893164fd6f880e8e030605e4ecb66` checks exact integrality before converting the observation indices.

## CausalWorld and DreamCoder attempt history

- `causalworld-01` loaded native CausalWorld and PyBullet in the sandbox and stopped while constructing TriFinger observations. The source references `np.bool`, which NumPy 1.26.4 removed. No probe ran. The retry uses NumPy 1.23.5 in a separate locked environment, retaining Python 3.9.25, Gym 0.17.2, PyBullet 3.2.5 and the original simulator source. Receipt SHA-256 `ed55e8c7e520afcffb8ed6452e8c0d8c54953102030909b62fc277874521d4db` is Fabric query-visible.
- `dreamcoder-01` stopped on the package initializer's eager import of `dill` through the wider training frontend before running the solver. The release initializer uses those imports for legacy pickle compatibility. The JSON replay retry imports the required upstream source modules through a namespace, which leaves the released DSL, Python evaluator and both native executables unchanged. Receipt SHA-256 `d545451eef7f43ecf20527c1dc1b6f423db1970f89a9bf24f46040ef2fa7ccc2` is Fabric query-visible.

[ReProver source and trace feasibility](reprover-feasibility.md).
