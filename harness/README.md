# Native reference environment

Docker is deferred by owner decision. `./harness/native` manages the native
WordPress oracle. `./harness/run` drives the Rust differential tests.

## Installed environment

- Rust stable, with Cargo, rustfmt and Clippy.
- PHP 8.3.20 + OPcache from Herd, selected explicitly; default PHP is unchanged.
- Oracle MySQL Community 8.0.40 for macOS 14 ARM64, installed locally.
- WordPress 7.1.4, database version 61833; exact release and tag are recorded in
  `reference/REFERENCE_VERSION`.
- Existing WP-CLI at `/opt/homebrew/bin/wp`, executed with PHP 8.3.

The MySQL server listens on `127.0.0.1:3307` and uses `harness/.local/mysql.sock`.
The global MySQL service is independent.

## Instances: one per worktree and fixture family

Several agents run the harness at the same time from separate git worktrees.
Each (worktree, fixture family) pair is an instance with its own reference
database, target database, copy of the reference site, PHP server port, Rust
server port and scratch directory. Nothing an instance compares can be changed
by another run. `harness/instance.py` derives the instance from the checkout
path; no setup is needed in a new worktree, the first run creates it.

| | Main checkout, smoke family | Any other instance |
| --- | --- | --- |
| Databases | `wprs_reference`, `wprs_test` | `wprs_reference_<name>`, `wprs_test_<name>` |
| Ports (PHP, Rust) | 8081, 8080 | a free pair from 8100, recorded in `instance.json` |
| Scratch, logs, reports | `harness/.local/` | `harness/.local/instances/<name>/` |

Shared by all instances, in the main checkout's `harness/.local/`: the MySQL
server process, downloaded tools, the Python environment and the generated
credentials. `./harness/native stop` stops only this instance's PHP server;
`./harness/native stop --all` also stops the shared MySQL server.

Every database stores the same logical site address, `http://127.0.0.1:8081`.
Instances listen on their own ports and the harness sends that address as the
`Host` header, so responses and committed golden files do not depend on the
instance that produced them.

To remove a finished worktree's instance: stop it, drop its two databases and
delete its directory under `harness/.local/instances/`.

## Commands

From the repository root:

```sh
./harness/native setup   # Create local databases and reference installation; safe to repeat.
./harness/native check   # Check versions, DB access/isolation, home page, REST and HTTP OPcache.
./harness/native stop    # Stop this instance's PHP server, preserving all data.
./harness/native stop --all  # Also stop the MySQL server shared by every instance.
./harness/native start   # Start and verify this instance; creates it on first use.
```

The setup creates this instance's reference database for PHP WordPress and its
target database for Rust. Each MySQL user has access only to its own side. The wprs database
holds the converted fixture; the harness starts the Rust server per run.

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

## Differential harness

```sh
./harness/run prepare           # Load smoke fixtures, transfer DBs, generate goldens/inventory.
./harness/run full              # Refresh everything, run checks and all current cases.
./harness/run quick             # Reuse committed vectors; reload fixtures, reset the target and run.
./harness/run golden            # Run Rust checks and golden vectors only.
./harness/run case http:home     # Reproduce one HTTP case with the full diff.
./harness/run case golden:absint:0000
./harness/run case storage:0011
./harness/run case state:fixture-transfer
cargo run -- parity            # Regenerate docs/PARITY.md from JSON inventory/evidence.
```

`run` bootstraps a private Python virtual environment with pinned HTML5/CSS
parser dependencies.

## The gate

Every failing case stays a failure in the report, including an expected 501.
On top of that, `quick` and `full` answer one question: did this change make
anything worse?

- Exit 0: the failing set equals the baseline in `harness/known-failures/`,
  and the oracle guard has nothing blocked.
- Exit 1: a case outside the baseline fails (a regression), a baseline case
  now passes or no longer exists (remove it from the baseline), or the oracle
  guard blocked a change.
- Exit 2: a harness or setup error.

The baseline only shrinks. Removing a case needs no approval; adding one does.
`./harness/run case <id>` ignores the baseline and reports that case as it is.
`harness/.local/gate.json` (or the instance directory) holds the last verdict.

`harness/oracle_guard.py` runs inside the gate, in CI and in the optional
pre-push hook (`git config core.hooksPath .githooks`). It blocks changes to
the comparator, `NORMALISE.md`, `docs/DEVIATIONS.md`, the fixture transfer,
the gate, the guard, CI and existing harness tests; removing or changing an
existing golden case; and adding a baseline case. The project owner approves
such a change with an `Oracle-Change-Approved: <reason>` commit trailer, or
`WPRS_ORACLE_APPROVED="<reason>"` for one uncommitted run. Agents run under
the owner's account, so this is a tripwire that makes every such change
explicit and visible in history; it is not an access control.

