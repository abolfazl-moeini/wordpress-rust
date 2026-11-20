# How work gets tested and landed

Adopted 2026-11-20 to make the port faster and cheaper. Before this, every
agent ran the full gate on its own branch: about 150 gates a day, each 26 to
36 minutes plus queueing, with the agent waiting and spending tokens
throughout. Two or three gates at once overloaded the 8-core Mac mini, and the
load caused one-second timing failures, which cost re-runs.

## The loop

1. **Work and test locally, in minutes.** An agent tests only what it changed:
   - `./harness/run suite <name>[,<name>...]` builds, resets the instance and
     runs the named groups, then compares their failures with the baseline.
     Names are:
     - a state suite such as `site_editor_check`, `media_upload_check` or
       `admin_core_check` (`STATE_SUITES` in `harness/runner.py`);
     - an in-process group: `theme`, `admin`, `media`, `query`, `assets` and
       others (`SUITE_GROUPS`);
     - `http:<prefix>`, for HTTP corpus cases whose ID starts with the prefix,
       such as `http:rest` or `http:postname`.

     Run without names, it prints the full list.
   - `./harness/run case <id>` reproduces one case with its full diff.
   - `cargo test -p <crate>` covers unit tests.
2. **Queue finished work.** Commit, merge `origin/main`, re-run your suites,
   then run `~/developer/bin/ready`. That pushes the branch to
   `origin/ready/<branch>`. The agent moves on to the next slice straight away.
3. **The merge queue lands it.** `~/developer/bin/mergeq` runs on the Mac
   mini as a launchd job (`com.wprs.mergeq`). Every 5 minutes, if anything is
   queued, it:
   1. merges every queued branch onto `origin/main`, oldest first;
   2. runs one full gate (`~/developer/bin/gate quick`) on the combined result;
   3. on PASS, pushes `main` and removes the landed `ready/` refs;
   4. on FAIL, splits the batch in half and gates each half, until each bad
      branch fails alone. The good branches land.

   A rejected branch gets an annotated tag
   `queue/rejected/<branch>/<time>-<sha>`. Its message lists the failing
   cases and the end of the gate output. A merge conflict is rejected the same
   way, without a gate.
4. **Agents check for rejections** at the start of a session and before
   queueing again: `~/developer/bin/ready status`.

Only the merge queue pushes `main`. `~/developer/bin/gate quick` refuses to run
outside it. The integrator can override that with `WPRS_GATE_ALLOW=1`, for
example to check a harness change.

## Making the full gate itself faster

- **One gate at a time.** The gate slot count is now 1, so each run gets the
  whole machine: about 26 minutes on an idle machine against 36 under load,
  and no load-induced timing failures.
- **Four shard instances instead of three.** `SHARD_PLAN` balances the state
  suites by measured time, at about 850 to 890 seconds per instance. Before,
  one instance had about 1,465 seconds. The expected full gate is about 15 to
  17 minutes. The two slowest suites, `site_editor_check` (about 750
  seconds) and `media_upload_check` (about 680 seconds), now set the floor.
- **Isolated re-run** (since gate v3.2). When a gate fails on 8 or fewer new
  cases, each one is re-run once on its own. If they all pass, the gate
  passes, so a one-second flake does not reject a batch.
- **Next: a fixed clock.** Freezing `time()` for both PHP and Rust during a
  comparison removes second-boundary differences at the source. This is the
  harness agent's task. It needs oracle approval, recorded with the
  `Oracle-Change-Approved` trailer.

## Agents and models

- About 5 to 6 agents, each owning a separate area, so that branches rarely
  conflict.
- Opus for hard subsystems: the block editor, the Site Editor, and harness
  work. Sonnet for routine porting: admin screens, media, classic themes.
- The MacBook runs at most 2 agents, on Codex, so its Claude 5-hour usage
  limit stops being the bottleneck. Its agents run their suites on the
  MacBook's own CPU.
- Agents start new sessions with a short brief instead of resuming very long
  threads, which re-read a large context on every turn.

## Small contexts

Each agent does one slice per session, writes a handoff note of 40 lines or
fewer to `$(git rev-parse --git-dir)/wprs-handoff.md`, and ends its turn. A
scheduled integrator task, "wprs restarter", runs every 20 minutes. It starts
each idle agent again with a fresh context and a short standard brief, so no
session builds up a long history. The rules for reading files and output are
in `AGENTS.md`, under "Small contexts".

## Operating the queue

```sh
~/developer/bin/mergeq status            # queued branches, recent results
~/developer/bin/mergeq run               # run one batch now (refuses if the loop is mid-batch)
touch ~/developer/wprs-queue/PAUSE       # pause landing; rm the file to resume
tail -f ~/developer/wprs-queue/mergeq.log
launchctl unload ~/Library/LaunchAgents/com.wprs.mergeq.plist   # stop the loop
```

Gate logs for each batch are written to `~/developer/wprs-queue/batch-*.log`.
