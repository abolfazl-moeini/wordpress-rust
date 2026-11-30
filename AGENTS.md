# Working rules for agents

Read this file first in every session, then `docs/STATUS.md`, then `SPEC.md`
sections 0 to 2 and the section for the subsystem in hand. `SPEC.md` is the
contract; this file is the short list of rules that past failures produced.

## Testing and landing (merge queue, from 2026-11-20)

Full gates run only in the merge queue. See `docs/WORKFLOW.md`.

- While you work, test only what you touched:
  `./harness/run suite <names>` (state suites such as `site_editor_check`,
  groups such as `theme` or `admin`, or `http:<prefix>` for HTTP corpus cases)
  and `./harness/run case <id>` for one case. Pick every suite that covers code
  you changed. `cargo test -p <crate>` for unit tests.
- Do not run `./harness/run quick` or `~/developer/bin/gate quick`; the gate
  script refuses it. The queue runs the full gate for everyone at once.
- When a slice is done: commit, `git merge origin/main`, run `cargo fmt --all`,
  `cargo clippy --workspace --all-targets -- -D warnings` and your suites again,
  then `~/developer/bin/ready` (or, without the script:
  `git push origin HEAD:refs/heads/ready/<your-branch> -f`). Then start the next
  slice at once. Do not wait for the queue, and do not poll it in a loop.
- Before you queue again, and at the start of each session, run
  `~/developer/bin/ready status`. A rejection is an annotated tag
  `queue/rejected/<branch>/...` whose message holds the failing cases: fix
  those first, then queue again.
- A new failure is a regression: fix it. Do not add it to the baseline.
- When your slice makes a baseline case pass, remove that case from the
  baseline in the same commit. The baseline only shrinks.
- Unfinished behaviour still fails explicitly (HTTP 501, `Unsupported`). The
  baseline records it; it does not hide it.
- Before queueing work on front-end, query, rewrite, feed or REST read paths,
  also run `WPRS_FAMILY=unit ./harness/run quick` (its own small instance).

## Choosing work and never asking (from 2026-11-20)

- Pick your next slice from your area's worklist first:
  `git fetch -q origin worklists && git show origin/worklists:<area>.md`
  (areas: query-rest, front-end, i18n, admin, site-editor, media,
  block-editor, harness). It lists failing cases clustered by likely cause,
  largest first, regenerated from main every few hours. Take the largest
  cluster you can fix in one slice. Skip `locale-*` cases: translations and
  locales are deferred to the end of the port. If your area's list is empty, use your
  `docs/STATUS.md` section and `docs/M6-E2E.md`.
- Never ask the owner or the integrator anything and never wait for an answer.
  When a decision is needed, pick the option most faithful to WordPress
  behaviour that keeps the gate honest, note it in the handoff (and in
  `docs/DEVIATIONS.md` if behaviour differs), and continue. If you are
  blocked, write why in the handoff, pick another slice, and keep going.

## Small contexts (from 2026-11-20)

Long sessions re-read their whole history on every step, which is most of the
token cost. So:

- One slice per session. When the slice is queued (or you are blocked), update
  your handoff note and end the turn with one line saying what you queued. The
  integrator's scheduler starts your next session fresh.
