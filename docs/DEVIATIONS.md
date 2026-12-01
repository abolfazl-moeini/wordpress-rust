# Behavioral deviations

Standing product deviations are defined in SPEC.md §§2.3 and 5.3. The storage
consequence below follows the mandatory JSON format in §5.3.

## Autoload size measures JSON storage

Reference: wp-includes/option.php::wp_filter_default_autoload_value_via_option_size.
The default autoload heuristic measures the bytes produced by maybe_serialize.
Rust measures its actual SPEC §5.3 stored bytes, including the JSON string guard.
JSON and PHP serialization can have different byte lengths, so the inferred
`auto`/`auto-off` choice can differ near the filtered size threshold (150000 bytes
by default). Explicit boolean/on/off choices keep their source behavior. This is
a consequence of the required storage substitution, not a separate size policy.

The harness retains an unmodified PHP-storage oracle and reports every mismatch
as native-options:NNNN. A separate, explicitly labeled SPEC5.3 oracle runs the
same actual WordPress APIs and the actual WordPress size function, substituting
only the stored payload passed to that function. The direct 192-program policy
corpus remains unmodified. Native mismatches are never converted into passes or
excluded from reports. Both corpora and their source/storage metadata are checked.

## Generated image sub-sizes are compared by dimensions

Reference: wp-includes/class-wp-image-editor-imagick.php (`multi_resize`,
`make_subsize`), wp-admin/includes/image.php::wp_create_image_subsizes.
SPEC §2.3 already allows resized image bytes to differ from GD/Imagick output.
Owner decision 2026-11-18: because the bytes differ, so does the `filesize`
WordPress records for each generated file. The `media:upload` suite therefore
compares generated `-WxH` and `-scaled` files by MIME type and dimensions, and
masks `filesize` inside `sizes.*` (and the top-level `filesize` of a `-scaled`
attachment) in `_wp_attachment_metadata` and REST `media_details`
(harness/NORMALISE.md). File names, dimensions, MIME types and the rest of the
stored metadata must still match. User-visible effect: generated files and the
sizes shown for them differ in bytes. Evidence: `harness/media_sizes_report.py`;
pinned by the `media:upload` image sub-size programs.
Integrator decision 2026-11-20 (owner delegated): the same applies to the
generated `-scaled` and EXIF `-rotated` copies an attachment's file can be,
so the attachment's own REST `filesize` and the media modal's
`filesizeInBytes`/`filesizeHumanReadable` are masked for them as well, and
for the `-edited` attachments the REST image editor saves.

## Fixed 2 MiB upload limit

Reference: wp-includes/media.php::wp_max_upload_size, which returns
`min( upload_max_filesize, post_max_size )` from php.ini (filterable through
`upload_size_limit`). wprs has no php.ini; it uses the PHP defaults of the
reference configuration (2M and 8M), so wp_max_upload_size() is a fixed
2 MiB (`MAX_UPLOAD_SIZE` in src/admin). User-visible effect: media-new.php,
the media modal and the block editor show "Maximum upload file size: 2 MB"
and the uploaders refuse larger files client-side; the limit is not yet
configurable in `wprs.toml`. The HTTP front end's request-body limits are
separate. Pinned by the `media-new.php` cases in harness/admin_screens_check.py
and the post editor cases in harness/editor_check.py.

## Initial single-site phase

Owner decision 2026-11-16: multisite, legacy/classic theme compatibility, XML-RPC
and WXR import/export are later work (SPEC §2.4; ADR 0011). Their detailed contracts
are retained, with feature-specific acceptance deferred. They are not reported as
working. Active core tests remain intact; shared single-site/block-theme behavior
is still required. PHP database opening remains unsupported, and startup messages
must not present deferred WXR as an available migration workflow.

## Unimplemented behavior

Unimplemented functions and HTTP entry points remain gaps, returning HTTP 501;
they are failures in the differential report, not accepted deviations.

The native harness decision is recorded in SPEC.md §11.1 and ADR 0001. The PHP
development server is test infrastructure, not a product behavior deviation or
an approved performance baseline.

## Failed fresh-install data initialization rolls back

