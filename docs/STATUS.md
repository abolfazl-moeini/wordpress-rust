# Implementation status

Current state only. Keep under 150 lines; replace stale lines instead of
appending. Slice history is in the commit log and, up to 2026-11-16, in
`docs/STATUS-HISTORY.md`. Working rules are in `AGENTS.md`.

Updated: 2026-11-19 (dashboard, themes, plugins, WXR export).

## Scope and priority

- Single-site core first (SPEC §2.4, ADR 0011). Deferred until the owner
  reactivates them: multisite, XML-RPC, WXR import/export. Classic-style
  themes reactivated 2026-11-18 as compiled Rust crates (ADR 0014), after the
  block editor and media. Enabled multisite configuration is refused at startup.
- Usable core before exhaustive helper parity (SPEC §2.5). Pick work by the
  user-visible behaviour it unlocks.
- Owner requirement: launch is Rust-only, so wp-admin must reach parity too.
- Standing instruction: continue across sessions; commit verified slices.

## Milestones

None of M0 to M12 is complete. Work so far spans M0 (harness), M1
(foundations), M2 (main query), M3 (blocks, block-theme rendering), M4 (auth,
capabilities) and M5 (REST reads).

## What works

- Fresh single-site install (`wprs install`): all 12 tables match PHP
  `wp_install()` in four prefix/charset configurations.
- Foundations: PHP value semantics, stored-value JSON codec, database
  session, hooks, object cache, options, transients, sanitizers, escaping,
  KSES, UTF-8, URL parsing, HTML decoder and tag processor, block parser.
- Main queries include date archives, hierarchical page paths and author slugs.
- Auth: salts, password hashes, nonces, auth cookies, capabilities
  (`map_meta_cap`, `has_cap`, `user_can`).
- REST: posts, pages, users, terms, comments, types, taxonomies and statuses
  reads; logged-in collections and `context=edit`; draft create/update with
  revisions, trash and force-delete (writes verified with database-state
  comparison).
- Pretty permalinks: WP_Rewrite rules, rewrite request matching, pretty link
  builders and canonical redirects (unit postname variant: 420 of 698 sampled
  HTTP cases pass); pretty comment links and speculative-loading scripts.
- Front end (Twenty Twenty-Five, plain permalinks): complete block-theme
  documents through template-canvas.php (wp_head styles queue, global styles,
  block supports, scripts, fonts, footer): home, paged, single posts and
  pages, password posts, category/tag/author/date archives, search, 404.
  Query loops, comments family, search/image/navigation and 46 TT5 patterns.
  Hover submenus, home/social links: 108 exact PHP block probes pass.
  Latest-posts (excerpts, author, dates, category/author filters, legacy and
  grid layouts): 132 exact probes (`harness/latest_posts_check.py`). Featured
  images with a thumbnail, `full_post` content and string categories refuse.
- Logged-in TT5 pages: persisted cookie sessions, role/capability-visible private
  posts, toolbar nodes/assets/bump styles, body classes, comment edit links,
  logged-in comment form and session-bound logout/unfiltered-HTML nonces.
  All 31 role/route, session, toolbar preference and mobile-hint cases pass.
  Draft/future previews, custom toolbar hooks and commenter cookies still refuse.
- Media: REST upload (raw/multipart; GIF/JPEG/PNG/WebP without EXIF, plain
  text), update and force delete; uploads dir, unique names, attachment meta;
  front-end srcset/sizes; media-new.php and its async-upload.php POST
  (`media:upload`, 55 programs). Sub-size bytes differ from Imagick (owner
  decision pending). upload.php (library) and attachment post.php: not yet.
- Feeds: posts RSS2, Atom, RDF and RSS 0.92 with archive/search titles; RSS2
  and Atom comment feeds (post/page, site-wide, archive; RSS2 search), 404
  feeds, emoji staticizing; XML sitemaps and XSL; robots.txt; canonical redirects.