- Handoff note: `$(git rev-parse --git-dir)/wprs-handoff.md` (inside the
  worktree's git dir, never committed). At most 40 lines: branch, what was
  queued or rejected, the next 3 slices in order, and traps you hit (commands,
  case IDs, file:line). Read it first in every session; rewrite it, do not
  append forever.
- Read narrowly: `grep -n`, `sed -n 'a,bp'` or ranged reads, never whole large
  files (`runner.py`, big Rust modules, PHP core files) unless you need all of it.
  Read only your area's section of `docs/STATUS.md`.
- Send long command output to a file and read only the failing lines; never
  print full harness reports, diffs of generated files, or build logs.
- Do not re-read a file you have already read in this session unless it changed.

## The oracle is not yours to change

`harness/oracle_guard.py` runs inside the gate and in CI. It blocks:

- changes to the comparator, `harness/NORMALISE.md`, `docs/DEVIATIONS.md`, the
  fixture transfer, the gate, the guard, CI and existing harness tests;
- removing or changing an existing golden case (appending is fine);
- adding a case to a known-failure baseline.

Decisions are delegated (owner, 2026-11-19 and 2026-11-20): the owner takes
no questions. The integrator holds the approval, and agents decide for
themselves rather than stopping. If your work needs one of these changes:

- keep it as narrow as possible, for example aligning one value that has a
  proven bound rather than loosening a comparison;
- document the rule in `harness/NORMALISE.md` or `docs/DEVIATIONS.md`;
- add the trailer `Oracle-Change-Approved: owner delegated harness decisions to
  the integrator on 2026-11-19; <what and why>`;
- list it under "Decisions taken" in your report so the integrator can review
  it.

Never add a case to a known-failure baseline to get a gate through, never set
`WPRS_ORACLE_APPROVED`, and never bypass a git hook.

When PHP and Rust disagree, the Rust port is wrong until the pinned source
proves otherwise. Do not adjust an oracle script so that the two agree.

## Working in parallel

- Each git worktree gets its own harness instance automatically: its own two
  databases, reference server, ports and scratch directory
  (`harness/instance.py`). Never point a run at another instance, and never
  write to a database that is not named for yours.
- The MySQL server is shared. Never run `./harness/native stop --all` while
  other agents may be working.
- Stay inside your own worktree and branch. Do not read uncommitted work from
  another worktree, copy it, or message another session to change its files.
  If two branches need the same file changed in incompatible ways, the
  integrator decides; say so in your report and keep working on something else.
- Do not symlink `harness/.local` from another checkout and do not wrap runs
  in a shared lock; isolation already keeps instances apart.
- Rebasing onto `main`: in conflicts on `harness/`, `docs/`, `.github/` or
  this file, keep the upstream side and re-apply only your own lines. Before
  pushing, check `git show --stat` for every commit you push: it must not
  delete or revert files you did not create. (a2b5185 once reverted the
  whole harness isolation this way.)
- Wait for your own suite runs in the foreground; do not end a turn just to wait.
- Do not wait for other agents' harness runs before starting yours: every
  instance is isolated. `pgrep -f "harness/runner.py"` in a wait loop matches
  the loop's own shell and never ends; if you must wait, match
  `'[h]arness/runner.py'`.
- A complete `./harness/run quick` runs the state suites on helper instances
  `<instance>s1..s4` in parallel (`WPRS_SHARDS=0` keeps them on one instance).
  A new suite that sets up and restores its own state goes in `STATE_SUITES`
  and in the `SHARD_PLAN` list with the smallest total (timings are in the
  comment above it).
- `main` is the integration branch. Only the merge queue pushes to it; never
  push `main` yourself. Deleting other people's branches or instances, or changing shared services,
  is still for the integrator.
- Decision points: decide yourself and keep going. Choose the option most
  faithful to the pinned PHP, never contact wordpress.org, and pick what is
  safest for data and security. Record the decision (DEVIATIONS.md, an ADR, or
  the commit message) and list it in your report. Do not stop and wait for an
  answer, and do not leave "owner decision pending" refusals behind.

## Builds and disk

- Stop on a failed build before running parity probes. Never test or copy a
  stale binary from another target directory.

- Sub-agents do not run `cargo` or the harness. Only the parent session does,
  one heavy build at a time.
- The harness refuses to build with under 8 GiB free. When disk is short, run
  with `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0`
  and `cargo clean` in worktrees that are finished.

## Porting

- Translate first, redesign second. Port the pinned behaviour as it is,
  including behaviour that looks like a bug. Record ideas for a better design
  instead of applying them.
- Port both halves of a pair in one slice: a write and its cache invalidation,
  a registration and its removal, a state change and what reads it.
- Read ambient values (time zone, locale, charset, current time) only through
  the request context, the way the pinned source reads its options.

## Where to register things

Put each new port in the folder or crate matching its WordPress source.
Name the Rust file after the PHP file, or use a directory of that name
for a split port. Put test adapters in `src/vectors/` and harness checks
in `src/checks/`. Do not add top-level `.rs` files to `src/`.

Central lists that every branch appended to were the main source of merge
conflicts. Each one is now a per-module table. Add your entry in your own
module, never as a new arm, field or branch in a central file:

- REST handler: the module's `handlers()` (`Handler::new`, or
  `Handler::logged_out` while logged-in requests stay Unsupported).
  Permission callback: its `permissions()`. Pre-permission argument check:
  its `validators()`. Write arguments the handler validates itself: a
  `HANDLER_VALIDATED_ARGS` list in the module, named once in the table in
  `wprs-rest/src/handlers.rs`. A new module adds one line to `handlers::all`.
