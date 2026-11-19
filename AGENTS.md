# Working rules for agents

Read this file first in every session, then `docs/STATUS.md`, then `SPEC.md`
sections 0 to 2 and the section for the subsystem in hand. `SPEC.md` is the
contract; this file is the short list of rules that past failures produced.

## The gate

- `./harness/run quick` must exit 0 before you commit a slice. It exits 0 only
  when the set of failing cases equals `harness/known-failures/smoke.json`.
- A new failure is a regression: fix it. Do not add it to the baseline.
- When your slice makes a baseline case pass, remove that case from the
  baseline in the same commit. The baseline only shrinks.
- Unfinished behaviour still fails explicitly (HTTP 501, `Unsupported`). The
  baseline records it; it does not hide it.
- Before closing work on front-end, query, rewrite, feed or REST read paths,
  also run `WPRS_FAMILY=unit ./harness/run quick`. Its corpus is generated
  from the fixture, not chosen by what already works.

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
- Wait for harness runs in the foreground; do not end a turn just to wait.
- Do not wait for other agents' harness runs before starting yours: every
  instance is isolated. `pgrep -f "harness/runner.py"` in a wait loop matches
  the loop's own shell and never ends; if you must wait, match
  `'[h]arness/runner.py'`.
- A complete `./harness/run quick` runs the state suites on helper instances
  `<instance>s1..s3` in parallel (`WPRS_SHARDS=0` keeps them on one instance).
  A new suite that sets up and restores its own state goes in `STATE_SUITES`
  and `SHARD_PLAN` in `harness/runner.py`.
- `main` is the integration branch. After a passing gate, merge `origin/main`.
  If the merge is conflict-free and `cargo build` and `cargo test` pass, push
  `HEAD:main` as a fast-forward. Re-gate only after hand-resolved conflicts.
  Deleting other people's branches or instances, or changing shared services,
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

## Notes and status

- `docs/STATUS.md` holds the current state only: scope, numbers from the last
  gate run, what is in progress, the next tasks. Keep it under 150 lines.
  Replace stale lines; do not append a section per slice.
- What a slice did goes in its commit message, including which parity cases
  moved. `docs/STATUS-HISTORY.md` is the frozen log up to 2026-11-16.
- When the same failure happens twice, fix its cause in the harness or add a
  rule here. Do not write another workaround note.
