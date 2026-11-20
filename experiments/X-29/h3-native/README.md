# H3 native environment admission

The native adapters expose public LongMemEval histories and ScienceWorld observations. Development fixtures qualify the interfaces and measure scoped local policies. Keep benchmark labels, official gold actions, and independent custody manifests outside candidate processes. Run local compilation and execution through the bounded Fedora worker with the campaign queue lock.

## Source staging

[Source and runtime digests](source-manifest.json) bind the cleaned S file and official QA evaluator, as well as ScienceWorld's JAR, wrapper, task definitions, and runtime. The ScienceWorld JAR reports version 1.3.0. The Fedora setup uses the pinned upstream Python wrapper with Py4J 0.10.9.9 and OpenJDK 25.0.5. Generate the wrapper's version module from the JAR manifest as the upstream build does. Keep dependencies and releases in the public-source staging archive.

ScienceWorld's inventory command enumerated the run-time train, development, and test variation IDs for all 30 task templates in the pinned JAR. It generates no gold paths and records no task states. The development episode plan uses native dev indices 14 for `boil` and 150 for `find-plant`.

## LongMemEval

`project_longmem.py` verifies the exact released source digest and projects custodian-selected development IDs. It preserves message text and chronological order with stable ordering at equal timestamps. The input file is trusted staging material. It contains history and question and is kept outside candidate mounts.

Build the Rust 1.100.0 pager with the checked-in lockfile. Pass it the answer-free staging projection and a fresh output path. Each `root-*/flat` or `root-*/structured` directory holds one JSON array file per serialized page. Deliver the same ordered page sequence once per arm. The flat array's fields are session ordinal, turn ordinal, timestamp, speaker, opaque source ID, and original content. The structured object carries the same fields and values. The larger of the two serialized page sizes sets each common boundary. Keep up to 4 KiB for the bounded state read and 1 KiB for the outer instructions and request envelope. The caller checks the entire request against 32 KiB. The first phase opens page files only. After ingestion and restart, the second phase opens a separate question-only file. `admission.json` records per-root page counts and canonical ordered-record digests.

The pinned official evaluator scores text through an OpenAI-compatible completion model under the source question-type and abstention rubric. An official QA score requires a separately qualified independent blind scorer and the frozen comparison. Record adapter, baseline, and reset diagnostics separately.

## ScienceWorld

`scienceworld_bridge.py` starts the exact JAR with no simplifications or gold-path generation. Before each action it emits step, public task instruction, exact latest observation, previous action, and observed reward, in an array or object. It receives one UTF-8 JSON line of the form `{"action":"look around"}`. The bridge charges each submitted attempt and limits the request to 32 KiB, reply to 8 KiB, step count to 50, and call duration to 120 seconds within the episode limit. The trusted host retains raw native scores and trajectories. The candidate receives observations and responds through pipes inside its offline sandbox.

`run_scienceworld.py` runs the two reserved development variations in each flat/structured representation and each local observation policy. It compares the heuristic with a passive read-only floor, pins the bridge and candidate revisions, hashes the preserved trajectories, and checks equal reset observations within each pair. This is a development comparison using scoped policies.

For a future registered scored run, apply the prospectively approved SW-v1 endpoint. The pinned simulator emits raw `-100` for terminal task failure. Preserve that value and count terminal failures separately. Map the corroborated failure sentinel to progress zero and success zero. For native scores in `[0,100]`, progress is the final score divided by 100. A successful completion requires the simulator's goal-completion flag and no failure. Quarantine any unexpected score or uncorroborated sentinel. Preserve the original raw development diagnostics.
