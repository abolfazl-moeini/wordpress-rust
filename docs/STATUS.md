# Implementation status

Updated: 2026-11-15.

## Current milestone

M0 — Harness and reference, in progress. Native environment prerequisites are
verified. M0 is not complete: there is no Rust server or differential runner yet.
No parity or performance claims have been made.

## Completed

- Read SPEC.md sections 0–5 and the verification, milestone and working rules.
- Recorded the owner decision to use no Docker for now in SPEC.md §§11.1 and 14.1.
- Installed stable Rust with rustup: rustc/Cargo 1.100.0, rustfmt and Clippy;
  compiled and ran a temporary Cargo binary. Shell startup loads ~/.cargo/env.
- Found working PHP 8.3.20 in Herd's explicit `php83` executable, with OPcache,
  mysqli and the required extensions. Default PHP selection is unchanged.
- Installed Oracle MySQL 8.0.40 for macOS 14 ARM64 under harness/.local/tools.
  It uses a project-local data directory and socket, and loopback port 3307.
  Existing Homebrew MySQL 9.3 remains independent.
- Created separate wprs_reference and wprs_test databases and restricted users.
  Verified both users can use their own DB and are refused access to the other.
- Looked up the stable WordPress release: 7.1.4. Recorded the tag, Git commit,
  db_version (61833), release URL and archive SHA-256 in reference/REFERENCE_VERSION.
  Downloaded release sources into ignored reference/wordpress; official core
  checksum verification passed. A disposable copy runs under harness/.local.
- Installed the reference WordPress site at http://127.0.0.1:8081. Home page and
  REST posts requests return HTTP 200 with the expected content types. Verified
  PHP 8.3 + OPcache in the HTTP process and matched installed version/db_version.
- Added harness/native setup/start/stop/check, pinned download digests, native
  setup documentation, and ADR 0001. Credentials and runtime state are ignored;
  credential files are created with mode 0600.
- Verified repeated setup, and stopping/restarting services with data preserved.

## Current running state

- Reference HTTP: 127.0.0.1:8081 (PHP development server + OPcache).
- Reference MySQL: 127.0.0.1:3307; socket harness/.local/mysql.sock.
- Rust database wprs_test exists but is empty; no Rust implementation exists.
- Run ./harness/native check to verify readiness; stop/start control these
  project-local services only. Services are not configured to start at login.
- Passwords are in ignored harness/.local/credentials.json; do not print or commit.
- Details, reconstruction commands and executable overrides: harness/README.md.
- Docker is deferred and is not a prerequisite or blocker.
- The PHP development server is not the performance baseline. A matching
  benchmark reference web server must be configured before performance claims.
- Long-running builds and the headless browser have not been exercised. Browser
  suites are needed from M6; the current environment is ready for M0 development.

## Next three tasks

1. Complete M0's harness entry point and Rust response target, with explicit
   unimplemented responses and reports. Read pinned sources before porting.
2. Build reference fixtures, fixture transfer/state normalization and a generated
   URL corpus; produce the initial failing HTTP differential report.
3. Add the first function-level golden generator/replayer and reference symbol
   inventory/parity ledger generator. Meet all M0 exit criteria before M1.

## Verification counts

- Native environment checks: passed, including HTTP, OPcache, versions,
  database separation, idempotent setup and stop/start.
- Official WordPress core checksum verification: passed.
- Differential cases run: 0.
- Golden vectors run: 0.
- Verified reference symbols: 0.
- Milestones completed: 0 of 13.
- No differential tests exist yet; native environment checks do not prove parity.