The Rust fresh installer holds its empty-database lock through initialization and
wraps data writes in one transaction. If a later initialization step fails, its
earlier option/role writes are rolled back and the command reports failure.
MySQL's implicitly committed schema remains unmarked for inspection; retries
refuse it. WordPress's separate initialization queries do not provide this
transactional rollback. The operator therefore gets empty tables instead of a
partially populated failed installation. ADR 0012 records the choice.

`installer:fresh-site` denies the final role upsert after the bulk
option insert, checks that data is empty despite advanced AUTO_INCREMENT state,
and verifies that the installer lock was released. Successful data state still
matches the pinned PHP initializer, apart from the mandated JSON storage codec.

## Fresh install skips update checks and the permalink probe

`wprs install` follows wp-admin/includes/upgrade.php::wp_install with two
recorded differences (ADR 0013):

- The `wp_version_check`, `wp_update_plugins` and `wp_update_themes` events are
  not scheduled, since update checks against wordpress.org are removed (SPEC §6.21).
  No `cron` option exists until another event is scheduled.
- The pretty-permalink loopback probe and rewrite flush are not run. With
  external HTTP blocked, as the harness reference is configured, WordPress falls
  back to plain permalinks; that final state is what the Rust installer leaves.
  Server rewrite files (.htaccess/web.config) are never written.

`installer:fresh-site` runs the real `wp_install()` against side-by-side tables
with those two behaviors disabled and compares every row of all 12 tables,
apart from the JSON storage codec, bcrypt salts and wall-clock timestamps. The
new-site email (wp_new_blog_notification) is sent through wp_mail and
compared as captured mail; a generated password is also printed once by the
command.

## setup-config.php writes wprs.toml, private and never replaced

Reference: wp-admin/setup-config.php step 2. WordPress writes `wp-config.php`
with fopen( 'w' ) (replacing a file that appeared meanwhile) and then
`chmod( $path_to_wp_config, 0666 )`. wprs writes its configuration file
instead (the `--config` path, `wprs.toml`, SPEC §4.5), creates it with
O_EXCL so an existing file is never replaced, and gives it mode 0600, because
it holds the database password and the eight keys and salts. The screens keep
WordPress's wording, which names `wp-config.php`.

Owner-approved 2026-11-20. `installer:setup-config:success` checks that the
written wprs.toml is not readable or writable by group or others, alongside
the posted settings and freshly generated keys on both sides.

## Remote block patterns are never loaded

Reference: wp-includes/block-patterns.php::_load_remote_block_patterns,
_load_remote_featured_patterns and _register_remote_theme_patterns. WordPress
fetches the core, featured and theme-declared patterns from the wordpress.org
Pattern Directory (through /wp/v2/pattern-directory/patterns) unless the
`should_load_remote_block_patterns` filter returns false. wprs never calls
wordpress.org (SPEC §6.21), so it registers only core, theme and
code-registered patterns, as WordPress does with that filter returning false.

User-visible effect: the block and site editors' pattern inserter and
/wp/v2/block-patterns/patterns list no Pattern Directory patterns, and the
categories those patterns would add are not listed.

Owner-approved 2026-11-18: the harness reference installs
`harness/php/mu-plugins/wprs-reference.php` (copied into the reference site's
must-use plugins by `harness/native` on setup and on every start), which adds
`add_filter('should_load_remote_block_patterns', '__return_false')`, so both
sides compare like for like. `harness/php/editor-check.php` refuses to run if
the filter would still load remote patterns; the `editor:*block-patterns*`
cases compare the pattern registry PHP-vs-Rust.

## The Google Fonts collection is not registered

Reference: wp-includes/fonts.php::_wp_register_default_font_collections.
WordPress registers a `google-fonts` font collection whose font families
load from
`https://s.w.org/images/fonts/wp-7.1/collections/google-fonts-with-preview.json`.
wprs never calls wordpress.org (SPEC §6.21), so it registers no font
collection.

User-visible effect: the site editor's font library (Styles > Typography >
Manage fonts) shows the Library and Upload tabs but no Google Fonts tab;
/wp/v2/font-collections lists no collections and
/wp/v2/font-collections/google-fonts is `rest_font_collection_not_found`
(404). Fonts can still be uploaded and installed.

Integrator-approved 2026-11-19 under the owner's delegation of harness
decisions: `harness/php/mu-plugins/wprs-reference.php` unregisters the
collection in the reference (`init`, priority 11), so both sides compare
like for like. The `site-editor:*font-collections*` cases compare the
endpoints PHP-vs-Rust.

