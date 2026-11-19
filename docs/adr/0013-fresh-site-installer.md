# ADR 0013 — Complete fresh single-site installer

Date: 2026-11-16. Status: accepted, under the owner priority in SPEC §2.5.

ADR 0012 created options and roles inside the installer transaction but withheld
the ownership marker. This stage completes `wp_install()` for a fresh English
single site, so the marker is now written.

- `wprs-model` is introduced (SPEC §4 layout) with the user meta API and the
  new-user path of `wp_insert_user`/`wp_create_user`, `WP_User::set_role` and
  user counts. `wprs-auth::pluggable` hashes with the pinned `$wp` + bcrypt
  (cost 10, HMAC-SHA384 prehash) scheme; PHP-written hashes verify in Rust and
  Rust hashes verify with PHP `wp_check_password`.
- `wprs-admin::upgrade` ports `wp_install` and the single-site branch of
  `wp_install_defaults`. Content rows use raw inserts, as the source does. The
  default privacy policy content is the pinned English output of
  `WP_Privacy_Policy_Content::get_default_content()` with the home URL
  substituted; the harness verifies the whole page against PHP.
- Default callbacks that run during user creation are registered in the hook
  registry in source order (`wp_maybe_update_user_counts`,
  `WP_Internal_Pointers::dismiss_pointers_for_new_users`). Hook callbacks cannot
  return errors, so they park the first failure on the context and the calling
  API returns it; the transaction then rolls back.
- Narrowed ports fail explicitly instead of guessing: non-ASCII logins/slugs
  (remove_accents), non-UTC install timezones, free-text user name filters and
  the deprecated privacy content filter return "not implemented" errors.
- The ownership marker `wprs_db_version` (autoload off) is the last write in the
  transaction. Any earlier failure leaves the unmarked empty schema of ADR 0012.

Update-check scheduling, the permalink loopback probe and the setup email are
recorded deviations in DEVIATIONS.md. The setup screens share this installer:
`wprs serve` on an empty database answers `install.php`, and without a
configuration file `setup-config.php` writes one (2026-11-19).
