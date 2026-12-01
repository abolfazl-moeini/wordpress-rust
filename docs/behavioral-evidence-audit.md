# Behavioral evidence audit

The [compiler reachability audit](compiler-reachability-audit.md) follows
this review with a linked-symbol check, updated counts, and a wiring worklist.

Audit base `95b7c0c5`. Both columns came from the same saved gate
`parity-report.json` using `cargo build --locked --bin wprs` and
`wprs parity`. The report SHA-256 begins `220fd684dcb5`. The new
inventory combines freshly scanned pinned PHP with the saved runtime rows.

| Kind | Before verified / total | After verified / total |
| --- | ---: | ---: |
| Admin Ajax | 93 / 96 | 93 / 96 |
| Admin entry | 135 / 135 | 135 / 135 |
| Ajax callback | 94 / 96 | 92 / 96 |
| Block | 115 / 115 | 115 / 115 |
| Class | 704 / 824 | 287 / 824 |
| WP-CLI command | 286 / 415 | 286 / 415 |
| Function | 4,119 / 4,383 | 2,859 / 4,383 |
| Hook | 2,852 / 3,100 | 1,288 / 3,075 |
| Method | 6,692 / 7,528 | 2,629 / 7,528 |
| REST route | 257 / 257 | 257 / 257 |
| XML-RPC method | 77 / 77 | 77 / 77 |
| **Total** | **15,424 / 17,026** | **8,118 / 17,001** |

After reconciling the inventory, the 15,399 passing claims divide into
**13 confirmed**, **7,281 marked unverified**, and **8,105 unchecked**.
On the original ID basis the corresponding counts were 14, 7,303, and
8,107, including the duplicate rows. No previously unverified claim had
both a qualifying comparison and a confirmed production caller in this review.

## How to repeat the review

- Count entries sharing sole evidence and group the Rust pointers by module.
  Resolve historical paths against `#[path]` declarations and crate exports.
  Search tracked Rust for references, re-exports, registrations and callers.
  Follow the callers through other reviewed modules to the HTTP, callback and
  command roots. Module declarations alone establish compilation. Examples
  include the Rust sodium and SimplePie ports, the compatibility versions of
  REST controllers, and the full HTML processor, whose incoming calls are
  from checks, vectors, and other development-only modules. Some corresponding
  WordPress features have separate production implementations. Repoint a row
  only when the comparison exercises that production implementation.
- Of the 7,281 new reasons, 6,960 cite harness-only Rust first. Another 230
  cite PHP fixtures that dispatch hooks directly, 85 cite a REST controller
  class-existence probe, and six cite PHP methods never entered by their
  cited HTML suites. Of the 321 PHP findings, 319 also had a reviewed
  harness-only Rust pointer. All 818 prior pass/fail-summary candidates were
  already marked on the audit base.
- Replay the committed HTML programs with
  `PHP_INI_SCAN_DIR=harness/php-ini php83 harness/php/audit-html-methods.php 'WP_HTML_Processor::next_token' <scratch-dir>`.
  Use a fresh scratch directory and the harness PHP executable. The helper
  instruments method entry in copies of the pinned HTML classes and checks
  the resulting golden bytes against the committed file before publishing the
  called-method list. All 5,120 programs across its five supported suites
  reproduced their PHP outputs. Method entry is a prerequisite. Inspect the
  compared fields to establish that an observed call contributes evidence.
- The 13 positive checks used the same report for all citations and traced
  both sides. They cover `absint` on comment submissions,
  `wp_validate_boolean` on XML-RPC post writes, and five tag-processor
  methods (constructor, token advance, class list, attribute read and
  modifiable text) used by the block renderer, KSES, or admin. Six corrected
  taxonomy hook IDs cover term creation, editing, saving and deletion.
  `taxonomy-api:term-writes` compares the real callers' emitted hooks and
  arguments, and the same Rust callers are registered through XML-RPC terms.
- Match old and new hook names by PHP source file and token position. PHP
  tokenizes an interpolation opener as an array token and the closer as a
  string. Counting both sides kept all 314 affected call sites and reduced
  their IDs to 289 unique hooks. The ledger moved 298 rows to 273 corrected
  IDs, retaining citations and both insert/update pointers for the saved-term
  hook. Of the 314 ledger keys over 200 characters, 243 were malformed hooks
  and 71 were real namespaced classes and methods. The parser change alone
  removed 25 duplicate verified rows. Of the corrected rows, 226 received
  new reasons, one retained its existing reason, and 46 remain counted.
  Six of those 46 received the positive checks described above.
- The ledger checker rejects reviewed harness-only namespaces, current and
  historical file paths, and reviewed case/symbol combinations. A second
  recognized Rust pointer or independently cited comparison can prevent the
  corresponding rejection. The checker cannot infer arbitrary Rust call
  graphs, resolve prose pointers, check whether an arbitrary cited case
  observes the proposed behavior, or certify any entry that it accepts.
  The normal runner refreshes cached inventories when the parser hash changes.

## Worklist

Counts below cover the 8,733 marked entries plus 150 inventory rows with no
ledger entry. They exclude the 8,105 unchecked passing claims. Prioritize
everyday single-site behavior and the WP-CLI lane ahead of compatibility
libraries.

| Needed | Rows | Order of work |
| --- | ---: | --- |
| Wire into the app or repoint to the real implementation | 8,231 marked | Start with admin editing and media, REST controller helpers, customization, taxonomy and front-end hooks. Connect comparisons to the existing request/callback code where production already has a different implementation. Follow with mail, feeds, and bundled compatibility libraries when a shipped caller needs them. |
| Write a comparison | 9 marked | Exercise the password-generation Ajax actions, default-password notice, nosniff response header and update action through WordPress. Cover tag-processor namespace changes and bookmark release on a production path. When wiring the development-only hooks and controllers above, compare their originating requests and observable effects as part of that work. |
| Resolve and port missing code | 140 with no ledger entry | The WP-CLI lane owns 129 command rows. For single-site core, start with the Site Health debug-mode Ajax action and localization, update and compatibility hooks. Search the production handlers before treating an absent pointer as missing code. |
| Deferred multisite | 493 marked, 10 with no ledger entry | Network and site queries, signup and activation, network admin and enabled-multisite-only hooks. Use the existing single-site tests where they exercise a supported single-site path. |

To form those groups, start with the existing multisite reasons and
network-only sources. For other rows with a reason, use
`ports_store.harness_only_pointer` and the recorded production-caller reason
to identify wiring work. Join the inventory against the ledger for rows
without pointers. For the next audit, start with `admin:core-writes`,
`admin:core`, `xmlrpc:core`, `post-api:users`, and `post-api:writes`.
They still support many unrelated symbols. Record execution at the actual
PHP origin and compare named outputs before treating a shared suite as proof.