`quick` reloads the fixtures and resets the target database on every run, and
the live transient check resets it again before comparing. A snapshot left by
an earlier run, or rows the reference wrote during earlier checks, cannot
cause a failure.

## Fixture families and the settings matrix

`WPRS_FAMILY` selects a fixture family. Each family is its own instance.

```sh
./harness/run quick                          # smoke: small hand-built fixture, all checks
WPRS_FAMILY=unit ./harness/run quick         # unit content, 11 settings variants
WPRS_FAMILY=scale ./harness/run quick        # 10,000 posts; sampled corpus
WPRS_FAMILY=unit ./harness/run case http:postname:post:1-hello-world
WPRS_FAMILY=unit ./harness/run baseline-propose
```

- `unit` (`harness/php/fixtures-unit.php`): the official theme unit test data
  (pinned commit, imported once by the WordPress Importer, which is removed
  again) plus generated content: users of every role, every post status,
  sticky, password-protected and scheduled posts, threaded and paged comments
  in every approval state, classic content with shortcodes, static core blocks
  in several configurations, one post per registered dynamic core block,
  media of five types, a navigation menu, a template and template part edited
  in the database, and edited global styles. All dates are fixed.
- `scale` (`harness/php/fixtures-scale.php`): 10,000 posts, 50,000 comments,
  2,000 terms, 1,000 users and 50,000 post meta rows from a fixed seed.

The HTTP corpus for these families is generated from the fixture by
`harness/php/url-corpus.php`: every post, page and attachment in every status,
every term, author and date archive, paged variants, feeds in every format,
sitemaps, search, REST reads, not-found, malformed and canonical-redirect
requests. It is not chosen by what the port can already serve. By default
each content kind is sampled evenly (25 rows for unit, about 700 requests per
variant; 60 rows for scale). `WPRS_CORPUS_LIMIT=0` requests every row: about
1,900 requests per unit variant and 36,000 for scale. Requests run one at a
time against the PHP development server, roughly ten a second, so a complete
corpus takes hours.

`wp-cron.php` is not part of this read-only corpus: it runs scheduled events
and mutates the database. Cover it with write-path state tests instead.

A body that does not parse as its declared type (an empty XML feed, for
example) is compared as raw text, and bytes that are not UTF-8 are kept as
escapes, so one odd response cannot abort a family run.

`harness/families.py` lists the settings variants: each permalink structure,
changed category and tag bases, time zones on both sides of UTC, a static
front page, the `de_DE` and `ar` (right-to-left) locales and the three bundled
block themes. Each variant is applied to the reference, transferred to the
target and compared. Case IDs are `http:<variant>:<kind>:<key>`.

`baseline-propose` writes a candidate baseline from the last report into the
instance directory. It never writes the tracked baseline: the owner reviews
the proposal and copies in what they accept.

## Suites

The current smoke fixture covers post statuses, a password-protected post,
stickiness, a page, terms, role users, comments and structured/string metadata.
It is not the complete unit-content, scale or multisite matrix of SPEC.md §11.1.
The larger single-site families and theme/locale/permalink matrix described
above now have separate runs; multisite coverage remains deferred.

`absint` runs 2,057 vectors and `wp_validate_boolean` runs 2,048 against the
pinned WordPress implementation, including deterministic edge/generated inputs. Expected
results come from the pinned PHP functions. A suite requires the pinned
version, source, exact case IDs and full vector count, with every vector passing.
Use `case suite:absint` to reproduce a whole suite. Single-case reproduction
preserves the comprehensive report.

### Ledger evidence

Cite exact report IDs in `harness/ports/`. For each verified symbol, all cited
cases must pass, at least one must compare its actual behavior in PHP and
Rust, and the named Rust code must have a production caller. For hooks,
exercise the caller that fires the hook and compare the observed effects or
trace. Existence checks, hard-coded expectations on the PHP side, test-side
copies of the WordPress behavior, and generic pass flags give no coverage to
the credited symbol.

When evidence falls short, keep `rust` and `cases` and add an `unverified`
string explaining the gap. Preserve the reason when writing or merging
entries. Remove it explicitly once the comparison and production caller have
been reviewed. Use `python3 harness/ports_store.py check` before submitting a
ledger change. The complete smoke gate checks case IDs against the fresh
report. See [ADR 0019](../docs/adr/0019-behavioral-parity-evidence.md).

Fixture transfer is destructive only to the disposable `wprs_test` tables. It
copies schema and every row from `wprs_reference`, converting structured
option/meta values to guarded JSON. `case state:fixture-transfer` only compares;
it deliberately does not reset the target, so a corrupted snapshot can be
reproduced. The transfer test runs before HTTP requests because WordPress reads
can write cache options. Future HTTP write-state tests require independent
before/after snapshots; the transfer check does not claim write-path parity.