## Theme pattern file caches are not stored

Reference: wp-includes/class-wp-theme.php::get_block_patterns,
set_pattern_cache and delete_pattern_cache. WordPress caches each theme's
pattern file headers in the site transient
`wp_theme_files_patterns-<md5( theme root path . '/' . stylesheet )>`, re-created
on the first load after the entry is missing. The key embeds the absolute
path of the PHP install's theme directory; wprs compiles its themes' patterns
in, reads no pattern files and has no such path, so it never writes this
cache. switch_theme() still deletes both themes' cached entries (wprs finds
them by their pattern slugs).

User-visible effect: none in output; the options table lacks the re-created
cache row after a theme switch.

Approved under the integrator's delegated harness decisions (2026-11-19):
`harness/admin_core_check.py`'s theme-switch programs copy the reference's
re-created entry (converted to the JSON stored form, same option ID) into the
target before the database comparison (`admin-core-check.php
mirror-pattern-caches`). Every WP-CLI load of the reference re-creates the
entry, so it cannot be removed from the reference side instead. No other row
is touched.

## Updates checks fail as if offline

Reference: wp-includes/update.php::wp_update_themes (load-themes.php). wprs
never contacts api.wordpress.org (SPEC §6.21). Where WordPress would send the
update request it stores the new `last_checked` time first, as WordPress does,
and then behaves as WordPress does when that request fails. The harness keeps
the reference offline for this check by seeding `update_themes` and
`update_plugins` with the installed versions (`admin-core-check.php
seed-updates`).

## Updates screen: no automatic updater and no version-control check

Reference: wp-admin/update-core.php (core_auto_updates_settings) and
WP_Automatic_Updater::is_vcs_checkout(). wprs has no core updater (SPEC
§2.3, §6.21): it runs as a site with `AUTOMATIC_UPDATER_DISABLED` and
`WP_AUTO_UPDATE_CORE` false, the configuration the reference install uses.
update-core.php shows what WordPress shows offline: no offers, the stored
`last_checked` time, "Check again" as the offline no-op (the time is stamped,
the request fails). Theme, plugin and translation update frames answer 501.
update.php answers what WordPress answers with nothing to update: single
upgrades report "at the latest version" (and schedule the temporary backup
cleanup), activation of a plugin that is not installed redirects to its
success frame, uploads without a file die with "Please select a file", and
directory installs fail at the blocked plugins_api()/themes_api() call. The
bulk update and reactivation frames (iframe_header() and the bulk upgrader
skins) and installing an uploaded zip answer 501: wprs cannot run uploaded
PHP plugins or load uploaded themes.

is_vcs_checkout() looks for `.git`, `.svn`, `.hg` or `.bzr` directories in
ABSPATH and every parent directory. wprs ships no core files that an updater
could overwrite, so it reports no version-control checkout. The harness
installs the reference site inside the wprs repository checkout, where the
check would always find the repository's `.git`; the oracle mu-plugin
filters `automatic_updates_is_vcs_checkout` to false so the status line
compares like for like.

## Site Health reports wprs runtime facts

Reference: wp-admin/includes/class-wp-site-health.php. Owner rule of
2026-11-19: tests about the PHP runtime report wprs facts. wprs has no PHP
version, extensions, opcode cache, sessions, php.ini limits or update
machinery, so `php_version`, `php_extensions`, `php_default_timezone`,
`php_sessions`, `ssl_support`, `file_uploads`, `opcode_cache`,
`update_temp_backup_writable` and `available_updates_disk_space` say what
wprs does instead, with WordPress's result shape and status. `autoloaded_options`
counts the same rows; its size is the JSON storage size ("Autoload size
measures JSON storage"). Of the REST tests, `dotorg_communication` (the
reference's text names the IP its DNS resolves), `background_updates` (its
checks read the checkout's directories and filesystem method) and
`page_cache` (its text gives measured response times) depend on the machine;
wprs reports its own facts with the reference's status (critical, critical,
recommended). The harness compares these results by keys, `test`,
`status` and `badge` only (NORMALISE.md, "Site Health runtime tests").
Every other test is ported exactly. Tests and filters that would need
plugins (`site_status_tests`, stored update offers, a suggested persistent
object cache) answer 501.

