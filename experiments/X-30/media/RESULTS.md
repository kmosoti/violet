# X-30 audiovisual qualification

Zero of the three requested public episodes were enrolled. The source check found creator references, but no authorized complete audio-and-video files for these runs. Public episode accuracy, transfer, and content coverage are therefore unmeasured. [Episode roster](availability.json)

## 35-second synthetic clip

| Stage | Observed |
| --- | --- |
| Chronological projection | 2/2 windows through 35 seconds. Four contact samples per window, two native clips, four bounded audio chunks. |
| Speech | 2/4 chunks decoded. The two silent chunks returned nonfinite embeddings and were unavailable. The first speech chunk preserved spatial color associations while misnaming the shapes. The tail speech was mistranscribed. |
| Still vision | 2/2 reports returned. The first named two colors without their positions. The tail described the contact sheet format. |
| Native temporal features | Both of two same-frame reversals changed features. The pooled forward/reverse cosine similarities were 0.999331 and 0.998518. This establishes representation sensitivity on these clips. |
| Text-to-state bridge | One of four reports yielded two provisional color bindings, all in the first window. Two reports yielded abstentions and one output was invalid. No learned binding was reviewed or accepted. |
| Independent RGB control | 8/8 contacts yielded a unanimous dominant hue per side within each window. The Rust journal returned known left red at 30 seconds and known left green at 35 seconds. Right remained blue. |
| Rendered state | Two independently invoked SmolVLM reads of draft-state SVG projections returned descriptions of their structure. Neither stated the held green revision. |
| Earlier-audio shift | One of three planned question pairs had the necessary reports for a paired output. Holding the vision report fixed and changing audio did not change that pair’s incorrect answer. |

The final color revision was recovered by a bounded pixel algorithm and independently admitted to the typed state. The general-purpose learned adapters missed it. The distinction isolates a perception and translation bottleneck on this simple fixture. The native reversal metric has no semantic interpretation and the audio-shift control has only one eligible pair.

Run receipts are named `media-native-qualification-02`, `media-extraction-qualification-03`, `media-pixel-control-01`, `media-audio-shift-01`, and `media-state-qualification-03`. No full episode or held answer text is included in the versioned evidence.
