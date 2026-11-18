# ADR 0014: Classic-style themes as compiled Rust crates

Date: 2026-11-18

## Context

ADR 0011 deferred legacy/classic theme compatibility. Most production
WordPress sites, including custom agency builds, use classic PHP themes
(`header.php`, `single.php`, `functions.php`, the Loop, template tags, widgets,
menus, Customizer). PHP themes can never run here (SPEC §2.1), so without a
classic-style Rust theme model those sites have no route onto the port.

The owner considered three models: runtime templates (a Jinja-style engine
loaded from the theme folder), compiled Rust crates, and a hybrid (runtime
templates plus compiled or WASM logic). On 2026-11-18 the owner chose fully
compiled Rust themes.

## Decision

Reactivate classic-style themes (SPEC §2.4 row "Legacy/classic theme
compatibility") using the model SPEC §8.3 already describes:

- A theme is a Rust crate in `wp-content/themes`, compiled into the server.
  No runtime template language, no WASM layer, no PHP.
- `Theme::setup` is the `functions.php` equivalent: theme supports, nav menu
  locations, sidebars, image sizes, enqueues and hooks through the SDK.
- Templates are Rust functions registered under template-hierarchy names
  (`index`, `single`, `single-{post_type}`, `page`, `archive`,
  `category-{slug}`, `404`, `search`, `header`, `footer`, `sidebar`,
  `comments`, named parts, custom page templates). Resolution matches
  `template-loader.php` / `get_query_template()` exactly.
- Markup uses an escaping-by-default `html!` macro plus raw output functions.
  Classic template tags and conditional tags keep their WordPress names and
  semantics, including `get_`/`the_` pairs and their filters.
- Child themes name a parent crate; templates resolve child first.
- wp-admin lists only compiled-in themes; activation switches between them
  (SPEC §7.4). Changing a theme requires rebuilding the server; this trade-off
  was accepted by the owner.

Design test (SPEC §8.3): a developer with a PHP theme file in one window can
write the Rust version line by line, changing syntax but not structure.

## Verification

Classic behaviour is verified differentially like everything else. The PHP
reference gains a pinned classic theme (first: Twenty Twenty-One, GPL, from
wordpress.org's theme SVN at a fixed version recorded in the harness), and a
first-party Rust port of it is rendered by wprs. Same fixture content, same
requests, DOM-compared through the existing HTTP harness. Adding that theme to
the reference and its cases is an owner-approved harness change made in the
slice that introduces it, with the usual `Oracle-Change-Approved:` trailer.

## Sequencing

Owner priorities on 2026-11-18 are block editor, then media, then core admin
screens. Classic themes start after the block editor and media branches merge,
unless the owner asks sooner. Suggested order:

1. Template hierarchy resolver for classic-style themes and the `Theme` trait
   with `setup` and template registration (SDK surface in `wprs-theme`).
2. `html!` macro, output buffer, and the classic Loop/template tags not
   already ported (`get_header`, `get_footer`, `get_sidebar`,
   `get_template_part`, `post_class`, `body_class`, `comments_template`,
   `wp_nav_menu` with walkers, `dynamic_sidebar`, pagination tags).
3. Port Twenty Twenty-One as `wp-content/themes/twentytwentyone` and pass its
   HTTP cases (home, single, page, archives, search, 404, comments).
4. Classic widgets and sidebars admin, Appearance > Menus, Customizer.

## Consequences

The SPEC §2.4 deferral table drops classic themes; multisite, XML-RPC and
WXR stay deferred. TASKS.md gains the classic-theme work list. Existing PHP
themes remain permanently unsupported: each site's theme must be ported to a
Rust crate once.
