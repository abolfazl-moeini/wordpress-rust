# ADR 0007: Request-owned default object cache

Date: 2026-11-15

## Context

The options layer needs WordPress's object-cache behavior before it can preserve
alloptions/notoptions semantics. SPEC requires owned request state and eventual
process-wide caching with explicit invalidation. The pinned default cache is a
request-local backend; it ignores expiration and force, and preserves false/null
hits separately from misses.

## Decision

Add wprs-cache::ObjectCache to Ctx. Own all groups, values, blog prefixes, global
group membership, counters and suspension state per request. Match the default
backend from cache.php and class-wp-object-cache.php, including numeric group
renumbering, group normalization, bulk result keys, PHP numeric arithmetic,
integer overflow and the distinct flush_group behavior for empty group names.
Return owned cloned values; Rust's plain data objects never invoke constructors.

This layer does not substitute for the process-wide backend and invalidation
required later by SPEC. The current Ctx initializes single-site state; multisite
configuration/bootstrap remains open. No HTTP dispatch path is enabled by this
slice. Invalid keys return an explicit InvalidKey error: the diagnostic hook
adapter remains unimplemented and invalid-input WordPress wrapper parity is not
claimed. Deprecated reset and magic object property APIs remain open.

## Evidence

256 deterministic programs run actual pinned wp_cache_* APIs, comparing results,
found flags and counters with an independently implemented Rust interpreter.
Programs cover CRUD, false/null hits, bulk operations, numeric strings/overflow,
suspension, group flush, supported features and isolated multisite class state.
The multisite scenarios are class tests, not full multisite installation evidence.
Separate Rust tests verify value-copy behavior, cross-request isolation and
explicit invalid-key rejection. Existing conversion/storage suites regress the
shared numeric scanner. The normal harness validates corpus source/version,
count and exact IDs before emitting suite:cache evidence.