- Dynamic block render callback (wprs-theme): the block module's
  `renderers()` (`blocks::Renderer::new`); a new module adds one line to
  `blocks/renderers.rs` `all`. Do not add arms to the `match` in
  `blocks::render`: its inline arms move out into modules.
- wp-admin screen: a `SCREENS` table in the screen's module
  (`admin::routes::Screen`); a new module adds one line to `routes::TABLES`.
  wp-admin files served before the admin bootstrap: `wp-admin/wprs-admin/src/screens/pre_admin.rs`
  `ENTRIES`.
- Root entry points (`wp-login.php`, `xmlrpc.php`, `wp-cron.php` and the
  like): `ENTRY_POINTS` in `src/main.rs`, with the body in its own module.
  The index.php front controller lives in `src/entry_points/index.rs`.
- Tooling subcommands: a function in `src/checks/tooling.rs`, with a single-call
  arm in main.rs.
- Golden vectors (ADR 0018), with no edit to any central file:
  - Rust adapter: a new `src/vectors/<name>_vectors.rs` whose first lines
    include `//! wprs: auto-vector`, with `pub const NAMES: &[&str]` and
    `pub fn replay(function: &str, input: serde_json::Value) ->
    Result<serde_json::Value, Box<dyn std::error::Error>>`. build.rs declares
    and registers it. Do not add it to main.rs or `VECTORS`.
  - Corpus: a new `harness/<name>_corpus.py` that sets
    `GOLDEN_SCRIPT = 'harness/php/<name>-golden.php'` next to `GOLDENS`.
    runner.py discovers it. Do not edit runner.py's imports, `GOLDEN_MODULES`
    or `GOLDENS`.
- Port ledger entries: the per-source file under `harness/ports/` (entries for
  `wp-includes/class-wp-query.php` live in
  `harness/ports/wp-includes/class-wp-query.php.json`). There is no
  `harness/ports.json` any more. `python3 harness/ports_store.py check` validates
  the ledger. If `git merge origin/main` stops on a conflict over
  `harness/ports.json` (your branch edited the old single file), run
  `python3 harness/ports_store.py migrate-merge` before you commit the merge:
  it moves only your changed entries into `harness/ports/`.
- Per-request theme or block-render state (a PHP static or global): a
  `#[derive(Debug, Default)]` type in your module, reached with
  `ctx.theme_state().features.get_mut::<T>()` or
  `ctx.render_state().features.get_mut::<T>()` (`wprs_hooks::StateMap`).
  Do not add fields to `ThemeState` or `RenderState`.
- A method on a crate's context trait (`impl <crate>::...Context for Ctx`):
  that crate's file in `src/ctx/`, not main.rs. (RowContext, RenderContext
  and RestContext still sit in main.rs until they move.)
- A new request context: `Ctx::new` or `Ctx::booted`, then set only the
  fields that differ. Do not spell out every field.

`VECTORS`, the admin screen tables, `ENTRY_POINTS`, pre_admin `ENTRIES` and
the block `renderers()` tables have unit tests for duplicate keys, and REST lookups `debug_assert!` that one
entry matches. A new table gets one of these checks too.

## Notes and status

- `docs/STATUS.md` holds the current state only: scope, numbers from the last
  gate run, what is in progress, the next tasks. Keep it under 150 lines.
  Replace stale lines; do not append a section per slice.
- What a slice did goes in its commit message, including which parity cases
  moved. `docs/STATUS-HISTORY.md` is the frozen log up to 2026-11-16.
- When the same failure happens twice, fix its cause in the harness or add a
  rule here. Do not write another workaround note.
