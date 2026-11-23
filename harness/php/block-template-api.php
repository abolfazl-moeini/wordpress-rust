<?php
/**
 * Differential oracle for WP_Block_Template, WP_Block_Templates_Registry,
 * and wp-includes/block-template.php functions.
 */
$cases = json_decode( file_get_contents( $args[0] ), true );

function bt_serialize( $t ) {
	return array(
		'id'             => $t->id,
		'theme'          => $t->theme,
		'slug'           => $t->slug,
		'type'           => $t->type,
		'source'         => $t->source,
		'origin'         => $t->origin,
		'content'        => $t->content,
		'title'          => $t->title,
		'description'    => $t->description,
		'status'         => $t->status,
		'wp_id'          => $t->wp_id,
		'has_theme_file' => (bool) $t->has_theme_file,
		'is_custom'      => $t->is_custom,
		'author'         => $t->author,
		'plugin'         => $t->plugin,
		'post_types'     => $t->post_types,
		'area'           => $t->area,
		'modified'       => $t->modified,
		'date'           => $t->date,
	);
}

// Suppress _doing_it_wrong notices during negative tests.
add_filter( 'doing_it_wrong_trigger_error', '__return_false' );

$out = array();
foreach ( $cases as $case ) {
	$op = $case['op'];
	switch ( $op ) {
		case 'default_template':
			$t     = new WP_Block_Template();
			$out[] = array(
				'title'       => $t->title,
				'content'     => $t->content,
				'description' => $t->description,
				'source'      => $t->source,
				'is_custom'   => $t->is_custom,
				'plugin'      => $t->plugin,
				'origin'      => $t->origin,
				'wp_id'       => $t->wp_id,
				'author'      => $t->author,
				'post_types'  => $t->post_types,
				'area'        => $t->area,
				'modified'    => $t->modified,
				'date'        => $t->date,
			);
			break;

		case 'registry_scenario':
			$reg = WP_Block_Templates_Registry::get_instance();
			// Clean any prior registered templates before starting scenario.
			foreach ( array_keys( $reg->get_all_registered() ) as $k ) {
				$reg->unregister( $k );
			}
			$step_results = array();
			foreach ( $case['steps'] as $step ) {
				$action = $step['action'];
				if ( 'register' === $action ) {
					$name = array_key_exists( 'name', $step ) ? $step['name'] : null;
					$r    = register_block_template( $name, $step['args'] ?? array() );
					if ( is_wp_error( $r ) ) {
						$step_results[] = array(
							'ok'      => false,
							'code'    => $r->get_error_code(),
							'message' => $r->get_error_message(),
						);
					} else {
						$step_results[] = array(
							'ok'       => true,
							'template' => bt_serialize( $r ),
						);
					}
				} elseif ( 'unregister' === $action ) {
					$name = array_key_exists( 'name', $step ) ? $step['name'] : null;
					$r    = unregister_block_template( $name );
					if ( is_wp_error( $r ) ) {
						$step_results[] = array(
							'ok'      => false,
							'code'    => $r->get_error_code(),
							'message' => $r->get_error_message(),
						);
					} else {
						$step_results[] = array(
							'ok'       => true,
							'template' => bt_serialize( $r ),
						);
					}
				} elseif ( 'is_registered' === $action ) {
					$name           = array_key_exists( 'name', $step ) ? $step['name'] : null;
					$step_results[] = $reg->is_registered( $name );
				} elseif ( 'get_registered' === $action ) {
					$name           = array_key_exists( 'name', $step ) ? $step['name'] : null;
					$t              = $reg->get_registered( $name );
					$step_results[] = $t ? bt_serialize( $t ) : null;
				} elseif ( 'get_by_slug' === $action ) {
					$t              = $reg->get_by_slug( $step['slug'] );
					$step_results[] = $t ? bt_serialize( $t ) : null;
				} elseif ( 'get_all_registered' === $action ) {
					$all = array();
					foreach ( $reg->get_all_registered() as $k => $t ) {
						$all[ $k ] = bt_serialize( $t );
					}
					$step_results[] = $all;
				} elseif ( 'get_by_query' === $action ) {
					$matched = array();
					foreach ( $reg->get_by_query( $step['query'] ?? array() ) as $k => $t ) {
						$matched[ $k ] = bt_serialize( $t );
					}
					$step_results[] = $matched;
				}
			}
			// Clean up after scenario.
			foreach ( array_keys( $reg->get_all_registered() ) as $k ) {
				$reg->unregister( $k );
			}
			$out[] = $step_results;
			break;

		case 'strip_suffix':
			$out[] = _strip_template_file_suffix( $case['file'] );
			break;

		case 'viewport_meta_tag':
			ob_start();
			_block_template_viewport_meta_tag();
			$out[] = ob_get_clean();
			break;

		case 'render_title_tag':
			$wanted = $case['title'];
			$cb     = static function () use ( $wanted ) {
				return $wanted;
			};
			add_filter( 'pre_get_document_title', $cb, 999 );
			ob_start();
			_block_template_render_title_tag();
			$out[] = ob_get_clean();
			remove_filter( 'pre_get_document_title', $cb, 999 );
			break;

		case 'empty_warning':
			$orig_user = get_current_user_id();
			wp_set_current_user( 1 );
			$t        = new WP_Block_Template();
			$t->title = $case['title'];
			$posts    = get_posts(
				array(
					'numberposts' => 1,
					'post_status' => 'any',
					'fields'      => 'ids',
				)
			);
			$t->wp_id = $posts ? (int) $posts[0] : 1;
			$link     = $case['edit_link'];
			$cb       = static function () use ( $link ) {
				return $link;
			};
			add_filter( 'get_edit_post_link', $cb, 999 );
			$out[] = wp_render_empty_block_template_warning( $t );
			remove_filter( 'get_edit_post_link', $cb, 999 );
			wp_set_current_user( $orig_user );
			break;

		case 'add_loader_filters':
			remove_action( 'pre_get_posts', '_resolve_template_for_new_post' );
			$orig_get = $_GET;
			if ( ! empty( $case['has_find_template'] ) ) {
				$_GET['_wp-find-template'] = '1';
			} else {
				unset( $_GET['_wp-find-template'] );
			}
			$had_support = current_theme_supports( 'block-templates' );
			if ( ! empty( $case['supports_block_templates'] ) ) {
				add_theme_support( 'block-templates' );
			} else {
				remove_theme_support( 'block-templates' );
			}
			_add_template_loader_filters();
			$added = (bool) has_action( 'pre_get_posts', '_resolve_template_for_new_post' );
			remove_action( 'pre_get_posts', '_resolve_template_for_new_post' );
			$_GET = $orig_get;
			if ( $had_support ) {
				add_theme_support( 'block-templates' );
			} else {
				remove_theme_support( 'block-templates' );
			}
			$out[] = $added;
			break;

		case 'resolve_new_post':
			$q = new WP_Query();
			if ( isset( $case['page_id'] ) ) {
				$q->query['page_id'] = $case['page_id'];
			}
			if ( isset( $case['p'] ) ) {
				$q->query['p'] = $case['p'];
			}
			global $wp_the_query;
			$orig_main = $wp_the_query;
			if ( ! empty( $case['is_main_query'] ) ) {
				$wp_the_query = $q;
			} else {
				$wp_the_query = new WP_Query();
			}
			$created_id = 0;
			if ( ! empty( $case['post_status'] ) ) {
				$created_id = wp_insert_post(
					array(
						'post_title'  => 'Temp auto draft test',
						'post_status' => $case['post_status'],
						'post_type'   => 'post',
					)
				);
				if ( isset( $case['page_id'] ) && $case['page_id'] > 0 ) {
					$q->query['page_id'] = $created_id;
				} elseif ( isset( $case['p'] ) && $case['p'] > 0 ) {
					$q->query['p'] = $created_id;
				}
			}
			$orig_user = get_current_user_id();
			if ( ! empty( $case['can_edit_post'] ) ) {
				wp_set_current_user( 1 );
			} else {
				wp_set_current_user( 0 );
			}
			_resolve_template_for_new_post( $q );
			$status = $q->get( 'post_status' );
			$out[]  = '' === $status ? null : $status;
			wp_set_current_user( $orig_user );
			if ( $created_id ) {
				wp_delete_post( $created_id, true );
			}
			$wp_the_query = $orig_main;
			break;

		case 'resolve_block_template':
			$res   = resolve_block_template(
				$case['template_type'],
				$case['template_hierarchy'],
				$case['fallback_template']
			);
			$out[] = $res ? $res->slug : null;
			break;

		case 'locate_block_template':
			global $_wp_current_template_id, $_wp_current_template_content;
			$orig_id      = $_wp_current_template_id ?? null;
			$orig_content = $_wp_current_template_content ?? null;
			$_wp_current_template_id      = null;
			$_wp_current_template_content = null;
			$had_support = current_theme_supports( 'block-templates' );
			if ( ! empty( $case['supports_block_templates'] ) ) {
				add_theme_support( 'block-templates' );
			} else {
				remove_theme_support( 'block-templates' );
			}
			$orig_user = get_current_user_id();
			wp_set_current_user( ! empty( $case['is_user_logged_in'] ) ? 1 : 0 );
			$ret = locate_block_template(
				$case['template'],
				$case['type'],
				$case['templates']
			);
			// Normalize ABSPATH . WPINC . '/template-canvas.php' to 'template-canvas.php'.
			if ( ABSPATH . WPINC . '/template-canvas.php' === $ret ) {
				$ret = 'template-canvas.php';
			}
			$out[] = array(
				'returned_path'            => $ret,
				'current_template_id'      => $_wp_current_template_id,
				'current_template_content' => $_wp_current_template_content,
			);
			wp_set_current_user( $orig_user );
			if ( $had_support ) {
				add_theme_support( 'block-templates' );
			} else {
				remove_theme_support( 'block-templates' );
			}
			$_wp_current_template_id      = $orig_id;
			$_wp_current_template_content = $orig_content;
			break;

		case 'add_skip_link':
			$out[] = _block_template_add_skip_link( $case['html'] );
			break;
	}
}
echo wp_json_encode( $out );