- Cron: wp-cron.php and an in-process scheduler (once a minute, off with
  DISABLE_WP_CRON): lock, reschedule, publish_future_post, transients, trash,
  comment, auto-draft and recovery-key cleanup; update-check events run with
  no callbacks (SPEC 6.21). `cron:wp-cron`, 29 state programs. Site Health
  and export-file cleanup refuse before writing.
- Comment moderation: wp-admin/comment.php action links (trash, untrash, spam,
  unspam, approve, unapprove, delete) with wp_set_comment_status and the
  trash/spam meta, and edit-comments.php bulk actions, Undo links and Empty
  Spam/Trash (`admin:comment-moderation`, 36 state programs). Edit form,
  confirmation screens and approval notification mail: not yet. edit-comments.php:
  every status view, user_id and p (one post) filters, IP links, spam/trash rows,
  moderation result and error notices, and every role's row rules
  (`admin:edit-comments`, 29 screens); search, type filter, sorting, paging
  and the `same` notice refuse.
- Term screens (category, post_tag, link_category, wp_pattern_category): list,
  form/Ajax actions, term.php (`admin:edit-tags` 66 + 15 unit screens,
  `admin:term-writes` 80); edit.php nested category filters, post formats,
  the Patterns list (wp_block, taxonomy/term filter); nav-menus.php and
  widgets.php die pages. Shared term IDs refuse.
- Users: users.php list (role views, search, sorting, paging, messages,
  hidden columns, per-page), bulk role change and the delete confirmation
  and dodelete flows with reassignment; user-edit.php and profile.php
  updates through edit_user()/wp_update_user() with wp_http_referer (`admin:users` 54 screens,
  `admin:user-writes` 43 programs). Deleting a user with draft, pending,
  auto-draft or trashed posts and pages is ported; other owned content,
  mail (reset, new user, password/email change) and the user-new.php and
  user-edit.php forms (random `data-pw`, owner rule pending) refuse.
- Settings: options-discussion.php (with the forced-default avatar picker),
  options-media.php, options-privacy.php (set-privacy-page, missing/trashed
  page errors, create-privacy-page, the policy guide with its suggested
  text cache and text_change_check) and the discussion/media/writing
  options.php saves (`admin:settings` 15 screens, `admin:settings-writes`
  14 programs). The writing form (random strings), permalinks
  (got_url_rewrite, owner decision pending) and plugin policy texts refuse.
