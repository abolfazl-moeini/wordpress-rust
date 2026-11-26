# Implementation status

Current state only. Keep under 150 lines; replace stale lines instead of
appending. Slice history is in the commit log and, up to 2026-11-16, in
`docs/STATUS-HISTORY.md`. Working rules are in `AGENTS.md`.

Updated: 2026-11-25 (port/comment-api: comment.php and comment-template.php verified except the DB-bound counters (get_comment_count, get_approved_comments, check_comment_flood_db, wp_defer_comment_counting), wp_create_initial_comment_meta, wp_comment_form_unfiltered_html_nonce, classic comments_template/wp_list_comments (no classic theme in the unit family) and the pingback/trackback network functions; proofs are golden suites plus theme:tags-comments).
Updated: 2026-11-24 (port/deprecated: 40 of 412 deprecated.php functions verified with unit differential suites; the remaining rows need unported subsystems (users/author meta, terms, posts, themes, admin screens, multisite, i18n, HTTP) and wait on those).
Updated: 2026-11-21 (port/scale: unit 6,980/6,980 non-locale HTTP pass after offline wp_dropdown_languages fallback and --root in families.py; scale 1,607/1,607 HTTP + transfer pass).
Updated: 2026-11-20 (editors under every bundled block theme).
Updated: 2026-11-22 (query/REST: installed-theme collection and item reads support status filters, field selection and permission checks).
Updated: 2026-11-22 (query/REST: REST permission matrix Area 2 complete — `rest_permission_matrix_check` passes 55/55 content routes x 6 roles x all registered methods; advancing to Area 3: Cron).
Updated: 2026-11-25 (query/REST: cron site-health dry run no longer writes theme_roots early, do_all_pings clears pending _pingme/_encloseme on link-free posts, permission matrix suite runs in ~85s instead of ~7min; port/rest-routes landed after the Herd php.ini pin).
Updated: 2026-11-21 (query/REST: plugin GETs work for the empty compiled-in catalog; PHP plugin files are ignored and plugin mutations are not ported. Logged-in menu-item reads passed a PHP probe. REST widget writes (POST /widgets, PUT /widgets/<id>) work for block widgets and sidebar moves, PUT /sidebars/<id> works; search/meta/calendar/archives/categories/recent-posts/recent-comments/pages/custom_html/tag_cloud/nav_menu/text widgets also save, show rendered_form and POST widget-types/<id>/encode; audio/image/video/gallery media widgets also save and show forms, empty-content ones render empty (media with content refuses: render_media not ported); text widgets with markup and no visual flag (DOM check), rss and widget-types render are still Unsupported. Next: block-types, widget-types writes, icons, menu-items writes and invalid `context`).
Updated: 2026-11-22 (query/REST: persisted user preference writes validate and sanitize against the pinned schema. Next in REST content: batch validation).
Updated: 2026-11-22 (parity backfill batch 0: multi-report `wprs parity` + cumulative `parity-report.json` + `./harness/run parity` + smoke REST routes; cli-command 0->109/415, rest-route 40->85/257, function 402/4383, method 268/7528).
Updated: 2026-11-22 (parity backfill batch 1: core blocks; block 0->73/115).
Updated: 2026-11-22 (parity backfill batch 2: admin-ajax + ajax-callback + wp_ajax_* functions; admin-ajax 0->65/96, ajax-callback 0->65/96, function 402->467/4383).
Updated: 2026-11-22 (parity backfill batch 3: admin screens; admin-entry 0->66/135).
Updated: 2026-11-23 (admin gaps: admin.php, menu-header, edit-form-blocks, edit-tag-form, widgets-form-blocks, admin-functions, custom-background, async-upload, load-scripts, load-styles credited in the ledger; include-* direct-access cases added to admin:core).
Updated: 2026-11-25 (admin-ajax: every non-plugin/theme action is ported and proved; parse-embed, fullscreen-save-post, imgedit-preview, update-widget, oembed-cache on port/admin-ajax. Left: plugin/theme install/update/delete/search and edit-theme-plugin-file (filesystem + wordpress.org, deferred), generate-password (random output, no differential case).)
Updated: 2026-11-22 (parity backfill batch 4: classes, dispatched hooks, WXR export & icons functions; class 0->85/824, hook 0->156/3110, function 467->484/4383, cli-command 109->117/415).
Updated: 2026-11-22 (parity backfill batch 5: render_block_core_* and doc-comment functions/methods/classes; function 484->752/4383, method 268->400/7528, class 85->105/824; total 710->1884 verified).
Updated: 2026-11-23 (port/blocks: Area 2 Global styles and theme.json — WP_Theme_JSON, WP_Theme_JSON_Data, WP_Theme_JSON_Resolver, WP_Style_Engine*, WP_Duotone (all 38 methods), and global-styles-and-settings.php — complete and verified across `suite theme`; advancing to Area 3: Block theme template resolution).

