# X-32 evidence

## Lifecycle checks

The bounded core attempt passed 18 Rust tests and eight cross-process checks against the compiled reducer and SQLite. The checks preserve committed history after correction, reject a wrong module and conflicting event ID, distinguish rejected, unresolved and conflicting cases, and check the fixed proposer order. Forced process exits covered three boundaries. An exit after durable start leaves the local effect eligible for one retry after termination is confirmed. An exit after callback return and before the receipt seal has the same recovery behavior. An exit after receipt seal leaves a completed result that a fresh host can commit without dispatching again. The tests also verify historical replay with a missing later object and failure on corrupt current history. Signed FabricO11y row `2011` binds the bounded attempt. Its terminal SHA-256 was `f63739415a4eed34de3786f25edeb1e90d29c7e151f3b43691a1ae104902468b`.

## Rust proposal delivery

Both pinned offline adapters delivered 12 proposals. Qwen2.5-Coder took 158.898 seconds of sandbox wall time and Open-dCoder took 398.604 seconds, measured in sequential model batches on the same worker. The bounded attempt charged 569 seconds and used 6.616 GB peak host memory. Native acceptance depends on the separately frozen compiler and behavior checks. Proposal generation is bound to signed FabricO11y row `2009` and proposal receipt SHA-256 `9bc5f93fcc84fc9704b8b5fa602aeb4ae49096907f46f8bd1da5f7e4312d5750`.

## Native Rust comparison

The durable route and the stateless control agreed on all 24 independently executed verifier verdicts and all 12 selections. Each accepted two of eight functions and one of four standalone repairs. Qwen compiled six candidates and passed three. Open-dCoder produced zero compiling candidates with the registered release decoder and output framing. Two Qwen functions ended at the generation cap. Open-dCoder uses one token ID for end-of-sequence and its generation mask, and the frozen adapter decodes the prefix before the first such token. These results describe the bounded adapter configurations.

The original durable route took 48.158 seconds including 3.392 seconds of verifier work. The stateless control took 3.245 seconds including 3.240 seconds of verifier work. Both paths made 24 independent native verification calls. They share the separately measured 557.502 seconds of native proposal generation. The durable journal closed at sequence 108 with no pending or running effects. An independent audit validated all 24 exact candidate bindings, all 12 final decisions, the event chain, and all 110 referenced content objects. The comparison result SHA-256 was `dbeb9099a7c01d0e3ad8160888d68abd4f1eb2acff1975d691467000ef6c7dc0` and the signed attempt row was `2012`. The independent audit SHA-256 was `5c5fb8f30d639de447395227988994626669f4efebf86b71850e918f0e805abb`.

## Video verification controls

The read-only X-31 replay rejects “60 minutes” as an unsupported interpretation and accepts the original count of doubling operations. The Collatz controls accept the arithmetic rule with its odd-input condition and reject the omitted condition, wrong multiplier, wrong input unit, and disjoint source span. Independent review confirmed all ten enrolled controls and zero false verifications. The bounded method attempt passed and was read back as signed row `2013`. The legacy, conditional-control, and independent audit SHA-256 values were `6dba750d670dd64f923109185e694180f8e73e0972a3f59327c7f821e712349e`, `1dedd1ba4be1beee8be1948020321bd1b812050b2e2cb45bdb66387f0bab1cf6`, and `e7ebd87753825efb3cf4341d59d89625a4c7b182c89ba25c7f7134eb435ce332` respectively.
