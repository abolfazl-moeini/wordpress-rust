# WordPress Rust

A Rust reimplementation of WordPress core, under GPLv2-or-later. The contract is
[SPEC.md](SPEC.md). This is early implementation, not a usable WordPress server.

Development uses native PHP 8.3 + OPcache and MySQL 8.0 as the reference oracle.
Docker is deferred. Setup and service controls are in [harness/README.md](harness/README.md).

```sh
./harness/run prepare
cargo run -- db-check --config harness/.local/wprs.toml
cargo run -- serve --config harness/.local/wprs.toml --root .
./harness/run full
./harness/run quick
./harness/run case http:home
cargo run -- parity
```

The HTTP surface includes the covered plain-permalink block-theme pages, feeds,
XML sitemaps, anonymous login screens and implemented REST routes. Unfinished
WordPress entry points return explicit 501 responses. The differential suite
reports unfinished cases as failures and exits nonzero.

Public JS, CSS, images, fonts and block metadata ship unchanged from the pinned
reference. `serve --root /path/to/site` selects their installation directory
(default: the working directory). The server also handles `load-scripts.php` and
`load-styles.php`, including RTL CSS and conditional ETags. Source files and
symlink aliases are excluded from public asset serving. Uploads are served from
`wp-content/uploads/`; only the compiled-in Twenty Twenty-Five theme is public.

Detailed reports live in ignored `harness/.local/`; concise milestone baselines
are versioned under `harness/baselines/`. Development health is available at
`/__wprs/health`. No PHP is read, interpreted or executed by the Rust server.

The generated [parity ledger](docs/PARITY.md) and [status file](docs/STATUS.md)
record actual test evidence and remaining work. Never infer compatibility from
the presence of a crate or an endpoint.

Runtime settings are TOML; see [wprs.toml.example](wprs.toml.example). `serve`
requires a configured database with matching `db_version` and `wprs_db_version`;
it refuses unmarked PHP WordPress databases. Two setup modes match a fresh
WordPress upload: without its `--config` file, `serve` answers
`wp-admin/setup-config.php`, which tests the database settings, generates the
keys and salts locally and writes that file (mode 0600); with an empty database
it answers `wp-admin/install.php`, which installs the site. Both switch to the
running site without a restart. The harness constructs explicitly
marked disposable fixtures. The fresh installer creates a complete single site:
the 12 tables, default settings, five roles, the administrator account, the
"Uncategorized" category, the first post and comment, the Sample Page, a draft
Privacy Policy page and default widgets, then writes the ownership marker:

```sh
cargo run -- install --config /path/to/fresh-site.toml --url https://example.test \
  --title "My Site" --admin-user admin --admin-email you@example.test
```

Pass `--admin-password-stdin` to supply the password on the first line of stdin;
otherwise a 12-character password is generated and printed once. `--private`
discourages search engines. The command requires an empty database and currently
supports the default English locale/theme. The installed database passes
`db-check` and `serve` starts against it. Covered Twenty Twenty-Five pages render;
admin screens, authenticated editing and other unported paths remain unfinished. A failed installation rolls back its data writes; created tables
remain for inspection and retries refuse them. WXR import/export is deferred, and
fixture transfer is not a supported migration path.

## Email

`wp_mail` builds the same MIME message as WordPress's PHPMailer and hands it to
the transport chosen under `[mail]` in `wprs.toml`:

- `transport = "log"` (the default): nothing is sent. Each message is appended
  as one JSON line (envelope sender, recipients, full message) to `log_path`,
  default `wprs-mail.log` beside `wprs.toml`, created with mode 0600 because
  messages carry password reset links. Use it for development.
- `transport = "smtp"`: relayed over SMTP (the `lettre` client). Set `host`,
  optionally `port` (587, or 465 with `tls = "tls"`), `username` and
  `password`, and `tls`: `"starttls"` (default, required), `"opportunistic"`,
  `"tls"` (SMTPS) or `"none"` (trusted local relays only).
- `transport = "sendmail"`: piped to `sendmail_path` (default
  `/usr/sbin/sendmail`) with `-i -t`, as PHPMailer's sendmail mode does.

The SMTP password is never written to logs or error messages. Notifications that
send today: the lost-password email, the administrator notice after a password
reset, the comment moderation and new-comment emails (also when a held
comment is approved), the confirmation sent to a new address entered as the
administration email on Settings > General, the notice to the old
address once that change is confirmed, and the two emails a self-registration
on wp-login.php sends (to the administrator, and to the new user with a link
to set a password), the "New WordPress Site" email `wprs install` sends to
the administrator, the personal data request emails ("Confirm Action" from Tools >
Export/Erase Personal Data and its resend, "Action Confirmed" when the
requester confirms, "Erasure Request Fulfilled" when an erasure
completes, "Personal Data Export" with the export archive link), and from Users: the password reset email (users.php), the
"Password Changed" and "Email Changed" notices (user-edit.php), the
profile email change request and its confirmation (profile.php), and the
new user notifications from Add New User (user-new.php). Attachments, embedded images and `phpmailer_init` callbacks are
refused explicitly.

The standing implementation goal and active queue are in [TASKS.md](TASKS.md).

## Themes

The bundled block themes are always installed. The compiled classic themes
(ADR 0014; today Twenty Twenty-One) ship in every build, but a WordPress site
only lists a classic theme it installed, so `wprs.toml` names them:

```toml
[themes]
installed = ["twentytwentyone"]
```

Appearance > Themes then lists and activates them like WordPress. The active
theme is always listed.
