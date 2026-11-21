# Persistent implementation tasks

## Standing owner instruction

Recorded 2026-11-15: continue implementing SPEC.md continuously, including night
and day while the execution environment is available. Do not stop merely because
a slice is committed, a progress report is written, or a session is compacted.
Carry the next task forward through automatic continuations until the spec's
acceptance criteria are met. Commit verified slices regularly.

This is an active implementation goal, not a claim that the app can run while
closed or that the machine will remain awake. Owner instruction 2026-11-20: no
questions go to the owner. Every decision is delegated, so decide it, record it
and continue (see AGENTS.md).
Never hide parity failures or claim unfinished milestones are complete.

Docker remains deferred. Use the native PHP/MySQL reference. Read `AGENTS.md`
and `docs/STATUS.md` at the start of a resumed session, then the applicable spec
and pinned WordPress sources. Keep this task list and STATUS current.

## Current owner-approved scope

Recorded 2026-11-16: continue single-site core first. Defer multisite and
XML-RPC until the owner asks to resume them (SPEC §2.4; ADR 0011). Classic-style
themes were reactivated on 2026-11-18 as compiled Rust crates (ADR 0014), after
the block editor and media. WXR export and import were reactivated by the
integrator on 2026-11-21 (SPEC §6.19; no remote attachment fetching). Block
themes and their shared core APIs, REST, auth/security, media, editor/admin and
single-site CLI remain in scope. Do not expand multisite environments now.

## Implementation priority

Owner decision 2026-11-16 (SPEC §2.5): get the single-site core working before
exhaustive granular helper parity or compatibility. Immediate order: installer
settings, default options and roles, first-run content, content queries, rendered
page; then continue the remaining active core milestones. Only expand helpers
when they directly unblock the current integrated capability. Keep broader parity
work tracked, with honest failures, without making every helper branch a gate.
Security and data integrity still apply to every implemented path.

## Active queue

- [x] Native Rust/PHP/MySQL environment and pinned reference.
- [x] Smoke differential harness and symbol ledger (full M0 remains open).
- [x] PHP Value conversions, absint and wp_validate_boolean oracle suites.
- [x] SPEC §5.3 guarded JSON codec and round-trip coverage.
- [x] Database/configuration foundation: pooled blocking client, WordPress
      connection settings, zero dates, database ownership/version checks.
- [x] Hook value/callback dispatch, reentrancy, mutation and request isolation.
- [ ] Finish hook reference-array APIs, deprecated wrappers, typed SDK and core
      default registration as their callback functions are ported.
