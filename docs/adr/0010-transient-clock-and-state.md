# ADR 0010: Transient state and observed-clock verification

Date: 2026-11-16

## Context

Pinned option.php implements ordinary transients through option rows and lazy
expiration, with an object-cache route during installation/external-cache use.
Tests must compare actual WordPress behavior without changing its time() calls,
sleeping until expiry, masking timestamp fields or executing PHP in the product.

## Decision

Add wprs-options::transients get/set/delete using the owned option/cache/hook
context. Supply Unix time through TransientContext; the production Ctx reads the
system clock and replay contexts use the oracle's recorded time. Keep before/after
filters/actions, timeout preservation, first-timeout recreation, false/null cache
behavior, and the conditional orphan-timeout deletion from the source.

Port scalar/array timeout comparisons used by this path; object diagnostic and
non-numeric arithmetic adapters remain explicit errors. A registered legacy
setted_transient callback is rejected before writes until deprecated-hook
notification support is ported. The default object cache remains request-owned;
external-cache flag cases verify routing through that reference class, not a
persistent backend's TTL guarantees. Expired-transient batch cleanup, deprecated diagnostics and process-wide
caching remain future work. Single-site site transients were added on 2026-11-16
using the same observed-clock/context contract, with their distinct hook,
priming and timeout behavior preserved. Multisite remains deferred.

## Evidence

267 programs execute the actual pinned transient APIs on a temporary options table.
Each program captures PHP time before/after its entire execution. A program that
crosses a second boundary is rerun from an empty table/cache; ten failed attempts
are an infrastructure error. Record both observations and retry count. Every
program must be present, both timestamps must equal its recorded replay clock,
and no retry-limit failure can produce suite evidence.

The corpus compares results, ordered hook arguments, query categories, every
option column (with semantic stored-value decoding), IDs and next auto-increment
state. It covers negative/zero/future expiry, equality at time(), malformed and
structured timeout values, updates and recreation, preserved timeouts, orphan
rows, filters, reentrant reads, zero/UTF-8/max-length names, and installation/
external-cache routing. Include both bare tables and an autoloaded anchor: the
reference's no-autoload fallback loads every option and can skip a timeout check.
This odd behavior is preserved, while anchored cases prove actual lazy expiry.

A live transients-check runs the production Ctx and SQL adapter against a derived,
connection-local temporary table. Compare with the actual PHP API sequence,
check timeout seconds against its observed before/after interval, require an
expired negative TTL, preserve timeout bytes when expiration is omitted, compare
cached/fresh structured values and verify final rows. Drop the temporary table
on success/error; the driver resets it on connection release as well. A strict
12-table fixture/schema comparison after the probe proves the real site is intact.
The original database is ownership/version checked before deriving the test store.

Four Python evidence tests reject unstable clocks, wrong scalar metadata types,
retry exhaustion, missing/truncated outputs and partial-suite claims. A Rust guard
test proves the deferred legacy-hook path cannot mutate the database/cache.


36 targeted site-transient/priming programs extend the original 267 to 303. They
cover autoloaded expiry, strict clock equality, the three no-timeout update keys,
filtered values/expiration, orphan rows, installation/external cache routing and
site-option priming. Production-Ctx evidence also includes site-transient expiry,
structured fresh reads and timeout preservation. Generated option/transient
corpora now use one case per line to reduce storage and review noise; no expected
values, scalar types, original programs or failures were removed.
