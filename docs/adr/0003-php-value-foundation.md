# ADR 0003: PHP value and function-vector foundation

Date: 2026-11-15

## Context

WordPress functions and hooks accept dynamically typed values. Rust conversion
rules differ from PHP, particularly around strings, arrays and integer overflow.
The first function slice needs explicit PHP semantics before higher-level ports.

## Decision

Use the `wprs-php` crate for owned dynamic values: null, booleans, signed 64-bit
integers, double precision floats, byte strings, insertion-ordered arrays and
plain objects. Array keys retain integer/string identity after PHP's canonical
integer-string coercion. Objects are data and never instantiate PHP classes.
Request values remain owned; the crate introduces no request globals.

Keep JSON-lines function replay as development tooling. Its decoder follows
PHP `json_decode(..., true)`, so objects in the transport become associative
arrays. This transport does not represent arbitrary byte strings, PHP objects,
nonfinite numbers or the stored JSON codec required by SPEC §5.3. Those require
separate coverage as their consumers are implemented.

Record a function suite as verified only after every vector in its pinned,
complete corpus passes. The harness validates the corpus version, function,
source, count and exact case IDs before producing aggregate evidence. Individual
vectors remain available for reproducing failures. CI also replays the committed
corpora directly against the Rust functions.

## Alternatives

Native Rust casts fail PHP numeric-prefix, overflow and truthiness semantics.
Using JSON values as runtime values loses byte strings and PHP array keys.
Listing thousands of vector IDs in each ledger row obscures the evidence;
validated aggregate suite IDs preserve compact, reproducible ledger entries.

## Consequences

This establishes the conversions needed by `absint` and `wp_validate_boolean`.
It is not a complete PHP runtime. Array operations, object behaviors, additional
casts and stored JSON encoding remain future slices and need oracle coverage.
