# ADR 0012 — Fresh installer data initialization

Date: 2026-11-16. Status: accepted implementation choice within the existing
fresh single-site installation scope and owner priority in SPEC §2.5.

The schema-only command already guards an empty database and holds a named lock.
The next stage must create real options and roles without bypassing the option
sanitizers or falsely marking the site ready to serve.

Keep the same WordPress tables and reuse that guard and connection. Hold the
installer lock across DDL and initialization. After creating the tables, start a
transaction for the data stage; return the connection to the boundary on both
success and failure so it can commit/roll back and release the lock. MySQL DDL
commits implicitly, so a failed initialization leaves empty, unmarked tables.
Retries refuse any nonempty schema and never drop those tables automatically.

`wprs-admin::install` contains the pinned option defaults and bulk initialization;
`wprs-auth::roles` contains the request-owned initial role data and persistence.
Role population makes one final option update, matching the source's suspended
per-capability database updates. Structured role/option values use the existing
JSON codec. Named timezones, locale/theme discovery, authentication and first-run
content remain unfinished; unsupported installer locale/theme selections are
rejected before schema creation. Empty timezone and the actual single-site role
lookup unblock the default installation path without pretending those broader
subsystems are complete.

`wprs install` exposes this stage and explicitly reports `ready_to_serve: false`.
It adds no ownership marker. The full installer must add that marker only after
all required stages exist and have succeeded. `install-schema` remains available
for its original schema-only purpose.

The integrated native test compares all 102 option rows (101 defaults plus the
roles option), their order, autoload values and decoded role capabilities against
PHP in four table-prefix configurations. A restricted test user allows the bulk
insert but denies the final role upsert, proving rollback after real writes and
lock release. Disposable test databases/users are removed by the harness.
