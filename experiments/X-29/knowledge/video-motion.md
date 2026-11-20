# A temporal input changed the released V-JEPA 2 classifier

Four public Something-Something V2 validation clips were each presented twice to the released V-JEPA 2 video encoder and classification head. The two views used the same source clip and preprocessing. One retained the ordered frames. The control repeated a single frame at every position. An independent reader compared the frozen predictions with the official labels.

With ordered frames, the correct action was first on three of four clips and among the first five on all four. With a single frame repeated, no correct action appeared in the first five. All four source-pixel checksums matched inside their pairs, and the encoder output changed on each pair.

The control removes motion and most frame content together. It establishes sensitivity to these two input conditions on four clips. Reversing or permuting the same frames would further distinguish temporal order from access to several distinct frames. Training-set overlap with these four clips is unresolved. [Native video protocol](../video-control/README.md)
