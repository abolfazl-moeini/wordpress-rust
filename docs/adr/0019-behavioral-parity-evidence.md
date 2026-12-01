# 0019 Behavioral evidence for verified ports

Status accepted, 2026-12-01

## Context

The ledger in ADR 0018 counted a port as verified when all of its cited
case IDs passed. This gave credit to existence checks, fabricated reference
outputs, and implementations used only by the differential harness.

## Decision

A port counts as verified when every cited case passed and at least one of
those cases compares the pinned WordPress implementation of the named
symbol with the corresponding Rust behavior. The named Rust implementation
must be reachable through a production entry point, such as a request handler,
a registered callback, or a shipped command.

A test can capture a result, response, state change, or hook emitted by
WordPress. For a hook, exercise the WordPress path where the hook originates.
Calling the hook from the test itself shows what the dispatcher does.
Existence checks, hard-coded PHP statuses or invocation counts, copies of
WordPress logic in the PHP fixture, and self-asserted success flags compared
with constants provide no behavioral evidence. A suite can cover several
symbols when a comparison in that suite exercises each credited symbol.

Use an optional nonempty `"unverified"` reason to keep the Rust pointer and
case history for an unsupported claim. `wprs parity` reports the entry as
implemented and shows the reason. Preserve the field when updating or merging
ledger records. Remove it explicitly once the replacement evidence and the
production call path meet the rule. Single-site comparisons can verify the
behavior of a network admin entry with multisite disabled. Enabled multisite
behavior remains deferred under ADR 0011.

## Enforcement

The ledger check recognizes reviewed non-behavioral case and source
combinations and known harness-only paths. The complete smoke gate checks
that active smoke citations occur in the fresh report. It also compares
the normal linked binary with a build that omits the development commands.
It rejects an active non-WP-CLI claim when it can prove that the named Rust
function was discarded by the app-only link. Family-specific evidence from
unit and scale is checked for a passing result by the report generator when
those reports are supplied. A marked entry
may retain stale IDs for history. Without a passing result for every cited
ID, the report generator continues to count the entry as implemented.

Reviewers still have to confirm that a comparison exercises the specific
symbol, including in mixed suites, and trace Rust pointers that the linker
check cannot resolve conclusively. Retained symbols cannot establish that
a cited case executes the code or recognize fabricated reference outputs.
See the [compiler reachability audit](../compiler-reachability-audit.md)
for the command, results, and limitations.
