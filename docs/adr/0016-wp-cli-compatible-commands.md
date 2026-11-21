# ADR 0016: WP-CLI-compatible commands (`wprs wp`) and the CLI differential suite

Date: 2026-11-21. Status: accepted (integrator delegated the decision).

## Context

SPEC 6.20 asks `wprs` to mirror WP-CLI's command names and output formats
for the commonly scripted set. The parity ledger lists the pinned WP-CLI
2.11.0 command tree (`cli-command`, 415 commands, none ported). Scripts that
call `wp ...` should be able to call `wprs wp ...` with the same arguments
and get the same bytes, exit code and database effect.

## Decision

1. Entry point: `wprs wp [<global>...] <command> [<subcommand>...] [<args>]`.
   Everything after `wp` is parsed by wprs itself, as WP-CLI parses it
   (`--key=value`, bare `--flag` = true, `--no-flag` = false, everything else
   positional), not by clap. Global parameters:
   - `--config=<file>` (wprs only): the wprs configuration. Default:
     `<path>/wprs.toml` when `--path` is given, else `$WPRS_CONFIG`, else
     `wprs.toml`.
   - `--path=<dir>`: the installation root (asset root).
   - `--url=<url>`: accepted (single site: the stored home is used).
   - `--quiet`: as WP-CLI's Quiet logger (only errors are printed).
   - `--color`/`--no-color`: accepted; wprs never colours output, as WP-CLI
     does not without a TTY.
   - `--user=<id|login|email>` and every other WP-CLI global (`--skip-plugins`,
     `--require`, `--exec`, `--context`, `--debug`, `--prompt`, ...) fail
     explicitly (`Error: wprs does not implement the global parameter ...`,
     exit 1) until a command needs them.
2. Output contract: byte-identical stdout and stderr and the same exit code as
   WP-CLI 2.11.0 running without a TTY: `Success:` and log lines on stdout,
   `Warning:`/`Error:` on stderr, usage text on stdout, exit 1 for errors and
   usage failures.
3. Commands live in per-module tables (`src/cli/<command>.rs`, `COMMANDS`),
   each entry carrying the command path, its WP-CLI synopsis and parameter
   docs (options, defaults, descriptions). A shared validator ports WP-CLI's
   `Subcommand::validate_args` (usage on missing positionals, "Too many
   positional arguments", invalid enumerated values, "needs a value",
   unknown parameters with Levenshtein suggestions), and parent-command usage
   is generated from the table as WP-CLI generates it. A new command module
   adds one line to `cli::TABLES`.
4. A WP-CLI command that wprs has not ported fails explicitly:
   `Error: wprs does not implement 'wp <command>' yet.` (exit 1). A wprs
   subsystem that refuses (`Unsupported`) inside a ported command prints
   `Error: wprs does not implement <detail>.` (exit 1). Neither is ever a
   silent success.
5. Contexts: the command runs in `Ctx::booted` from the same boot as `serve`
   (hooks, constants, secrets), without the in-process cron scheduler, as a
   logged-out GET request for `/`.

## Harness

`harness/cli_check.py` is a state suite (kind `cli`). Each case is a list of
WP-CLI invocations (argv, optional stdin) run on the reference with the
pinned `wp-cli-2.11.0.phar --path=<reference site>` and on the target with
`wprs wp --config=<target config> --path=<checkout>`. A case passes when, for
every invocation, stdout, stderr and the exit code are identical, and the
whole-database snapshot comparison (`snapshot.php compare`, unchanged) passes
after the case. The suite saves the reference with `rest-write-state.php`
before it starts and restores it afterwards; a case whose database differs
re-transfers the reference before the next case. Nothing is normalised.

Case IDs are `cli:<command>:<name>`; `harness/ports.json` maps each ported
`cli-command:WP-CLI:<path>` to its cases.

## Consequences

Commands are ported most-used first (option, post, user, term, comment,
cache, transient, rewrite, cron, menu, widget, sidebar, theme/plugin, core,
media, site, search-replace, export/import, db). `eval`, `eval-file`,
`shell`, packages and `--require` stay unavailable (SPEC 6.20): wprs runs no
PHP.