## Site Health Info reports wprs's install

Reference: wp-admin/site-health-info.php and WP_Debug_Data. Owner rule of
2026-11-19: the WordPress, theme, database and filesystem sections match
exactly; the PHP and server sections are a deviation. wprs reports its own
`wp-media` and `wp-server` sections (no PHP, no GD or Imagick, no php.ini),
its database driver ("Database Extension", "Client version") and no PHP
memory limits (`WP_MEMORY_LIMIT`, `WP_MAX_MEMORY_LIMIT`); these, the database
account and name of each server's own connection, and the WordPress.org row
(whose reference text names the address DNS gave) are compared as runtime
facts (NORMALISE.md, "Site Health Info runtime fields"). Paths are wprs's
install directory (`--root`), compared as `{ABSPATH}`. `DB_CHARSET` is the
`[database] charset` wprs connects with, and `DB_COLLATE` is defined and
empty because wprs names no collation. The harness defines `WP_HOME` and
`WP_SITEURL` only in the reference's wp-config, so those rows are compared
as runtime facts too. The suite creates wprs's empty `wp-content/uploads` and
`wp-content/plugins` directories, which an install has and a source checkout
lacks. The oracle mu-plugin drops the reference's must-use plugin section and
directory row, which list the harness's own mu-plugins. The directory sizes
(`/wp-site-health/v1/directory-sizes` and the deprecated
`health-check-get-sizes` Ajax action) walk wprs's own install, as
get_sizes() and recurse_dirsize() walk ABSPATH, and store the same
`dirsize_cache` transient; their byte counts are runtime facts
(NORMALISE.md, "Site Health directory sizes").

## REST requests with an Authorization header and a cookie session

determine_current_user runs wp_validate_logged_in_cookie before
wp_validate_application_password (both priority 20, added in that order), so
when the logged-in cookie names a user the Authorization header plays no part
in authentication (the Site Health JS sends `Basic user:pwd` to the
authorization-header test). wprs serves such requests; one whose cookie does
not determine a user would be an application-password login, which is not
ported and answers 501.

## Site Health loopback requests

Reference: get_test_rest_availability() and the loopback tests, which
request the site's own URL. wprs has no outbound HTTP client and answers its
own loopback requests in-process, with the current user's session: the REST
API is available when the user can read `wp/v2/types/post` in the edit
context. The harness serves the reference on its own port but names it by
the fixture's Host, so its loopbacks reached nothing; the oracle mu-plugin
sends requests for the site's own `http://` URL to the port the reference
listens on, with the Host header kept, as a deployed site's loopback reaches
its own server.

## Compiled-in themes cannot be deleted from themes.php

themes.php?action=delete reaches delete_theme() only after its nonce,
capability and existence checks, which are ported. Themes are compiled into
the binary (SPEC §7.4), so removing one is a rebuild without its crate; the
delete itself answers 501. theme-editor.php shows the files of the theme
directory wprs serves from, which is the Rust-crate equivalent of the PHP
theme (SPEC 8.1: no functions.php, patterns as HTML), so its file tree
differs from the reference's by construction (NORMALISE.md, "Theme file
editor tree"); the selected file and its content are exact. Saving a file
answers 501: the theme is compiled in, so the edit would change nothing
until a rebuild.

## No PHP plugins are installed

wprs never reads or runs PHP plugin files (SPEC §2.3), and no Rust plugin is
compiled in yet, so plugins.php lists no plugins: its plugin directory holds
only the stock `index.php`. Actions naming a plugin take WordPress's paths for
a plugin that is not installed: activation fails validate_plugin() ("Plugin
file does not exist." or, for the directory and index.php, "The plugin does
not have a valid header."), deactivation finds nothing active but records the
name in `recently_activated`, bulk actions on inactive or absent plugins
redirect. Deleting plugins, plugin updates, the activation error scrape and
resuming paused plugins answer 501. An `active_plugins` list naming a plugin
answers 501: that plugin's code cannot run.

Rust extension discovery supplies metadata to `wprs doctor`. General
extension linking and registration are unsupported. `wprs build` rejects
extension manifests it cannot link. The doctor checks whether the active
theme is runnable. Plugin management in wp-admin and the
REST API refuses compiled-in Rust plugins until it can render their
metadata and execute their lifecycle operations correctly.

Harness: `harness/admin_core_check.py` moves the reference's stock PHP
plugins (Akismet, Hello Dolly) out of its site for that suite and restores
them afterwards; the harness's own oracle mu-plugin hides must-use plugins
from list screens (`show_advanced_plugins`) and from the Site Health Info tab
(`debug_information`), since it is test configuration and wprs has no
must-use plugins.

## The admin script compression probe

When WordPress selects gzip or raw deflate for `wp-compression-test&test=2`,
it sends the probe compressed with PHP's zlib settings. wprs answers 501
for those encodings until it can produce the same bytes. Requests for which
WordPress selects no encoding have the matching `-1` response.

## WXR exports refuse shared term IDs

export.php's all-content export lists every term through get_terms(); for a
term ID shared by two taxonomies (rows WordPress has not created since 4.3)
the term object it prints depends on unordered query results. wprs answers
501 for such an export. The harness compares the all-content export after
splitting the fixture's shared rows off (`harness/admin_core_check.py`,
`unshared_terms`).