## Scope and priority

- Single-site core first (SPEC §2.4, ADR 0011). Deferred until the owner
  reactivates them: multisite, XML-RPC. Classic-style themes reactivated
  2026-11-18 as compiled Rust crates (ADR 0014), after the block editor and
  media. WXR export and import reactivated 2026-11-21 by the integrator
  (SPEC §6.19, no remote attachment fetching). Enabled multisite configuration
  is refused at startup.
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
- HTML API: `wprs-html::processor` ports class-wp-html-processor.php and its
  stack, formatting, state and doctype classes (fragment and full parser,
  breadcrumbs, seek, serialize/normalize, same bailouts as PHP). Replayed from
  pinned PHP by the `WP_HTML_Processor::next_token`, `::is_special` and
  `WP_HTML_Doctype_Info::from_doctype_token` goldens. PHP's `_doing_it_wrong`
  notices are recorded in `Processor::diagnostics()`, not raised.
  `WP_HTML_Tag_Processor::set_modifiable_text` (raw-text elements, script
  types, processing instructions) has its own golden. Not ported: `__wakeup`
  guards and the deprecated `has_element_in_select_scope`.
- Theme and template tags: theme.php paths, supports, mods, custom header,
  background, logo, editor styles, starter content and custom CSS;
  class-wp-theme.php object API for the bundled themes; general-template.php
  dates, custom logo, tooltips, admin colour schemes; script-loader.php tag
  printers and polyfills. Proven by the `theme-api:*`, `theme:tags-*` and
  `general-template:funcs` suites. Left: dynamic block type registration,
  theme-compat header/footer/sidebar, theme file scans, the editor and TinyMCE
  registrations.
- Main queries handle dates, page paths, authors, attachments, tax and meta
  queries, and title, comment count, password, comment status and ping status.
  WP_User_Query backs the REST users collection.
- Auth: salts, password hashes, nonces, auth cookies, capabilities
  (`map_meta_cap`, `has_cap`, `user_can`).
- REST application passwords (users/<id>/application-passwords): the plain-HTTP
  case (501 `application_passwords_disabled` for every role and method) is
  verified; the store, Basic auth and handlers are not ported (Unsupported).
- REST reads cover posts, pages, users, terms, comments, types, taxonomies
  and statuses. Comment collections support authenticated edit context,
  author filters and threaded editor notes. Moderation counts exclude notes.
  Post writes cover drafts, revisions, trash and force-delete. Comment writes
  cover create, update, trash and force-delete. When no mail is due, notes
  can be created too, including empty resolution and reopen replies with
  `_wp_note_status` metadata. REST user creation covers profiles, default and
  explicit roles, validation and edit-context responses. REST user updates
  cover profile fields, roles, slug, email and password, with change notices
  to the old address. Creates and updates set or reset the registered
  `persisted_preferences` user meta. wp-links-opml.php supports sites without links.
- Pretty permalinks: WP_Rewrite rules, rewrite request matching, pretty link
  builders and canonical redirects (unit postname variant: 420 of 698 sampled
  HTTP cases pass); pretty comment links and speculative-loading scripts.
