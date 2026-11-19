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
 * Integrator-approved 2026-11-19 under the owner's delegation
 * (docs/DEVIATIONS.md, "The Google Fonts collection is not registered"):
 * WordPress's default font collection loads its font families from s.w.org,
 * which wprs never calls (SPEC 6.21), so wprs registers no font collection.
 * The reference unregisters it after _wp_register_default_font_collections
 * (init, priority 10), so the font library compares like for like.
 */
add_action(
	'init',
	static function () {
		wp_unregister_font_collection( 'google-fonts' );
	},
	11
);