## Asset paths that are not files

The reference web server hands any path that is not a file to index.php, so
`/wp-includes/js/none.js` or `/wp-content/../wprs.toml` get WordPress's
canonical redirect (`.../none.js/`) or its 404 page. wprs routes such paths
(missing files, directories, dot-segment paths) to the front controller.
A file that exists but is not public (sources, `.php`, theme.json) still
answers an empty 404. `harness/assets_check.py` therefore accepts a 404 or a
301 (not followed) for its "private or missing asset" paths; it used to
require 404 and followed redirects to the reference host.

## Theme file paths are not compared

`get_theme_file_path()` and `get_parent_theme_file_path()` return absolute
filesystem paths (`WP_CONTENT_DIR/themes/<theme>/<file>`). The reference and the
wprs instance run from different directories, so the bytes can never agree and
the harness has no normalisation for them. They are not ported as comparable
functions; `get_theme_file_uri()` and `get_parent_theme_file_uri()` are, and are
verified by `link-template:site-urls`.

## PHPMailer loops that PHP never leaves

`PHPMailer::wrapText()` in quoted-printable mode (a length of 2 or less, or a
UTF-8 boundary search that backs up to zero), `PHPMailer::utf8CharBoundary()`
(a text whose first `=` is followed by a UTF-8 continuation byte) and
`PHPMailer::base64EncodeWrapMB()` (a line limit that rounds to zero) run
forever in PHP, growing a string until the process is killed. The ports in
`wprs-mail::phpmailer_lib` give up after a million steps and raise an `Error`
("Maximum execution time exceeded"), so a request cannot hang the server. The
goldens avoid inputs that make the pinned PHP hang, so no case compares the
two behaviours.

Likewise `SimplePie\HTTP\Parser::chunked()` raises `AssertionError` for a chunk
size above `PHP_INT_MAX` only when assertions are on (`zend.assertions=1`, the
reference's setting); the port always raises it.

## WP-CLI's own PHP deprecation notices

On PHP 8.3 the pinned WP-CLI 2.11.0 phar prints `Deprecated:` notices from its
bundled code (`symfony/finder`, `mustangostang-spyc` and `CLI_Alias_Command.php`)
during `wp cli cache` and `wp cli alias`. The port does not reproduce them. The
`cli:cache-alias` case alone runs the reference with those notices off. In a run
with them on, removing only notices raised inside the phar left no difference in
any of its 20 differing steps. No other case may use the setting without the
same check. The branch had set it on seven more cases, which pass without it.

`wp package uninstall missing/pkg` is not compared: the reference looks the name
up in the online wp-cli.org package index, so its output depends on the network.

## Unsupported cron callbacks stay queued

The cron runner checks each due event's callback before changing its schedule.
A callback outside the port keeps its original timestamp and arguments, and
the runner logs the reason. Other due events proceed. This includes pending
pingbacks and enclosures for posts with links, pending trackbacks, and core
cron callbacks without a Rust implementation. The runner retries the queued
event on the next pass. WordPress runs its corresponding callbacks and removes
or reschedules the events.

Configured update-service pings use the existing safe XML-RPC client.
The `publish-future-with-default-pings` program in `cron:wp-cron` compares the
response, published post, ping flags and remaining queue with PHP using the
default ping list and the harness's offline HTTP configuration.