- Twenty Twenty-Five renders complete plain-permalink documents for home,
  posts, pages, archives, search and 404, with query loops, comments,
  search, image, navigation and 46 patterns. Latest-posts passes 132 probes.
  Latest-posts full post content, thumbnails and string categories are ported.
- Logged-in TT5 covers role-visible private posts, toolbar, body classes,
  comment forms and edit links, and session nonces. All 31 cases pass.
  Draft/future previews and commenter cookies are ported; only hooked callbacks refuse.
- Media covers uploads (EXIF/IPTC, rotation, non-ASCII names, CBR MP3 ID3v2
  text tags, H.264 MP4), REST edit/post-process/sideload, admin media screens,
  media shortcodes and offline embeds (`media:upload`, 235 programs).
  Area 1 (image sub-sizes on upload), Area 2 (image editing: WP_Image_Editor,
  wp_crop_image, image-edit.php, image-editor/crop-image/imgedit-preview Ajax,
  REST media edit/post-process; `media:image-edit`, 11 programs), Area 3
  (responsive image markup: wp_get_attachment_image/_src/_url/_srcset/_sizes,
  wp_calculate_image_srcset/sizes, wp_image_add_srcset_and_sizes,
  wp_filter_content_tags and loading/decoding/fetchpriority helpers;
  image helpers `add/has/remove_image_size`, `set_post_thumbnail_size`,
  `get_image_tag`, `attachment_url_to_postid`, `wp_expand_dimensions`,
  `wp_getimagesize`, `wp_get_webp_info`, `wp_get_avif_info` (`Avifinfo`),
  `file_is_valid_image`, `file_is_displayable_image`, `wp_exif_frac2dec`,
  `wp_exif_date2ts`, `wp_get_image_alttext` XMP, `wp_read_image_metadata`,
  `WP_Image_Editor` / `WP_Image_Editor_GD` / `WP_Image_Editor_Imagick`
  quality/format/suffix/size/make_image/save/stream/transform methods,
  `wp_get_image_encode_quality`, `wp_get_image_editor_output_format`,
  `_copy_image_file`, `_load_image_to_edit_path`, `load_image_to_edit`,
  `wp_maybe_generate_attachment_metadata`, `wp_max_upload_size`,
  `wp_get_audio_extensions`, `wp_get_video_extensions`,
  `wp_get_attachment_id3_keys`, `get_attached_media`,
  `get_attachment_taxonomies`, `get_adjacent_image_link`/`adjacent_image_link`,
  `get_previous_image_link`/`previous_image_link`,
  `get_next_image_link`/`next_image_link`, `get_media_embedded_in_content`,
  `get_post_galleries`/`get_post_gallery`/`get_post_galleries_images`/
  `get_post_gallery_images`, `gallery_shortcode`, `img_caption_shortcode`,
  `wp_mediaelement_fallback`, `wp_audio_shortcode`, `wp_video_shortcode`,
  `wp_playlist_shortcode`, `wp_playlist_scripts`,
  `wp_underscore_playlist_templates`; `media:content-tags`, 756 programs) and
  `image_make_intermediate_size` are complete and verified. Local-URL oEmbeds,
  other ID3 frames, VBR media and YouTube/Vimeo refuse.
  builders and canonical redirects, pretty comment links and speculative-loading
  scripts. Front-end HTTP parity, 2026-11-21 (main + this branch): unit family,
  full corpus (`WPRS_CORPUS_LIMIT=0`, 12 variants x 1875 requests incl. classic
  Twenty Twenty-One and the 2023/2024 block themes) fails only `locale-*` (deferred)
  and the i18n language switcher on entry:login, rest:index, rest:pretty-index;
  smoke `suite http:` 759 of 759 pass; scale family (default limit) passes.
- Front end (Twenty Twenty-Five, plain permalinks): complete block-theme
  documents through template-canvas.php (wp_head styles queue, global styles,
  block supports, scripts, fonts, footer): home, paged, single posts and
  pages, password posts, category/tag/author/date archives, search, 404.
  Query loops, comments family, search/image/navigation and 46 TT5 patterns.
  Hover submenus, home/social links: 108 exact PHP block probes pass.
  Latest-posts (excerpts, author, dates, category/author filters, legacy and
  grid layouts): 132 exact probes (`harness/latest_posts_check.py`). Featured
  images with a thumbnail, `full_post` content and string categories pass.
