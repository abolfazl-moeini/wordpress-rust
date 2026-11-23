<?php
// Differential oracle for wp-includes/style-engine.php and
// wp-includes/style-engine/class-wp-style-engine*.php.
$inputs  = json_decode( file_get_contents( $args[0] ), true );
$results = array();

$build_declarations_object = static function ( $spec ) {
	$obj = new WP_Style_Engine_CSS_Declarations( $spec['init'] ?? array() );
	foreach ( $spec['ops'] ?? array() as $step ) {
		switch ( $step['action'] ) {
			case 'add':
				$obj->add_declaration( $step['property'], $step['value'], $step['options'] ?? array() );
				break;
			case 'add_many':
				$obj->add_declarations( $step['declarations'] );
				break;
			case 'remove':
				$obj->remove_declaration( $step['property'] );
				break;
			case 'remove_many':
				$obj->remove_declarations( $step['properties'] );
				break;
		}
	}
	return $obj;
};

foreach ( $inputs as $case ) {
	WP_Style_Engine_CSS_Rules_Store::remove_all_stores();
	$op = $case['op'];
	switch ( $op ) {
		case 'declarations':
			$obj       = $build_declarations_object( $case );
			$results[] = array(
				'declarations' => $obj->get_declarations(),
				'options'      => $obj->get_declaration_options(),
				'css'          => $obj->get_declarations_string(
					! empty( $case['prettify'] ),
					(int) ( $case['indent'] ?? 0 )
				),
			);
			break;

		case 'css_rule':
			$decls = isset( $case['declarations_object'] )
				? $build_declarations_object( $case['declarations_object'] )
				: ( $case['declarations'] ?? array() );
			$rule  = new WP_Style_Engine_CSS_Rule(
				$case['selector'] ?? '',
				$decls,
				$case['rules_group'] ?? ''
			);
			if ( isset( $case['set_selector'] ) ) {
				$rule->set_selector( $case['set_selector'] );
			}
			if ( isset( $case['set_rules_group'] ) ) {
				$rule->set_rules_group( $case['set_rules_group'] );
			}
			if ( isset( $case['extra_declarations'] ) ) {
				$rule->add_declarations( $case['extra_declarations'] );
			}
			if ( isset( $case['extra_declarations_object'] ) ) {
				$rule->add_declarations( $build_declarations_object( $case['extra_declarations_object'] ) );
			}
			$results[] = array(
				'selector'     => $rule->get_selector(),
				'rules_group'  => $rule->get_rules_group(),
				'declarations' => $rule->get_declarations()->get_declarations(),
				'options'      => $rule->get_declarations()->get_declaration_options(),
				'css'          => $rule->get_css(
					! empty( $case['prettify'] ),
					(int) ( $case['indent'] ?? 0 )
				),
			);
			break;

		case 'store':
			$store = WP_Style_Engine_CSS_Rules_Store::get_store( $case['store_name'] ?? 'default' );
			if ( null === $store ) {
				$results[] = array(
					'store'  => null,
					'stores' => array_keys( WP_Style_Engine_CSS_Rules_Store::get_stores() ),
				);
				break;
			}
			if ( isset( $case['rename'] ) ) {
				$store->set_name( $case['rename'] );
			}
			$added_null = array();
			foreach ( $case['rules'] ?? array() as $r ) {
				$rule = $store->add_rule( $r['selector'] ?? '', $r['rules_group'] ?? '' );
				if ( null === $rule ) {
					$added_null[] = $r['selector'] ?? '';
				} else {
					$rule->add_declarations( $r['declarations'] ?? array() );
				}
			}
			foreach ( $case['remove'] ?? array() as $sel ) {
				$store->remove_rule( $sel );
			}
			$all_rules = array();
			foreach ( $store->get_all_rules() as $key => $rule ) {
				$all_rules[ $key ] = $rule->get_css();
			}
			$results[] = array(
				'name'       => $store->get_name(),
				'stores'     => array_keys( WP_Style_Engine_CSS_Rules_Store::get_stores() ),
				'added_null' => $added_null,
				'rules'      => $all_rules,
			);
			break;

		case 'processor':
			$processor = new WP_Style_Engine_Processor();
			foreach ( $case['stores'] ?? array() as $store_spec ) {
				$s = WP_Style_Engine::get_store( $store_spec['name'] );
				foreach ( $store_spec['rules'] as $r ) {
					$decls = isset( $r['declarations_object'] )
						? $build_declarations_object( $r['declarations_object'] )
						: ( $r['declarations'] ?? array() );
					WP_Style_Engine::store_css_rule(
						$store_spec['name'],
						$r['selector'] ?? '',
						$decls,
						$r['rules_group'] ?? ''
					);
				}
				$processor->add_store( $s );
			}
			$direct_rules = array();
			foreach ( $case['rules'] ?? array() as $r ) {
				$decls          = isset( $r['declarations_object'] )
					? $build_declarations_object( $r['declarations_object'] )
					: ( $r['declarations'] ?? array() );
				$direct_rules[] = new WP_Style_Engine_CSS_Rule(
					$r['selector'] ?? '',
					$decls,
					$r['rules_group'] ?? ''
				);
			}
			if ( ! empty( $direct_rules ) ) {
				$processor->add_rules( $direct_rules );
			}
			$results[] = $processor->get_css( $case['options'] ?? array() );
			break;

		case 'get_styles':
			$out = wp_style_engine_get_styles(
				$case['block_styles'],
				$case['options'] ?? array()
			);
			$res = array( 'styles' => $out );
			if ( ! empty( $case['options']['context'] ) ) {
				$res['context_css'] = wp_style_engine_get_stylesheet_from_context(
					$case['options']['context'],
					$case['context_options'] ?? array()
				);
			}
			$results[] = $res;
			break;

		case 'stylesheet_from_rules':
			$css_rules = array();
			foreach ( $case['css_rules'] as $r ) {
				$entry = array();
				if ( array_key_exists( 'selector', $r ) ) {
					$entry['selector'] = $r['selector'];
				}
				if ( isset( $r['declarations_object'] ) ) {
					$entry['declarations'] = $build_declarations_object( $r['declarations_object'] );
				} elseif ( array_key_exists( 'declarations', $r ) ) {
					$entry['declarations'] = $r['declarations'];
				}
				if ( array_key_exists( 'rules_group', $r ) ) {
					$entry['rules_group'] = $r['rules_group'];
				}
				$css_rules[] = $entry;
			}
			$css = wp_style_engine_get_stylesheet_from_css_rules(
				$css_rules,
				$case['options'] ?? array()
			);
			$res = array( 'css' => $css );
			if ( ! empty( $case['options']['context'] ) ) {
				$res['context_css'] = wp_style_engine_get_stylesheet_from_context(
					$case['options']['context'],
					$case['context_options'] ?? array()
				);
			}
			$results[] = $res;
			break;

		case 'compile_css':
			$results[] = WP_Style_Engine::compile_css(
				$case['declarations'] ?? array(),
				$case['selector'] ?? ''
			);
			break;
	}
}

echo wp_json_encode( $results );
