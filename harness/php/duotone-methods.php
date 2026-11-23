<?php
// Differential oracle for all remaining WP_Duotone methods.
$inputs  = json_decode( file_get_contents( $args[0] ), true );
$results = array();

foreach ( $inputs as $case ) {
	$op = $case['op'];
	switch ( $op ) {
		case 'colord_clamp':
			$rm        = new ReflectionMethod( 'WP_Duotone', 'colord_clamp' );
			$results[] = $rm->invoke( null, $case['number'], $case['min'] ?? 0, $case['max'] ?? 1 );
			break;
		case 'colord_clamp_hue':
			$rm        = new ReflectionMethod( 'WP_Duotone', 'colord_clamp_hue' );
			$results[] = $rm->invoke( null, $case['degrees'] );
			break;
		case 'colord_parse_hue':
			$rm        = new ReflectionMethod( 'WP_Duotone', 'colord_parse_hue' );
			$results[] = $rm->invoke( null, $case['value'], $case['unit'] ?? 'deg' );
			break;
		case 'colord_parse_hex':
			$rm        = new ReflectionMethod( 'WP_Duotone', 'colord_parse_hex' );
			$results[] = $rm->invoke( null, $case['hex'] );
			break;
		case 'colord_clamp_rgba':
			$rm        = new ReflectionMethod( 'WP_Duotone', 'colord_clamp_rgba' );
			$results[] = $rm->invoke( null, $case['rgba'] );
			break;
		case 'colord_parse_rgba_string':
			$rm        = new ReflectionMethod( 'WP_Duotone', 'colord_parse_rgba_string' );
			$results[] = $rm->invoke( null, $case['input'] );
			break;
		case 'colord_clamp_hsla':
			$rm        = new ReflectionMethod( 'WP_Duotone', 'colord_clamp_hsla' );
			$results[] = $rm->invoke( null, $case['hsla'] );
			break;
		case 'colord_hsva_to_rgba':
			$rm        = new ReflectionMethod( 'WP_Duotone', 'colord_hsva_to_rgba' );
			$results[] = $rm->invoke( null, $case['hsva'] );
			break;
		case 'colord_hsla_to_hsva':
			$rm        = new ReflectionMethod( 'WP_Duotone', 'colord_hsla_to_hsva' );
			$results[] = $rm->invoke( null, $case['hsla'] );
			break;
		case 'colord_hsla_to_rgba':
			$rm        = new ReflectionMethod( 'WP_Duotone', 'colord_hsla_to_rgba' );
			$results[] = $rm->invoke( null, $case['hsla'] );
			break;
		case 'colord_parse_hsla_string':
			$rm        = new ReflectionMethod( 'WP_Duotone', 'colord_parse_hsla_string' );
			$results[] = $rm->invoke( null, $case['input'] );
			break;
		case 'colord_parse':
			$rm        = new ReflectionMethod( 'WP_Duotone', 'colord_parse' );
			$results[] = $rm->invoke( null, $case['input'] );
			break;
		case 'get_slug_from_attribute':
			$rm        = new ReflectionMethod( 'WP_Duotone', 'get_slug_from_attribute' );
			$results[] = $rm->invoke( null, $case['attr'] );
			break;
		case 'is_preset':
			$rm        = new ReflectionMethod( 'WP_Duotone', 'is_preset' );
			$results[] = $rm->invoke( null, $case['attr'] );
			break;
		case 'get_css_custom_property_name':
			$rm        = new ReflectionMethod( 'WP_Duotone', 'get_css_custom_property_name' );
			$results[] = $rm->invoke( null, $case['slug'] );
			break;
		case 'get_filter_id':
			$rm        = new ReflectionMethod( 'WP_Duotone', 'get_filter_id' );
			$results[] = $rm->invoke( null, $case['slug'] );
			break;
		case 'get_css_var':
			$rm        = new ReflectionMethod( 'WP_Duotone', 'get_css_var' );
			$results[] = $rm->invoke( null, $case['slug'] );
			break;
		case 'get_filter_url':
			$rm        = new ReflectionMethod( 'WP_Duotone', 'get_filter_url' );
			$results[] = $rm->invoke( null, $case['filter_id'] );
			break;
		case 'get_filter_svg':
			$rm        = new ReflectionMethod( 'WP_Duotone', 'get_filter_svg' );
			$results[] = @$rm->invoke( null, $case['filter_id'], $case['colors'] );
			break;
		case 'get_filter_css_property_value_from_preset':
			$results[] = @WP_Duotone::get_filter_css_property_value_from_preset( $case['preset'] );
			break;
		case 'get_svg_definitions':
			$rm        = new ReflectionMethod( 'WP_Duotone', 'get_svg_definitions' );
			$results[] = $rm->invoke( null, $case['sources'] );
			break;
		case 'get_global_styles_presets':
			$rm        = new ReflectionMethod( 'WP_Duotone', 'get_global_styles_presets' );
			$results[] = $rm->invoke( null, $case['sources'] );
			break;
		case 'get_all_global_styles_presets':
			$rm        = new ReflectionMethod( 'WP_Duotone', 'get_all_global_styles_presets' );
			$results[] = $rm->invoke( null );
			break;
		case 'get_all_global_style_block_names':
			$rm        = new ReflectionMethod( 'WP_Duotone', 'get_all_global_style_block_names' );
			$results[] = $rm->invoke( null );
			break;
		case 'register_duotone_support':
			$bt_spec        = $case['block_type'];
			$bt             = new WP_Block_Type( $bt_spec['name'] ?? 'test/block', $bt_spec );
			$bt->attributes = $bt_spec['attributes'] ?? null;
			WP_Duotone::register_duotone_support( $bt );
			$out = $bt_spec;
			if ( null !== $bt->attributes ) {
				$out['attributes'] = $bt->attributes;
			}
			$results[] = $out;
			break;
		case 'migrate_experimental_duotone_support_flag':
			$results[] = WP_Duotone::migrate_experimental_duotone_support_flag(
				$case['settings'],
				$case['metadata']
			);
			break;
		case 'get_selector':
			$rm = new ReflectionMethod( 'WP_Duotone', 'get_selector' );
			if ( is_array( $case['block_type'] ) ) {
				$bt        = new WP_Block_Type( $case['block_type']['name'] ?? 'test/block', $case['block_type'] );
				$results[] = $rm->invoke( null, $bt );
			} else {
				$results[] = $rm->invoke( null, $case['block_type'] );
			}
			break;
		case 'restore_image_outer_container':
			// Only compare when has_theme_json matches active theme (block theme = true).
			// For classic-theme simulation (has_theme_json=false), run the TagProcessor logic directly via filter.
			if ( ! empty( $case['has_theme_json'] ) ) {
				$results[] = WP_Duotone::restore_image_outer_container( $case['content'] );
			} else {
				// Temporarily swap stylesheet to a nonexistent theme so wp_theme_has_theme_json() is false.
				$cb = static function () {
					return '__nonexistent_classic_theme__';
				};
				add_filter( 'stylesheet', $cb );
				add_filter( 'template', $cb );
				wp_clean_themes_cache();
				WP_Theme_JSON_Resolver::clean_cached_data();
				$res = WP_Duotone::restore_image_outer_container( $case['content'] );
				remove_filter( 'stylesheet', $cb );
				remove_filter( 'template', $cb );
				wp_clean_themes_cache();
				WP_Theme_JSON_Resolver::clean_cached_data();
				$results[] = $res;
			}
			break;
		case 'add_editor_settings':
			$results[] = WP_Duotone::add_editor_settings( $case['settings'] );
			break;
		case 'enqueue_and_output':
			// Reset static state on WP_Duotone before running the sequence.
			$rc = new ReflectionClass( 'WP_Duotone' );
			foreach ( array( 'block_css_declarations', 'used_svg_filter_data', 'used_global_styles_presets' ) as $prop ) {
				$rp = $rc->getProperty( $prop );
				$rp->setValue( null, array() );
			}
			$m_block  = new ReflectionMethod( 'WP_Duotone', 'enqueue_block_css' );
			$m_custom = new ReflectionMethod( 'WP_Duotone', 'enqueue_custom_filter' );
			$m_preset = new ReflectionMethod( 'WP_Duotone', 'enqueue_global_styles_preset' );
			foreach ( $case['steps'] as $step ) {
				if ( 'block_css' === $step['kind'] ) {
					$m_block->invoke( null, $step['filter_id'], $step['selector'], $step['value'] );
				} elseif ( 'custom' === $step['kind'] ) {
					$m_custom->invoke( null, $step['filter_id'], $step['selector'], $step['value'], $step['filter_data'] );
				} elseif ( 'preset' === $step['kind'] ) {
					@$m_preset->invoke( null, $step['filter_id'], $step['selector'], $step['value'] );
				}
			}
			// Capture output_block_styles, output_global_styles, output_footer_assets.
			WP_Style_Engine_CSS_Rules_Store::remove_all_stores();
			WP_Duotone::output_block_styles();
			$block_css = wp_style_engine_get_stylesheet_from_context( 'block-supports' );

			wp_deregister_style( 'global-styles' );
			wp_register_style( 'global-styles', false );
			WP_Duotone::output_global_styles();
			$reg          = wp_styles()->registered['global-styles'] ?? null;
			$global_css   = $reg && isset( $reg->extra['after'] ) ? implode( "\n", $reg->extra['after'] ) : '';
			wp_deregister_style( 'global-styles' );

			ob_start();
			WP_Duotone::output_footer_assets();
			$footer_svgs = ob_get_clean();

			$results[] = array(
				'block_styles'  => $block_css,
				'global_styles' => $global_css,
				'footer_svgs'   => $footer_svgs,
			);
			break;
	}
}
echo wp_json_encode( $results );
