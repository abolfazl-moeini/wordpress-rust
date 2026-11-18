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
