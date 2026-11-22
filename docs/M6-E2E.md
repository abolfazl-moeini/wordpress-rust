# M6 block-editor readiness: the Gutenberg e2e suite

A measurement, not a gate. It runs the Gutenberg end-to-end suite that matches
the pinned WordPress against the PHP reference and against wprs, and groups
the wprs failures by root cause so the editor work goes to the biggest gaps
first. Tooling: `harness/m6/` (outside `./harness/run quick`).

## Method

- **Suite.** `test/e2e/specs` of Gutenberg commit
  `8daba429215ef3dce75da4360156b1a2f39897c6` (23.6.0-rc.1), the build
  WordPress 7.1.4 ships (`wordpress-develop` 7.1.4 `package.json`,
  `gutenberg.sha`): 1841 tests in 319 files, Chromium project only, with
  `@playwright/test` 1.61.1 and `@wordpress/e2e-test-utils-playwright`
  1.51.0. The RTC WebSocket specs are excluded, as Gutenberg's own default
  config excludes them.
- **Sites.** One instance, two sites, each with its own database and port:
  - PHP: a hard-linked copy of the instance's WordPress 7.1.4 reference,
    configured like `.wp-env.test.json`: Gutenberg's e2e test plugins,
    mu-plugins and test themes (Twenty Twenty-One from wordpress-develop
    7.1.4, not downloads.wordpress.org), `WP_DEBUG`/`SCRIPT_DEBUG` off,
    admin/password.
  - wprs: `wprs install` on a fresh database, admin/password.
  - Both use plain permalinks, as wp-env leaves them; the navigation specs
    switch to `/%postname%/` and back themselves.
- **Offline.** The PHP site blocks every outbound HTTP request (an mu-plugin
  on `pre_http_request`); the browser maps `*.wordpress.org`, `*.w.org` and
  `*.gravatar.com` to 0.0.0.0.
- **Load.** One Playwright worker per site (two in total); the specs share a
  site's state, as in Gutenberg CI.
- **Setup.** Gutenberg's global setup (log in, activate Twenty Twenty-One,
  delete posts, pages and patterns, reset preferences), recording each step
  instead of aborting, in `results-<site>/setup-report.json`.
- **Attribution.** `harness/m6/m6_report.py` gives each failing wprs test
  the first "not implemented" warning the wprs server logged while it ran;
  tests without one are classified by their error message.

Not comparable by design: specs that activate one of Gutenberg's PHP test
plugins or test themes. wprs runs no PHP plugins and serves compiled-in
themes only (docs/DEVIATIONS.md), so those fail on wprs whatever the editor
does; they are grouped separately below.

## Results (2026-11-20)

Measured on wprs `579d9b3` plus the widget, preference and post-delete fixes
that became `a1f4617` (the run started after them; earlier runs found the
blockers listed under "Fixed while measuring").

| Site | Tests | Passed | Failed | Skipped or did not run |
| ---- | ----: | -----: | -----: | ---------------------: |
| PHP (WordPress 7.1.4) | 1841 | 1610 | 163 | 68 |
| wprs | 1841 | 217 | 979 | 645 |

PHP's 163 failures are Gutenberg-plugin-only or environment specs:
collaboration (51), connectors (19), interactivity (18), user taxonomies
and post types (11) and a few editor specs; 109 of wprs's failures also fail
on PHP. wprs's "did not run" count is high because serial `describe` blocks
stop at their first failure.

### wprs failures by root cause

Most common first. "wprs-only" excludes tests that also fail on PHP.

