# ADR 0008: Option reads through an owned context

Date: 2026-11-15

## Context

Pinned option.php reads through alloptions, notoptions, individual cache entries
and finally wpdb. Filters can reenter option retrieval and distinguish an omitted
default from an explicitly passed false. SPEC replaces PHP serialization with
its guarded JSON storage contract, while retaining these retrieval semantics.

## Decision

Use a generic OptionsContext extending HookContext. Each request supplies its
ObjectCache, flags and synchronous database reads. Drop all mutable field borrows
before invoking hooks. The server Ctx implements this trait with its owned SQL
connection and shared database pool configuration. Bind option names/autoload
values as bytes and validate table identifiers through Database::table.

Port get_option's string-name path, wp_load_alloptions and autoload-list filtering.
Preserve negative caching, cache false sentinels, missing/default filter arguments,
short circuits, installation cache bypass and empty autoload fallback to all rows.
The empty autoload filter list retains the reference's IN ('') semantics.
Read raw DB text into the cache; decode only when returning an option. Preserve
home-to-siteurl recursion and URL trailing slash removal.

SQL failures return explicit errors; error-diagnostic/suppression parity remains
unfinished. Deprecated-name diagnostic redirects return Unsupported rather than
silently omitting diagnostic hooks. Non-string caller coercion, arbitrary filter
objects, multisite bootstrap/configuration and default core registrations remain
future adapters. Write APIs, cache priming, transients, site/network options and
persistent backend invalidation are still unimplemented. HTTP remains 501.

## Evidence

192 programs run actual pinned WordPress option functions on a temporary MySQL
table cloned from the real options schema. Compare returned values, ordered hook
observations and database-read categories with a separate Rust interpreter. For
alloptions hooks, record hook names; raw stored bytes deliberately differ under
SPEC §5.3. Returned load arrays are decoded by the respective storage codec for
semantic comparison. Option/default hooks compare full arguments.

Cases cover legacy/current/empty autoload modes, empty autoload filter selection,
filtered lists and duplicate keys, pre/cache/final hook paths, false/null values,
structured arrays, missing/default semantics, URL cleanup, installation reads,
reentrant reads and cache behavior after direct SQL edits. Direct SQL edits are
test-only probes of cache semantics and do not represent a product write API.

A separate live check runs the production SQL adapter against six selected
fixture names, compares actual WordPress values, and compares repeated cached
reads with cache-flushed reads. It includes a case-insensitive name and an SQL
quote/injection-shaped missing name. No arbitrary options or secrets are emitted.
Rust error tests verify failed database reads never become cached misses.

## Write-time autoload policy follow-up

Port wp_determine_option_autoload_value and the option-size filter, and register
only that implemented default filter at priority 5 in the server boot registry.
192 additional actual WordPress programs compare exact policy results, direct
size-filter results and hook observations. Explicit stored byte inputs exercise
the 150000-byte threshold, UTF-8 byte lengths, PHP empty("0"), integer casts of
filtered limits and callbacks before/after the core size policy. Future writes
must pass their actual SPEC JSON bytes; no PHP serialization is introduced.

## Cache priming follow-up

Port wp_prime_option_caches/get_options using one bound IN query for the uncached
names. Keep the original requested names/duplicates, cache raw values by returned
DB names and set negative entries only for names absent from the returned rows.
64 further WordPress programs cover empty/duplicate lists, installation paths,
positive/negative caches, repeated reads and direct-edit/flush sequences. The
live check also compares batch results, including MySQL's case-insensitive name
matching followed by WordPress's case-sensitive negative-cache bookkeeping.

## Option deletion follow-up

Port delete_option's string-name path with owned cache updates and ordered action
calls. Keep invalidation after a zero-row DELETE when a callback removed the row
first. Add 64 WordPress programs, bringing the option suite to 320. The new cases
compare final option rows as well as results, hooks and SQL categories, including
all autoload modes, installation state, repeated deletion, recreation, cached and
fresh reads, and reentrant reads/removal in before/after actions.

Protected option names return an explicit ProtectedOption error before SQL; the
translated wp_die HTTP adapter remains open. Query errors remain explicit and do
not yet emulate wpdb's suppressed-error continuation. The live SQL probe creates
and drops a connection-local table cloned from the options schema and exercises
the same bound metadata/delete helpers used by Ctx, checking affected-row counts
and quote-containing names while preserving site rows. No process-wide cache or
cross-request invalidation is claimed by this request-cache slice.

## Option addition follow-up

Port add_option's string-name API through the supported sanitize_option branches;
unported core sanitizers return an explicit error before cache access or SQL.
Match duplicate detection through default/get filters, the source's upsert, typed
scalar cache entries, autoload selection and before/after actions. Clear stale
notoptions entries after the cache update, preserving the source's ordering.
Scalar values retain their PHP types in the immediate cache; fresh database reads
return text. Structured/literal JSON-looking strings use SPEC's stored codec.

136 new programs bring the options suite to 456, covering custom values, core
numeric/charset/status/GMT settings, sanitization overrides, negative caches,
all autoload modes, reentrant reads and forced duplicate upserts. Write scenarios
now compare every option column (including option_id) and the next auto-increment
value, with semantic stored-value decoding under the intentional JSON contract.
The live temporary-table probe shares the production insert/upsert helpers and
checks unchanged/changed affected-row counts plus NUL/quote/backslash/UTF-8 byte
round trips. Option update and process-wide invalidation remain future work.

## Option update follow-up

Port update_option's string-name API with ordered sanitize/get/pre-update filters,
strict typed comparisons, missing-option fallback through add_option, optional
and automatically reevaluated autoload, affected-row behavior and cache moves.
Preserve scalar types in the cache and SQL text coercion on fresh reads. Compare
structured encoded values under the SPEC JSON contract, while scalar equality
remains typed. Reentrant removals can leave a zero-row update; no successful-update
actions or cache updates are then emitted, matching the source.

256 further programs bring options to 712. They compare results, hooks, SQL-read/
write categories, every option column and auto-increment state. The original 456
native cases are retained exactly. The SQL temporary-table probe now also checks
unchanged/value-only/autoload-only updates, missing quote-containing names and
NUL/quote/backslash/UTF-8 round trips through the production helpers.

The suite exposed the expected stored-byte-size consequence of SPEC §5.3. Preserve
the unmodified PHP-storage corpus in options-php-storage.json and replay it with
native-options IDs, retaining all mismatches. options.json is now explicitly the
SPEC5.3 storage-contract corpus: only the stored payload supplied to the native
WordPress size filter is adapted by the harness codec. See DEVIATIONS.md. The
standalone size-policy corpus remains wholly native and unchanged.

## Autoload setters follow-up

Port all three wp_set_option(s)_autoload APIs. Preserve strict false/no/off input
classification, source on/off query ordering, one candidate SELECT and at most two
UPDATE statements, affected-row results and the distinct cache invalidation paths.
Names remain untrimmed, and all protected names are checked before any SQL runs.
136 additional programs bring each storage corpus to 848. The cases cover every
legacy/current autoload value, duplicate names, missing names, installation mode,
mixed groups, cache re-reads, full row/ID state and MySQL's case-insensitive name
matching followed by PHP's case-sensitive array_intersect. The live temporary
probe verifies candidate binding/collation, grouped updates, unchanged results,
and preservation of option IDs/values. Empty/protected setters are guarded by a
Rust test that refuses any database call. The same two native JSON-size differences
remain recorded; the new setters add no storage-contract differences.
