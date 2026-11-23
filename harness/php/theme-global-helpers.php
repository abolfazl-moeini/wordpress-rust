<?php
// Differential oracle for global-styles-and-settings.php helpers and
// WP_Theme_JSON data/variable/selector/accessor methods.
$inputs = json_decode( file_get_contents( $args[0] ), true );
// Ensure active theme's block style variation partials are registered.
WP_Theme_JSON_Resolver::get_theme_data();

$results = array();
foreach ( $inputs as $case ) {
	$op = $case['op'];
	switch ( $op ) {
		case 'wp_get_global_settings':
			wp_clean_theme_json_cache();
			$results[] = wp_get_global_settings( $case['path'] ?? array(), $case['context'] ?? array() );
			break;
		case 'wp_get_global_styles':
			wp_clean_theme_json_cache();
			$results[] = wp_get_global_styles( $case['path'] ?? array(), $case['context'] ?? array() );
			break;
		case 'resolve_variables':
			$tj        = new WP_Theme_JSON( $case['doc'], $case['origin'] ?? 'theme' );
			$results[] = WP_Theme_JSON::resolve_variables( $tj )->get_raw_data();
			break;
		case 'wp_get_block_css_selector':
			if ( isset( $case['block_name'] ) ) {
				$block_type = WP_Block_Type_Registry::get_instance()->get_registered( $case['block_name'] );
			} else {
				$bt         = $case['block_type'];
				$block_type = new WP_Block_Type(
					$bt['name'],
					array(
						'selectors' => $bt['selectors'] ?? array(),
						'supports'  => $bt['supports'] ?? array(),
					)
				);
			}
			$results[] = wp_get_block_css_selector(
				$block_type,
				$case['target'] ?? 'root',
				! empty( $case['fallback'] )
			);
			break;
		case 'wp_theme_has_theme_json':
			$results[] = wp_theme_has_theme_json();
			break;
		case 'wp_get_theme_data_custom_templates':
			$results[] = wp_get_theme_data_custom_templates();
			break;
		case 'wp_get_theme_data_template_parts':
			$results[] = wp_get_theme_data_template_parts();
			break;
		case 'wp_get_theme_directory_pattern_slugs':
			$results[] = wp_get_theme_directory_pattern_slugs();
			break;
		case 'get_settings':
			$tj        = new WP_Theme_JSON( $case['doc'], $case['origin'] ?? 'theme' );
			$results[] = $tj->get_settings();
			break;
		case 'get_raw_data':
			$tj        = new WP_Theme_JSON( $case['doc'], $case['origin'] ?? 'theme' );
			$results[] = $tj->get_raw_data();
			break;
		case 'get_data':
			$tj        = new WP_Theme_JSON( $case['doc'], $case['origin'] ?? 'theme' );
			$results[] = $tj->get_data();
			break;
		case 'get_custom_css':
			$tj        = new WP_Theme_JSON( $case['doc'], $case['origin'] ?? 'theme' );
			$results[] = $tj->get_custom_css();
			break;
		case 'get_custom_templates':
			$tj        = new WP_Theme_JSON( $case['doc'], 'theme' );
			$results[] = $tj->get_custom_templates();
			break;
		case 'get_template_parts':
			$tj        = new WP_Theme_JSON( $case['doc'], 'theme' );
			$results[] = $tj->get_template_parts();
			break;
		case 'get_patterns':
			$tj        = new WP_Theme_JSON( $case['doc'], 'theme' );
			$results[] = $tj->get_patterns();
			break;
		case 'get_element_class_name':
			$results[] = WP_Theme_JSON::get_element_class_name( $case['element'] );
			break;
		case 'get_from_editor_settings':
			$results[] = WP_Theme_JSON::get_from_editor_settings( $case['settings'] );
			break;
	}
}
echo wp_json_encode( $results );
