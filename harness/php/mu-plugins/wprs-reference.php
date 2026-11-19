<?php
/*
 * Test oracle only. Never included in the Rust product.
 *
 * Installed into the reference site's wp-content/mu-plugins by
 * harness/native, so it applies to every reference request and WP-CLI run.
 *
 * Owner-approved 2026-11-18 (docs/DEVIATIONS.md, "Remote block patterns are
 * never loaded"): wprs never calls wordpress.org (SPEC 6.21), so it serves
 * only core, theme and registered patterns. The reference is configured the
 * same way, so pattern responses compare like for like.
 */
add_filter( 'should_load_remote_block_patterns', '__return_false' );

/*
 * This oracle mu-plugin is test configuration, not part of the site under
 * test, and wprs has no must-use plugins: list screens (plugins.php, Site
 * Health info) leave must-use plugins out, as for a site without any
 * (docs/DEVIATIONS.md, "No PHP plugins are installed").
 */
add_filter( 'show_advanced_plugins', static fn( $show, $type ) => 'mustuse' === $type ? false : $show, 10, 2 );
