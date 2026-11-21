# X-31 source and replay qualification

All six [source editions](sources.json) passed stream validation. The three creator titles are the original public YouTube releases, acquired without a browser login. The 3Blue1Brown lesson's case-sensitive video ID is `kYB8IZa5AuE`. The registered media remain in the private archive.

The [live-browser probe](browser/README.md) also played the exact Veritasium video for about 12 seconds. It captured all 20 targeted video frames and one approximately eight-second span of real audio on an isolated sink. The maximum observed alignment residual between sampled player and wall clocks was 14.436 ms, excluding buffering uncertainty. This exercise qualifies a short live viewing route.

The native dataset worker fetched 80 selected complete members from the official Perception Test archive using verified HTTPS byte ranges. The independent assessor reproduced the selection, official options, and 16-development/64-held split. Seven selected clips had published frame cuts. The full archive is about 75 GB in decimal bytes.

NOAA's first observation attempt processed all 17 windows and produced 50 speech reports and 17 visual reports. A fresh process reproduced the journal export byte for byte. The export contains 67 observations and 23 provisional claims. The observation attempt was `x31-publisher-noaa-observe-01`, and its event stream SHA-256 was `64398ea9dd6fe82872a000f566483429c741f9a079e9c16cbbce0a4faa3f401c`.

The initial Perception Test development split returned all 64 requested responses across 16 clips and four arms. Question only scored 7/16, timecoded speech scored 5/16, flat speech and vision scored 7/16, and the journal scored 8/16. The assessor reconstructed all 64 prompts from answer-free inputs and replayed all 16 journals. A subsequent label-free comparison of the frozen development prompts and outputs found that the journal arm included an empty proposals field in 13 cases. The output differed from flat in two of those cases. All three cases with actual proposals produced the same answer as flat. The initial development scores bind to SHA-256 `03391d258f2cdc390783cdd49eeabbd41816361fcefaeea803b3aed90907d26a`.

The held queue was stopped before any held inference. The prospective correction removes the empty field from the journal prompt and reruns only the developmental answer stage on the sealed reports and journal replay. The selected clips, options, model, and token bounds stay fixed. The initial development grade records the original prompt sensitivity. The 64 held clips under the corrected protocol supply the native decision grade.

Compare film answer accuracy and evidence entailment using the independently sealed film grades.