- Dashboard: index.php widgets for every role, saved widget order
  (do_meta_boxes' sorted boxes), closed/hidden boxes, the welcome panel;
  the closed-postboxes, hidden-columns, meta-box-order and
  update-welcome-panel Ajax actions; the Quick Draft post (edit_post() of
  the auto-draft). Events and News offline: the dashboard-widgets Ajax feeds
  (RSS errors, cached twelve hours, then shown inline) and
  get-community-events' error. The Site Health widget and menu counter from
  stored results, and the health-check-site-status-result Ajax action that
  stores them. Saved event locations refuse.
- Themes: themes.php for the compiled-in themes (cards, notices, Backbone
  templates, wp_prepare_themes_for_js, offline wp_update_themes, theme_roots),
  activation through switch_theme() and the next load's check_theme_switched()
  (menu/sidebar remapping, saved-sidebar restore, rewrite rule flush for
  plain and pretty permalinks), delete and auto-update branches; deleting a compiled-in
  theme refuses.
- Plugins: plugins.php for a site with no plugins (no PHP plugins ever run;
  none are compiled in): list, search, notices, offline wp_update_plugins,
  dependency data, recently_activated upkeep, activate/deactivate/bulk/clear
  branches; delete, update, error-scrape and resume refuse.
- Export: export.php form and the WXR 1.2 download (all content, posts with
  category/author/date/status filters, pages, media, other exportable
  types), plain, pretty and index permalinks, structured meta
  PHP-serialized; shared term IDs and requests missing their filter fields
  refuse. Admin screens build get_rest_url() under pretty permalinks.
- Import: import.php with wp_get_popular_importers()'s offline list and the
  invalid-importer notice/redirect. About, Credits (offline), Freedoms (with
  the privacy-notice redirect), Privacy and Get Involved screens
  (`admin:core` 57 screens, `admin:core-writes` 70 programs).
- moderation.php, admin-post.php (logged in, no handlers), press-this.php
  (no plugin), link-manager.php/link-add.php denial pages, revision.php's
  redirect when no revision is named, upgrade.php's "No Update Required";
  link.php and the revisions screen refuse.
- admin_init's _maybe_update_core/_plugins/_themes run offline: a due check
  stamps last_checked and stops, as WordPress does when wordpress.org is out
  of reach (they were skipped before).
- site-health.php refuses: its direct tests report PHP runtime facts (PHP
  version, modules, server); what wprs reports there needs an owner rule.
- Login: wp-login.php GET/POST sign-on, sessions, auth cookies, reauth
  redirect; admin-ajax.php (anonymous, and the logged-in term actions).

## Gate (smoke family)

`./harness/run quick` exits 0 when the failing set equals
`harness/known-failures/smoke.json`.

- Latest smoke run (2026-11-19): 108,486 cases, three known failures; the only
  new one is the owner-accepted machine-only `media:upload` raw-jpeg timing.
  Oracle guard passes; fmt, Clippy, tests and build pass. No baseline additions.
- HTTP: 495 of 495 pass, including the four-role front-end matrix. The baseline
  lists only two native-storage option cases and their suite (SPEC §5.3).
- Tied-timestamp ordering: owner-approved target-side `ANALYZE TABLE` after
  each fixture table load.
- Native PHP-storage options: 990 of 992. Two cases and their suite differ by
  design (SPEC §5.3; `docs/DEVIATIONS.md`).
- Everything else passes: 63,851 golden vectors in 52 suites, 2,048 storage,
  1,072 database, 212 hook, 256 cache, 992 option, 192 autoload, 2,976
  sanitizer and 303 transient programs; 37,585 capability and 151 auth
  vectors; 87 query cases; schema, installer, block registry, theme checks.
- Ledger (`docs/PARITY.md`): 394 of 4,383 functions, 217 of 7,528 methods,
  18 of 257 REST routes verified.

## Larger fixture families

- `unit` (theme unit test data plus generated content, 11 settings variants,
  sampled corpus) and `scale` (10,000 posts, 50,000 comments, 2,000 terms);
  `WPRS_FAMILY=unit ./harness/run quick`, details in `harness/README.md`.
  Their baselines are proposals until the owner accepts them.
- Latest unit run (2026-11-17): 3,785 of 7,678 HTTP cases pass, all 11
  fixture transfers pass, zero regressions. Last scale run (2026-11-16): all
  1,608 HTTP cases fail with 501; transfer passes.

## In progress

Lost-password POST, comment submission, authenticated admin screens, draft
and future previews, remaining theme branches. Galleries, media playback,
shortcodes in HTML attributes and non-hover navigation colors refuse.
Missing-static-path fallthrough is deferred (asset checks require 404).

## Next tasks

1. Continue remaining dynamic blocks, element/colour wrapper supports, then
   pretty permalinks.
2. wp-admin shell and block-editor groundwork (dashboard, editor
   bootstrap, the REST endpoints the editor loads, media uploads).
3. i18n (`.mo` loading, locale switching): both locale variants depend on it.

## Local performance check

`harness/bench/compare.py` (release, smoke, c=10): home 84.15, single 65.21, REST posts 244.64 req/s.

## Not yet covered by any test

- Process-wide object cache (SPEC §5.5) is not built (needs restart-free tests).
- Browser suites (SPEC §11.5), PHPUnit ports (§11.7), performance acceptance (§12).
- MariaDB 10.6+ untested live; CI `differential` never ran on Linux.

## Environment

- PHP 8.3.20 + OPcache (Herd), MySQL 8.0.40 on 127.0.0.1:3307, WordPress 7.1.4
  (db_version 61833); one harness instance per worktree and fixture family.
  Setup, checks and credentials handling: `harness/README.md`.