- [x] Default request-local object cache, with 256 reference programs.
- [ ] Cache diagnostic adapters and process-wide backend/invalidation.
- [x] Option reads/autoload selection, with hook and live SQL/cache evidence.
- [x] Option autoload write/size policy and its core default filter.
- [x] Option cache priming and batch reads.
- [x] Option deletion and request-cache invalidation with final-state evidence.
- [x] Numeric/charset/status/GMT and custom-option sanitization branches.
- [x] Email validation/sanitization helpers and valid administrator-email setting branches.
- [x] UTF-8 validity, maximal-subpart repair and strict charset recognition helpers.
- [x] Request-scoped charset resolution and UTF-8 checking with production Ctx.
- [x] HTML/XML entity normalization and XML-codepoint validation.
- [x] HTML escaping, attribute escaping and charset canonicalization (byte APIs).
- [x] Site-name/description sanitizers for valid utf8mb4 text/scalars, including filters and live writes.
- [x] PHP-compatible URL parsing, KSES protocol helpers and request-owned allowed-protocol cache.
- [x] URL escaping/sanitization and home/siteurl/ping_sites valid-setting branches, with live writes.
- [x] Valid permalink/category/tag paths and moderation/disallowed lists, with native filters and live writes.
- [x] Shared HTML character-reference decoder, all named spellings and numeric/attribute rules.
- [x] HTML attribute tokenization and KSES parsing for installer settings.
- [x] KSES attribute scanning/normalization with HTML5 decoding, URI filter and protocol cleanup.
- [x] KSES data-content pipeline for default/strip/user-description contexts and boolean attribute policies.
- [x] Pinned block parser/token offsets and block serialization, including malformed-document recovery.
- [ ] Block parser replacement factories and attribute JSON UTF-8 repair diagnostics.
- [x] Recursive block-attribute KSES filtering, malformed comment repair and template-part tagName rules.
- [x] Request-owned KSES callback failures, pinned default registration and six installer text settings.
- [ ] Remaining KSES post policies, CSS and value restrictions, when core paths need them.
- [x] Installer default options and roles, with default-role lookup and empty timezone settings.
- [x] Administrator creation, first-run content and the ownership marker, verified against PHP wp_install().
- [x] Main-query port: WP::parse_request (plain permalinks), WP_Query and WP_Tax_Query for anonymous requests; 86 URLs match PHP (vars, flags, SQL, IDs, counts).
- [x] Media REST uploads (raw and multipart), attachment updates and force deletes, content srcset (`media:upload`).
- [x] Media admin: media-new.php (all roles) and async-upload.php short-form uploads.
- [x] Media admin: upload.php (grid and list mode, bulk actions), post.php for attachments, async-upload.php fetch=3 and upload-attachment, media modal Ajax.
- [x] Media: audio/video uploads (untagged CBR MP3, single-track H.264 MP4 via narrow getID3 ports), their edit screens and modal data, [audio]/[video]/[playlist] with the mediaelement assets.
- [ ] Media: EXIF rotation and REST image editing (owner decisions: re-encoded file sizes, random edit names); async-upload.php long form (legacy get_media_item) and error notices (uniqid IDs, owner decision).
- [ ] Image sub-size comparison rule (owner decision; evidence from `harness/media_sizes_report.py`).
- [x] Query branches: date queries, page paths, attachments, rewrite rules, logged-in visibility, WP_Tax_Query relations/nesting/EXISTS, taxonomy/term variables.
- [ ] Meta queries (meta_key/meta_value/meta_query), comment_count, post_password/has_password and title query variables.
- [x] WP_HTML_Tag_Processor port (tokenizer, attributes, classes, lexical updates, bookmarks, text): 2,048 golden programs match PHP.
- [x] Core block registry (115 block.json + legacy post-comments) and static-block do_blocks/render_block with default render hooks: 1,024 golden programs match PHP.
- [ ] Block supports that generate styles (layout, typography, colors via theme.json, duotone, states, presets), dynamic block render callbacks, bindings and interactivity.
- [ ] Content filters (wptexturize, convert_smilies, capital_P_dangit, excerpts) and the RSS2 feed route.
      Done: posts RSS2/Atom/RDF/RSS 0.92 feeds (incl. 404 feeds), RSS2 and Atom comment feeds.
- [ ] Rendered page serving for the installed site (template loading, theme.json, block templates).
- [ ] Remaining invalid-text/settings diagnostics after the working core path.
- [ ] Remaining dependent core option sanitizers and invalid-setting diagnostics.
- [x] Option addition/upsert, typed cache entries and missing-cache invalidation.
- [x] Option updates and request-cache invalidation with complete row/ID evidence.
- [x] Bulk/single option autoload setters and cache invalidation.
- [ ] Group-based option priming and remaining adapters.
- [x] Ordinary transient get/set/delete, observed-clock and live isolation evidence.
- [x] Single-site site-option get/add/update/delete with native hook/state evidence.
- [x] Single-site site-transient APIs and site-option cache priming.
- [x] Single-site expired-transient batch cleanup and native SQL evidence.
- [ ] Deprecated transient diagnostics.
- [x] Preserve SQL NULL/empty-string fixture differences and verify corruption detection.
- [x] Active single-site M0 fixtures/settings: `unit` and `scale` families, generated URL corpus, and the
      permalink/time zone/locale/theme matrix (`harness/families.py`). Their baselines await owner acceptance.
- [x] Regression gate with an owner-approved known-failure baseline, oracle guard, per-worktree harness instances.
- [ ] Work down the `unit` and `scale` family failures; add the theme unit test media (attachments are skipped).
- [ ] Run the CI `differential` job on a Linux runner and fix what it finds.
- [x] Pinned single-site fresh-schema DDL, empty-database guard and native DDL matrix.
- [x] Fresh installer default options and five persisted roles, verified against PHP in four prefix configurations.
- [x] Fresh installer administrator, first-run content and completion marker (all 12 tables match PHP in four configurations).
- [ ] Installer setup screens (wp-admin/install.php) and non-English locales/themes.
- [ ] Finish M1: full fresh-install state parity, options state tests and i18n.
- [ ] Continue active single-site M2–M12 work, prioritizing data/query and page serving.
- [x] Reject multisite activation before database connection or HTTP listening.

