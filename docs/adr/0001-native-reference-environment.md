# ADR 0001: Isolated native reference services

Date: 2026-11-15. Status: accepted.

## Context

The owner deferred Docker. The host already runs Herd and a password-protected
Homebrew MySQL 9.3 service. The specification requires PHP 8.3 + OPcache and
MySQL 8.0 for its WordPress reference, with separate reference and wprs databases.

## Decision

Use Herd's explicit `php83` executable (8.3.20), rather than changing the default
PHP executable. Install Oracle's MySQL Community 8.0.40 macOS 14 ARM64 archive in
`harness/.local/tools`. This archive runs on the host's macOS 14.1.1; the current
8.0.46 macOS archive targets macOS 15. Record archive digests for reproducibility.

Use port 3307, a project-local socket and data directory, and bind to loopback.
Create `wprs_reference` and `wprs_test` databases with separate restricted users.
The isolated test MySQL root account has no password and is used through its local
socket. Application accounts have random passwords. Keep all credentials and
service state in ignored local files; credential files have mode 0600.

Keep pinned release sources under `reference/wordpress`, and run a disposable
copy under `harness/.local/wordpress`. The PHP development server listens on
127.0.0.1:8081 with OPcache enabled and a harness-only router. Use this server for
harness development and environment checks. It is not a production server or a
PHP-FPM performance baseline; comparative benchmarks will require a matching
reference web-server configuration recorded with their settings.

`harness/native` controls only these project-local services. No global PHP
selection, existing database, or Homebrew service configuration changes.

## Alternatives

- Docker: deferred by the owner.
- Reuse the existing MySQL 9.3 service: does not match the reference version and
  would couple harness lifecycle and access to unrelated databases.
- Homebrew MySQL 8.0: current bottles do not target this macOS version; compiling
  or changing shared installations is unnecessary for the native harness.

## Consequences

The native environment is specific to this host; executable paths can be
configured with `WPRS_PHP`, `WPRS_MYSQL_HOME`, and `WPRS_WP_CLI`. Local state can be
recreated from the pinned archives and setup commands. Completing the reference
environment alone does not satisfy M0 or establish any Rust parity.
