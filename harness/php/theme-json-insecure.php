<?php
// Differential oracle for WP_Theme_JSON::remove_insecure_properties:
// reads a JSON array of {"doc": ..., "origin": ..., "edit_css": bool} inputs
// from $args[0] and prints a JSON array of sanitized results.
$inputs = json_decode( file_get_contents( $args[0] ), true );
// Register active theme's block style variation partials (as the REST save path does).
WP_Theme_JSON_Resolver::get_theme_data();

$results = array();
foreach ( $inputs as $case ) {
	$doc      = $case['doc'];
	$origin   = $case['origin'] ?? 'custom';
	$edit_css = ! empty( $case['edit_css'] );
	if ( $edit_css ) {
		wp_set_current_user( 1 );
	} else {
		wp_set_current_user( 0 );
	}
	$results[] = WP_Theme_JSON::remove_insecure_properties( $doc, $origin );
}
wp_set_current_user( 0 );
echo wp_json_encode( $results );