The stored-value codec has a separate 2,048-case PHP-backed corpus for the JSON
adaptation in SPEC §5.3. It checks scalar database text, string guards, array
shapes, key order and nested values. `cargo test --workspace` also exercises
string/ordered-array round-trip properties, depth boundaries, invalid UTF-8 and
nonfinite numbers. These storage checks are not claims of unchanged WordPress
serialization parity and do not mark additional functions verified in the ledger.

The database slice adds 1,072 pinned wpdb vectors and seven live checks. Prepare
creates mode-0600 `harness/.local/wprs.toml` with target credentials and locally
generated keys/salts. The fixture builder adds identical `wprs_db_version`
metadata to both disposable databases before copying; this is not a migration
feature. The production startup guard has no bypass. Run:

```sh
cargo run -- db-check --config harness/.local/wprs.toml
cargo run -- serve --config harness/.local/wprs.toml
./harness/run case database:reuse
./harness/run case database:serve-refuses-unmarked
./harness/run case db-vector:sql-mode:0064
```

Negative checks alter only target marker/version fields and restore exact values
before HTTP comparisons. Connection reuse is tested with pool_max=1 after
poisoning charset, modes and a session variable. No request/database errors print
credentials. The full product installer and doctor command are still pending.

Hook dispatch is checked with 212 operation programs interpreted by actual pinned
WordPress APIs and, separately, Rust. They cover priority and insertion order,
accepted argument limits, registration/removal during callbacks, recursion,
`all` observers, current hook/priority and action/filter counters. Run
`./harness/run case hooks:0128` or `./harness/run case suite:hooks` to reproduce.
The program generator is `harness/hook_corpus.py`; PHP remains harness-only.
Rust additionally tests request/worker isolation against one frozen registry.
Reference-array mutation, deprecated wrappers and core default registrations are
not part of this completed slice and remain tracked gaps.

## Options and transient evidence

Option programs compare hooks, query categories and complete option row/ID state.
`case suite:options` uses the explicitly labeled SPEC §5.3 JSON storage contract.
`case suite:native-options` retains the unmodified PHP-storage comparison; its
recorded size-policy differences remain failures (see docs/DEVIATIONS.md).
`case options:live-reads` checks production SQL adapters on copied fixtures and
temporary tables.

Transient programs record PHP's actual before/after clock. Programs crossing a
second boundary are rerun from clean temporary state; ten unsuccessful attempts
fail generation. Replays use the recorded clock without sleeping or changing the
WordPress source. `prepare` therefore refreshes timestamp-bearing vectors.

```sh
./harness/run case suite:transients
./harness/run case transients:0000
./harness/run case transients:live-ctx
cargo run -- transients-check --config harness/.local/wprs.toml
```

The live probe writes only a connection-local temporary table. It verifies actual
lazy expiry with an autoloaded anchor, timeout preservation, cached/fresh values,
and final rows; the harness then compares all 12 real fixture tables/schema to
prove isolation. Class-level external-cache routing cases use WordPress's default
cache class and do not establish a persistent backend's TTL guarantees.

Nullable metadata fixtures distinguish a SQL NULL from an empty string. Transfer
preserves SQL NULL directly, and semantic snapshots use a separate NULL tag before
running either stored-value decoder. `./harness/run case state:null-vs-empty`
changes only the known disposable target sentinel to an empty string, requires
the comparator to detect the mismatch, restores NULL in a finally block, and
requires an exact restored snapshot. This prevents NULL coercion from hiding
state differences as the fixture matrix grows.

Option and transient golden files use one complete JSON case per line. This
keeps generated snapshots compact and localizes future diffs. Inspect the small
Python corpus builders for scenario intent; the large JSON files are generated
oracle evidence. Regeneration preserves every case and all JSON scalar types.

The fresh-schema check (`./harness/run case schema:single-site`) uses four
short-lived native databases and compares the product DDL to actual
`wp_get_db_schema` output. It also verifies existing-row/view preservation,
installer-lock contention, repeated-install refusal and unmarked startup refusal.
It removes its databases, temporary grants and private configs afterward. This
checks schema creation only; fresh-install default state and setup screens remain
unfinished.


Static asset and concatenation checks (read-only, existing native reference):

```sh
harness/.local/with-lock ./harness/run case assets:public
# Standalone (with a custom temporary listener if needed):
harness/.local/with-lock python3 harness/assets_check.py --config harness/.local/wprs.toml
```

The same case runs in quick/full. This compares binary responses, MIME types, all 271 script and 75 style loader
handles, ETags/304 responses, HEAD and access boundaries. The standalone registry
oracle is `harness/php/asset-registry.php`; run it with the explicit reference PHP
binary and the pinned checkout directory, rather than `wp eval-file`, because
`load-scripts.php` and `load-styles.php` use their own no-op bootstrap. Its JSON is
compiled into the product. Regeneration is a development harness operation;
product builds and requests never inspect or execute PHP.
