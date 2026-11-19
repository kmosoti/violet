# Composite Rust repair (X-23)

The study asks whether a proposal source that performs poorly alone can repair cases the strongest source misses. Each source gets eight opportunities. The two mixtures use four grammar proposals and four from the other source. Each selector receives the same pool without source labels. Record correct first fixes, cases with any correct proposal, paired rescues and losses, and elapsed time. If six pools contain a valid patch, six first fixes is the best any selector could achieve on those cases.

The [prospective protocol](protocol.json) was frozen by Astra before the new development outcomes. The first 32 cases are drawn from a previously used public X-16 development release. Report their results as exploratory. Independent confirmation uses 88 fresh cases, a committed key and separate Terra custody. Each source and selector receives only its public inputs. Scientific direction, extrapolation to public engineering benchmarks and formal correctness on the 81-input bounded domain are distinct claims.

## Development and review

Run campaign commands from the Violet root. Use a private archive on local disk. Stage the development blocks through the bounded worker using the registered X-16 release.

```sh
archive=/data/violet/composite-v1
workflow/run-cpu --receipt "$archive/staging.worker.json" -- \
  experiments/composite/stage-development "$archive" "$release/dev-public.jsonl"
python3 -B experiments/composite/coordinator.py "$archive" status
```

The coordinator registers the public cohort, revision, prediction and expected arms before the scored run. Matched development blocks contain four cases from each slot count (3–6). The independent scorer consumes immutable candidate predictions and emits JSONL with a case ID, a family ID and per-arm measurements. The coordinator reconciles every expected case and arm, delivers the bounded observation to Fabric, obtains a review from Astra, and publishes the decision. Repeating a step reuses identical files. Pending evidence returns exit 2. A conflicting record fails explicitly. All raw prompts, patches, program outputs and hidden evaluator inputs stay in the private archive.

## Experiments that separate explanations

| Mechanism | Observation that can change its role |
| --- | --- |
| Recurrence | Compare graph depths at equal computation. Measure the depth at which extra updates start to help. |
| Energy ranking | Hold each program's pool constant and measure which selector finds its first correct fix. |
| Joint embeddings | Retrieve behavior-preserving rewrites. Check whether a comparator change at equality remains distinguishable. |
| Discrete diffusion | Count cases rescued by new edits at equal proposal counts, stratified by one versus several edit sites. |
| Next-Concept Modeling | Check whether a coarse representation preserves behavior-changing operators after decoding. |
| Continuous latent state | Shuffle or zero the state while holding the number of steps constant. Measure where performance changes. |

The equality of `x > 0` and `0 < x` throughout the input domain supplies a positive control. The pair `x > 0` and `x >= 0` must disagree at zero. Duplicating a behaviorally equivalent proposal cannot increase the cases covered by a pool. A learned semantic representation that merges the second pair calls for investigating its training examples, even if it retrieves equivalent programs accurately. [Violet's research dossier](../../research/local-benchmarks/README.md) · [Einstein's magnet and conductor example](https://www.fourmilab.ch/etexts/einstein/specrel/www/) · [Newton's prism experiment](https://www.newtonproject.ox.ac.uk/view/texts/normalized/NATP00006)

Astra may redirect unspent development work after a complete 16-case block. Each review gives a rival explanation and a prediction that a fresh experiment can distinguish. When learning is implicated, first check whether the candidate can fit a tiny labeled subset. Compare diverse and original sets of 512 examples with the same optimizer and training budget only after establishing enough selection headroom. A new hypothesis after confirmation starts gets a separate revision. [Training recipe](https://karpathy.github.io/2019/04/25/recipe/) · [LeCun's architecture proposal](https://openreview.net/pdf?id=BZ5a1r-kVsf)
