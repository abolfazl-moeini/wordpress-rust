# Response and state normalization

The shared comparator has no nonce, timestamp, password, cookie or session-token
masks. Focused live-clock checks are described below; other differences remain
failures until a precise, justified rule is added here.
Never normalize arbitrary numbers, strings, URLs, IDs, dynamic attributes or JSON
fields to make a comparison pass.

Structural normalization required by SPEC.md §11.2:

- HTML is parsed as HTML5; attributes are sorted. Ordinary text whitespace is
  collapsed, and whitespace-only layout nodes are omitted. Nonempty text keeps
  boundary spaces. Preformatted text, textarea and JavaScript remain exact.
- Inline CSS is parsed with tinycss2. Rule and declaration order are preserved;
  insignificant token-edge whitespace and comments are ignored. Descendant
  selector whitespace remains significant.
- Inline JSON script bodies and JSON responses are compared as JSON objects;
  array order is significant. No values are removed or replaced.
- XML uses canonical XML, including comments. XML text whitespace remains exact.
- Header names are case-insensitive. The header set is exactly the list required
  in §11.2, including all `X-WP-*` headers and every Set-Cookie header. Values,
  cookie names, values, attributes and header multiplicity remain observable.
  `Server`, `X-Powered-By`, `Date`, and transport framing are outside that set.
- Install paths: each server's own installation directory (the reference
  site's ABSPATH and wprs's `--root`) is replaced by `{ABSPATH}` in response
  bodies before parsing. Screens print it (plugins.php's Troubleshooting
  help, Site Health); the two installs necessarily live in different
  directories. Paths below the root, and every other string, stay exact.
- The same Host header is sent to both targets. Fixture site URLs are preserved
  in both databases; no base URL replacement is performed on response content.
- Fixture snapshots decode option/meta PHP serialization on the reference and
  guarded JSON on wprs. Scalar stored text is compared as text. Structured keys,
  value types and insertion order are preserved. Rows are sorted for comparison;
  column/index metadata, table engine/collation/options/auto-increment, table names
  and every row are compared. Redundant explicit CHARACTER SET clauses emitted
  by SHOW CREATE TABLE are textual presentation, so schema comparison uses
  information_schema instead of SQL text. No data columns are ignored.

The fixture transfer is harness tooling only, targets `wprs_test` exclusively,
and cannot instantiate serialized PHP objects (`allowed_classes=false`). Object
class names and properties are represented as plain maps. It is not a product
migration API.

Database fixtures carry `wprs_db_version=1` as explicit test metadata, inserted
through the reference options API before transfer. Both snapshots contain the
same row. There is no marker exclusion or schema-counter exception. Negative
startup probes modify only the target, restoring the original fields afterward.


Focused live-clock contracts:

- Fixed clock (`harness/fixed_clock.py`, `harness/clock/fixed_clock.c`). The
  reference PHP server and the wprs servers that `site-editor:*`,
  `media:upload`, `editor:*`, the admin screen, term and comment moderation
  suites, `comment:*`, `cron:*`, `preview:*`, the login, lost-password,
  registration, privacy-request and confirm-action suites and the media sizes
  report start are
  preloaded with a shim that reads their wall clock
  (time, gettimeofday, clock_gettime REALTIME) from one record in the instance
  directory. Each comparison step sets it to the current whole second, slowed
  a thousandfold, so both servers stamp the same second however long the step
  takes; a step waits for a real second boundary only when the previous step
  began in the same second, so each step keeps its own second as before. A
  read-only step (a screen GET) may instead share the previous step's second.
  Customizer control requests start on a fresh second and stay within its first
  millisecond on both servers. A focused case with cached fixtures refreshes
  the reference process if its shim differs from the current checkout. The
  clock never runs ahead of real time, monotonic clocks are untouched, and
  WP-CLI setup reads the real clock. Nothing is aligned or masked: this only
  replaces the per-step sleep to a second boundary, and every existing
  alignment below still applies unchanged. When the shim cannot be built
  (`WPRS_FIXED_CLOCK=0`, no C compiler) the steps sleep to a boundary as before.

- `assets:public` compares the standalone loaders' live Expires timestamps within
  five seconds; content, ETags and Cache-Control remain exact. Each loader derives
  expiration from its own request time plus one year.
