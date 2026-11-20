# Bolmo 1B and OLMo 2 1B continuation likelihood

OLMo 2 scored all eight fixed WikiText-2 test continuations in the [protocol](protocol.md). Its native canonical subword path assigned 143.472246 bits to 215 original UTF-8 continuation bytes, or 0.667313 bits per byte across 55 tokens. The case boundaries passed exact token-sequence alignment and byte round trips.

| Release and CPU path | Cases | Weight bytes | Worker peak bytes | Elapsed (s) | Bits per byte |
| --- | ---: | ---: | ---: | ---: | ---: |
| OLMo 2 1B, FP32 eager canonical subword path | 8/8 | 5,939,687,552 | 5,854,846,976 | 15.277 | 0.667313 |

On the Intel Core i7-10750H worker, OLMo 2 took 1.247 s to initialize the model and tokenizer after imports, 2.039 s for the first case and a median of 0.701 s for the subsequent cases. The worker peak includes charged filesystem cache and other descendants. It used four physical cores, an isolated sandbox, and a 16 GB no-swap memory cap.

The first Bolmo attempt stopped while importing the upstream mLSTM package, which imports Triton type definitions on the CPU path. The second passed weight loading and stopped during offline Dolma2 tokenizer initialization because Transformers 5.14.1 requested a model configuration even for the tokenizer-only release. Both failures, with their peak charges and terminal logs, remain in the local archive. The third protocol revision supplies a local class declaration matching the pinned Dolma2 release's tokenizer class. [Protocol](protocol.md) · [Input manifest](inputs.sha256)
