# X-00 · GPU worker qualification

**Open as of 18 November 2026.** The research worker read back a RAM limit of 3,999,997,952 bytes and zero swap. Every visible CPU bandwidth control reported `max`. NVIDIA's namespace limit query again returned `Not Supported` with exit zero. The leaf lacked both device memory controller files. These observations leave allocation-time GPU enforcement unqualified. [Worker receipt](runs/20261118-policy-v1/worker.json) · [GPU readback](runs/20261118-policy-v1/limit.json) · [Operating limits](../../research/workstation.md)

To repeat just the readback, choose a fresh run directory and execute both commands from the Violet root.

```sh
run=experiments/X-00/runs/my-readback
./workflow/run-cpu --receipt "$run/worker.json" -- python3 -B experiments/X-00/preflight.py "$run/limit.json"
```

## Evidence required for a pass

1. In a reserved window, identify the GPU, driver, worker, allocation APIs and accounting owner. Read back the actual cap for the worker that will execute the backend. For a per-client limiter, verify the client is attached, count context and server overhead attributable to Violet, and restrict the trial to the qualified client topology. A job with multiple independent allowances needs an aggregate bound.
2. Use a low-limit rehearsal first. Demonstrate that a small in-budget allocation succeeds. Confirm that allocation-time refusal follows a change in the configured bound with ample physical headroom, using the same API and worker setup. An OOM caused by desktop usage, fragmentation, or host RAM pressure is inconclusive.
3. At the active aggregate ceiling of 2,000,000,000 bytes (at most 1,907 MiB for an integer-MiB setting), include warmed context and library overhead. Count weights, gradients, optimizer state, activations, workspaces and allocator caches. Demonstrate a valid in-budget case and refusal of a request crossing the cap. Bound the attempted overshoot in advance so a faulty limiter still leaves the desktop reserve. Release allocations promptly and check recovery. A request that could exhaust the physical GPU is unsuitable for this workstation.
4. Record limit readback, effective worker identity, allocation type, requested bytes, result, GPU and host peaks, physical headroom, and cleanup. A readback from another namespace, an uncovered allocation path, or a successful over-limit allocation leaves the gate closed. Retest after material worker, driver, or backend allocation changes.

The imported no-cap baseline is observation only. Begin with an already available worker-scoped mechanism. Keep any test that requires system-wide reconfiguration outside the daily-use plan. [Original X-00 card and hardware envelope](../../source/Post-AR%20Experiment%20Plan.md#3-hardware-and-scientific-acceptance-envelope)
