# ADR 0015: is_ssl() and HTTPS site URLs

Date: 2026-11-20

Status: decided by the integrator (owner delegated harness and porting
decisions on 2026-11-19 and 2026-11-20); not yet implemented.

## Context

WordPress decides most URL schemes through `is_ssl()`
(wp-includes/load.php): true when `$_SERVER['HTTPS']` is `on` or `1`, or when
`$_SERVER['SERVER_PORT']` is `443`. It never reads `X-Forwarded-Proto`; sites
behind a TLS-terminating proxy set `$_SERVER['HTTPS']` themselves, through the
web server (`fastcgi_param HTTPS on`) or `wp-config.php`. `set_url_scheme()`,
`admin_url()`, `site_url()`, `force_ssl_admin()`, auth cookie names
(`wordpress_sec_` versus `wordpress_`) and their `secure` flag, and the
`https` site URLs (`siteurl`, `home`) all follow from it.

wprs serves plain HTTP only (SPEC §11: TLS terminates at nginx or Caddy).
Today every path that would depend on `is_ssl()` treats it as false and
refuses `https` site URLs and `FORCE_SSL_ADMIN` up front (for example
src/login.rs `set_url_scheme`, src/admin `admin-ajax.php` and redirects,
wprs-feeds `https home URLs`).

## Decision

`is_ssl()` is a per-request value read only through the request context, set
from the same two inputs PHP has:

1. the connection's own scheme (always plain HTTP while wprs has no built-in
   TLS; true when built-in TLS is added and the request used it), and
2. an explicit `wprs.toml` server setting equivalent to the web server
   passing `HTTPS=on` (for example `[server] https = "on"` for every request,
   or a list of trusted proxy addresses whose `X-Forwarded-Proto: https` is
   honoured).

No request header is trusted unless that setting names its sender. This is the
faithful mapping (WordPress core trusts only `$_SERVER`, which the operator
controls) and the safe one (a client cannot claim HTTPS and receive secure
cookies or https redirects by sending a header).

With `is_ssl()` available, the `https` site URL and `FORCE_SSL_ADMIN`
refusals are replaced by the ported `set_url_scheme()` branches, secure auth
cookies (`wordpress_sec_`, `secure` flag) and `force_ssl_admin()` redirects.

## Consequences

- The harness keeps the reference on plain HTTP; https parity cases run the
  reference with `HTTPS=on` set by its router and wprs with the matching
  `wprs.toml` setting, so the two sides see the same input.
- Implementation touches login/auth, admin, REST URLs and feeds; it is not
  part of the media slice that records this decision.

# ADR 0015 addendum: oEmbed auto-embeds

Date: 2026-11-20 (integrator, owner delegated)

`[embed]` and auto-embedded URLs go through `WP_oEmbed`, which fetches the
provider over HTTP (and caches the result in `_oembed_*` post meta). wprs
ports that path as WordPress has it, including the outbound fetch, because it
is core behaviour and site content depends on it; providers are third-party
hosts, not wordpress.org (SPEC §6.21 is unaffected).

For parity the harness blocks every external host on both sides (the
reference's `pre_http_request` filter returns WordPress's own
`http_request_not_executed` error for all non-local hosts, and wprs runs with
outbound HTTP disabled in the harness configuration). The compared behaviour is
then WordPress's deterministic offline path: the fetch fails, `{{unknown}}` is
cached for the post, and `WP_Embed::maybe_make_link()` leaves the link. Live
provider responses are never part of a parity case. Blocking the reference's
non-wordpress.org hosts is an oracle change and lands with the port, under the
`Oracle-Change-Approved` trailer.
