# H1 second development candidate

## Visible regression

| Source-native visible development input | Flat off | Flat on | Structured off | Structured on | General control |
|---|---:|---:|---:|---:|---:|
| ConceptARC, 16 tasks | 0/16 | 4/16 | 0/16 | 4/16 | 0/16 |
| COGS, 84 official development sentences | 82/84 | 84/84 | 82/84 | 84/84 | 82/84 |

The enabled ARC search produced 12/48 correct grids, 11 abstentions and one
invalid program execution per serialization. Its complete-task rate was 4/16.
Both source and transformed targets were correct for 4/16 palette pairs and
3/16 horizontal-reversal pairs. It retained the generated no-op and changed-rule
pair. COGS repaired all 12 visible passive-recipient omissions and achieved
84/84 exact with both serializers. It passed the passive, argument-swap and
whitespace controls. The complete status record contains 1,105 attempted
calls, 1,028 answers, 71 abstentions and six invalid programs. All 663
direct/control outputs across the two tasks and their variants reproduced the
first version's status, predictions and program payloads exactly.
[Visible regression results](visible-results.json)

These roots informed the second candidate. The visible regression took
145.868 seconds at 29,032,448 peak bytes. The trained lexical artifact and
scorer match the first version. The executable is pinned at
`4d1b792cb2ad9e0b48b49183e0b3793b82601844`, with binary SHA-256
`b2556798a69844f7986a7f09443cceba5495bd57cc8e274b41f4c130e5a34128`.
The visible request SHA-256 is
`21edfb33b21ebafd51a7ba02349af47b91469f9840116922f1e5612a4de4ffef`.
The prediction SHA-256 is
`411c25700c11c51f74576ba68c1a48bdc60b83783e72db40e4a3b9d13b5ee829`.
The receipt SHA-256 is
`81db0c162e3703cf075971d134ec4ed9d697de196cb843b45481149a9572bdaf`.

## Retained infrastructure attempts

The first Rust 1.100 build failed because vertical tiling called a slice
operation requiring `Copy` rows. The corrected executable clones the rows in
the same order. The failed build preceded inference and is archived with
receipt SHA-256
`488a1e30fed78aa3d25256acd24188a77bb83b3d2f9bbca04492525d31af0bb8`.

The first fresh manifest delivered an object wrapper around the three flat
COGS arms' sentence strings. That document shape fell outside the frozen
candidate contract and caused 252 mechanical abstentions. No grade was
opened. The entire first paired fresh attempt is unavailable for selection.
The unavailable request digest is
`c070f0e59846defab05b973a372d2a4a8efd049f5782aaabb8384122f1fc8c44`.
The retained prediction digest is
`3553df0de974f183f2d05102a2300a59c4da30120d78135366df332a74f09b9b`.
The answer-free projection checker validates all paired representations and
rejects that wrapper before candidate execution.
