# ADR 0009: Port option sanitizers before enabling their write paths

Date: 2026-11-15

## Context

Option add/update APIs call sanitize_option before reading/comparing/writing data.
Silently bypassing core setting sanitizers could persist invalid or unsafe data.
The source function depends on email/URL/HTML, database text checks, settings
errors, roles, locales and timezone helpers that have not yet been ported.

## Decision

Add wprs-formatting and port the source's numeric settings, posts-per-page/RSS,
comment/ping status, charset, blog-public and GMT-offset branches. Preserve the
unmodified custom-option fallback and its dynamic filter with the original value.
Every recognized remaining core branch returns an explicit SanitizeError before
executing the final filter; dependent sanitizers are still mandatory future work.
Do not treat any of those branches as a pass-through custom option. PHP warning
and translated settings-error adapters are also unfinished.

Use existing PHP casts, absint and numeric recognition instead of approximating
these conversions in each sanitizer. PHP string casts of arrays produce 'Array';
plain Rust data objects have no __toString adapter and fail explicitly where a
string cast is required. Scalar float text uses the existing PHP text formatter.

## Evidence

2048 actual WordPress programs compare sanitized values and the full dynamic
filter arguments, including original inputs and filter replacement results.
They cover each implemented core name, custom UTF-8 names, numeric-prefix and
integer boundaries, ASCII charset filtering, PHP emptiness, numeric strings and
structured inputs. This is evidence for named branches, not full sanitize_option.

The corpus exposed numeric strings that parse to infinity: PHP casts them to zero,
while large finite numeric strings saturate. Fix the shared conversion helper and
append nine direct absint vectors, retaining the original 2048 cases and RNG
sequence. All dependent existing suites must continue to pass.


2026-11-16 extension: valid admin_email/new_admin_email branches now use the
source-backed sanitize_email/is_email helpers. Their 4,096 direct compact vectors
compare filter arguments and first-failure contexts; 32 appended setting programs
and the live temporary-table write/read probe cover integration. Invalid-setting
settings-error/fallback paths, invalid UTF-8 column handling and non-string
sanitized hook outputs remain explicit unsupported adapters. Full sanitization
and i18n are not claimed complete.
