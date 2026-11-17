# Local release comparison

`compare.py` runs ApacheBench against two release binaries using the same
isolated smoke fixture. Run from the repository root while this checkout's
harness is idle. Use a private copy of its `harness/.local/wprs.toml` with
`pool_max = 16`; keep its credentials private. The helper owns and stops each
server it starts, chooses a free port, and uses the fixture's logical Host.

```sh
python3 harness/bench/compare.py \
  --before harness/.local/wprs-before-theme-cache \
  --after target/release/wprs \
  --config harness/.local/theme-cache-bench.toml \
  --output harness/.local/theme-cache-bench.json
```

The default is three runs of 100 requests at concurrency 1 and 10, following
ten warm-up requests per URL, with ten server workers. Results include raw
ApacheBench output, binary hashes, host information and response body hashes.
The helper rejects failed responses and differing before/after sampled bodies.
There is no page cache. This does not implement the SPEC scale-fixture/PHP
performance acceptance benchmark.

On 2026-11-17, Apple M1 Pro/macOS, comparing `8cfceeb` with the prepared
theme.json cache slice gave these median requests per second. Other worktrees
were active on the host; use these as local directional measurements.

| URL | Concurrency | Before | After |
| --- | ---: | ---: | ---: |
| Home | 1 | 12.48 | 15.57 |
| Single post | 1 | 9.73 | 12.05 |
| REST posts | 1 | 38.70 | 38.65 |
| Home | 10 | 56.18 | 84.15 |
| Single post | 10 | 47.08 | 65.21 |
| REST posts | 10 | 245.78 | 244.64 |

Sampled response bodies matched byte for byte. Remaining allocation costs in
hook arguments, PHP values and block rendering have not been optimized here.
