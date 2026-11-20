# Original V-JEPA on four public SSv2 clips

This diagnostic uses the publisher's original 224-pixel ViT-L/16 target encoder
and separate 174-class SSv2 attentive probe. The released evaluation path
samples two 16-frame segments at a configured stride of four and applies
three spatial crops per segment. The attentive head sees both segments for
each view, and the evaluator averages the three probability distributions.
[Publisher source and weights](https://github.com/facebookresearch/jepa/tree/51c59d518fc63c08464af6de585f78ac0c7ed4d5)
[SSv2 evaluation configuration](https://github.com/facebookresearch/jepa/blob/51c59d518fc63c08464af6de585f78ac0c7ed4d5/configs/evals/vitl16_ssv2_16x2x3.yaml)

The four source clips are the same public validation videos used in the
V-JEPA 2 diagnostic. Both arms use identical spatial preprocessing. The
ordered arm uses the released deterministic segment selection on these
four short videos. The repeat arm replaces every temporal slot with the
original video frame identified by slot 7 in the earlier fixture and keeps
both segments and all three views. Decord decodes both arms. The label key
stays outside the offline candidate. The published accuracy uses a different
hardware and evaluation configuration, including accelerator autocast. This
CPU diagnostic uses Float32 and serializes the six encoder views to bound
working memory. The result covers the four fixed clips.

The candidate requires both publisher archives to load their declared
tensor mappings strictly. The trusted runner binds the local bytes of those
archives, exact source revision, answer-free clip projection and dependency
wheels. Each of the four queue admissions runs a complete ordered/repeat
pair using one four-core bounded worker. Source hashes, sampled indices,
preprocessed view hashes, aggregated encoder hashes and top-five class
indices are kept in frozen predictions for independent comparison.