## Current HTTP delivery queue

- [x] Serve the ordinary posts RSS2 feed through real query/content rendering;
      `http:feed` matches PHP output and compared headers.
- [x] Robots query output and visibility-dependent sitemap declaration; preserve
      plain-permalink path redirects and verify public/private HTTP behavior.
- [x] Sitemap XML index/provider/stylesheet responses and send_404 routes (plain permalinks).
- [ ] Remaining canonical routes.
- [x] Installed block-theme template selection and scoped numeric page canonical recovery.
- [x] Scoped singular/site dynamic blocks and nine compiled theme pattern outputs.
- [x] Bundled version 3 theme.json origin resolution, JSON variation partials,
      preset variables/classes and fluid font sizes; native data/CSS comparisons.
- [x] Canvas global styles/root layout and head/footer output for the covered
      Twenty Twenty-Five templates.
- [x] Covered plain-permalink front page, singular/archive/search and 404 templates.
- [ ] Remaining block/template branches, patterns and canonical redirects.
- [x] REST front controller with anonymous GET /wp/v2/posts, /wp/v2/posts/{id},
      /wp/v2/users and rest_no_route matching PHP.
- [x] Single-site capabilities: map_meta_cap, WP_User::has_cap, user_can/current_user_can
      (`suite:caps`, 36,480 live vectors). Wire into REST permission checks next.
- [ ] Remaining public REST reads: users who=authors and list_users collections,
      the object form of taxonomy filters, media search/mime filters (media
      owner), block-types, comment writes.
- [ ] Owner requirement 2026-11-16: launch is Rust-only, so wp-admin must reach
      parity too. Order: login/auth cookies and nonces, REST writes, admin shell
      (menu, list tables, post/site editor hosts, settings, media library), then
      the remaining admin screens. Serve core JS/CSS assets as static files.

- [x] Serve shipped core/theme static assets, uploads and standalone concatenated
      script/style endpoints; retain private-source and symlink boundaries.

- [x] Anonymous entry to the covered admin screens redirects to the reauth
      login form, with default single-site expired-cookie headers.
- [ ] POST login, persisted sessions/auth cookies, logout, then authenticated admin.

## Classic-style themes (ADR 0014; after block editor and media)

- [ ] `Theme` trait with `setup`, template registration and classic hierarchy
      resolution matching `get_query_template()`; child-theme fallback.
- [ ] `html!` escaping macro, output buffer and remaining classic template tags
      (`get_header`/`get_footer`/`get_sidebar`/`get_template_part`,
      `post_class`, `comments_template`, `wp_nav_menu` walkers,
      `dynamic_sidebar`, pagination tags).
- [ ] Pin Twenty Twenty-One in the PHP reference (owner-approved harness
      change) and port it as `wp-content/themes/twentytwentyone`; pass its
      HTTP cases.
- [ ] Classic widgets/sidebars admin, Appearance > Menus, Customizer.

## Deferred until owner reactivates

- Multisite/network provisioning, routing, admin, network-only APIs and fixtures.
- XML-RPC and its legacy publishing/pingback integration.
- Direct PHP database opening remains unsupported (migration uses WXR).

Unverified multisite scripts are archived under docs/deferred/multisite. Private
partial resources are ignored and inactive; no extra HTTP listener is running.

## Working loop

1. Select the next integrated core capability under SPEC §2.5; read its pinned source and contract.
2. Add or extend the oracle/contract checks needed for that capability; avoid unrelated helper corpus expansion.
3. Implement a coherent slice that advances that core capability, including only the helpers it needs.
4. Run `./harness/run quick`; it must exit 0. Fix regressions; remove baseline cases that now pass.
5. Update the ledger and this queue, refresh the numbers in STATUS, and commit the verified slice
   with a message that says which parity cases moved.
6. Start the next unblocked slice immediately.

## Follow-up oracle edge case

A newly explored malformed KSES input (`<!-- unfinished></! weird><!a <b>>`)
with explicit tags `{a: {href: true, data-*: true}, b: true, strong: {}, custom: {}}`
spins in the pinned PHP oracle when default pre_kses callbacks are disabled.
The exploratory batch was stopped; the committed corpus retains its original
inputs and adds default-callback coverage. Investigate with a bounded oracle
case after the core path, without blocking installer integration.