| # | Failures (wprs-only) | Root cause | Area |
| -: | -: | --- | --- |
| 1 | 561 (543) | The block editor (`post-new.php`, `post.php`) refuses themes other than Twenty Twenty-Five: their registries (theme.json, block styles, global styles data) are not compiled in. A spec activates Twenty Twenty-Four; the suite's reset theme (Twenty Twenty-One) cannot be activated on wprs, so every later editor spec runs under it. | Site Editor (themes, global styles): reported |
| 2 | 83 (68) | Specs that activate one of Gutenberg's PHP test plugins (`/wp/v2/plugins` is unported; wprs runs no PHP plugins). | Not comparable (docs/DEVIATIONS.md) |
| 3 | 74 (69) | Specs that activate a test theme (`emptytheme`, `gutenberg-test-themes/*`, Twenty Twenty-One). | Not comparable; test themes |
| 4 | 47 (1) | `/wp/v2/users` collections for `list_users` without a capability filter (the author dropdowns). Fails on PHP too in all but one test. | Query/REST (read routes): reported |
| 5 | 26 | core/page-list rendering (title post KSES) through the block renderer. | Block rendering |
| 6 | 20 | core/accordion-item's render callback (Interactivity API derived state). | Block rendering / Interactivity |
| 7 | 20 | core/navigation submenu entity visibility. | Block rendering |
| 8 | 18 | Block bindings in the site editor (`site-editor.php`). | Site Editor: every core source and supported attribute (image included) now renders |
| 9 | 18 (16) | `admin-ajax.php?action=wp-compression-test` attributed by the first report; it only logs a console error (see the second run). | — |
| 10 | 17 (15) | `/wp-block-editor/v1/url-details` (link previews). | Block editor REST |
| 11 | 11 | oEmbed auto-embeds in rendered content. | Embeds |
| 12 | 10 | core/image lightbox attributes. | Block rendering |
| 13 | 9 (0) | Settings screens with query arguments (connectors specs; fail on PHP too). | wp-admin settings |
| 14 | 9 | Fit-text typography support. | Block rendering |
| 15 | 6 (5) | Block bindings through REST rendering. | Block rendering |
| 16 | 6 | `/wp/v2/settings` updates of `timezone_string`. | REST settings |
| 17 | 5 | core/gallery `randomOrder`. | Block rendering |
| 18 | 5 | options-permalink.php (the navigation specs switch permalinks there). | wp-admin settings |
| 19 | 3 each | `/wp/v2/themes` without `status=active`; non-JSON REST bodies; `POST /wp/v2/blocks` with hooked blocks. | REST |
| — | ≤ 2 each | `POST /wp/v2/users`, autosaves with revisioned meta, `post-new.php?post_title=`, General/Writing/All Settings forms, attachment arguments, `POST /wp/v2/menus`, fileinfo, `OPTIONS /batch/v1`, `/wp/v2/widgets`, block-directory search. | Various |

### Second run: the reset theme mapped to Twenty Twenty-Five

The suite resets to Twenty Twenty-One, which wprs does not ship, so after a
spec switched themes every later editor spec ran under that theme (cause 1
above). A second wprs run, on wprs `e32cb01` plus the page-list, submenu,
lightbox, gallery and timezone changes of `e8b4183`, mapped
`activateTheme( 'twentytwentyone' )` to Twenty Twenty-Five
(`M6_THEME_ALIAS=twentytwentyone=twentytwentyfive harness/m6/m6_run.sh wprs`)
to show the editor failures behind it:

| Site | Tests | Passed | Failed | Skipped or did not run |
| ---- | ----: | -----: | -----: | ---------------------: |
| wprs, reset theme mapped | 1841 | 627 | 553 | 661 |

