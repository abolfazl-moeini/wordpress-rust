<?php
/*
 * Test oracle only. Never included in the Rust product.
 *
 * Installed only into the installer probe's reference site
 * (harness/install_check.py), never into the shared reference.
 *
 * SPEC 6.21: wprs never calls wordpress.org, and the harness reference
 * compares like for like with external HTTP blocked. The installer's
 * translations_api() call then fails, so install.php skips the language
 * chooser, as it does on a server that cannot reach the API. wp_install()
 * runs as `installer:fresh-site` runs it (docs/DEVIATIONS.md, "Fresh install
 * skips update checks and the permalink probe").
 */
add_filter( 'pre_http_request', static fn() => new WP_Error( 'wprs_blocked', 'External HTTP blocked' ) );
add_filter( 'pre_schedule_event', '__return_false' );
