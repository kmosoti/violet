# Running Violet on the shared Fedora workstation

Email, work applications and other coding harnesses have priority. Use a single manually started Violet worker. Short CPU jobs are the daily default. GPU tests belong in a chosen quiet window. A free-memory reading, an inactive display on the NVIDIA card, or a screen lock alone cannot establish that such a window is available.

## Measured starting point

| Resource | Observation on 17 November 2026 | Implication |
| --- | --- | --- |
| Host | Fedora Workstation 44, kernel 7.2.13-200.fc44, systemd 259, i7-10750H with 6 cores and 12 hardware threads | Background CPU quota is expressed relative to one logical CPU. |
| RAM | 31.2 GiB kernel-visible, about 22.0 GiB available in the sample. About 5.5 GiB of swap was already occupied. | Use available RAM and current pressure at admission. Occupied swap alone does not measure active swapping. |
| GPU | GeForce RTX 3060 Laptop, 6,144 MiB total, 5,795 MiB free at sampling, compute capability 8.6, driver 615.78.08, CUDA driver interface 13.4 | Treat free VRAM as transient. The compiler `nvcc` was absent from the sampled shell path. Backend buildability remains open. |
| Controls | The user manager exposed CPU, I/O, RAM and task-count controllers. The transient worker showed the requested CPU and memory limits. Its GPU cap query reported `Not Supported`. | CPU control readback is available. GPU allocation enforcement and desktop responsiveness under load require separate evidence. |
| Storage | About 304 GiB free on the workspace volume and 222 GiB on the mounted ext4 `/data` volume | Keep the small KB and receipts with Violet. Use a project directory on the mounted data volume for bulk artifacts when needed. |

The receipt records the time, units, commands and scope of the observations. [Host receipt](../knowledge/workstation.json)

## Proposed starting limits

These are conservative starting values for Violet. Only the daily CPU worker settings have been read back here. Adjust the limits down when normal work feels slower.

| | Daily CPU work | Reserved batch window |
| --- | --- | --- |
| Work | KB queries and rebuilds, small fixtures, symbolic retrieval, short simulations | Larger CPU checks or compilation, X-00 qualification, then qualified model trials |
| Concurrency and CPU | One Violet worker, 50% of one logical CPU, one compute thread | One Violet worker, at most 200% CPU, two compute or build threads |
| Host memory | Throttle at 768 MiB, hard ceiling 1 GiB, zero worker swap | Throttle at 3 GiB, hard ceiling 4 GiB, zero worker swap |
| Time and I/O | Up to 5 minutes per worker, low CPU and I/O priority | On AC power, up to 15 minutes per chunk, checkpoint at least once a minute where possible |
| GPU | CPU-only program, CUDA visibility empty | One qualified GPU worker. Start with the smallest viable workload. Absolute device allocation ceiling is 4,096 MiB across its allocations. |
| Storage | Small inputs and receipts, up to 100 MiB new output per batch | Estimate output first. Initial allowance is 1 GiB per chunk. Reuse measured build caches. |

**Admission.** Before a batch, require available host RAM to exceed the worker maximum plus an 8 GiB interactive reserve. Leave at least 20 GiB free on the actual output volume after projected writes. For GPU work also leave at least 1,536 MiB of *currently free* physical VRAM after the proposed incremental peak, including qualification-probe overhead. Recheck before every chunk. Skip the chunk when another GPU user is active or its headroom is uncertain. Hardware pressure readings, reserves, and byte estimates are admission checks. The CPU and RAM cgroup maxima are enforced bounds. Disk estimates, I/O weights and idle I/O priority do not enforce a byte quota.

**Yield and recovery.** End the current chunk if a meeting or coding job needs capacity, interaction becomes sluggish, available RAM falls below the reserve, power changes to battery during batch work, thermal throttling persists, or another GPU workload needs the card. Check headroom during the chunk as well as at entry. Use bounded kernels and short checkpoints. A synchronous GPU call may delay cancellation. Stop Violet's own service, retain the last complete checkpoint, and mark the attempt interrupted. Stop immediately if responsiveness needs it. A later resume starts with a fresh preflight.

Before increasing a budget, compare the same short foreground action with the worker stopped and running during representative daily use. Record elapsed time, aggregate memory/I/O pressure and any noticeable delay. A reproducible slowdown or an interruption to normal work calls for a smaller chunk or a reserved window. Record timings and aggregate counters only.

## Reproduce the daily profile

From the Violet directory, this command checks the research index in a transient user service. The fixed unit name also prevents a second instance of this command from running concurrently. The blank CUDA device list applies to cooperative CUDA programs. Use CPU-only code for daytime runs.

```sh
systemd-run --user --unit=violet-research --quiet --collect --wait --pipe --same-dir \
  -p CPUQuota=50% -p CPUWeight=10 -p Nice=10 \
  -p MemoryHigh=768M -p MemoryMax=1G -p MemorySwapMax=0 -p TasksMax=32 \
  -p IOWeight=10 -p IOSchedulingClass=idle \
  -p RuntimeMaxSec=5min -p TimeoutStopSec=5s -p KillMode=control-group \
  -E CUDA_VISIBLE_DEVICES= -E OMP_NUM_THREADS=1 -E OPENBLAS_NUM_THREADS=1 \
  /usr/bin/python3 -B knowledge/build.py --check
```

Use `systemctl --user stop violet-research.service` to stop this worker and its children. For an experiment, substitute its bounded foreground command, write durable results to the study directory, and keep subprocesses in the service. Long builds must share the same limits as training. [systemd resource control](https://www.freedesktop.org/software/systemd/man/259/systemd.resource-control.html)

## GPU admission is a separate decision

The tested user-service leaf lacked `dmem.max` and `misc.max`. Its read-only namespace query returned exit code zero alongside the text `Unable to get memory limit: Not Supported`. Treat that as an unavailable readback on this path. A different worker configuration or a documented single-client MPS limit needs its own accounting and allocation test. System-wide driver, power, clock, and display changes are outside the shared-workstation profile. Ordinary MPS client limits and cgroup device-memory limits have different accounting scopes. Managed or shared allocations require explicit coverage before a backend can use them under the cap. [NVIDIA R615 memory partitioning](https://docs.nvidia.com/deploy/mps/615/mpsv3-memory-partitioning.html) · [X-00 qualification protocol](../experiments/X-00/README.md)
