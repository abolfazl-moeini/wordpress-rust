<?php
// Differential oracle for remaining WP_Theme_JSON methods,
// wp_filter_global_styles_post, and wp_enqueue_global_styles_css_custom_properties.
$inputs = json_decode( file_get_contents( $args[0] ), true );
// Ensure active theme's block style variation partials are registered.
WP_Theme_JSON_Resolver::get_theme_data();

$results = array();
foreach ( $inputs as $case ) {
	$op = $case['op'];
	switch ( $op ) {
		case 'convert_custom_properties':
			$rm        = new ReflectionMethod( 'WP_Theme_JSON', 'convert_custom_properties' );
			$results[] = $rm->invoke( null, $case['input'] );
			break;
		case 'resolve_custom_css_format':
			$rm        = new ReflectionMethod( 'WP_Theme_JSON', 'resolve_custom_css_format' );
			$results[] = $rm->invoke( null, $case['tree'] );
			break;
		case 'maybe_opt_in_into_settings':
			$rm        = new ReflectionMethod( 'WP_Theme_JSON', 'maybe_opt_in_into_settings' );
			$results[] = $rm->invoke( null, $case['theme_json'] );
			break;
		case 'unwrap_shared_block_style_variations':
			$rm        = new ReflectionMethod( 'WP_Theme_JSON', 'unwrap_shared_block_style_variations' );
			$results[] = $rm->invoke( null, $case['theme_json'], $case['valid_variations'] );
			break;
		case 'get_metadata_boolean':
			$rm        = new ReflectionMethod( 'WP_Theme_JSON', 'get_metadata_boolean' );
			$results[] = $rm->invoke( null, $case['data'], $case['path'], $case['default'] ?? false );
			break;
		case 'should_override_preset':
			$rm        = new ReflectionMethod( 'WP_Theme_JSON', 'should_override_preset' );
			$results[] = @$rm->invoke( null, $case['theme_json'], $case['path'], $case['override'] );
			break;
		case 'get_default_slugs':
			$rm        = new ReflectionMethod( 'WP_Theme_JSON', 'get_default_slugs' );
			$results[] = $rm->invoke( null, $case['data'], $case['node_path'] );
			break;
		case 'get_name_from_defaults':
			$tj        = new WP_Theme_JSON( $case['doc'], 'default' );
			$rm        = new ReflectionMethod( 'WP_Theme_JSON', 'get_name_from_defaults' );
			$results[] = $rm->invoke( $tj, $case['slug'], $case['base_path'] );
			break;
		case 'filter_slugs':
			$rm        = new ReflectionMethod( 'WP_Theme_JSON', 'filter_slugs' );
			$results[] = $rm->invoke( null, $case['node'], $case['slugs'] );
			break;
		case 'merge':
			$base = new WP_Theme_JSON( $case['base'], $case['base_origin'] ?? 'default' );
			$inc  = new WP_Theme_JSON( $case['incoming'], $case['incoming_origin'] ?? 'theme' );
			$base->merge( $inc );
			$results[] = $base->get_raw_data();
			break;
		case 'replace_slug_in_string':
			$rm        = new ReflectionMethod( 'WP_Theme_JSON', 'replace_slug_in_string' );
			$results[] = $rm->invoke( null, $case['input'], $case['slug'] );
			break;
		case 'flatten_tree':
			$rm        = new ReflectionMethod( 'WP_Theme_JSON', 'flatten_tree' );
			$results[] = $rm->invoke( null, $case['tree'], $case['prefix'] ?? '', $case['token'] ?? '--' );
			break;
		case 'get_settings_values_by_slug':
			$rm        = new ReflectionMethod( 'WP_Theme_JSON', 'get_settings_values_by_slug' );
			$results[] = $rm->invoke( null, $case['settings'], $case['preset_metadata'], $case['origins'] );
			break;
		case 'get_settings_slugs':
			$rm        = new ReflectionMethod( 'WP_Theme_JSON', 'get_settings_slugs' );
			$results[] = $rm->invoke( null, $case['settings'], $case['preset_metadata'], $case['origins'] ?? null );
			break;
		case 'compute_preset_vars':
			$rm        = new ReflectionMethod( 'WP_Theme_JSON', 'compute_preset_vars' );
			$results[] = $rm->invoke( null, $case['settings'], $case['origins'] );
			break;
		case 'compute_theme_vars':
			$rm        = new ReflectionMethod( 'WP_Theme_JSON', 'compute_theme_vars' );
			$results[] = $rm->invoke( null, $case['settings'] );
			break;
		case 'get_setting_nodes':
			$rm        = new ReflectionMethod( 'WP_Theme_JSON', 'get_setting_nodes' );
			$results[] = $rm->invoke( null, $case['theme_json'], $case['selectors'] ?? array() );
			break;
		case 'get_blocks_metadata':
			$rm   = new ReflectionMethod( 'WP_Theme_JSON', 'get_blocks_metadata' );
			$all  = $rm->invoke( null );
			$pick = array();
			foreach ( $case['blocks'] as $blk ) {
				if ( isset( $all[ $blk ] ) ) {
					$pick[ $blk ] = $all[ $blk ];
				}
			}
			$results[] = $pick;
			break;
		case 'get_valid_block_style_variations':
			$rm = new ReflectionMethod( 'WP_Theme_JSON', 'get_valid_block_style_variations' );
			if ( isset( $case['blocks_metadata'] ) ) {
				$results[] = $rm->invoke( null, $case['blocks_metadata'] );
			} else {
				$all  = $rm->invoke( null );
				$pick = array();
				foreach ( $case['blocks'] as $blk ) {
					if ( isset( $all[ $blk ] ) ) {
						$pick[ $blk ] = $all[ $blk ];
					}
				}
				$results[] = $pick;
			}
			break;
		case 'get_block_nodes':
			$rm        = new ReflectionMethod( 'WP_Theme_JSON', 'get_block_nodes' );
			$results[] = $rm->invoke(
				null,
				$case['theme_json'],
				$case['selectors'] ?? array(),
				$case['options'] ?? array()
			);
			break;
		case 'get_svg_filters':
			$tj        = new WP_Theme_JSON( $case['doc'], $case['origin'] ?? 'theme' );
			$results[] = @$tj->get_svg_filters( $case['origins'] );
			break;
		case 'wp_filter_global_styles_post':
			$results[] = wp_filter_global_styles_post( $case['data'] );
			break;
		case 'wp_enqueue_global_styles_css_custom_properties':
			wp_deregister_style( 'global-styles-css-custom-properties' );
			wp_enqueue_global_styles_css_custom_properties();
			$styles    = wp_styles();
			$reg       = $styles->registered['global-styles-css-custom-properties'] ?? null;
			$results[] = array(
				'enqueued' => wp_style_is( 'global-styles-css-custom-properties', 'enqueued' ),
				'inline'   => $reg && isset( $reg->extra['after'] ) ? implode( "\n", $reg->extra['after'] ) : '',
			);
			wp_deregister_style( 'global-styles-css-custom-properties' );
			break;
	}
}
echo wp_json_encode( $results );
