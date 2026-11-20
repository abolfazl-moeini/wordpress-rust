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
| 8 | 18 | Block bindings in the site editor (`site-editor.php`). | Site Editor: null-valued bindings and pattern-overrides values (paragraph, heading, list item, button) render; other source values still refuse |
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

### Next

In order: theme registries for the other bundled themes (Site Editor
owners); REST comment creation (reported); a third run to re-rank what is
left; options-permalink.php (web-server detection and `.htaccess` writes);
an outbound HTTP client for url-details and oEmbed. Since run 2 (current
binary, single specs): quote 18/18, links 25/27; inserting-blocks 2/18 is
blocked by logged-in `/batch/v1` (deleteAll* request utils), the next
editor slice.