- Front end, final 2026-11-21: nested navigation-link submenus, site-logo block,
  custom-header support, toolbar updates node ported (navigation_items_check 144/144).
  Legacy widget block (id and idBase with signed instances; 200 probes,
  `harness/legacy_widget_check.py`) is ported; the search widget
  now renders (get_search_form built-in form). Still refusing: playlist tracks,
  responsive/pseudo block-style nodes in stylesheet.rs, gallery array sizes.
- Logged-in TT5 pages: persisted cookie sessions, role/capability-visible private
  posts, toolbar nodes/assets/bump styles, body classes, comment edit links,
  logged-in comment form and session-bound logout/unfiltered-HTML nonces.
  All 31 role/route, session, toolbar preference and mobile-hint cases pass.
  Draft/future previews and commenter cookies are ported; only hooked callbacks refuse.
- Media: uploads (EXIF/IPTC and rotation, non-ASCII names, CBR MP3 with ID3v2
  text and COMM frames in any encoding, genre references, Xing/Info VBR headers
  with or without a LAME tag (3.90+), TXXX/WXXX/URL/PRIV/UFID/PCNT/POPM/RBUF/POSS/ENCR/GRID/SEEK/AENC/OWNE/COMR/SIGN/ASPI/ETCO/SYTC/MLLT/RGAD/RVA2/EQU2/RVAD/EQUA/RVRB/GEOB/SYLT/CHAP frames, USER/USLT/LINK frames and ASCII MCDI, ID3v1/1.1 tags after CBR streams (Latin-1 bytes that are not UTF-8 save no metadata, as wpdb rejects them), H.264 MP4 with or without an AAC audio track), REST edit/post-process/sideload, upload.php, attachment post.php,
  media modal; [gallery]/[audio]/[video]/[playlist]/[embed], auto-embeds and
  oEmbed offline, the embed page and /oembed/1.0/embed (`media:upload`, 284
  programs). Refused: local-URL oEmbeds, IPLS, binary MCDI and other non-text ID3 frames (non-GIF/JPEG/PNG APIC, CTOC, ...),
  VBRI headers and LAME tags before 3.90, ID3v1 text in the media-modal description path and ID3v1 after Xing streams, YouTube/Vimeo.
  Media 2026-11-22: Area 1 (image sub-sizes on upload, `wp_update_image_subsizes`, positional crops in `image_resize_dimensions`, `image_make_intermediate_size`, and `POST admin-ajax.php?action=media-create-image-subsizes` with legacy support and 10-minute failed-upload cleanup) is complete and verified (`media:upload`). Area 2 (Image editing: `WP_Image_Editor` API, `wp_crop_image`, `wp_copy_parent_attachment_properties`, `wp-admin/includes/image-edit.php`, `GET imgedit-preview`, `POST image-editor`, `POST crop-image` with `WP_Site_Icon`, REST media edit/post-process) is complete and verified (`media:image-edit`, 11 programs; `media:upload`); advancing to Area 3 (Responsive image markup). MP4 also covers moov-after-mdat, rotated tracks and iTunes ilst tags; still refused:
  audio-only MP4/M4A/mov/webm, other udta items, HEVC/other codecs, version-1 headers.
- Feeds: posts RSS2, Atom, RDF and RSS 0.92 with archive/search titles; RSS2
  and Atom comment feeds (post/page, site-wide, archive; RSS2 search), 404
  feeds, emoji staticizing; conditional GET 304s (If-None-Match/If-Modified-Since,
  logged-in viewers refuse); XML sitemaps and XSL; robots.txt; canonical redirects.
- Cron: wp-cron.php and an in-process scheduler (once a minute, off with
  DISABLE_WP_CRON): lock, reschedule, publish_future_post, transients, trash,
  comment, auto-draft, export-file, personal-data-cleanup-requests,
  recovery-key cleanup and wp_site_health_scheduled_check; update-check events run with
  no callbacks (SPEC 6.21). `cron:wp-cron`, 31 state programs.
