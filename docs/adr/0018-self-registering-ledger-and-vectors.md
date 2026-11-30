# 0018: Self-registering port ledger, golden corpora and vector adapters

Status: accepted (integrator, 2026-11-28)

## Context

Up to seven lanes land through one merge queue. Most queue rejections on
2026-11-27 and 2026-11-28 were merge conflicts, not test failures. Nearly all of
them were in four central lists that every slice appended to:

- `harness/ports.json`, a single 11,000-entry object;
- `harness/runner.py`: corpus imports, `GOLDEN_MODULES` and `GOLDENS`;
- `src/vectors.rs` `VECTORS`;
- `src/main.rs`: one `#[path] mod <name>_vectors;` line per adapter.

Each conflict cost a lane a full cycle (merge, rebuild, re-run, requeue) and
sometimes a gate run.

## Decision

1. **Port ledger split by PHP source.** `harness/ports/<source>.json` holds the
   entries whose key `<kind>:<source>:<name>` names that source, so the tree
   mirrors WordPress (`harness/ports/wp-includes/class-wp-query.php.json`). A
   directory source (`wp-includes/rest-api/`) uses `_directory.json` inside
   that directory. `harness/ports_store.py` and `wprs parity` read the legacy
   `harness/ports.json` (if present) plus every file under `harness/ports/`,
   and reject a key that appears twice. The legacy file is still read so
   existing harness tests and old checkouts work.
2. **Self-registering corpora.** A `harness/*_corpus.py` that defines
   `GOLDEN_SCRIPT` is imported by `discover_golden_corpora()` in runner.py and
   added to `GOLDEN_MODULES` and `GOLDENS`. Redefining an already registered
   golden function is an error.
3. **Self-registering vector adapters.** build.rs declares every
   `src/vectors/*_vectors.rs` carrying the `//! wprs: auto-vector` marker as a
   module and lists it in `AUTO_VECTORS`. `vectors::run` falls back to it after
   `VECTORS`. The duplicate-name unit test covers both tables.

Existing explicit entries stay as they are. New work uses the self-registering
form. `rest_endpoints_batch2` was converted as the reference example.

## Consequences

- Two lanes only conflict on the ledger when they port the same PHP file.
- The comparator, the gate and verdicts are unchanged. This changes only where
  registrations live. The split ledger loads exactly the same 11,195 entries,
  and `wprs parity` produces identical rows.
- Branches that still edit `harness/ports.json` get a modify/delete conflict
  when they merge main. `python3 harness/ports_store.py migrate-merge` moves
  only the entries the branch changed since the merge base, unioning case
  lists and keeping the branch's `rust` value.