| Failures (wprs-only) | Root cause | Area |
| -: | --- | --- |
| 116 (99) | Specs needing a PHP test plugin. | Not comparable |
| 49 (48) | core/navigation responsive submenu visibility (the navigation-submenu-visibility specs). | Block rendering |
| 47 (1) | `/wp/v2/users` for `list_users` (also fails on PHP). | Query/REST: reported |
| 42 | REST comment creation other than block notes (the Block Notes specs' replies). | REST comments |
| 39 (36) | Specs needing a test theme. | Not comparable |
| 37 (34) | No server error: the editor behaves differently (client-side asserts and timeouts). | Investigate per spec |
| 22 (21) | Excerpt wrapper block rendering (revisions specs). | Block rendering |
| 20 | core/accordion (Interactivity API derived state). | Block rendering / Interactivity |
| 20 | Block bindings in the site editor. | Site Editor: reported |
| 18 (16) | `/wp-block-editor/v1/url-details`: wprs has no outbound HTTP client yet. | Block editor REST |
| 15 | `OPTIONS /batch/v1`. | REST |
| 14 | Fit-text typography (Interactivity API). | Block rendering / Interactivity |
| 12 (11) | Deleting site-setting pages (fixed in `e8b4183`, after this run's build). | REST deletes |
| 9 each | Settings screens with query arguments (fail on PHP too); image lightbox enabled; revisions `page` parameter. | Various |

The compression test (`admin-ajax.php?action=wp-compression-test`) only logs
a console error, which the e2e fixture does not fail on, so the report never
counts it as a cause (run 1's row 9 was this misattribution).

### Fixed while measuring

These stopped the suite before any spec ran, or before the editor loaded,
and are on main with differential cases:

- `HEAD` requests (REST root discovery), `admin-ajax.php?action=rest-nonce`,
  logging in again while holding auth cookies (`c4ab093`).
- The editor and media settings under pretty permalinks (`90b35a2`).
- Core widget settings options created on each request as
  `wp_widgets_init()` does, so `check_theme_switched()` no longer refuses
  the editor after a theme switch; stored editor preferences printed into
  admin screens; deleting published posts (`a1f4617`).

### Fixed after the second run

On main with differential cases (editor, http and theme suites):

- Navigation submenu visibility modes, excerpt wrapper blocks,
  `OPTIONS /batch/v1`, deleting site-setting pages and sticky posts,
  `timezone_string` updates (`e8b4183`, `641df73`).
- `/wp-block-editor/v1/url-details` on the blocked path: validation,
  permissions and the `no_response` answer WP_Http gives when outbound HTTP
  is blocked (wprs has no HTTP client; a request that would leave the
  process still answers 501).
- Revision collections with `page`/`per_page`; autosaves carrying the
  revisioned `footnotes` meta.
- The Interactivity API's server-side directive processing (root block
  only, as WP_Block::render does), with core/accordion, fit text and the
  image lightbox on top of it, and block-theme script module output (import
  map, head and footer modules, preload priority, module data).

### Third run (2026-11-22): reset theme mapped after REST batch, comment writes, and Interactivity

Measured on wprs `f7584c40` plus the `get_theme_mods()` fallback when the
`current_theme` option is absent (fresh `wprs install` otherwise answered 501
on `HEAD /` via `core/site-logo`, breaking REST root discovery), with
`M6_THEME_ALIAS=twentytwentyone=twentytwentyfive harness/m6/m6_run.sh wprs`:

| Site | Tests | Passed | Failed | Skipped or did not run |
| ---- | ----: | -----: | -----: | ---------------------: |
| wprs, reset theme mapped | 1841 | 858 | 334 | 649 (41 skipped, 608 did not run) |

| Failures | Root cause | Area |
| -: | --- | --- |
| 91 | Test theme not available (`emptytheme`, `gutenberg-test-themes/*`, `darktheme`, `emptyhybrid`). | Not comparable |
| 70 | Needs a PHP test plugin or `/wp/v2/plugins`. | Not comparable |
| 54 | Editor behaviour differs without a server error (mostly TT1 color palette/layout assertions under the TT5 alias: contrast-checker 7, cover 6, buttons 4, navigation 3, font-size-picker 3, publishing 3). | Theme alias / investigate per spec |
| 50 | `editor/collaboration` (`sanitize_option` string-coercion on `options.php`; fails on PHP too). | Gutenberg-plugin-only |
| 12 | Settings screens with query arguments (`connectors`, `user-taxonomies`, `user-post-types`, `font-library`, `guidelines`). | Mostly Gutenberg-plugin-only |
| 10 | `block-notes.spec.js`: post-author note notifications (6) and trashing top-level notes with their replies (4). | REST comments / notifications (fixed below) |
| 5 | `rest_no_route` (`user-taxonomies`, `user-post-types`; fail on PHP too). | Gutenberg-plugin-only |
| 5 | Theme pattern `twentytwentyfour/banner-project-description` (`site-editor-inserter`, `zoom-out`). | Bundled themes |
| 4 | `/wp/v2/themes` without `status=active` (`image`, `block-removal`, `block-style-variations`). | REST themes |
| 4 | Outbound HTTP requests (`links`, `navigation`). | HTTP client / oEmbed |
| 4 | REST dates outside local ISO8601 seconds (`switch-to-draft`). | REST dates |
| 3 each | REST updates of `default_post_format` (`post-type-locking`, `post-type-templates`); `post-new.php?post_title=` (`block-fields-pattern-overrides`, `change-detection`). | REST / wp-admin |
| ≤ 2 each | Fileinfo beyond prose/PDF, `OPTIONS /wp/v2/block-directory/search`, non-GIF/JPEG/PNG/WebP image signatures (HEIC), template autosaves, rendering widgets for a block theme (under TT5 alias), image edit post fields, attachment `type`/`url` args, `edit.php?trashed=`, autosave previews with footnotes. | Various |

### Fixed after the third run

- `get_theme_mods()` falls back to `wp_get_theme()->get( 'Name' )` when the
  `current_theme` option is absent (fresh installs).
- `wp_notify_postauthor()` for `'note'` comments (including `get_edit_post_link`
  and `rest_insert_comment` firing `wp_new_comment_via_rest_notify_postauthor`),
  and `wp_trash_comment()` trashing direct child notes of top-level notes.
  Single-spec check: `block-notes.spec.js` 36/48 -> 46/48 passed (only 2
  TT5-alias popover overlap timeouts remain).
- All 57 Twenty Twenty-Four patterns compiled in (`patterns::twentytwentyfour`),
  unregistered non-core pattern slugs (such as TT4's offline Pattern Directory
  slug `clients-section`) return `None` as `WP_Block_Patterns_Registry::get_registered()`
  does, and `WP_REST_Themes_Controller` handles `/wp/v2/themes` with any/no
  `status`, `_fields`, and `/wp/v2/themes/<stylesheet>` (with `theme_roots`
  site transient sync and inactive-theme fields/links). Targeted spec check:
  `site-editor-inserter.spec.js` and `zoom-out.spec.js` pass completely;
  zero `banner-project-description` or `/wp/v2/themes` 501s remain across the
  5 affected specs (26/38 passed).

- Full `rest_parse_date()` / `rest_get_date_with_gmt()` in `wprs-query` and
  `wprs-rest` (ISO8601 dates with `Z`, fractional seconds, `±HH` / `±HH:MM`
  offsets, and `t`/` ` separators, plus `date`/`date_gmt: null` reset on post
  writes), `post-new.php` initial-edit query arguments (`post_title`,
  `content`, `excerpt` via `esc_html` on the in-memory auto-draft), and
  `default_post_format` / `set_post_format()` on auto-draft creation,
  `edit-form-blocks.php` post-format block templates (`core/audio`,
  `core/gallery`, `core/image`, `core/quote`, `core/video`), and REST post
  `format` writes. Targeted spec check: 29/30 passed across
  `switch-to-draft.spec.js` (8/8), `block-fields-pattern-overrides.spec.js`
  (all passed), and `change-detection.spec.js` (only `edit.php?trashed=`
  remains).
- Editable post fields (`title`, `caption`, `description`, `alt_text`, `post`)
  on `POST /wp/v2/media/<id>/edit`, ignoring unregistered attachment arguments
  (such as Gutenberg's `type`) on `POST/PUT /wp/v2/media`, `url` parameter
  validation and `create_item_from_url()` pre-fetch/blocked-HTTP paths on
  `POST /wp/v2/media`, `OPTIONS` on `/wp/v2/templates/<id>` and
  `/wp/v2/template-parts/<id>`, `edit.php` bulk-action notice arguments
  (`updated`, `locked`, `deleted`, `trashed`, `untrashed`, `ids`, `skipped`)
  with Undo/Edit links and `REQUEST_URI` stripping, and two-tick
  `wp_verify_nonce()` verification in `async-upload.php`. Targeted spec check:
  39/43 passed across `image.spec.js` and `change-detection.spec.js`
  (`change-detection.spec.js` 100% pass; `image.spec.js` rotating modal and
  Openverse drag-and-drop pass; only outbound HTTP sideload, a PHP test plugin,
  and `emptytheme` fail).

### Fourth run (2026-11-22): reset theme mapped after media edit, REST dates, patterns, and themes

Measured on wprs `1be8517f` with `M6_THEME_ALIAS=twentytwentyone=twentytwentyfive harness/m6/m6_run.sh wprs`:

| Site | Tests | Passed | Failed | Skipped or did not run |
| ---- | ----: | -----: | -----: | ---------------------: |
| wprs, reset theme mapped | 1841 | 878 | 315 | 648 (41 skipped, 607 did not run) |

| Failures | Root cause | Area |
| -: | --- | --- |
| 94 | Test theme not available (`emptytheme`, `gutenberg-test-themes/*`, `darktheme`, `emptyhybrid`). | Not comparable |
| 75 | Needs a PHP test plugin or `/wp/v2/plugins`. | Not comparable |
| 55 | Editor behaviour differs without a server error (mostly TT1 palette/layout assertions under the TT5 alias: contrast-checker 7, cover 6, buttons 3, navigation 3, font-size-picker 3, publishing 3). | Theme alias / investigate per spec |
| 50 | `editor/collaboration` (`sanitize_option` string-coercion on `options.php`; fails on PHP too). | Gutenberg-plugin-only |
| 11 | Settings screens with query arguments (`connectors`, `guidelines`, `user-post-types`, `user-taxonomies`). | Gutenberg-plugin-only |
| 5 | `rest_no_route` (`user-post-types`, `user-taxonomies`; fail on PHP too). | Gutenberg-plugin-only |
| 5 | Outbound HTTP requests (`image`, `links`, `navigation`). | Area 3 (HTTP client / oEmbed) |
| 4 | `site-editor-inserter`: Patterns tab active state on zoom level. | Investigate |
| 2 each | Fileinfo beyond prose/PDF (`paragraph`, `playlist`); `OPTIONS /wp/v2/block-directory/search` (`block-directory`); non-GIF/JPEG/PNG/WebP image signatures (`heic-unsupported-error`); template autosaves (`template-id-format`); rendering widgets for a block theme (`widgets`). | Various |
| 1 each | `GET /wp/v2/users/<id>?context=edit` (`avatar`); autosave previews with footnotes (`footnotes`); client-only assertions (`block-switcher`, `list-view`, `post-summary`, `wasm-inlining`). | Various |

### Fixed after the fourth run

- `OPTIONS /wp/v2/block-directory/search` (and template/template-part autosaves `OPTIONS`).
- `GET /wp/v2/users/<id>?context=edit` (matching `WP_REST_Users_Controller::get_item_permissions_check()` `rest_forbidden_context` check and edit-context response).
- `WP_REST_Template_Autosaves_Controller` (`GET`/`POST /wp/v2/templates/<id>/autosaves`, `GET /wp/v2/templates/<parent>/autosaves/<id>`, and `/wp/v2/template-parts/...` equivalents), plus allowing database templates in `wp_get_post_content_block_attributes()`.
- `_wp_preview_meta_filter()` for revisioned `footnotes` post meta during autosave previews (`QueryContext::activate_preview_meta()` / `preview_meta_active()`, wired in `WP_Query::set_preview()` and `core/footnotes`).
- Targeted spec check: 11/11 passed across `avatar.spec.js` (1/1), `block-directory.spec.js` (2/2), `footnotes.spec.js` (6/6), and `template-id-format.spec.js` (2/2).

### Next

In order: remaining small wprs-only M6 clusters (`heic-unsupported-error` non-GIF/JPEG/PNG/WebP image signatures, `playlist` audio fileinfo detection, `site-editor-inserter` Patterns tab), then Area 3 (HTTP client and oEmbed, SPEC 6.16).

### Fifth run (2026-11-22, final Area 2): after avatar, block-directory, footnotes, template-autosaves, and HEIC/AVIF fixes

Measured on wprs `992a9725` with `M6_THEME_ALIAS=twentytwentyone=twentytwentyfive harness/m6/m6_run.sh wprs`:

| Site | Tests | Passed | Failed | Skipped or did not run |
| ---- | ----: | -----: | -----: | ---------------------: |
| wprs, reset theme mapped | 1841 | 890 | 305 | 646 (41 skipped, 605 did not run) |

Remaining failures break down into: 91 missing test themes (`emptytheme`, `gutenberg-test-themes/*`, `darktheme`, `emptyhybrid`, `twentytwenty`), 75 PHP test plugins / `/wp/v2/plugins`, 54 editor behaviour/layout differences without a server error (mostly TT1 vs TT5 alias assertions), 50 `options.php` string-coercion (`editor/collaboration`, fails on PHP too), 11 settings screens with query arguments (Gutenberg-plugin-only), 5 `rest_no_route` (Gutenberg-plugin-only), 5 outbound HTTP requests (`image`, `links`, `navigation` — Area 3), 4 `site-editor-inserter` Patterns tab zoom state (passes 5/5 in isolation), 2 `unique names for images converted on output` (`heic-unsupported-error`, fails on PHP too), and 8 single-test client/theme failures. Area 2 is complete; remaining server-side wprs-only work moves to Area 3 (HTTP client and oEmbed).