- Comment moderation covers row and bulk actions, status metadata, Undo,
  Empty Spam/Trash, and list views with user and post filters
  (`admin:comment-moderation`, 36 programs, `admin:edit-comments`, 29 screens).
  Edit forms, confirmations, approval mail, search, type filter, sorting,
  paging and the `same` notice refuse.
- Term screens (category, post_tag, link_category, wp_pattern_category): list,
  form/Ajax actions, term.php (`admin:edit-tags` 66 + 15 unit screens,
  `admin:term-writes` 80); edit.php nested category filters, post formats,
  the Patterns list (wp_block, taxonomy/term filter); nav-menus.php and
  widgets.php die pages. Shared term IDs refuse.
- Users covers list views, search, sorting, paging, bulk role changes,
  deletion with reassignment, and profile and user updates
  (`admin:users` 54 screens, `admin:user-writes` 43 programs). Deletion covers
  draft, pending, auto-draft and trashed posts and pages. Other owned
  content, mail and user-new.php/user-edit.php forms refuse.
- Settings (Area 2 complete, 2026-11-22) covers all core settings screens and
  saves: General (form, timezones incl. repeated UTC offsets, admin email
  confirm/dismiss), Writing (incl. legacy `initial_db_version < 32453`
  formatting options and `ping_sites`), Reading (incl. no-pages reset, page
  warnings, non-UTF-8 `blog_charset`), Discussion, Media (incl. custom
  `upload_path`/`upload_url_path`), Permalinks (incl. `category_base`-only),
  Privacy (page selection/creation, policy guide), All Settings (`options.php`
  GET/POST incl. masked `connectors_*_api_key` and `page_options`), and
  query-argument variants (`admin:settings` 34 screens, `admin:settings-writes`
  36 programs). Advancing to Area 3 (Mail, SPEC 6.16). Site language installs
  (`WPLANG`), changing `siteurl`/`home`, non-writable `.htaccess` and plugin
  policy texts refuse.
- Site editor font library covers family and face writes, font uploads and
  empty font collections. Menu conversion waits on classic nav menu items.
- Core admin covers Dashboard, theme activation, plugins, WXR export,
  import screen, About, moderation, authenticated admin-post, Press This,
  link lists, upgrade screen, revisions with diff and restore, offline
  update checks and installs, and Site Health Status/Info with REST and Ajax
  (`admin:core` 57 screens, `admin:core-writes` 142+ programs). Core `admin-ajax.php`
  interactive actions are ported (Area 1 done); Customizer (`customize.php`,
  `WP_Customize_Manager`, changesets/AJAX, preview frames and selective refresh)
  is ported for bundled themes (Area 2 done; classic-theme widgets refuse);
  Privacy tools (export/erase personal data requests end-to-end with mail, export-file cleanup)
  and Site Health (Status/Info tabs, direct/async REST & Ajax tests, directory sizes) are ported
  (Area 3 done);
  image-editor/crop/upload,
  oembed-cache/parse-embed/parse-media-shortcode, add-user/add-link-category,
  update-widget, deprecated Press This/fullscreen, and plugin/theme install/update/delete refuse. Shared term
  IDs, revisioned footnotes, directory sizes, update frames, upgrades and
  uploads, theme editor and logged-out admin-post.php refuse.
- Users: users.php list (role views, search, sorting, paging, messages,
  hidden columns, per-page), bulk role change and the delete confirmation
  and dodelete flows with reassignment; user-edit.php and profile.php
  updates through edit_user()/wp_update_user() with wp_http_referer (`admin:users` 54 screens,
  `admin:user-writes` 43 programs). Deleting a user with draft, pending,
  auto-draft or trashed posts and pages is ported; other owned content,
  mail (reset, new user, password/email change) and the user-new.php and
  user-edit.php forms (random `data-pw`, owner rule pending) refuse.
