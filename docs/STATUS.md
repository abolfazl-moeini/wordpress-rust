# Implementation status

Current state only. Keep under 150 lines; replace stale lines instead of
appending. Slice history is in the commit log and, up to 2026-11-16, in
`docs/STATUS-HISTORY.md`. Working rules are in `AGENTS.md`.

Updated: 2026-11-20 (front-end merge, script modules, interactivity and feeds).

## Scope and priority

- Single-site core first (SPEC §2.4, ADR 0011). Deferred until the owner
  reactivates them: multisite, XML-RPC, WXR import/export. Classic-style
  themes reactivated 2026-11-18 as compiled Rust crates (ADR 0014), after the
  block editor and media. Enabled multisite configuration is refused at startup.
- Usable core before exhaustive helper parity (SPEC §2.5). Pick work by the
  user-visible behaviour it unlocks.
- Owner requirement: launch is Rust-only, so wp-admin must reach parity too.
- Standing instruction: continue across sessions; commit verified slices.

## What works

- Fresh single-site install (`wprs install`): all 12 tables match PHP
  `wp_install()` in four prefix/charset configurations.
- Foundations: PHP value semantics, stored-value JSON codec, database
  session, hooks, object cache, options, transients, sanitizers, escaping,
  KSES, UTF-8, URL parsing, HTML decoder and tag processor, block parser.
- Main queries: dates, page paths, authors, attachments, full tax and meta
  queries, title/comment_count/password vars; WP_User_Query (REST users).
- Auth: salts, password hashes, nonces, auth cookies, capabilities
  (`map_meta_cap`, `has_cap`, `user_can`).
- REST: posts, pages, users, terms, comments, types, taxonomies and statuses
  reads; logged-in collections and `context=edit`; draft create/update with
  revisions, trash and force-delete; comment create/update/trash/delete
  (excluding notes). Writes verified with database state.
- Pretty permalinks: WP_Rewrite rules, rewrite request matching, pretty link
  builders and canonical redirects (unit postname variant: 420 of 698 sampled
  HTTP cases pass); pretty comment links and speculative-loading scripts.
- Front end (Twenty Twenty-Five): template canvas, global styles, block
  supports, fonts and scripts on home, paged, single, password, archives,
  search and 404. Query loops, comments, 46 TT5 patterns, duotone, featured
  image borders/shadow/overlay, static-front shortlinks and template-part
  theme injection. Navigation click/hover/always modes, latest-posts
  layouts and string categories, accordion, tabs and image lightbox.
  Interactive roots use one directive pass and the pinned script-module
  registry. Empty playlist/widget blocks and uncached offline core/rss render.
- Logged-in TT5: cookie sessions, private posts, toolbar, body classes,
  comment form and edit links, session-bound nonces (31 cases). Draft/future
  previews, custom toolbar hooks and commenter cookies refuse.
- Media: uploads (EXIF/IPTC and rotation, non-ASCII names, CBR MP3 with ID3v2
  text tags in any encoding, H.264 MP4), REST edit/post-process/sideload, upload.php, attachment post.php,
  media modal; [gallery]/[audio]/[video]/[playlist]/[embed], auto-embeds and
  oEmbed offline, the embed page and /oembed/1.0/embed (`media:upload`, 230
  programs). Refused: local-URL oEmbeds, cover art and other ID3 frames,
  VBR media, YouTube/Vimeo.
- Feeds: RSS2, Atom, RDF and RSS 0.92 posts; RSS2 and Atom comments;
  archive/search titles, 404 feeds, enclosures, galleries and emoji.
  XML sitemaps and XSL, robots.txt, canonical redirects, GET trackbacks
  and OPML without link outlines. Cached core/rss feeds refuse.
- Cron: wp-cron.php and an in-process scheduler (once a minute, off with
  DISABLE_WP_CRON): lock, reschedule, publish_future_post, transients, trash,
  comment, auto-draft and recovery-key cleanup; update-check events run with
  no callbacks (SPEC 6.21). `cron:wp-cron`, 29 state programs. Site Health
  and export-file cleanup refuse before writing.
- Comment moderation: action links, edit-comments.php bulk actions, Undo,
  Empty Spam/Trash, views, user/post filters and role-specific rows (36
  programs, 29 screens). Edit, confirmations, approval mail, search, type
  filters, sorting, paging and the `same` notice refuse.
- Term screens: categories, tags, link categories and pattern categories
  (66 + 15 unit screens, 80 write programs). Nested category filters,
  post formats, Patterns list, nav-menus.php and widgets.php die pages.
  Shared IDs refuse.
- Users: list filters, sorting, paging, preferences, bulk roles, profile
  edits and delete/reassign (54 screens, 43 programs). Other owned content,
  mail and random-password user forms refuse.
- Settings: discussion/media/privacy screens and discussion/media/writing
  writes (15 screens, 14 programs), privacy policy page and guide.
  Writing/permalink forms and plugin policy texts refuse.
- Site editor font library: font families and uploaded faces, updates,
  deletion and empty collections (Google Fonts deviation). Classic menu
  conversion waits on nav menu items.
- Core admin (57 screens, 142 write programs): dashboard, theme activation,
  plugin-less screens, WXR export, revisions/restore, offline updates,
  Site Health Status/Info and server tests, About/import/moderation,
  editor notices and offline install screens. Compiled-in theme editing
  and deletion, shared WXR terms, revisioned footnotes, Site Health
  directory sizes, updates/uploads, link.php and logged-out admin-post.php refuse.
- Login: wp-login.php GET/POST sign-on, sessions, auth cookies, reauth
  redirect; admin-ajax.php (anonymous, and the logged-in term actions).
- Classic themes (ADR 0014): Twenty Twenty-One as a compiled crate (theme-2021
  dev corpus 671/698; the rest is theme-independent); core legacy widgets,
  sidebars/widgets/widget-types and menu-location REST; wp-admin under TT1
  (lists, media library, settings, dashboard, themes.php, block editor
  and block widgets editor with the core widgets' admin scripts; themes,
  global-styles and pattern-category REST). nav-menus.php, customize.php,
  the block-types and block-patterns REST routes refuse for classic themes.

## Verification

- Smoke gate runs on the merge queue (see `docs/WORKFLOW.md`). Last recorded
  run (2026-11-19): 108,486 cases, 495/495 HTTP, two native-storage option
  differences and their suite (SPEC §5.3), and a machine-only raw JPEG
  timing failure. Fixture transfer uses the approved target-side `ANALYZE TABLE`.
- Ledger (`docs/PARITY.md`): 394 of 4,383 functions, 217 of 7,528 methods,
  18 of 257 REST routes verified.

## Larger fixture families

- `unit` (theme unit test data plus generated content, 12 settings variants,
  sampled corpus) and `scale` (10,000 posts, 50,000 comments, 2,000 terms);
  `WPRS_FAMILY=unit ./harness/run quick`, details in `harness/README.md`.
  Their baselines are proposals until the owner accepts them.
- Front-end merge (2026-11-20) passed 148 focused cases and 7,370 of 8,376
  unit HTTP cases (theme-2021 690/698). All 12 fixture transfers matched.
  Unit exits 1 with 1,006 differences and no accepted baseline. The last
  scale run (2026-11-16) matched transfer and returned 501 for 1,608 HTTP cases.

## In progress

Lost-password POST, comment submission, authenticated admin screens, draft
and future previews, remaining theme branches. Media playback, shortcodes
in HTML attributes and non-hover navigation colors refuse.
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
