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

/*
 * This oracle mu-plugin is test configuration, not part of the site under
 * test, and wprs has no must-use plugins: list screens (plugins.php, Site
 * Health info) leave must-use plugins out, as for a site without any
 * (docs/DEVIATIONS.md, "No PHP plugins are installed").
 */
add_filter( 'show_advanced_plugins', static fn( $show, $type ) => 'mustuse' === $type ? false : $show, 10, 2 );

/*
 * SPEC 6.21: the reference is configured with requests to wordpress.org
 * blocked, so screens that would fetch from it (popular importers, update
 * checks, plugin and theme information) show what WordPress shows offline,
 * which is what wprs shows. Other hosts are not affected.
 */
add_filter(
	'pre_http_request',
	static function ( $response, $args, $url ) {
		$host = (string) wp_parse_url( $url, PHP_URL_HOST );
		if ( preg_match( '/(^|\.)(wordpress\.org|w\.org)$/i', $host ) ) {
			// The error WP_Http::request() returns for a blocked host
			// (WP_HTTP_BLOCK_EXTERNAL), so the offline output is WordPress's own.
			/* translators: %s: URL to which the HTTP request was blocked. */
			return new WP_Error( 'http_request_not_executed', sprintf( __( 'User has blocked requests through HTTP to the URL: %s.' ), $url ) );
		}
		return $response;
	},
	10,
	3
);

/*
 * Integrator-approved 2026-11-20 under the owner's delegation
 * (docs/DEVIATIONS.md, "Updates screen: no automatic updater and no
 * version-control check"): the harness installs this site inside the wprs
 * repository checkout, so WP_Automatic_Updater::is_vcs_checkout() would
 * always find the repository's .git directory. A deployed site is not inside
 * it, and wprs has no core files under version control.
 */
add_filter( 'automatic_updates_is_vcs_checkout', '__return_false' );