- `admin:anonymous-entry` compares every Set-Cookie name/value/attribute, path,
  ordering and multiplicity. Only the reauth cookie-clear Expires attributes
  (`time() - YEAR_IN_SECONDS`) may differ by at most five seconds between the
  sequential reference and Rust requests. Both timestamps must parse and satisfy
  that bound before the checked timestamp is aligned for structural comparison.
  Max-Age=0 and all other cookie fields remain exact. The fixed HTTP Expires
  header, nonces, body output and every existing shared comparator case retain
  their previous comparison rules. This adds coverage of new reauth responses;
  it does not relax any existing case or failure baseline.

- `media:upload` starts each step on the same second (fixed clock) for both
  servers. An upload step (a POST to `/wp/v2/media`, a `/sideload` route or
  `wp-admin/async-upload.php` without `fetch`) may take longer than a second
  while sub-sizes are generated. When such a step's requests straddle a
  second, only the new attachment's upload-time values are aligned: the
  response's `date`, `date_gmt`, `modified` and `modified_gmt` (and the
  `date`/`modified` millisecond timestamps inside an Ajax `data` object), and
  the same four `post_*` columns of its `wp_posts` row in the target database,
  each only when both values parse and lie within two seconds of each other;
  the reference value is then copied onto the wprs side before comparison.
  Every other field, header, file and row stays exact, and other timed steps
  that straddle are retried as before. (Owner delegated harness decisions to
  the integrator, 2026-11-19.)

- `editor:*` block editor screens embed `wp_set_post_lock()`'s `activePostLock`
  ("time:user") in the editor settings. Both sides start on the same second
  boundary, but a slow response can stamp one second later. When each body
  carries exactly one lock for the same user and the times differ by at most two
  seconds, the Rust stamp is aligned to the reference before comparison. The
  user, the lock's presence and every other byte remain exact
  (owner-delegated 2026-11-19). The `site-editor:*` suite applies the same
  rule to the same stamp (for example its `post-new` screens).

- `editor:*` cases that write compare the database afterwards; the screens
  and flows also store that lock as the post's `_edit_lock` meta. When both
  databases hold exactly one `_edit_lock` row for a post, for the same user,
  with times at most two seconds apart, the target row is set to the
  reference value before the comparison. Lock presence, the user and every
  other row stay exact (owner-delegated 2026-11-20). The `site-editor:*` suite
  applies the same rule to its post editor screens.

- HTTP cases (`http:*`) request the two servers one after the other. A
  cookie-clearing Set-Cookie (Max-Age=0, Expires = `time() - YEAR_IN_SECONDS`,
  as on logout) can stamp one second apart. Pairwise, when both headers clear
  the same cookie and both Expires values parse within two seconds, the Rust
  Expires is aligned to the reference. Header count, order, names, values,
  every other attribute and every non-clearing cookie remain exact
  (owner-delegated 2026-11-19).

Generated image sub-sizes (owner-approved 2026-11-18):

- `media:upload` compares every new file under `wp-content/uploads` by name.
  Uploaded originals and all other files must match byte for byte. A file whose
  name ends in `-WxH.<ext>`, `-scaled.<ext>`, `-rotated.<ext>` or
  `-edited.<ext>` / `-edited-N.<ext>` is a generated image, encoded
  by Imagick on the reference and by the `image` crate in wprs (SPEC.md §2.3,
  `docs/DEVIATIONS.md`): for it, the MIME type and the width and height read
  from the image header must match instead of the bytes.
- In `_wp_attachment_metadata` (database snapshot comparison) and in REST
  `media_details`, the `filesize` member of each `sizes.*` entry is replaced by
  a marker on both sides, as is the top-level `filesize` when `original_image`
  is set (the top-level file is then the generated `-scaled` copy). The key must
  still be present on both sides; every other member (file names, dimensions,
  MIME types, `original_image`, `image_meta`, the original's `filesize`) and
  key order stay exact. Evidence: `harness/media_sizes_report.py`.
- Integrator decision 2026-11-20 (owner delegated harness decisions): when the
  attachment's file is such a generated copy (`original_image` set in
  `media_details`), the REST attachment's own top-level `filesize`, and in
  wp_prepare_attachment_for_js() output with `originalImageURL` the
  `filesizeInBytes` and `filesizeHumanReadable` members, are that copy's size
  and are masked the same way, as is the attachment edit screen's File size
  row (`misc-pub-filesize`) when it shows the Original image row. `-rotated`
  copies come from
  wp_maybe_exif_rotate() through the same encoder.
