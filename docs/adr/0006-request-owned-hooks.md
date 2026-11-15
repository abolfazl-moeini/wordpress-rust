# ADR 0006: Request-owned hook dispatch

Date: 2026-11-15

## Context

SPEC §§4.2/6.1 require WordPress callback order and mutation behavior without PHP
request globals. Callbacks must query the DB or reenter the same hook naturally.
The registry must not leak request registrations or counters across workers.

## Decision

Use `wprs-hooks` with a generic HookContext trait implemented by owned Ctx.
Callbacks receive `&mut Ctx` and dynamic Value arguments. Store immutable callback
maps in an Arc-backed boot Registry. Lazily create per-request hook instances;
Arc::make_mut provides copy-on-write callback-table overlays. Stack, iterations,
action/filter counters and registration tombstones belong only to that request.
No registry borrow or lock spans a callback invocation.

Read pinned plugin.php and class-wp-hook.php before implementing dispatch. Port
WP_Hook's priority-array pointers and resort_active_iterations, rather than
restarting dispatch from a freshly sorted list after each callback. Snapshot only
the current priority's callbacks to mirror PHP foreach/COW. Adding/removing future
priorities changes active iterations; replacing a callback keeps its position.
Keep removed active hook instances alive: removing the last callback and adding
that name again creates a distinct object, as it does in the reference.

Expose explicit stable callback IDs for Rust registration/removal. The PHP
spl_object_id representation is not a Rust ABI; the SDK can allocate stable Rust
tokens. Do not claim `_wp_filter_build_unique_id` is ported. Preserve action-mode
state across nested calls exactly, including action/filter nesting quirks. The
`all` path receives all arguments regardless of accepted_args. Dynamic changes
to the `all` registration retain even the reference's odd stack side effects.

The server's owned Ctx now contains Hooks, sharing only the frozen boot Registry.
No default hooks are registered until their target functions are implemented.
WordPress HTTP paths continue to fail explicitly at entry dispatch.

## Evidence and remaining scope

212 JSON scenario programs run through actual pinned WordPress APIs and a separate
Rust test interpreter. Logs compare callback args, order, current hook/priority,
action/filter counts, final values and stack state. Independent Rust tests cover
request isolation, four worker threads and PHP4-style single-object action arrays.
The normal harness replays every program and validates metadata, count and IDs.

Reference-array mutation, deprecated wrappers, typed-hook SDK/macros, callback
handle APIs and core default-filter registration remain future slices. These
are gaps, not approved behavioral deviations. The ledger records only the APIs
covered by the named value/callback scenario suite. No performance claim is made;
empty-hook slot optimization remains work under the spec's performance contract.
