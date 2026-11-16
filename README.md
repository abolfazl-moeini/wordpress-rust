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

The HTTP surface serves the ordinary posts RSS2 feed and robots query endpoint,
plus the implemented plain-permalink canonical redirects. Unfinished WordPress
entry points return explicit 501 responses. The differential suite reports these
as failures and exits nonzero.
Detailed reports live in ignored `harness/.local/`; concise milestone baselines
are versioned under `harness/baselines/`. Development health is available at
`/__wprs/health`. No PHP is read, interpreted or executed by the Rust server.

The generated [parity ledger](docs/PARITY.md) and [status file](docs/STATUS.md)
record actual test evidence and remaining work. Never infer compatibility from
the presence of a crate or an endpoint.

Runtime settings are TOML; see [wprs.toml.example](wprs.toml.example). `serve`
requires a configured database with matching `db_version` and `wprs_db_version`;
it refuses unmarked PHP WordPress databases. The harness constructs explicitly
marked disposable fixtures. The fresh installer creates a complete single site:
the 12 tables, default settings, five roles, the administrator account, the
"Uncategorized" category, the first post and comment, the Sample Page, a draft
Privacy Policy page and default widgets, then writes the ownership marker:

```sh
cargo run -- install --config /path/to/fresh-site.toml --url https://example.test \
  --title "My Site" --admin-user admin --admin-email you@example.test
```

Pass `--admin-password-stdin` to supply the password on the first line of stdin;
otherwise a 12-character password is generated and printed once. `--private`
discourages search engines. The command requires an empty database and currently
supports the default English locale/theme. The installed database passes
`db-check` and `serve` starts against it, but front-end pages are not rendered
yet (HTTP 501). A failed installation rolls back its data writes; created tables
remain for inspection and retries refuse them. WXR import/export is deferred, and
fixture transfer is not a supported migration path.

The standing implementation goal and active queue are in [TASKS.md](TASKS.md).
