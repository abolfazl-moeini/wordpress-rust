# WordPress Rust

A Rust reimplementation of WordPress core, under GPLv2-or-later. The contract is
[SPEC.md](SPEC.md). This is early implementation, not a usable WordPress server.

Development uses native PHP 8.3 + OPcache and MySQL 8.0 as the reference oracle.
Docker is deferred. Setup and service controls are in [harness/README.md](harness/README.md).

```sh
./harness/run prepare
cargo run -- db-check --config harness/.local/wprs.toml
cargo run -- serve --config harness/.local/wprs.toml
./harness/run full
./harness/run quick
./harness/run case http:home
cargo run -- parity
```

The HTTP surface currently returns explicit 501 responses for all WordPress
entry points. The differential suite reports these as failures and exits nonzero.
Detailed reports live in ignored `harness/.local/`; concise milestone baselines
are versioned under `harness/baselines/`. Development health is available at
`/__wprs/health`. No PHP is read, interpreted or executed by the Rust server.

The generated [parity ledger](docs/PARITY.md) and [status file](docs/STATUS.md)
record actual test evidence and remaining work. Never infer compatibility from
the presence of a crate or an endpoint.

Runtime settings are TOML; see [wprs.toml.example](wprs.toml.example). `serve`
requires a configured database with matching `db_version` and `wprs_db_version`;
it refuses unmarked PHP WordPress databases. The harness constructs explicitly
marked disposable fixtures. The fresh installer currently creates the 12 tables,
101 default options and five persisted roles:

```sh
cargo run -- install --config /path/to/fresh-site.toml --url https://example.test
```

This command requires an empty database and currently supports the default
English locale/theme. It reports `ready_to_serve: false` and writes no ownership
marker: administrator creation, first-run content and routing are unfinished.
A failed data initialization rolls back its writes; created tables remain for
inspection and retries refuse them. WXR import/export is deferred, and fixture
transfer is not a supported migration path.

The standing implementation goal and active queue are in [TASKS.md](TASKS.md).