- Admin agent final note (2026-11-21): users.php also handles orderby=post_count
  and role=a,b; plugins.php validates plugin paths (plugin_basename/validate_file).
  Still refusing: orderby=meta_value, array users.php/plugins.php arguments,
  plugin files needing real plugin PHP, themes-not-installed (PHP fatal).
- Classic wp-admin 2026-11-22: Area 1 (single-site wp-admin entry screens, including
  font-library.php, options-connectors.php, media-upload.php, my-sites.php, network.php,
  and tools.php legacy 301 redirects; `admin:core` 111 programs) is complete; advancing to Area 2 (Settings).
- Settings: options-discussion.php (with the forced-default avatar picker),
  options-media.php, options-privacy.php (set-privacy-page, missing/trashed
  page errors, create-privacy-page, the policy guide with its suggested
  text cache and text_change_check) and the discussion/media/writing
  options.php saves (`admin:settings` 18 screens, `admin:settings-writes`
  18 programs). The writing form (random strings), permalinks
  (got_url_rewrite, owner decision pending) and plugin policy texts refuse.
- Site editor font library: font family create/update/force-delete (with
  child faces and files), font face uploads (woff/woff2/ttf/otf into
  uploads/fonts) and deletes, font collections (none registered: Google Fonts
  deviation). Classic menu to navigation conversion waits on nav menu items.
- Block and site editors under all three bundled block themes (TT5, TT4,
  TT3): per-theme block definitions, block styles, pattern categories and
  post templates (`site-editor:administrator:theme-*`). Block bindings:
  process_block_bindings with every core source (post-meta, post-data,
  term-data, pattern overrides, twentytwentyfive/format) for every supported
  attribute: paragraph, heading, list item, button, image (with the bound
  `wp-image-N` class), post date, navigation link/submenu
  (`site-editor:administrator:*-bindings`, `*pattern-overrides`).
  Next: re-measure M6 (docs/M6-E2E.md) with TT4 active.
- Block editor, 2026-11-21 (final): M6 setup now activates TT1 on wprs
  (`[themes] installed`); navigation.spec.js 23/25. TT1 front-end
  `wp_styles_for_blocks` transient now matches PHP (port/scale); left:
  classic-theme REST routes (block-types/patterns).
- Block editor e2e (Area 2, 2026-11-22, final): full M6 run on `992a9725`
  with `M6_THEME_ALIAS=twentytwentyone=twentytwentyfive` reached 890/1841
  passing (305 failed, 646 skipped/not run); remaining server-side wprs-only
  failures are Area 3 outbound HTTP requests (5), test themes/plugins, and
  Gutenberg-plugin-only specs. Area 2 complete; Area 3 (HTTP client and oEmbed,
  SPEC §6.16) complete (`wp_remote_*`, `wp_safe_remote_*`, `wp_remote_fopen`,
  `WP_HTTP_Proxy`, `WP_oEmbed`, `WP_oEmbed_Controller`, `WP_Embed`, discovery).
- Core admin (`admin:core` 57 screens, `admin:core-writes` 142 programs):
  Dashboard (layout Ajax, Quick Draft, offline Events/News, stored Site
  Health, remind-later); themes.php with activation and the next load's
  after_switch_theme (deleting compiled-in themes refuses); plugins.php for a
  plugin-less site; WXR export and import complete (SPEC §6.19: `export_wp()`
  all permalink kinds/filters/`rss2_site_icon()`, WXR 1.0/1.1/1.2 XML parser +
  `php_unserialize` in `wxr_parse_check.py`, `WP_Import` engine + `wprs import`
  CLI + `admin.php?import=wordpress` steps 0/1/2 in `wxr_import_check.py`,
  passwordless users, PHP-serialized->JSON meta, local attachment metadata;
  remote attachment fetching, `rewrite_urls=1`, and shared term IDs refuse);
  import.php; About pages; moderation.php, admin-post.php,
  press-this.php, link pages, upgrade.php; revision.php with the Text_Diff
  engine, restore and the get-revision-diffs Ajax (revisioned footnotes
  refuse); update-core.php offline (no offers, stored last-checked time,
  offline re-check and update no-ops; update frames refuse). admin_init
  update checks run offline; site-health.php Status tab (runtime tests
  report wprs facts), its REST tests and Ajax, the Info tab. Site Health is
  complete (directory sizes included). plugin-editor.php shows its no-plugins
  notice; theme-editor.php views wprs's theme files (saving refuses).
  plugin-install.php, theme-install.php and update.php are ported offline
  (the reactivation success and failure frames are ported with iframe_header/footer; the
  failure frame of installed plugins, bulk update frames and zip installs refuse). plugins.php
  delete-selected shows its confirmation page; verify-delete works for plugins in missing
  folders (installed plugins and delete errors refuse). Link Manager's list,
  bulk delete, Add/Edit Link forms and their save actions work (`admin:core-writes`).
