# Compiler reachability in the parity ledger

ADR 0019 requires the named Rust implementation to be used by the application.
The complete smoke gate checks this where linked text symbols give a definite
answer. It reuses its normal dev binary and links a second `wprs` with
`--no-default-features`. The default `harness-commands` feature controls the
development CLI variants and their dispatch arms. The second link keeps
`wp`, `serve`, `install-schema`, `install` and `import`. Rust's linker
discards unused code after those development roots disappear. When adding
a development command, guard both its variant and dispatch arm with
`harness-commands`.

Run from the checkout with Cargo, `nm`, a Rust v0-capable `c++filt` and
Python 3.11 or later.

```sh
python3 harness/ports_reachability.py --check --output target/reachability.json
```

Without `--check`, the tool reports findings without rejecting claims.
The JSON includes each ledger entry outside the WP-CLI lane. Cargo keeps the
second executable under `target/reachability` and shares its intermediate
build directory with the regular build. On the audit checkout, the first
app-only link took 25 seconds with dependencies cached. The warm scan of
both binaries and the ledger took 8 to 10 seconds. A gate adds about
35 seconds when it also recompiles and relinks the app binary at the
measured cost. It checks reachability after the normal build and before
starting differential cases.

## What the linker check establishes

The tool matches demangled, crate-qualified text symbols. It reads Cargo's
workspace targets and follows Rust module declarations, including
`#[path]`. A function named in another symbol's generic arguments is
insufficient evidence. A proof of absence requires a uniquely resolved
function declaration, a non-generic symbol in the full build, and no
matching function or closure symbol in the app build. Async, generic,
inline, conditionally attributed, and optimized-package functions with no
app symbol are left unchecked. The ordinary media profile stays optimized.
Known direct harness paths and reviewed fallbacks in `ports_store.py`
still cover cases outside the linker's proof. Two duplicate bare-stem rules
were removed in favor of their crate-scoped rules.

A module with no surviving text can still supply types or constant values.
Module-only findings are informational. Prose, multiple candidate pointers,
and paths without a matching item or module are unresolvable. Some
re-exports, macro-generated names, and trait implementations also remain
unresolved or unchecked. A retained text symbol shows that the linker kept
code. Reviewers still need to assess runtime configuration and dispatch,
whether the cited test exercises the named code, and whether it compares
observed behavior with pinned PHP. The results were validated on Mach-O
with the workspace's dev profile.

## Results

Both columns use `wprs parity` with copies of the same WordPress 7.1.4
inventory and cumulative smoke report. The inventory SHA-256 starts
`76b58985229e` and the report SHA-256 starts `c464afb1f6e8`. The branch
base was `be6ea840`. Earlier snapshots in the behavioral evidence audit
used a separate report.

| Kind | Inventory | Verified before | Verified after |
| --- | ---: | ---: | ---: |
| Admin Ajax | 96 | 93 | 93 |
| Admin entry | 135 | 135 | 135 |
| Ajax callback | 96 | 92 | 92 |
| Block | 115 | 115 | 115 |
| Class | 824 | 287 | 249 |
| WP-CLI command | 415 | 286 | 286 |
| Function | 4,383 | 2,859 | 2,299 |
| Hook | 3,075 | 1,288 | 1,245 |
| Method | 7,528 | 2,629 | 2,112 |
| REST route | 257 | 257 | 257 |
| XML-RPC method | 77 | 77 | 77 |
| **Total** | **17,001** | **8,118** | **6,960** |

The reachability findings below cover the claims counted as verified
outside WP-CLI. The second column uses the original pointers. The third
uses the corrected pointers and includes the rows that remain verified.

| Linker finding | Original 7,832 claims | Remaining 6,674 claims | Hand sample | False positives |
| --- | ---: | ---: | ---: | ---: |
| Named item present | 2,098 | 2,116 | 6 | 0/6 |
| Named item absent, module still linked | 391 | 0 | 6 | 0/6 |
| Named item absent, no module text symbols | 741 | 0 | 6 | 0/6 |
| No module text symbols, pointer names only a module | 237 | 237 | 6 | 0/6 for text absence |
| Not checked | 1,870 | 1,870 | 6 | No absence asserted |
| Unresolvable as written | 2,495 | 2,451 | 6 | No absence asserted |

The 36-row sample used seed 19 within each original category. Review
compared the symbols with their source declarations and caller references
where identifiable. The sample supports marking the two exact-item
absence categories. The 237 module-only rows remain unchecked for the
underlying implementation.
Among unresolvable pointers, 44 explicitly named an unambiguous Rust
function in parentheses and were converted to item paths. Eighteen are
linked by the app and 26 were subsequently marked. In all, 1,158 claims
were marked and all cited cases were preserved. The sample does not
measure the quality of the PHP comparisons.

## Wiring worklist

The new marks name items across 135 modules. Use the absent-item findings
for the current list, and the earlier behavioral evidence audit for
previous marks. For each group, exercise a real request or callback in
both implementations. Where a separate Rust implementation already
serves the request, point the claim there once the comparison exercises it.

1. **Admin editing.** Compare list-table actions, bulk edits, menu saves,
   editor and admin notices, and plugin-page registration through actual
   handlers. Start with `list_table_api`, `posts_list_table_api`,
   `nav_menu_api`, `plugin_api`, and `template_misc_api`.
2. **Media.** Trace image edit and attachment reads, upload tabs, list-table
   actions, and media template helpers through the shipped media screens
   and endpoints. The named `load_image_to_edit` helper disappears even
   though the image edit screen retains other code.
3. **REST controllers.** Trace request preparation, response preparation,
   permissions and schema helpers to the registered REST routes. Start with
   the shared controller helpers, attachments and widgets. Add cases at the
   individual methods the ledger credits.
4. **Customization.** Connect custom-header and widget settings, selective
   refresh, font collections and theme modification helpers to the
   Customizer or editor flows that use them.
5. **Taxonomy and navigation.** Wire term APIs, menu registration and
   update helpers, and rewrite endpoint registration into the request
   lifecycle. Compare persisted changes and hook arguments.
6. **Front-end hooks and rendering.** Trace query tags, header and footer
   hooks, block supports, theme JSON and interactivity through actual
   renders. Compare the callback outputs the production renderer uses.
7. **Shared services and compatibility libraries.** Review the
   development-only cron, feeds and Requests helpers when a production
   caller needs them. Keep sodium, SimplePie, getID3, the AI client and
   PHPMailer behind the single-site work above. Revisit their existing
   marks when a shipped feature calls the named API.
