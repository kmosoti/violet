# X-00 · GPU worker qualification

**Open as of 18 November 2026.** The latest attempt, `./workflow/qualify-gpu X-00 fedora-r615-admission-20261118`, reached the first 512 MiB synchronous worker and refused before CUDA. The loaded driver was 615.78.08 and admission requires 620.70.06. No gate was emitted. The earlier policy-v1 namespace query returned `Not Supported` with exit zero. [Latest refusal](runs/fedora-r615-admission-20261118/512-sync/worker.json) · [Earlier readback](runs/20261118-policy-v1/limit.json)

Follow the [signed Fedora maintenance procedure](../../workflow/fedora/README.md) once local authorization and the DNF queue decision are resolved. After booting the approved stack, start the current allocation matrix with a fresh ID.

```sh
./workflow/qualify-gpu X-00 <fresh-id> --toolkit /usr/local/cuda-13.5
```

The command runs synchronous and pool allocation trials at 512, 768 and 1,792 MiB, then independently verifies the matrix and emits a current-boot gate on success. The reserved external observer uses 64 MiB of the 4 GB host budget. [Operating limits](../../research/workstation.md) · [Follow-on parity command](../../workflow/README.md#gpu-qualification-and-parity)

## Evidence required for a pass

1. In a reserved window, identify the GPU, driver, worker, allocation APIs and accounting owner. Read back the actual cap for the worker that will execute the backend. For a per-client limiter, verify the client is attached, count context and server overhead attributable to Violet, and restrict the trial to the qualified client topology. A job with multiple independent allowances needs an aggregate bound.
2. Use a low-limit rehearsal first. Demonstrate that a small in-budget allocation succeeds. Confirm that allocation-time refusal follows a change in the configured bound with ample physical headroom, using the same API and worker setup. An OOM caused by desktop usage, fragmentation, or host RAM pressure is inconclusive.
3. At the operating limiter setting of 1,792 MiB and absolute aggregate ceiling of 2,000,000,000 bytes, include warmed context and library overhead. Count weights, gradients, optimizer state, activations, workspaces and allocator caches. Demonstrate a valid in-budget case and refusal of a request crossing the cap. Bound the attempted overshoot in advance so a faulty limiter still leaves the desktop reserve. Release allocations promptly and check recovery. A request that could exhaust the physical GPU is unsuitable for this workstation.
4. Record limit readback, effective worker identity, allocation type, requested bytes, result, GPU and host peaks, physical headroom, and cleanup. A readback from another namespace, an uncovered allocation path, or a successful over-limit allocation leaves the gate closed. Retest after material worker, driver, or backend allocation changes.
