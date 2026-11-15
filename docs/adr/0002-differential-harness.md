# ADR 0002: Differential harness and initial Rust HTTP target

Date: 2026-11-15. Status: accepted.

## Context

The spec requires a failing differential baseline before porting subsystems,
function goldens from the pinned source, and a generated symbol ledger. Docker
is deferred and the native oracle is already available.

## Decision

Use Python to orchestrate native services, compare HTTP and write JSON reports.
Use pinned html5lib/tinycss2 for HTML5/CSS comparison and canonical XML from the
standard library. Behavioral normalization is enumerated in harness/NORMALISE.md.
Do not mask nonces, timestamps, session tokens or arbitrary content by default.
The same Host header and fixture site URLs are used for both HTTP targets.

Use PHP scripts exclusively inside the harness to build fixtures through the
pinned WordPress APIs, transfer/compare disposable databases and inspect reference
symbols with token_get_all and reflection. Serialized objects are never
instantiated by the transfer tool. The server does not depend on these scripts.

The initial corpus is a smoke fixture. Full unit-content, scale, multisite,
locale/theme/permalink matrices remain required; the smoke baseline is not a
claim that those broader fixtures have been verified.

Use axum/tokio for HTTP and a fixed rayon pool for synchronous dynamic requests.
Request-owned Ctx values move into that pool; immutable Boot state is shared.
Until a path is ported, it returns HTTP 501 with a logged missing function.
Development health is /__wprs/health, consistent with the operations requirement.

`wprs parity` reads generated JSON only. Source inventory production is harness
work; neither the server nor its build parses PHP. Track source functions,
classes/methods, literal/dynamic hook expressions and core block definitions;
supplement with runtime REST methods, XML-RPC methods, AJAX callbacks/actions and
the installed WP-CLI 2.11.0 command tree. Reflection cross-checks loaded lexical
declarations and identifies trait-expanded methods. Admin entry files include
network and user admin; dynamic screens will be refined as admin is ported.

## Alternatives

- Rust-only self-authored unit expectations: cannot establish WordPress parity.
- Pretending unfinished HTTP cases pass: violates the spec and hides coverage.
- A PHP subprocess in the server for unported paths: violates the product design.

## Consequences

The baseline suite intentionally exits 1 for unimplemented behavior. CI can
verify current Rust checks, replay versioned goldens, and test comparator
invariants while all failing HTTP results remain visible. A comprehensive report
is separate from one-case reproductions. No correctness or performance claim is
made beyond the explicitly recorded test evidence.
