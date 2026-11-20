# Capability atlas

Violet tests a specialist by giving it a question it was built to answer. For a code model the question can be which operator repairs a function. For a world model it can be what a physical scene will look like after an action. A task score tells whether the answer was useful. A controlled change inside the same model can identify which component affected that answer.

## What the map covers

There are 14 public release bundles. Several contain distinct task-trained models, and NCM stores its generator and tokenizer separately. Across 19 native module entries that makes 22 released weight files and 2,686 named tensors and buffers. The original inventory also records deterministic controls, old weight edits, hosted services and an analytic flow model. Each has its own entry and provenance. [Released weights and prior measurements](../intelligence-modules/README.md) · [Concepts without a compatible released checkpoint](concepts/README.md)

| Specialist | What it receives and produces | What the experiment changes |
|---|---|---|
| NCM XSum, TinyStories, Sudoku | An article becomes a summary, a seed becomes a story, or clues become a grid using a task-specific release | Change an early or late learned scale head. Hold its codes fixed to test the decoder separately. |
| CRAM and EBR | Two configurations for the same graph, board or maze receive energy scores | Compare native scoring and controlled parameter interventions. Score whether valid configurations rank first and retain ties. |
| TRM and HRM | Repeated updates refine a proposed solution | Vary refinement depth and compare changes in the output against independently checked solutions. |
| Coconut and CODI | A text question produces a Boolean or numeric answer after six latent reasoning steps | Replace the internal feedback with zeros or rotate its coordinates while preserving its norm. |
| LeWM | Recent images and actions predict a future state | Compare true and alternative action sequences, persistence and retrieved goals. Test rendered goals separately in a physical simulator. |
| Qwen Coder and Open-dCoder | The two models choose between operators in a Rust function | Change ordered context, access to the suffix, or named parameters; run the resulting programs against published tests. |
| GPT-2 and Mamba | A sequence of text bytes receives a next-token likelihood score | Change one middle-layer output projection and its matched control. Score the same bytes across different tokenizers. |
| HRM with EBR | A refiner proposes maze paths and an energy model ranks the very same candidates | Compare both stages against the final refiner output, a topology check and the best available candidate. |
| Luna Low and the flow oracle | Hosted text generation and an exactly solvable discrete probability process | Grade the public text output at the service boundary. Enumerate exact transitions for the flow control. |

Numerical results apply to the cited checkpoint, task, inputs and inference settings. A changed tensor and a changed test score can justify a local causal finding when the controls replay. Removing an internal signal can identify a necessary computational step on a cohort. Merely executing a layer or sharing a tensor shape supplies a weaker kind of evidence. A general architectural advantage would require comparable training data, compute and independent fits. [Frozen experimental design](protocol.md)

## Find a component

Each observation in the [machine-readable map](map.json) identifies the native capability, tested site, evidence type, result and scope. Named parameters resolve to their exact stored path, shape, dtype, digest and original Fabric tensor page. Evidence from the same case can support several measurements. Counts of observations or stored elements do not measure intelligence.

From the Violet repository root, look up a module, tensor name or text from a finding. The committed map can be queried without loading model weights.

```bash
python3 experiments/capability-atlas/map.py find lewm-pusht
python3 experiments/capability-atlas/map.py find h.5.attn.c_proj.weight
```

On the research workstation, run `python3 experiments/capability-atlas/map.py check` to reconstruct every binding against the pinned tensor inventory and compare it to the committed map. The original [Fabric query interface](../intelligence-modules/observations/README.md) also searches tensors which were inventoried but never edited in this campaign.
