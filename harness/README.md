# Native reference environment

Docker is deferred by owner decision. `./harness/native` manages the native
WordPress oracle only. It is not yet the spec's differential `./harness/run`.

## Installed environment

- Rust stable, with Cargo, rustfmt and Clippy.
- PHP 8.3.20 + OPcache from Herd, selected explicitly; default PHP is unchanged.
- Oracle MySQL Community 8.0.40 for macOS 14 ARM64, installed locally.
- WordPress 7.1.4, database version 61833; exact release and tag are recorded in
  `reference/REFERENCE_VERSION`.
- Existing WP-CLI at `/opt/homebrew/bin/wp`, executed with PHP 8.3.

The reference site is at `http://127.0.0.1:8081`. Its MySQL server listens on
`127.0.0.1:3307` and uses `harness/.local/mysql.sock`. The global MySQL service
is independent.

## Commands

From the repository root:

```sh
./harness/native setup   # Create local databases and reference installation; safe to repeat.
./harness/native check   # Check versions, DB access/isolation, home page, REST and HTTP OPcache.
./harness/native stop    # Stop local services, preserving all data.
./harness/native start   # Restart and verify existing local services.
```

The setup creates `wprs_reference` for PHP WordPress and `wprs_test` for future
Rust tests. Each user has access only to its own database. The wprs database is
currently empty; no Rust server exists yet.

Credentials are generated locally and stored in mode-0600 files under the
ignored `harness/.local/` directory. The reference administrator is `wprs_admin`;
its generated password is in `credentials.json`. Do not commit or log this file.
`wprs_reference.cnf` and `wprs_test.cnf` are MySQL client option files. The
passwordless root account belongs only to this disposable test instance.

Logs: `harness/.local/mysql.log`, `mysql-start.log` and `php.log`.

## Recreating downloaded tools and reference sources

On this macOS 14 ARM64 host, with Herd PHP 8.3 and WP-CLI already installed:

```sh
mkdir -p harness/.local/downloads harness/.local/tools reference
curl -fL --retry 2 https://cdn.mysql.com/archives/mysql-8.0/mysql-8.0.40-macos14-arm64.tar.gz -o harness/.local/downloads/mysql-8.0.40-macos14-arm64.tar.gz
curl -fL --retry 2 https://downloads.wordpress.org/release/wordpress-7.1.4.tar.gz -o harness/.local/downloads/wordpress-7.1.4.tar.gz
shasum -a 256 -c harness/native-downloads.sha256
tar -xzf harness/.local/downloads/mysql-8.0.40-macos14-arm64.tar.gz -C harness/.local/tools
tar -xzf harness/.local/downloads/wordpress-7.1.4.tar.gz -C reference
./harness/native setup
```

These hashes pin the downloaded archives; they are not publisher signatures.
The installed reference source also passed WordPress's official core checksum
verification. Keep `reference/wordpress` unmodified: setup copies it into
`harness/.local/wordpress` before writing configuration or serving it.

Override executable locations with `WPRS_PHP` (PHP 8.3), `WPRS_MYSQL_HOME` (MySQL
8.0 installation directory), and `WPRS_WP_CLI` (WP-CLI phar/executable file).
Ports 3307 and 8081 must be free. The script refuses to replace another listener.

This PHP development server is suitable for environment and harness development.
Performance comparisons require a configured reference server with the benchmark
settings recorded; no performance or parity claim follows from this setup.
