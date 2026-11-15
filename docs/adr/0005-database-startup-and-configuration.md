# ADR 0005: Database startup and runtime configuration

Date: 2026-11-15

## Context

SPEC §§4.2/4.5/5 require blocking pooled MySQL access on request workers, TOML
configuration, PHP-compatible session settings and refusal of PHP-created
production databases. These checks must exist before options/meta consumers.

## Decision

Use the synchronous `mysql` crate with its Rust compression backend and Rustls
support. Store its pool in boot state. Acquire connections inside the existing
Rayon worker and retain them in owned Ctx. Driver errors are mapped to operation
names without logging credentials, configuration source lines or SQL values.

Read `[database]` for credentials, host/port/socket, charset/collation, prefix,
pool bounds and timeouts. Read `[wordpress]` for original uppercase WordPress
constant names with scalar string/bool/integer values, including all eight keys
and salts. Require nonempty keys/salts at startup. Preserve optional constants
for their owning subsystems; accepting a setting does not claim its consumer is
already implemented. `wprs.toml.example` documents the mapping. A real runtime
config is ignored by Git. Parse errors report line numbers without source text.

Read pinned class-wpdb.php before porting its behavior. On each checkout, apply
SET NAMES with the resolved charset/collation and remove exactly wpdb's default
incompatible modes. NO_ZERO_IN_DATE remains; the original implementation does
not remove it. The incompatible_sql_modes filter remains a hook-subsystem gap.
Reset pooled connections between uses, then reapply settings. Test reuse with a
single-connection pool after poisoning charset, SQL modes and a session variable.

Support MySQL 8.0+ and MariaDB 10.6+ at the version gate. Their baseline supports
wpdb's utf8mb4 Unicode 520 upgrade. The live suite currently exercises MySQL
8.0.40; MariaDB live verification is outstanding. Keep DATETIME as raw components
including zero/partial-zero dates; do not use a civil-date type that rejects them.

Before listening, read-only startup checks require wprs_db_version=1 and pinned
db_version=61833. There is no adoption, schema rewrite or legacy upgrade path.
`db-check` is development DB diagnostics; it is not the full `doctor` command.

## Test fixture metadata

The reference fixture builder adds wprs_db_version as explicit test-only metadata
through the WordPress options API before copying either database. Both snapshots
therefore contain identical rows and schema without marker masks or exceptions.
This is fixture construction, not production acceptance of PHP database imports.
Refusal probes rename the marker or alter its value only in the disposable target,
then restore the exact original values/names. They do not change option IDs,
autoload flags, row counts or schema counters. A serve-specific negative case
verifies rejection before a listener is opened.

## Alternatives

An async client would force async hook signatures. Connecting without wpdb session
settings changes SQL behavior. A development flag bypassing ownership checks would
leave the main refusal rule untested. Auto-marking an existing production database
would contradict the spec's WXR-only content-transfer contract.

## Consequences

1,072 actual wpdb vectors cover charset determination and default SQL-mode
filtering; live startup/session/refusal probes cover the database contract.
Only determine_charset is added to the method ledger; set_sql_mode's hook behavior
is unfinished. Fresh schema installation, DB query helpers and typed consumers
remain further M1 work. No additional WordPress HTTP entry point is completed.
