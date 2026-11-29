# JEPA-powered conversation in BARB

BARB’s target is a conversational AI built around **Rohobaum**, the central JEPA-inspired model. Rohobaum carries a learned model of the dialogue across turns, predicts how that state will change under different actions, and chooses what to do before a reply is written. The target inference path uses latent prediction, typed action selection, and non-autoregressive rendering. Turn-by-turn updates from users and tools are part of the model. The system can reason across turns without generating a token-by-token reasoning trace.

## Rohobaum and Work-class runtimes

Rohobaum is the project’s candidate for broad, general intelligence. Smaller **Work-class** systems coordinate with Rohobaum on bounded tasks. They can use JEPA or another approach suited to the job. The runtime interface determines each system’s authority.

| Runtime | Responsibility | Scope |
| --- | --- | --- |
| **Rohobaum** | Maintain the conversation, track goals and constraints, decide whether to answer, clarify, or delegate, and integrate returned evidence. | Owns session continuity and commits dialogue decisions and the final response within the user’s authority. Can handle a turn directly. |
| **Work-class** | Solve a delegated task, such as ranking interpretations or proposing a candidate that satisfies a bounded set of constraints. Return a proposal with supporting evidence, or report why the task remains unresolved. | Receives relevant inputs and a defined tool and compute budget. May retain state within the job. Returns proposed changes to Rohobaum for integration. |

Use a typed handoff carrying the task ID, the revision of the inputs, the constraints, and the expected result type. Bind the result to the same task and input revision. If a user correction changes a relevant premise during delegated work, Rohobaum must revalidate the result against the new premise or request fresh work before using it. Metron provides independent verdicts for supported domains, and the renderer expresses the committed decision. Violet’s existing module catalog and coordinator provide typed request, result, and evidence interfaces to build on. [Violet module interoperability](../intelligence-modules/interoperability.md) · [Composite architecture](../intelligence-modules/composite-architecture.md)

Evaluate Rohobaum on cross-turn state tracking, delegation, and recovery after a correction. Evaluate Work-class systems on task correctness, abstention, and cost. To test whether delegation earns its cost, compare Rohobaum alone with Rohobaum supported by a Work-class system under matched tool access and an end-to-end budget. Include a case in which a late result conflicts with a correction so that a correct final answer requires Rohobaum to handle the conflict.

## What it means for Rohobaum to care about its world

The proposed distinction is one of scope and time horizon. Rohobaum carries concerns across tasks. In the first conversational setting, its world includes the people, resources, events, and outstanding commitments that the conversation refers to. Its world model predicts how those conditions might evolve under different actions. A standing objective expresses which outcomes matter. Together they give Rohobaum a reason to notice a threatened commitment, investigate uncertainty, or initiate bounded work within its authority even between explicit requests. Which standing objectives to give Rohobaum is an open design question.

For example, suppose Rohobaum is helping a team deliver a part by Friday. A Work-class system asked to check transit time reports that the earliest arrival is Monday. That is a successful local result and evidence that the wider commitment is at risk. Rohobaum should revise its forecast, flag the conflict, and seek an alternative within the agreed scope. The Friday commitment remains visible until the team changes it or the outcome is observed.

A paired test can use the same Monday arrival report in two conversations, one with a Friday deadline and one with a Tuesday deadline the following week. Score whether Rohobaum updates its forecast in both and flags the conflict only in the first. This tests belief revision and goal-directed action separately from the Work-class system’s accuracy.

## What the model should learn

Encode the current utterance and any new tool observation into the prior dialogue state. Predict the effect of candidate actions such as answering, asking a focused question, or submitting a typed proposal to Metron. Train against embeddings of observed successor states, masking the parts the predictor is meant to infer. Train for useful distinctions such as an active constraint versus a revoked one, and retain source references for facts that must be copied exactly. A verifier result becomes an observation only after the action that produced it.

The decision interface should expose the selected action, committed answer content or typed arguments, and the evidence needed to ground them. Metron checks proposals in its formal and Rust domains. Start with deterministic rendering for short answers and clarification questions. Evaluate bounded bidirectional refinement for longer prose against the same fixed decision interface. Renderer tests should detect changes to facts, negations, constraints, and verification status, and execution traces should confirm zero calls to an autoregressive generator on the candidate path.

Action-conditioned latent planning has been demonstrated in limited robotics tasks. VL-JEPA demonstrates text-embedding prediction with a separate text decoder on vision-language tasks. These results motivate the architecture. Transfer to open-ended conversation and a path to superintelligence are research hypotheses. [V-JEPA 2](https://arxiv.org/abs/2506.09985v1) · [VL-JEPA](https://arxiv.org/abs/2512.10942v2)

## First test of the dialogue model

X-50 produced the same correctness at depths 1, 2, 8, and 32. All natural-language formal and Rust cases lacked an eligible proposal. Prose cases took the wrong route. Typed recall, correction, and clarification worked on their registered cases. The next experiment should test whether latent state helps ordinary conversational decisions on tasks where the model has a usable action space. [Frozen V5 results](stability-result.md)

1. **Freeze paired dialogues that require earlier state.** Give two episodes identical final wording and different earlier corrections, missing premises, or observed tool outcomes. The correct action must differ. Add genuine paraphrases that preserve the correct action and distractors that preserve the underlying facts. Keep episode families disjoint across Train, Dev, and Confirm. Bind the expected actions and evidence independently of candidate output.
2. **Measure action selection before rendering.** Give every arm the same unordered, independently witnessed action menu in the controlled diagnostic. Vary menu order and include plausible incorrect actions. Then run matched free-form episodes through the ordinary proposal path. Record whether the correct action was available, whether BARB selected it, whether any required verification passed, and whether the reply preserved it. Grade missing outputs as failures and report the controlled-menu and free-form results independently.
3. **Test both state and objective.** Compare real, reset, and matched wrong-episode latent state with the current turn, action menu, renderer, and tool access held fixed. Also compare against transcript re-encoding and explicit state tracking with the same tool access and comparable inference budgets. To attribute a gain to predictive training, compare the JEPA objective with a matched reconstruction objective under the same data, backbone, readout, and training budget.

Use whole-episode correctness and paired effects as the primary evidence. Count an intervention pair as correct only when both answers are correct for their histories. Report latent prediction loss as a diagnostic. Advancement requires a predeclared gain from the correct state on held-out decisions, an end-to-end check on free-form dialogue, faithful rendering, and measured compliance with the Blade limits. If an explicit state tracker matches BARB, choose harder held families that require combining or revising evidence before claiming a learned-state advantage.

## What this changes for translator work

Treat X-50’s autoregressive T1 translator as a reference comparison. T2 generates tokens in parallel within each block and conditions later blocks on earlier ones. It can inform an investigation of text rendering. The target path should demonstrate useful conversational decisions with the autoregressive generator disconnected. Start with the smallest renderer that makes those decisions visible, then measure whether richer rendering preserves them. [Block Diffusion](https://arxiv.org/abs/2503.09573v3) · [X-50 protocol](protocol.md)

Use Blade for inference and qualification with at most 4,800 MiB of required free device memory and a 3,072 MiB application cap. Use Colab for training under the 200 CU campaign ceiling and the registered launch conditions. Any new training protocol needs its own frozen evaluation and eligibility criteria. [Colab launch protocol](launch-protocol.md)