- Login: wp-login.php GET/POST sign-on, sessions, auth cookies, reauth
  redirect; admin-ajax.php (anonymous, and the logged-in term actions).
- Classic themes (ADR 0014): Twenty Twenty-One as a compiled crate (theme-2021
  dev corpus 671/698; the rest is theme-independent); core legacy widgets,
  sidebars/widgets/widget-types and menu-location REST; wp-admin under TT1
  (lists, media library, settings, dashboard, themes.php, block editor
  and block widgets editor with the core widgets' admin scripts; themes,
  global-styles and pattern-category REST), nav-menus.php's Edit Menus view
  and Manage Locations tab with its save; switching block theme <-> TT1 from
  themes.php (sidebars, menu locations, wp_classic_sidebars), listed when
  `wprs.toml` `[themes] installed` names it. Done; leftovers: nav-menus.php's
  other write actions (add/update/delete menu, menu items), customize.php,
  and the block-types and block-patterns REST routes refuse for classic themes.

REST site-building (rest-site lane, 2026-11-22): Area 1 has nothing unported left
except `GET /wp-block-editor/v1/export` (a permitted request refuses: ZipArchive
bytes are nondeterministic and the harness decodes bodies as UTF-8) and
`/wp/v2/pattern-directory/patterns` (asks wordpress.org); both deny correctly
for every role. Area 2 (permission matrix): `editor:<role>:matrix-*` in
editor_check.py covers about 50 site routes x 6 roles for reads and 25 writes x 5
non-admin roles, plus `matrix-real-*` (8 item routes with real ids, view/edit/update/
delete, all roles) and context=edit on 19 collections (the wp_pattern_category list
resolves shared terms to the last taxonomy row, as PHP's primed term cache does). Area 3 (feeds, sitemaps, robots): nothing unported left except
fetch_feed/core/rss/atomlib (SimplePie, loopback HTTP) and sitemap provider hooks.

## Gate (smoke family)

- The merge queue runs the smoke gate against `harness/known-failures/smoke.json`.
  Latest recorded smoke run (2026-11-19): 108,486 cases, including 495 HTTP
  passes. The raw-JPEG timing failure was accepted as machine-only. The
  native PHP-storage option differences are documented in SPEC §5.3.
- Tied-timestamp ordering uses target-side `ANALYZE TABLE` after fixture loads.
- Ledger (`docs/PARITY.md`): 394 of 4,383 functions, 217 of 7,528 methods,
  18 of 257 REST routes verified.

## Larger fixture families

- `unit` (theme unit test data plus generated content, 12 settings variants,
  sampled corpus) and `scale` (10,000 posts, 50,000 comments, 2,000 terms);
  `WPRS_FAMILY=unit ./harness/run quick`, details in `harness/README.md`.
  Their baselines are proposals until the owner accepts them.
- Latest unit run (2026-11-21, port/scale): 7,462 of 8,376 HTTP cases pass
  (all 10 non-locale variants 698/698, 0 non-locale failures; only deferred
  `locale-de`/`locale-ar` fail 457 each), all 12 fixture transfers and
  `admin:edit-tags` pass. Latest scale run (2026-11-21, port/scale): all 1,607
  of 1,607 HTTP cases and fixture transfer pass (1,608/1,608).

## In progress

Lost-password POST, comment submission, authenticated admin screens, draft
and future previews, and remaining theme branches. Missing-static-path
fallthrough is deferred because asset checks require 404.

Site Editor (2026-11-21, final): global-styles block CSS covers pseudo,
custom-state and responsive nodes, button width calc(), paragraph
textIndent and duotone filter rules (`site_editor_check` 0 failing).
Background images and gradients (block, element and root nodes, uploaded
image size/position defaults) go through the style engine, and nested
custom CSS keeps pseudo elements outside `:where()`.
Still refused: global-styles duotone presets on the front end, nested
variations, root styles in variation stylesheets.

WP-CLI (ADR 0016): `wprs wp ...` with WP-CLI's argument validation and
output. Ported: option, post (+meta), user (+meta, roles/caps), term (+meta),
comment, transient, cache, rewrite, cron, menu, sidebar, widget, theme
mod/activate, core version/is-installed, plugin manage, site empty and
search-replace (value-aware on wprs JSON storage columns; --regex, --export
and --log refuse), role, cap, taxonomy, post-type, media image-size and
regenerate, export (WXR on stdout or split files; filtered export hooks,
non-builtin taxonomies and strtotime() forms beyond Y-m-d refuse). Next:
import, media import, db query/export.

## Next tasks

1. Blocks: Area 1 (Core blocks) is complete — all 115 core block rows, `core/rss` loopback feeds with items (RSS 2.0/Atom 1.0/RSS 1.0), and block-supports front-end render helpers are ported and verified (2026-11-22); advancing to Area 2 (Global styles and theme.json).
2. wp-admin shell and block-editor groundwork (dashboard, editor
   bootstrap, the REST endpoints the editor loads, media uploads).
3. i18n (`.mo` loading, locale switching): both locale variants depend on it.
4. REST note resolution and user writes, then canonical redirect gaps.

## Verification gaps
- wp-includes/taxonomy.php, category.php, class-wp-term(-query)/taxonomy/tax-query and wp-admin/includes/taxonomy.php are ported in wprs-query (`taxonomy_functions`, `term_query`, `term_writes`, `term_admin`) and proved against PHP on temporary tables by the `taxonomy_api_check` suite (ids `taxonomy-api:*`: values, hook arguments, DB state). Not ported: `_wp_batch_split_terms`, `_wp_check_for_scheduled_split_terms`, `_wp_check_split_nav_menu_terms`, `_wp_check_split_terms_in_menus` (need cron, theme mods, post meta), `wp_create_categories` with a post id, `get_ancestors` post-type branch. The same suite also proves the category-template filters (`taxonomy-api:category-template`, `walker-category`), `url_to_postid`, `image_add_caption` and the wp-admin media.php/file.php helpers (`media-filters`); the theme-tags oracle restores `blogname`/`ping_sites` after a ping scenario so later cases do not see them.

Process-wide object cache, browser suites, PHPUnit ports, performance
acceptance, MariaDB 10.6+ and Linux CI differential runs. The release smoke
bench (c=10) measured home 84.15, single 65.21 and REST posts 244.64 req/s.

## Environment

- PHP 8.3.20 + OPcache (Herd), MySQL 8.0.40 on 127.0.0.1:3307, WordPress 7.1.4
  (db_version 61833); one harness instance per worktree and fixture family.
  Setup, checks and credentials handling: `harness/README.md`.

- link-template.php: 8 differential suites (`link-template:*`, harness/link_template_check.py) verify all but 8 comment/bookmark rows (edit_bookmark_link and the comments navigation/pagination get+echo functions need comment-query and links state not ported outside TT1 wrappers); theme file paths are recorded in DEVIATIONS.md.
- post.php function API (port/post-api): readers, sanitizers, labels/caps, attachment readers and post caches live in `wprs-model` (`post_read`, `post_types`, `post_attachments`, `post_cache`) with golden proofs; still open: DB-bound rows (`get_posts`, `get_page_by_path`, trash/untrash, `wp_insert_attachment`, `wp_count_attachments`, `clean_post_cache`) and the `register_post_type` family (needs a WP_Post_Type registry).
