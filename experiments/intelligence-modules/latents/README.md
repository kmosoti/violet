# Native latent module survey

The adapters execute released checkpoints on their own task formats. Every native screen uses 16 cases selected by source order before inference. Only the public JSONL projection is delivered to a model process. The runtime is CPU-only, in Violet's bounded worker and a network-disabled Bubblewrap namespace. Checkpoint tensors and independent references stay on local disk.

| Model | Released weights | Implementation and data |
| --- | --- | --- |
| Coconut multimode | [PrOntoQA GPT-2 checkpoint 37](https://huggingface.co/connordilgren/gpt2-prontoqa-multimode-coconut/tree/4ec759a9f9b8a8e7e1a8d1e3e2d43eef969ac83f) | [Pinned follow-up source and test split](https://github.com/connordilgren/are-lrms-easily-interpretable/tree/3c0c004e2cec09bdb26861c4fe5e39d2b0278cfe). The projection takes the first 16 questions. |
| CODI | [GPT-2 checkpoint](https://huggingface.co/zen-E/CODI-gpt2/tree/fd641b3d3edc59e4f534b55588e906588c9e36bb) | [Pinned CODI and GPT-2 test launcher](https://github.com/zhenyi4/CODI/tree/2c2314662c63e9f482ebc46614ffe9af17a241e5). The projection takes the first 16 GSM8K [main test rows](https://huggingface.co/datasets/openai/gsm8k/tree/740312add88f781978c0658806c59bc2815b9866/main). |
| LeWM | [PushT checkpoint and architecture](https://huggingface.co/quentinll/lewm-pusht/tree/22b330c28c27ead4bfd1888615af1340e3fe9052) | [Pinned LeWM source](https://github.com/lucas-maes/le-wm/tree/8edfeb336732b5f3ce7b8b210d0ba370a09e2cac) and the [published Lance conversion](https://huggingface.co/datasets/librakevin/lewm-pusht/tree/f15d59fd877b9556445a1209b2bc08891547380c) of the [expert trajectories](https://huggingface.co/datasets/quentinll/lewm-pusht/tree/655cd446b9929369d7d406001da85c15d1457850). The projection takes one step-0 clip from each of the first 16 episodes. |
| GPT-2 control | [Base model and tokenizer](https://huggingface.co/openai-community/gpt2/tree/607a30d783dfa663caf39e06633721c8d4cfcd7e) | The prompted base model supplies an additional reference point on both text projections. |

Every JSONL request has an `id` and a `case` object. Text cases are `prontoqa_boolean` and `gsm8k_numeric`; each contains a `question` string. The response has the same `id` and a `prediction` with its own `kind`. The text kinds are `boolean_answer` or `numeric_answer`, each with an `answer` field. A null answer means the generation could not be parsed. The `pusht_next_embedding` case contains three 224×224 RGB JPEGs in base64 in `history` and a 3×10 normalized action array in `actions`. Its `latent_embedding` prediction contains 192 finite coordinates in `embedding`, defined by the ViT CLS readout and learned projector at LeWM revision `22b330c28c27ead4bfd1888615af1340e3fe9052`.

- **Coconut** uses the authors' native greedy generator with six hidden-state substitutions and a 32-token answer cap. The direct mode uses the same release's trained direct-answer interface. The zero-feedback control keeps the latent positions and replaces each substituted vector with zeros. The GPT-2 base control ranks the two answer tokens after `Answer:`. Score exact Boolean agreement.
- **CODI** uses the upstream model module and six projected latent feedback steps, with the GPT-2 evaluation launcher's BF16 arithmetic, token boundaries, greedy sampling and 256-token cap. Cases run singly on CPU. The zero-feedback control replaces each projected vector with zeros. The GPT-2 base control samples greedily with a 32-token cap after `The answer is:`. Parse the last number in the continuation, as in the upstream CODI evaluation.
- **LeWM** observes steps 0, 5 and 10 and predicts the embedding of step 15. Each consecutive block of five 2-D actions is normalized with statistics from the full Lance table before flattening. Controls repeat the last observed embedding and rotate the three action blocks within the same trajectory. Score mean squared error against the separately encoded future frame. The use of expert train trajectories and lossy JPEG frames restricts this to a native behavior check on data from the training distribution.

`project_text.py` and `project_pusht.py` generate distinct candidate and grader streams. `run_offline.py` mounts the selected checkpoint, the minimal upstream modules and the local runtime. Text continuations and stage traces go to diagnostics. Predictions on standard output contain only the typed response. The PushT reference encoder receives only the target image stream in a separate run.

```sh
r=/data/violet/public-models/module-survey-01
p="$r/latents"
s=experiments/intelligence-modules/latents
flock "$r/cpu.lock" workflow/run-cpu --receipt "$p/runs/example.worker.json" -- \
  python3 -B "$s/run_offline.py" prontoqa_boolean native --max-new-tokens 32 --trace \
  < "$p/public/prontoqa.jsonl" > "$p/runs/example.predictions.jsonl" 2> "$p/runs/example.stderr"
python3 -B "$s/score.py" boolean_answer "$p/public/prontoqa.jsonl" \
  "$p/scoring/prontoqa.jsonl" "$p/runs/example"
```

The runner uses the shared pinned CPython 3.12.16, Torch 2.8.0 CPU and Transformers 4.51.3 environment. The CODI extra packages are PEFT 0.15.2, Accelerate 1.7.0 and psutil 7.0.0. PushT inference uses Pillow 12.2.0 and the registry's einops 0.8.1. Its source projection uses pylance 14.0.3 and PyArrow 20.0.0.
