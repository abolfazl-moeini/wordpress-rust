# ADR 0004: Guarded JSON storage

Date: 2026-11-15

## Context

SPEC §5.3 replaces PHP serialization for structured option/meta values while
retaining PHP's scalar database strings. Literal JSON-looking strings must be
protected from accidental decoding. The fixture transfer already implements
this approved format, but the Rust product needs its own codec.

## Decision

Implement `encode_stored` and `decode_stored` in `wprs-php`. Keep the PHP test
adapter in `harness/php/stored-values.php` shared by fixture transfer and vector
generation. Read `maybe_serialize`, `maybe_unserialize` and `is_serialized` in
the pinned `wp-includes/functions.php` before implementing their specified JSON
adaptation. This codec does not read PHP serialization and is not recorded as
verified parity for those unchanged WordPress functions.

Lists encode as JSON arrays. Other arrays encode as JSON objects with insertion
order and canonical integer keys restored on read. Object values become plain
maps with `__php_class` and `__php_properties`, matching the harness's existing
serialized-object representation. Such maps are never promoted into executable
objects. There is no reserved-key dispatch or class constructor.

Read only complete JSON documents whose first byte is `{`, `[` or `"`. All other
values remain byte strings. Quote any plain string the reader would decode.
Scalar null/false use empty text, true uses `1`, integers use decimal text and
floats use PHP 8.3's default scalar precision of 14 significant digits. Structured
floats retain JSON precision. Raw byte strings round-trip; invalid UTF-8 inside
JSON and nonfinite structured numbers return explicit errors.

Match the harness's PHP JSON decoder depth setting of 512 (511 nested
containers). Reject deeper structured writes explicitly; deeper candidate reads
remain raw strings. Preflight depth before parsing. Use serde_stacker and stacker
for bounded-depth processing on normal worker/test stacks. The crate continues
to forbid unsafe code in its own implementation. Enable serde_json's precise
float parser to preserve numeric round trips. Preserve large numeric tokens
until PHP-style conversion, including JSON exponent overflow to infinity; a
subsequent structured write of nonfinite values remains an explicit error.

## Alternatives

Using Rust Display for scalar floats differs from PHP's database text at rounding
and exponent boundaries. Treating every valid JSON scalar as structured changes
ordinary string/numeric metadata. Tagging every stored value would change the
fixed JSON shape and scalar SQL semantics required by the spec.

## Consequences

The shared PHP adapter provides 2,048 storage vectors independent of the Rust
implementation. Generated round-trip tests cover ordered arrays, integer-like
keys, nested values, arbitrary byte strings and JSON guard strings. These are
codec evidence, separate from WordPress function parity. Database consumers,
typed core structs and query adaptations remain unfinished.