- Integrator decision 2026-11-20: an attachment made by the REST image editor
  (`POST /wp/v2/media/{id}/edit`, a `-edited` file, `parent_image` in its
  metadata) is encoder output too: its top-level `filesize` in
  `_wp_attachment_metadata` and REST `media_details`, its REST `filesize`, and
  the media modal's `filesizeInBytes`/`filesizeHumanReadable` for a `-edited`
  file name are masked the same way.

Post embed template randoms (integrator decision 2026-11-20, owner delegated):

- In HTML, JSON and XML responses that contain `wp-embed` (the embed page and
  the oEmbed endpoint's `html`), the number after the post ID in
  the sharing dialog ids (`wp-embed-share-tab-…-{ID}-{wp_rand()}`,
  `wp-embed-share-description-…`) and the 10-character
  `wp_generate_password( 10, false )` secret after `data-secret=` and
  `secret=` (raw, JSON-escaped or entity-escaped in the embed code textarea)
  are replaced
  with markers on both sides. Both are random per request in
  print_embed_sharing_dialog() and get_post_embed_html(); everything else in
  the embed page must match.

Post-by-email example strings (integrator decision 2026-11-21, owner delegated):

- In HTML responses that contain `Here are three random strings you could
  use:` (the Settings > Writing screen), the three `<kbd>` strings after it
  are replaced with markers on both sides, but only when each is exactly 8
  letters/digits. options-writing.php prints three
  `wp_generate_password( 8, false )` values per request; everything else on
  the screen must match.

Upload error notice ids (integrator decision 2026-11-20, owner delegated):

- `media:upload` replaces the 13 hex digits after `dismiss-` and
  `error-description-` with a marker on both sides. async-upload.php builds
  those ids with PHP's uniqid(), a microsecond wall-clock value that differs
  on every request; the prefixes, the rest of the notice and the script must
  match exactly.

Image lightbox ids (owner delegated 2026-11-20):

- In `editor:*` flow steps whose body renders an image lightbox
  (`wp-lightbox-container`), each 13-hex-digit id found after `data-wp-key="`
  or in the `imageId` context is replaced, on both sides, by
  `<uniqid-N>` numbered by first appearance, everywhere it occurs (the
  context, the key and the `core/image` state metadata).
  block_core_image_render_lightbox names images with PHP's uniqid(), a
  microsecond wall-clock value; the number of ids, their order, the markup,
  the state and the footer overlay must match exactly.

Captured mail (owner-approved 2026-11-18):

- Suites that trigger `wp_mail` compare every captured message: the reference
  capture (`harness/php/mu-plugins/wprs-mail-capture.php`, PHPMailer's SMTP
  form) against the target's `log` transport. The envelope sender, the
  recipient list and order, the message count, every header (name, value,
  order, multiplicity) and the body bytes are exact.
- Three header values are random or wall-clock by construction and are
  replaced by a marker on both sides after a shape check: `Date` (an RFC 2822
  date within five seconds of the other side), `Message-ID` (`<id@host>`,
  where id is PHPMailer's generateId(): base64 of a random SHA-256 with `=`,
  `+` and `/` removed, so up to 43 alphanumerics) and MIME boundary
  strings (`b1=_<id>`, `b2=_<id>`, `b3=_<id>`) wherever they occur. Nothing
  else in a message is normalised.

Personal data export archives (owner delegated to the integrator, approved
2026-11-19):

- `admin:privacy-requests` compares the zip that
  wp_privacy_generate_personal_data_export_file() writes. Its file name is
  `wp-personal-data-file-<wp_generate_password( 32, false, false )>.zip`, random
  by construction: each side must hold exactly one archive whose name matches
  `wp-personal-data-file-[A-Za-z0-9]{32}\.zip` (and nothing else but
  `index.php`), and only that shape is proven. The archive bytes (entry
  timestamps, compression) are not compared; the entry names and order and
  the unzipped bytes of every entry (`export.json`, `index.html`) are exact.
- The target's `_export_file_name` meta is aligned to the reference's after
  each side's value is proven equal to its archive name, and the target's
  name is replaced by the reference's in its export email and in the Ajax
  response's `url`. Nothing else is normalised.
- Site Health runtime tests (docs/DEVIATIONS.md, "Site Health reports wprs
  runtime facts"): in a `var SiteHealth = {...};` script's
  `site_status.direct` list and in a JSON response that is a single Site
  Health test result (or `{"success":true,"data":<result>}`), the results
  whose `test` is one of `php_version`,
  `php_extensions`, `php_default_timezone`, `php_sessions`, `ssl_support`,
  `file_uploads`, `opcode_cache`, `available_updates_disk_space`,
  `update_temp_backup_writable`, `autoloaded_options`, `dotorg_communication`,
  `background_updates` or `page_cache` keep their keys, key
  order, `test`, `status` and `badge` exact; their `label`, `description` and
  `actions` text is replaced by `{runtime}`. Scripts with no such result are
  compared byte for byte as before. Every other test result is exact.
- Site Health Info runtime fields (docs/DEVIATIONS.md, "Site Health reports
  wprs runtime facts"): on a page with the Info tab's accordion and clipboard
  button, the table bodies of the `wp-media` and `wp-server` sections and
  those sections' bodies in the `data-clipboard-text` attribute are replaced
  by `{runtime}`, as are the values of the rows "Communication with
  WordPress.org" (wp-core: its text names the address DNS gave), "Database
  Extension", "Client version", "Database username", "Database host",
  "Database name" (wp-database) and "WP_HOME", "WP_SITEURL",
  "WP_MEMORY_LIMIT", "WP_MAX_MEMORY_LIMIT" (wp-constants: the harness defines
  the URL constants only in the reference's wp-config), and the clipboard
  lines `extension`, `client_version`, `WP_HOME`, `WP_SITEURL`,
  `WP_MEMORY_LIMIT` and `WP_MAX_MEMORY_LIMIT`. Section headings, row labels,
  counts and every other value are exact.
- Theme file editor tree (docs/DEVIATIONS.md, "Compiled-in themes cannot be
  deleted from themes.php"): on a page with theme-editor.php's
  `<ul role="tree" aria-labelledby="theme-files-label">`, that list's items
  are replaced by `{theme files}`. A wprs theme directory is the Rust-crate
  equivalent of the PHP theme (SPEC 8.1), so its files differ by
  construction. The selected file, its content, the theme list and the rest
  of the page are exact. `recently_edited` (database state) stores the edited
  file's absolute path; `admin_core_check.py` replaces the target's install
  directory with the reference's in that one option before comparing, the
  database counterpart of "Install paths".
- Site Health directory sizes (docs/DEVIATIONS.md, "Site Health Info reports
  wprs's install"): in a JSON response holding `raw`, `wordpress_size` and
  `database_size` (the directory-sizes route, or the deprecated Ajax
  action's `data`), each entry's `raw` key is dropped and its `size` and
  `debug` become `{runtime}` unless `debug` is one of the fixed states
  (`directory not found`, `not accessible`, `timeout while calculating size`,
  `not available`). The entries, their order and the states are exact. The
  `dirsize_cache` transient (absolute paths and byte counts of each install)
  is copied from the reference to the target before the database comparison,
  after checking that the target wrote both of its rows. These two programs
  may end in a later second than they started (`same_second: False`): the
  size walk is long, and the cache's timeout is its only time-stamped state.

- `wp-links-opml.php` prints `gmdate( 'D, d M Y H:i:s' )` as its
  `<dateCreated>`. When each canonical XML body carries exactly one, both parse
  and they lie within five seconds, the wprs value is aligned to the reference
  before comparison. Only that one element of that one entry point moves;
  headers, the rest of the body and every other case stay exact
  (owner-delegated 2026-11-19).
- `antispambot()` in `<wp_ajax>` XML responses: `WP_Comments_List_Table::column_author()`
  encodes comment author email links with `antispambot()`, which randomly turns
  ASCII characters into decimal HTML entities (`&#NNN;`). In `text/html` pages,
  `html5lib` decodes those entities automatically; in `text/xml` `<wp_ajax>`
  responses, the row HTML sits inside `<response_data><![CDATA[...]]></response_data>`
  where XML canonicalisation preserves them literally. For `text/xml` responses
  containing `<wp_ajax>`, printable ASCII decimal entities (`&#32;`–`&#126;`)
  inside `<a href="mailto:...">...</a>` are decoded before canonicalisation.
  Every other element, attribute, entity and response stays exact
  (owner-delegated 2026-11-19).
- Empty XML-typed bodies: a conditional-GET `304` feed response keeps the feed
  `Content-Type` but has no body, which XML canonicalisation cannot parse. An
  empty body of a `304` response is compared as the empty string instead of
  canonicalised (an empty body on any other status still fails to parse and is
  reported as `unparsed` by the family comparison); status
  and headers stay exact, and any non-empty body is canonicalised as before
  (owner-delegated to the integrator 2026-11-19).
