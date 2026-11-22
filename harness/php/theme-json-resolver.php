<?php
// Differential oracle for WP_Theme_JSON_Data, WP_Theme_JSON_Schema,
// WP_Theme_JSON_Resolver, and wp_register_block_style_variations_from_theme_json_partials.
$inputs = json_decode( file_get_contents( $args[0] ), true );
// Ensure active theme's block style variation partials are registered.
WP_Theme_JSON_Resolver::get_theme_data();

$results = array();
foreach ( $inputs as $case ) {
	$op = $case['op'];
	switch ( $op ) {
		case 'theme_json_data_lifecycle':
			$origin = $case['origin'] ?? 'theme';
			$data   = new WP_Theme_JSON_Data( $case['initial'], $origin );
			foreach ( $case['updates'] ?? array() as $upd ) {
				$data->update_with( $upd );
			}
			$results[] = array(
				'get_data'       => $data->get_data(),
				'get_theme_json' => $data->get_theme_json()->get_raw_data(),
			);
			break;
		case 'schema_migrate':
			$results[] = WP_Theme_JSON_Schema::migrate( $case['doc'], $case['origin'] ?? 'theme' );
			break;
		case 'resolver_get_core_data':
			WP_Theme_JSON_Resolver::clean_cached_data();
			$results[] = WP_Theme_JSON_Resolver::get_core_data()->get_raw_data();
			break;
		case 'resolver_get_block_data':
			WP_Theme_JSON_Resolver::clean_cached_data();
			$results[] = WP_Theme_JSON_Resolver::get_block_data()->get_raw_data();
			break;
		case 'resolver_get_theme_data':
			WP_Theme_JSON_Resolver::clean_cached_data();
			$with_supports = $case['with_supports'] ?? true;
			$results[]     = WP_Theme_JSON_Resolver::get_theme_data( array(), array( 'with_supports' => $with_supports ) )->get_raw_data();
			break;
		case 'resolver_get_user_data':
			WP_Theme_JSON_Resolver::clean_cached_data();
			$results[] = WP_Theme_JSON_Resolver::get_user_data()->get_raw_data();
			break;
		case 'resolver_get_merged_data':
			WP_Theme_JSON_Resolver::clean_cached_data();
			$origin    = $case['origin'] ?? 'custom';
			$results[] = WP_Theme_JSON_Resolver::get_merged_data( $origin )->get_raw_data();
			break;
		case 'resolver_get_resolved_theme_uris':
			$tj        = new WP_Theme_JSON( $case['doc'], $case['origin'] ?? 'theme' );
			$results[] = WP_Theme_JSON_Resolver::get_resolved_theme_uris( $tj );
			break;
		case 'resolver_resolve_theme_file_uris':
			$tj        = new WP_Theme_JSON( $case['doc'], $case['origin'] ?? 'theme' );
			$results[] = WP_Theme_JSON_Resolver::resolve_theme_file_uris( $tj )->get_raw_data();
			break;
		case 'resolver_remove_json_comments':
			$rm        = new ReflectionMethod( 'WP_Theme_JSON_Resolver', 'remove_json_comments' );
			$results[] = $rm->invoke( null, $case['input'] );
			break;
		case 'resolver_style_variation_has_scope':
			$rm        = new ReflectionMethod( 'WP_Theme_JSON_Resolver', 'style_variation_has_scope' );
			$results[] = $rm->invoke( null, $case['variation'], $case['scope'] );
			break;
		case 'resolver_inject_variation_files':
			$rm        = new ReflectionMethod( 'WP_Theme_JSON_Resolver', 'inject_variations_from_block_style_variation_files' );
			$results[] = $rm->invoke( null, $case['data'], $case['variations'] );
			break;
		case 'resolver_inject_styles_registry':
			$registry = WP_Block_Styles_Registry::get_instance();
			$added    = array();
			foreach ( $case['register'] ?? array() as $reg ) {
				$registry->register( $reg['block'], $reg['props'] );
				$added[] = array( $reg['block'], $reg['props']['name'] );
			}
			$rm  = new ReflectionMethod( 'WP_Theme_JSON_Resolver', 'inject_variations_from_block_styles_registry' );
			$out = $rm->invoke( null, $case['data'] );
			foreach ( $added as $pair ) {
				$registry->unregister( $pair[0], $pair[1] );
			}
			$results[] = $out;
			break;
		case 'resolver_get_fields_to_translate':
			$results[] = @WP_Theme_JSON_Resolver::get_fields_to_translate();
			break;
		case 'resolver_get_style_variations':
			$results[] = WP_Theme_JSON_Resolver::get_style_variations( $case['scope'] ?? 'theme' );
			break;
		case 'register_partials':
			$registry = WP_Block_Styles_Registry::get_instance();
			$before   = array();
			foreach ( $case['blocks'] as $blk ) {
				$before[ $blk ] = array_keys( $registry->get_registered_styles_for_block( $blk ) );
			}
			wp_register_block_style_variations_from_theme_json_partials( $case['variations'] );
			$newly = array();
			foreach ( $case['blocks'] as $blk ) {
				$after = $registry->get_registered_styles_for_block( $blk );
				foreach ( $after as $name => $props ) {
					if ( ! in_array( $name, $before[ $blk ], true ) ) {
						$newly[] = array(
							'block' => $blk,
							'name'  => $name,
							'label' => $props['label'] ?? '',
						);
						$registry->unregister( $blk, $name );
					}
				}
			}
			$results[] = $newly;
			break;
	}
}
echo wp_json_encode( $results );
