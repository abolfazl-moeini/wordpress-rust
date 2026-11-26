"""Inputs for context-free functions.php helpers; results come from pinned PHP."""
import random

SOURCE = 'wp-includes/functions.php'
COUNTS = {
    'is_serialized': 512, 'is_serialized_string': 512, 'bool_from_yn': 128, 'wp_is_stream': 256,
    'wp_normalize_path': 512, 'path_is_absolute': 256, 'path_join': 256, 'validate_file': 512,
    'wp_is_uuid': 512, 'get_status_header_desc': 256,
    'wp_get_mime_types': 1, 'wp_get_ext_types': 1, 'wp_check_filetype': 512, 'wp_ext2type': 256,
    'wp_get_default_extension_for_mime_type': 256, 'wp_is_heic_image_mime_type': 128,
    'wp_fuzzy_number_match': 256, 'human_readable_duration': 512,
    'wp_parse_list': 512, 'wp_parse_id_list': 512, 'wp_is_numeric_array': 256, 'wp_array_slice_assoc': 512,
    '_wp_array_get': 512, '_wp_array_set': 512, 'wp_checkdate': 512, 'wp_list_pluck': 512,
    'maybe_serialize': 512, 'maybe_unserialize': 768, 'wp_filter_object_list': 768, 'wp_list_filter': 512,
    '_wp_to_kebab_case': 768, 'number_format_i18n': 768, 'size_format': 768,
    '__return_true': 1, '__return_false': 1, '__return_zero': 1,
    '__return_empty_array': 1, '__return_null': 1, '__return_empty_string': 1,
    '_cleanup_header_comment': 256, '_wp_mysql_week': 128, 'get_tag_regex': 256,
    'wp_unique_id': 64, 'wp_unique_prefixed_id': 64, 'wp_unique_id_from_values': 256,
    '_deprecated_function': 128, '_deprecated_constructor': 128, '_deprecated_class': 128,
    '_deprecated_file': 128, '_deprecated_argument': 128, '_deprecated_hook': 128,
    '_doing_it_wrong': 128,
    'wp_has_noncharacters': 256, '_wp_has_noncharacters_fallback': 128,
    '_wp_scan_utf8': 512, '_wp_is_valid_utf8_fallback': 256, '_wp_scrub_utf8_fallback': 256,
    '_wp_utf8_codepoint_count': 256, '_wp_utf8_codepoint_span': 256,
    '_wp_utf8_encode_fallback': 256, '_wp_utf8_decode_fallback': 256,
    '_wp_filter_build_unique_id': 256, 'plugin_basename': 256,
    'wp_register_plugin_realpath': 128, 'plugin_dir_path': 256, 'plugin_dir_url': 256,
    'plugins_url': 256, 'register_activation_hook': 128, 'register_deactivation_hook': 128,
    'register_uninstall_hook': 128,
    'add_action': 128, 'remove_action': 128, 'remove_all_actions': 128,
    'has_action': 128, 'current_action': 128, 'doing_action': 128,
    'apply_filters_ref_array': 128, 'do_action_ref_array': 128, '_wp_call_all_hook': 128,
    'apply_filters_deprecated': 128, 'do_action_deprecated': 128,
    '_wp_json_convert_string': 256, '_wp_json_sanity_check': 256,
    '_http_build_query': 256, 'remove_query_arg': 256, 'wp_removable_query_args': 32,
    'add_magic_quotes': 256, 'wp_parse_args': 256, 'wp_recursive_ksort': 256,
    'wp_list_sort': 256, 'wp_extract_urls': 256, '_wp_json_prepare_data': 128,
    'wp_check_jsonp_callback': 256, 'wp_json_encode': 256, 'force_ssl_admin': 64,
    'wp_suspend_cache_invalidation': 64, '_wp_timezone_choice_usort_callback': 256,
    'wp_find_hierarchy_loop_tortoise_hare': 256, 'wp_find_hierarchy_loop': 256,
    '_validate_cache_id': 256, 'xmlrpc_getposttitle': 128, 'xmlrpc_getpostcategory': 128,
    'xmlrpc_removepostdata': 128, 'wp_get_wp_version': 1, 'is_wp_version_compatible': 256,
    'is_php_version_compatible': 256, 'wp_get_default_update_php_url': 1,
    'wp_get_default_update_https_url': 1, 'wp_get_update_php_url': 64,
    'wp_get_update_https_url': 64, 'wp_get_direct_php_update_url': 64,
    'wp_get_direct_update_https_url': 64, 'wp_get_update_php_annotation': 64,
    'wp_update_php_annotation': 64, 'wp_direct_php_update_button': 64,
    'wp_get_admin_notice': 256, 'wp_admin_notice': 256,
    'wp_fast_hash': 128, 'wp_verify_fast_hash': 128,
    'wp_timezone_string': 128, 'get_weekstartend': 256, 'wp_maybe_decline_date': 128,
    'wp_date': 256, 'date_i18n': 256, 'mysql2date': 256, 'current_time': 64,
    'is_new_day': 64, 'wp_get_raw_referer': 128, 'wp_referer_field': 128,
    'wp_nonce_url': 128, 'wp_nonce_field': 128,
    'mbstring_binary_safe_encoding': 16, 'reset_mbstring_encoding': 1,
    'is_lighttpd_before_150': 128, 'apache_mod_loaded': 64, 'iis7_supports_permalinks': 32,
    '_mce_set_direction': 128, '_config_wp_home': 64, '_config_wp_siteurl': 64,
    'wp_is_serving_rest_request': 1, '_device_can_upload': 128, 'wp_post_preview_js': 64,
    'wp_generate_uuid4': 16, '_wp_check_existing_file_names': 256,
    '_wp_check_alternate_file_names': 64, 'wp_mkdir_p': 64, 'wp_is_writable': 32,
    'win_is_writable': 32, 'wp_filesize': 64, 'wp_delete_file': 32,
    'wp_delete_file_from_directory': 32, 'get_allowed_mime_types': 32,
    'get_file_data': 64, 'wp_trigger_error': 64, 'wp_json_file_decode': 64,
    '_get_non_cached_ids': 128, 'wp_cache_set_last_changed': 32,
    'wp_cache_get_last_changed': 32,
    'wp_timezone': 64, 'current_datetime': 32,
    'wp_get_referer': 64, 'wp_get_original_referer': 64, 'wp_original_referer_field': 64,
    '_wp_die_process_input': 64, '_json_wp_die_handler': 64, '_jsonp_wp_die_handler': 64,
    '_xml_wp_die_handler': 64, '_scalar_wp_die_handler': 64,
    'wp_send_json': 64, 'wp_send_json_success': 64, 'wp_send_json_error': 64,
    'get_temp_dir': 1, '_wp_upload_dir': 64, 'wp_upload_dir': 64, 'wp_get_upload_dir': 16,
    'wp_unique_filename': 64, 'wp_upload_bits': 32, 'recurse_dirsize': 32,
    'wp_guess_url': 64, 'is_main_site': 16, 'get_main_site_id': 8,
    'is_main_network': 16, 'get_main_network_id': 1, 'is_site_meta_supported': 1,
    'wp_auth_check': 32, 'get_num_queries': 16,
    # wp-includes/option.php remaining 21 functions
    'wp_protect_special_option': 16, 'form_option': 32,
    'register_setting': 64, 'unregister_setting': 64,
    'get_registered_settings': 16, 'filter_default_option': 32,
    'register_initial_settings': 1, 'wp_prime_option_caches_by_group': 32,
    'get_network_option': 64, 'add_network_option': 64,
    'update_network_option': 64, 'delete_network_option': 64,
    'wp_prime_network_option_caches': 32, 'wp_load_core_site_options': 8,
    'wp_user_settings': 32, 'get_user_setting': 32,
    'set_user_setting': 32, 'delete_user_setting': 32,
    'get_all_user_settings': 32, 'wp_set_all_user_settings': 32,
    'delete_all_user_settings': 16,
    # wp-includes/meta.php remaining 20 functions
    '_get_meta_table': 16, '_wp_register_meta_args_allowed_list': 32,
    'sanitize_meta': 32, 'register_meta': 64,
    'unregister_meta_key': 32, 'get_registered_meta_keys': 32,
    'registered_meta_key_exists': 32, 'filter_default_metadata': 32,
    'get_metadata_default': 32, 'get_metadata_raw': 64,
    'get_metadata': 64, 'get_registered_metadata': 32,
    'metadata_exists': 32, 'get_metadata_by_mid': 32,
    'update_metadata_by_mid': 32, 'delete_metadata_by_mid': 32,
    'delete_metadata': 64, 'update_meta_cache': 32,
    'get_meta_sql': 32, 'wp_metadata_lazyloader': 32,
    # wp-includes/functions.php + wp-includes/load.php remaining helpers
    'wp_get_server_protocol': 16, 'wp_convert_hr_to_bytes': 64,
    'wp_is_ini_value_changeable': 16, 'status_header': 64,
    'wp_get_nocache_headers': 16, 'get_dirsize': 16,
    'clean_dirsize_cache': 32, '_delete_option_fresh_site': 8,
    'wp_raise_memory_limit': 32, 'wp_debug_backtrace_summary': 32,
    'wp_auth_check_load': 32, 'wp_auth_check_html': 32,
    'wp_maybe_load_widgets': 16, 'wp_widgets_add_menu': 16,
    'wp_schedule_delete_old_privacy_export_files': 8,
    'wp_schedule_personal_data_cleanup_requests': 8,
    'is_blog_installed': 8,
    # wp-includes/post.php core API helpers (27 functions)
    'post_type_exists': 32, 'is_post_type_hierarchical': 32,
    'get_post_type_object': 32, 'add_post_type_support': 32,
    'remove_post_type_support': 32, 'get_all_post_type_supports': 32,
    'get_post_types_by_support': 32, 'register_post_status': 32,
    'get_post_status_object': 32, 'get_post_stati': 32,
    'get_post_statuses': 1, 'get_page_statuses': 1,
    'is_post_status_viewable': 32, 'register_post_meta': 32,
    'unregister_post_meta': 32, '_count_posts_cache_key': 32,
    'get_post_mime_types': 4, 'wp_match_mime_types': 64,
    'wp_post_mime_type_where': 64, 'get_extended': 64,
    '_wp_relative_upload_path': 32, '_truncate_post_slug': 64,
    'get_page_children': 32, 'get_page_hierarchy': 32,
    '_page_traverse_name': 32, 'wp_resolve_post_date': 64,
    'wp_cache_set_posts_last_changed': 16,
    # wp-includes/taxonomy.php core API helpers (25 functions) + _get_custom_object_labels (post.php)
    'taxonomy_exists': 32, 'is_taxonomy_hierarchical': 32,
    'is_taxonomy_viewable': 32, 'get_taxonomies': 32,
    'is_object_in_taxonomy': 32, 'register_taxonomy': 32,
    'unregister_taxonomy': 32, 'register_taxonomy_for_object_type': 32,
    'unregister_taxonomy_for_object_type': 32, '_get_custom_object_labels': 32,
    'get_taxonomy_labels': 32, 'register_term_meta': 32,
    'unregister_term_meta': 32, 'sanitize_term_field': 64,
    'sanitize_term': 32, 'get_term_field': 32,
    'get_term_to_edit': 32, 'term_is_ancestor_of': 32,
    '_get_term_children': 32, 'wp_defer_term_counting': 16,
    'wp_cache_set_terms_last_changed': 16, 'wp_check_term_meta_support_prefilter': 32,
    'wp_get_split_terms': 32, 'wp_get_split_term': 32,
    'update_term_cache': 32, 'wp_lazyload_term_meta': 32,
    'create_initial_taxonomies': 2, 'get_term': 128, 'wp_get_term_taxonomy_parent_id': 48, 'is_term_publicly_viewable': 48,
    'get_object_term_cache': 48, 'clean_object_term_cache': 48,
    # wp-includes/post.php field readers and sanitizers
    'sanitize_post_field': 128, 'sanitize_post': 64, 'get_post_field': 64,
    'get_post_status': 128, 'get_post_type': 48, 'get_post_mime_type': 48,
    'wp_get_post_parent_id': 48,
    'get_post_type_labels': 64, 'get_post_type_capabilities': 64, '_post_type_meta_capabilities': 48,
    'get_attached_file': 64, 'wp_get_attachment_caption': 48, 'wp_get_attachment_metadata': 64, 'wp_attachment_is': 128,
    'get_post_custom_keys': 48, 'get_post_custom_values': 64, 'get_enclosed': 48, 'get_pung': 64,
    'is_post_publicly_viewable': 96, 'wp_transition_post_status': 96,
    'get_page_uri': 96, 'get_post_ancestors': 96, 'get_to_ping': 64,
    'update_post_cache': 64, 'clean_attachment_cache': 48, 'update_postmeta_cache': 48, 'wp_create_initial_post_meta': 2,
    'wp_get_attachment_url': 128, 'wp_get_original_image_url': 96,
    'register_post_type': 96, 'unregister_post_type': 48, 'create_initial_post_types': 6,
    'add_rewrite_endpoint': 64, '_wp_filter_taxonomy_base': 64, 'wp_queue_posts_for_term_meta_lazyload': 64,
    'wpdb::esc_like': 64, 'wpdb::quote_identifier': 64, 'wpdb::_escape_identifier_value': 64, 'wpdb::_weak_escape': 64,
    'wpdb::check_ascii': 64, 'wpdb::parse_db_host': 128, 'wpdb::prepare': 400,
    'WP_Rewrite::mod_rewrite_rules': 64,
    'wpdb::get_table_from_query': 128, 'wpdb::get_charset_collate': 64, 'wpdb::init_charset': 32,
    'wpdb::get_blog_prefix': 64, 'wpdb::tables': 96, 'wpdb::set_prefix': 96,
    'wpdb::set_blog_id': 64, 'wpdb::_escape': 64, 'wpdb::escape': 64,
    'wpdb::escape_by_ref': 64, 'wpdb::show_errors': 32, 'wpdb::hide_errors': 32,
    'wpdb::suppress_errors': 32, 'wpdb::flush': 32, 'wpdb::print_error': 64,
    'wpdb::bail': 48, 'wpdb::placeholder_escape': 32, 'wpdb::remove_placeholder_escape': 64,
    'wpdb::process_field_formats': 96, 'wpdb::has_cap': 96, 'wpdb::supports_collation': 48,
    'wpdb::db_version': 64, 'wpdb::check_database_version': 64, 'wpdb::timer_start': 32,
    'wpdb::timer_stop': 32, 'wpdb::log_query': 64, 'wpdb::__get': 64,
    'wpdb::__set': 64, 'wpdb::__isset': 64, 'wpdb::__unset': 64,
    'wpdb::strip_invalid_text': 128, 'wpdb::get_caller': 32,
    'wpdb::get_table_charset': 64, 'wpdb::get_col_charset': 64, 'wpdb::get_col_length': 64,
    'wpdb::process_field_charsets': 48, 'wpdb::process_field_lengths': 48, 'wpdb::process_fields': 64,
    'wpdb::check_safe_collation': 64, 'wpdb::strip_invalid_text_from_query': 64,
    'wpdb::strip_invalid_text_for_column': 64,
    'wpdb::get_var': 64, 'wpdb::get_row': 64, 'wpdb::get_col': 48, 'wpdb::get_results': 64,
    'wpdb::insert': 48, 'wpdb::replace': 48, 'wpdb::_insert_replace_helper': 48,
    'wpdb::update': 48, 'wpdb::delete': 48,
    'wpdb::query': 64, 'wpdb::_do_query': 32, 'wpdb::set_sql_mode': 48, 'wpdb::set_charset': 32,
    'wpdb::select': 32, 'wpdb::close': 16, 'wpdb::db_connect': 16, 'wpdb::check_connection': 16,
    'wpdb::__construct': 16, 'wpdb::db_server_info': 8, 'wpdb::load_col_info': 32, 'wpdb::get_col_info': 48,
    'WP_User::__construct': 64, 'WP_User::__set': 48, 'WP_User::__unset': 48,
    'WP_User::__call': 48, 'WP_User::_init_caps': 48, 'WP_User::for_blog': 32,
    'WP_User::for_site': 48, 'WP_User::get_caps_data': 48, 'WP_User::get_site_id': 32,
    'WP_User::level_reduction': 64,
    'WP_Rewrite::__construct': 48, 'WP_Rewrite::iis7_url_rewrite_rules': 64,
    'WP_Rewrite::set_permalink_structure': 48, 'WP_Rewrite::set_category_base': 32,
    'WP_Rewrite::set_tag_base': 32, 'WP_Rewrite::refresh_rewrite_rules': 48,
    'WP_Rewrite::page_uri_index': 32,
}
PLUGIN = {
    '_wp_filter_build_unique_id', 'plugin_basename', 'wp_register_plugin_realpath',
    'plugin_dir_path', 'plugin_dir_url', 'register_activation_hook',
    'register_deactivation_hook', 'register_uninstall_hook',
    'add_action', 'remove_action', 'remove_all_actions', 'has_action',
    'current_action', 'doing_action', 'apply_filters_ref_array',
    'do_action_ref_array', '_wp_call_all_hook', 'apply_filters_deprecated',
    'do_action_deprecated',
}
UTF8 = {'wp_has_noncharacters'}
COMPAT_UTF8 = {
    '_wp_scan_utf8', '_wp_is_valid_utf8_fallback', '_wp_scrub_utf8_fallback',
    '_wp_utf8_codepoint_count', '_wp_utf8_codepoint_span', '_wp_has_noncharacters_fallback',
    '_wp_utf8_encode_fallback', '_wp_utf8_decode_fallback',
}
LINK_TEMPLATE = {'plugins_url'}
OPTION = {
    'wp_protect_special_option', 'form_option',
    'register_setting', 'unregister_setting',
    'get_registered_settings', 'filter_default_option',
    'register_initial_settings', 'wp_prime_option_caches_by_group',
    'get_network_option', 'add_network_option',
    'update_network_option', 'delete_network_option',
    'wp_prime_network_option_caches', 'wp_load_core_site_options',
    'wp_user_settings', 'get_user_setting',
    'set_user_setting', 'delete_user_setting',
    'get_all_user_settings', 'wp_set_all_user_settings',
    'delete_all_user_settings',
}
META = {
    '_get_meta_table', '_wp_register_meta_args_allowed_list',
    'sanitize_meta', 'register_meta',
    'unregister_meta_key', 'get_registered_meta_keys',
    'registered_meta_key_exists', 'filter_default_metadata',
    'get_metadata_default', 'get_metadata_raw',
    'get_metadata', 'get_registered_metadata',
    'metadata_exists', 'get_metadata_by_mid',
    'update_metadata_by_mid', 'delete_metadata_by_mid',
    'delete_metadata', 'update_meta_cache',
    'get_meta_sql', 'wp_metadata_lazyloader',
}
LOAD = {
    'wp_get_server_protocol', 'wp_convert_hr_to_bytes', 'wp_is_ini_value_changeable',
}
POST = {
    'post_type_exists', 'is_post_type_hierarchical', 'get_post_type_object',
    'add_post_type_support', 'remove_post_type_support', 'get_all_post_type_supports',
    'get_post_types_by_support', 'register_post_status', 'get_post_status_object',
    'get_post_stati', 'get_post_statuses', 'get_page_statuses',
    'is_post_status_viewable', 'register_post_meta', 'unregister_post_meta',
    '_count_posts_cache_key', 'get_post_mime_types', 'wp_match_mime_types',
    'wp_post_mime_type_where', 'get_extended', '_wp_relative_upload_path',
    '_truncate_post_slug', 'get_page_children', 'get_page_hierarchy',
    '_page_traverse_name', 'wp_resolve_post_date', 'wp_cache_set_posts_last_changed',
    '_get_custom_object_labels',
    'sanitize_post_field', 'sanitize_post', 'get_post_field', 'get_post_status',
    'get_post_type', 'get_post_mime_type', 'wp_get_post_parent_id',
    'get_post_type_labels', 'get_post_type_capabilities', '_post_type_meta_capabilities',
    'get_attached_file', 'wp_get_attachment_caption', 'wp_get_attachment_metadata', 'wp_attachment_is',
    'get_post_custom_keys', 'get_post_custom_values', 'get_enclosed', 'get_pung', 'is_post_publicly_viewable',
    'wp_transition_post_status', 'get_page_uri', 'get_post_ancestors', 'get_to_ping',
    'update_post_cache', 'clean_attachment_cache', 'update_postmeta_cache', 'wp_create_initial_post_meta',
    'wp_get_attachment_url', 'wp_get_original_image_url',
    'register_post_type', 'unregister_post_type', 'create_initial_post_types', 'wp_queue_posts_for_term_meta_lazyload',
}
WPDB = {
    'wpdb::prepare', 'wpdb::esc_like', 'wpdb::quote_identifier', 'wpdb::_escape_identifier_value',
    'wpdb::_weak_escape', 'wpdb::check_ascii', 'wpdb::parse_db_host',
    'wpdb::get_table_from_query', 'wpdb::get_charset_collate', 'wpdb::init_charset',
    'wpdb::get_blog_prefix', 'wpdb::tables', 'wpdb::set_prefix', 'wpdb::set_blog_id',
    'wpdb::_escape', 'wpdb::escape', 'wpdb::escape_by_ref',
    'wpdb::show_errors', 'wpdb::hide_errors', 'wpdb::suppress_errors',
    'wpdb::flush', 'wpdb::print_error', 'wpdb::bail',
    'wpdb::placeholder_escape', 'wpdb::remove_placeholder_escape',
    'wpdb::process_field_formats', 'wpdb::has_cap', 'wpdb::supports_collation',
    'wpdb::db_version', 'wpdb::check_database_version',
    'wpdb::timer_start', 'wpdb::timer_stop', 'wpdb::log_query',
    'wpdb::__get', 'wpdb::__set', 'wpdb::__isset', 'wpdb::__unset',
    'wpdb::strip_invalid_text', 'wpdb::get_caller',
    'wpdb::get_table_charset', 'wpdb::get_col_charset', 'wpdb::get_col_length',
    'wpdb::process_field_charsets', 'wpdb::process_field_lengths', 'wpdb::process_fields',
    'wpdb::check_safe_collation', 'wpdb::strip_invalid_text_from_query',
    'wpdb::strip_invalid_text_for_column',
    'wpdb::get_var', 'wpdb::get_row', 'wpdb::get_col', 'wpdb::get_results',
    'wpdb::insert', 'wpdb::replace', 'wpdb::_insert_replace_helper',
    'wpdb::update', 'wpdb::delete',
    'wpdb::query', 'wpdb::_do_query', 'wpdb::set_sql_mode', 'wpdb::set_charset',
    'wpdb::select', 'wpdb::close', 'wpdb::db_connect', 'wpdb::check_connection',
    'wpdb::__construct', 'wpdb::db_server_info', 'wpdb::load_col_info', 'wpdb::get_col_info',
}
REWRITE = {'add_rewrite_endpoint', '_wp_filter_taxonomy_base'}
REWRITE_CLASS = {
    'WP_Rewrite::mod_rewrite_rules',
    'WP_Rewrite::__construct', 'WP_Rewrite::iis7_url_rewrite_rules',
    'WP_Rewrite::set_permalink_structure', 'WP_Rewrite::set_category_base',
    'WP_Rewrite::set_tag_base', 'WP_Rewrite::refresh_rewrite_rules',
    'WP_Rewrite::page_uri_index',
}
USER_CLASS = {
    'WP_User::__construct', 'WP_User::__set', 'WP_User::__unset',
    'WP_User::__call', 'WP_User::_init_caps', 'WP_User::for_blog',
    'WP_User::for_site', 'WP_User::get_caps_data', 'WP_User::get_site_id',
    'WP_User::level_reduction',
}
TAXONOMY = {
    'taxonomy_exists', 'is_taxonomy_hierarchical', 'is_taxonomy_viewable',
    'get_taxonomies', 'is_object_in_taxonomy', 'register_taxonomy',
    'unregister_taxonomy', 'register_taxonomy_for_object_type',
    'unregister_taxonomy_for_object_type', 'get_taxonomy_labels',
    'register_term_meta', 'unregister_term_meta', 'sanitize_term_field',
    'sanitize_term', 'get_term_field', 'get_term_to_edit',
    'term_is_ancestor_of', '_get_term_children', 'wp_defer_term_counting',
    'wp_cache_set_terms_last_changed', 'wp_check_term_meta_support_prefilter',
    'wp_get_split_terms', 'wp_get_split_term', 'update_term_cache',
    'wp_lazyload_term_meta', 'create_initial_taxonomies', 'get_term', 'wp_get_term_taxonomy_parent_id',
    'is_term_publicly_viewable', 'get_object_term_cache', 'clean_object_term_cache',
}
FUNCTIONS = {
    name: ('wp-includes/plugin.php' if name in PLUGIN else
           'wp-includes/utf8.php' if name in UTF8 else
           'wp-includes/compat-utf8.php' if name in COMPAT_UTF8 else
           'wp-includes/link-template.php' if name in LINK_TEMPLATE else
           'wp-includes/option.php' if name in OPTION else
           'wp-includes/meta.php' if name in META else
           'wp-includes/load.php' if name in LOAD else
           'wp-includes/post.php' if name in POST else
           'wp-includes/class-wpdb.php' if name in WPDB else
           'wp-includes/class-wp-rewrite.php' if name in REWRITE_CLASS else
           'wp-includes/class-wp-user.php' if name in USER_CLASS else
           'wp-includes/rewrite.php' if name in REWRITE else
           'wp-includes/taxonomy.php' if name in TAXONOMY else SOURCE, count)
    for name, count in COUNTS.items()
}

SERIAL = ['s', 'a', 'O', 'E', 'b', 'i', 'd', 'N', 'x', ':', ';', '}', '{', '"', '0', '1', '12', '.', 'E', '+',
          '-', ' ', '\n', '\t', 'abc', 's:1:"a";', 'a:0:{}', 'i:5;', 'b:1;', 'd:1.5E+3;', 'N;', '\x00', '\x0b',
          '\x0c', 'é']
YN = ['y', 'Y', 'n', 'N', 'yes', ' ', '', 'ý', 'y\n', '1']
WRAPPERS = ['http', 'https', 'file', 'php', 'data', 'ftp', 'phar', 'glob', 'zip', 'HTTP', 'foo', 'wp', 'compress.zlib',
            '', ' http', 'sqlsrv']
PATH = ['/', '\\', '//', '\\\\', '///', 'a', 'dir', 'x.php', '.', '..', '../', '..\\', ' ', 'é', '\n', 'c:', 'C:',
        'z:', ':', '~', '%2F', '://', 'file://', 'php://', 'foo://', '\0', 'tmp', 'b']
UUID = ['0', '9', 'a', 'f', 'g', 'A', 'F', '4', '8', 'b', 'c', '-', '\n', ' ', 'x']
CODES = [0, 1, 99, 100, 101, 102, 103, 200, 204, 207, 208, 226, 300, 306, 308, 400, 404, 418, 419, 420, 421, 425,
         427, 429, 451, 500, 505, 508, 510, 511, 512, 600, -404, -200, 2**31]


MIME_COUNT = 98  # Entries in the pinned wp_get_mime_types(); picks are positions in it.
EXTS = ['jpg', 'jpeg', 'jpe', 'gif', 'png', 'tif', 'tiff', 'heic', 'heics', 'mp4', 'm4v', 'mov', 'qt', 'txt',
        'asc', 'c', 'h', 'srt', 'csv', 'htm', 'html', 'js', 'css', 'mp3', 'm4a', 'wav', 'x-wav', 'ogg', 'oga',
        'pdf', 'swf', 'exe', 'zip', 'gz', 'gzip', '7z', 'doc', 'docx', 'xls', 'pps', 'ppt', 'onetoc2', 'wp',
        'wpd', 'key', 'pages', 'php', 'svg', 'bmp', 'aiff', 'tgz', 'ram', 'ra', 'mkv', 'avif', '', 'é', 'x']
MIMES = ['image/jpeg', 'image/gif', 'image/heic', 'image/heif', 'image/heic-sequence', 'image/heif-sequence',
         'video/mp4', 'text/plain', 'text/html', 'audio/mpeg', 'audio/wav', 'application/pdf', 'application/zip',
         'application/x-gzip', 'application/msword', 'application/vnd.ms-powerpoint', 'application/javascript',
         'application/x-shockwave-flash', 'application/x-msdownload', 'application/wordperfect', 'audio/ogg',
         'image/svg+xml', 'IMAGE/JPEG', 'image/jpeg ', 'image/HEIC', 'image/heic\n', '', 'text', 'image/']
DURATION = ['0', '1', '5', '9', '00', '01', '59', '60', '99', '123', ':', ':', ':', '-', ' ', '\n', '\t', 'a',
            '\x00', '\x0c', '.']


LIST = ['1', '2', '12', '0', '-3', '007', 'a', 'b-c', ' ', ',', ', ', ',,', '\t', '\n', '\r', '\x0b', '\x0c',
        '\x85', '\xa0', '1.5', '1e2', '+4', 'é', '\x00', '99999']
KEYS = [0, 1, 2, 3, -1, 7, 'a', 'b', 'key', '', '0', '1', '01', '-1', ' 1', '1.5', 'é']
DATE = ['1', '2', '12', '13', '0', '-1', '28', '29', '30', '31', '32', '2000', '1900', '2024', '2023', '32767',
        '32768', '02', '1.9', '1e1', ' 3', '3 ', 'a', '', '0x1', '+5', '2.']


def key(rng):
    k = rng.choice(KEYS)
    return {'hex': k.encode('latin-1').hex()} if isinstance(k, str) else k


def scalar_value(rng):
    kind = rng.random()
    if kind < .35:
        return rng.choice([0, 1, 2, 5, -3, 42, 7])
    if kind < .75:
        return {'hex': rng.choice(['a', '1', '0', '', 'x y', '2', '-4', 'abc', '1.5', ' 3']).encode().hex()}
    if kind < .85:
        return rng.choice([True, False])
    if kind < .93:
        return None
    return rng.choice([0.0, 1.5, -2.25, 3.0, 0.125])


def php_array(rng, depth=0, most=5, list_only=False):
    entries = []
    for i in range(rng.randrange(0, most)):
        k = i if list_only else key(rng)
        v = php_array(rng, depth + 1, 4) if depth < 2 and rng.random() < .3 else scalar_value(rng)
        entries.append([k, v])
    return {'array': entries}


def php_value(rng):
    return php_array(rng) if rng.random() < .6 else scalar_value(rng)


def php_serialize(value):
    """PHP serialize() of a corpus transport value (strings, ints, bools, null, floats, arrays)."""
    if isinstance(value, dict) and 'hex' in value:
        data = bytes.fromhex(value['hex'])
        return b's:%d:"' % len(data) + data + b'";'
    if isinstance(value, dict):
        body = b''.join(php_serialize(k) + php_serialize(v) for k, v in value['array'])
        return b'a:%d:{' % len(value['array']) + body + b'}'
    if value is None:
        return b'N;'
    if isinstance(value, bool):
        return b'b:%d;' % value
    if isinstance(value, int):
        return b'i:%d;' % value
    return b'd:' + repr(value).encode() + b';'


SERIAL_BITS = [b'i:', b's:', b'a:', b'b:', b'd:', b'N;', b'O:', b'E:', b'r:', b'R:', b'1', b'0', b'2', b':',
               b';', b'"', b'{', b'}', b' ', b'\n', b'+', b'-', b'.', b'e', b'INF', b'NAN', b'x']
UNSERIAL = [b'i:1;', b'i:+1;', b'i:-0;', b'i:01;', b'i:1.5;', b'i:;', b'i:99999999999999999999;', b'b:1;',
            b'b:0;', b'b:2;', b'b:;', b'd:1.5;', b'd:.5;', b'd:1.;', b'd:1e5;', b'd:-1E-2;', b'd:INF;',
            b'd:-INF;', b'd:NAN;', b'd:1;', b'N;', b's:0:"";', b's:1:"a";', b's:2:"a";', b's:1:"ab";',
            b's:3:"a;b";', b's:-1:"";', b'S:1:"a";', b'a:0:{}', b'a:1:{i:0;i:1;}', b'a:2:{i:0;i:1;}',
            b'a:1:{s:1:"1";b:1;}', b'a:2:{i:0;i:1;i:0;i:2;}', b'a:1:{i:0;a:1:{i:0;N;}}',
            b'a:2:{i:0;s:1:"x";i:1;r:2;}', b'a:2:{i:0;i:5;i:1;R:2;}', b'a:1:{d:1.5;i:1;}', b'a:1:{N;i:1;}',
            b'a:1:{b:1;i:1;}', b'a:1:{i:0;i:1;};', b'i:1;i:2;', b'i:1;x', b'b:1;}', b'E:5:"A:Foo";',
            b'a:1:{i:0;i:1;', b'a:01:{i:0;i:1;}', b'a:1:{i:0;i:1;}}']


def serialized_text(rng):
    kind = rng.random()
    if kind < .45:
        text = php_serialize(php_value(rng))
    elif kind < .75:
        text = rng.choice(UNSERIAL)
    else:
        text = b''.join(rng.choice(SERIAL_BITS) for _ in range(rng.randrange(0, 9)))
    if rng.random() < .15:
        text = text[:rng.randrange(0, len(text) + 1)]
    if rng.random() < .15:
        text = rng.choice([b' ', b'\n', b'\t', b'\x00', b'\x0b', b'\r', b'\x0c']) + text
    if rng.random() < .15:
        text = text + rng.choice([b' ', b'\n', b'\t', b'\x00', b'\x0b', b'\r', b'\x0c'])
    return text


def filter_row(rng):
    """A row for WP_List_Util::filter(): arrays mostly, scalars sometimes, over a small key set."""
    if rng.random() < .1:
        return scalar_value(rng)
    return {'array': [[rng.choice(FILTER_KEYS), filter_value(rng)] for _ in range(rng.randrange(0, 4))]}


FILTER_KEYS = [0, 1, 'a', 'b', 'name', '1']
FILTER_STRINGS = ['', '0', '1', '1.0', '01', ' 1', '1 ', '1e0', 'a', 'A', 'abc', 'null', '0.0', '-0', 'x1',
                  '10', '9', 'true', '1abc', ' ', '0x1', '.5', '+1']


def filter_value(rng):
    kind = rng.random()
    if kind < .45:
        return {'hex': rng.choice(FILTER_STRINGS).encode().hex()}
    if kind < .65:
        return rng.choice([0, 1, -1, 10, 9])
    if kind < .75:
        return rng.choice([True, False])
    if kind < .82:
        return None
    if kind < .9:
        return rng.choice([0.0, 1.0, 0.5, -0.0, 10.0, 1e20])
    return {'array': [[rng.choice([0, 1, 'a']), filter_value(rng) if rng.random() < .3 else
                       rng.choice([0, 1, None, {'hex': '31'}])] for _ in range(rng.randrange(0, 3))]}

KEBAB = ['foo', 'Bar', 'BAZ', 'camelCase', 'XMLHttpRequest', 'fontSize', 'color--primary', 'spacing|20', 'a1b',
         '1st', '2nd', '3RD', '4th', '11th', '21ST', '3rdParty', '123', 'x2', 'A', 'z', 'é', 'É', 'ß', 'ñ', 'Ü',
         '×', '÷', 'Ω', 'ω', '日本', '😀', "'", "'s", ' ', '-', '_', '.', '/', ':', '@', '[', '`', '{', '~', '\n',
         '\t', '\u00a0', '\u2003', '\u2028', '\u200b', '\ufeff', '\u3000', '\u00bf', '\u00c0', '\u00d7', '\u00f7',
         '\u00ff', '\u0100', '\u0660', 'Ⅻ']


def number_value(rng):
    """An int, float or numeric string around the size_format unit boundaries."""
    kind = rng.random()
    scale = 1024 ** rng.randrange(0, 9)
    base = rng.choice([0, 1, 1, 2, 999, 1000, 1023, 1024, 1025, 1536, 1048575, 0.5, 0.999, 1.005, 1.955, 0.285,
                       2.675, 5.055, 1.5, 123.456, 1023.995, 1e-7, 7, 99.5])
    value = base * scale if rng.random() < .7 else base
    if rng.random() < .15:
        value = -value
    if kind < .45:
        return int(value) if abs(value) < 2 ** 63 else float(value)
    if kind < .85:
        return float(value) if rng.random() < .8 else rng.choice([1e15 + 0.5, 4503599627370497.5, 1e16, 1e20, 1e30,
                                                                   -0.0, 0.0, 1.7976931348623157e308, 5e-324])
    text = rng.choice([str(int(value)) if abs(value) < 2 ** 63 else repr(float(value)), repr(float(value)),
                       f' {int(value)}', f'{int(value)} ', '1e3', '1.5e3', '0', '0.0', '-0', '.5', '5.'])
    return {'hex': text.encode().hex()}


def decimals_value(rng):
    return rng.choice([0, 0, 0, 1, 2, 2, 3, 5, 10, 15, -1, -3, 1.7, True, None, {'hex': '32'}, {'hex': '616263'},
                       {'hex': '2d34'}])


def pieces(rng, items, most):
    return ''.join(rng.choice(items) for _ in range(rng.randrange(0, most))).encode()


def uuid(rng):
    groups = [8, 4, 4, 4, 12]
    if rng.random() < .6:
        alphabet = '0123456789abcdef'
        parts = [''.join(rng.choice(alphabet) for _ in range(n)) for n in groups]
        if rng.random() < .5:
            parts[2] = '4' + parts[2][1:]
            parts[3] = rng.choice('89ab') + parts[3][1:]
        text = '-'.join(parts)
        mutation = rng.random()
        if mutation < .15:
            at = rng.randrange(len(text))
            text = text[:at] + rng.choice(UUID) + text[at + 1:]
        elif mutation < .25:
            text += rng.choice(['\n', '\n\n', ' ', 'a', '-'])
        elif mutation < .3:
            text = text.upper()
        return text.encode()
    return pieces(rng, UUID, 40)


def path(rng, nul=True):
    words = PATH if nul else [w for w in PATH if w != '\0']
    text = pieces(rng, words, 7)
    if rng.random() < .15:
        text = rng.choice(WRAPPERS).encode() + b'://' + text
    return text


def hx(text):
    return {'hex': text.encode().hex()}


def tarr(pairs):
    return {'array': [[hx(k), v] for k, v in pairs]}


POST_FIELDS = ['ID', 'post_parent', 'menu_order', 'post_content', 'post_title', 'post_excerpt', 'post_password',
               'post_status', 'post_name', 'post_date', 'post_author', 'comment_status', 'guid', 'post_type',
               'post_mime_type', 'ancestors', 'filter', 'custom_field', 'to_ping', 'post_modified_gmt']
POST_CONTEXTS = ['raw', 'edit', 'db', 'display', 'attribute', 'js', 'EDIT', 'other', '', 'display']
POST_TEXT = ['Hello World', '<b>Bold & "quoted"</b>', "It's a 'test' <script>alert(1)</script>", 'plain-slug',
             'line1\r\nline2', '', 'caf\u00e9 & cr\u00e8me', '0', '&amp; already &lt;escaped&gt;', 'a\\b\'c', '\u4e2d\u6587']
POST_NUMBERS = [-5, 0, 1, 42, 9100001, hx('17'), hx('-3'), hx('abc'), hx('12abc'), hx(' 7'), None, True, 3.0]


def post_trace(rng, field):
    nop = field.replace('post_', '')
    names = ['edit_' + field, nop + '_edit_pre', 'edit_post_' + field, 'pre_' + field, nop + '_save_pre',
             'pre_post_' + field, field + '_pre', field, 'post_' + field, 'format_to_edit', 'esc_textarea',
             'attribute_escape', 'js_escape']
    if rng.random() < .5:
        return []
    return [n.encode().hex() for n in rng.sample(names, rng.randint(1, 4))]


def post_field_value(rng, field):
    if field in ('ID', 'post_parent', 'menu_order', 'post_author'):
        return rng.choice(POST_NUMBERS)
    if field == 'ancestors':
        return rng.choice([
            tarr([]), {'array': [[0, 3], [1, hx('7')], [2, -4]]}, {'array': [[0, hx('abc')], [5, 2.9]]},
            5, hx('12'), None, hx('x')])
    return hx(rng.choice(POST_TEXT))


def post_row(rng, pid, **over):
    row = [('ID', pid if rng.random() < .8 else hx(str(pid))),
           ('post_author', hx(str(rng.choice([0, 1, 2])))),
           ('post_title', hx(rng.choice(POST_TEXT))),
           ('post_content', hx(rng.choice(POST_TEXT))),
           ('post_status', hx(rng.choice(['publish', 'draft', 'private', 'trash', 'inherit', 'auto-draft', 'pending', 'future']))),
           ('post_name', hx(rng.choice(['a-post', 'x', 'caf-latte']))),
           ('post_parent', rng.choice([0, hx('0')])),
           ('post_type', hx(rng.choice(['post', 'page', 'attachment', 'revision']))),
           ('post_mime_type', hx(rng.choice(['', 'image/jpeg', 'application/pdf']))),
           ('menu_order', rng.choice([0, 3, hx('2')]))]
    row = [(k, over[k]) if k in over else (k, v) for k, v in row]
    row += [(k, v) for k, v in over.items() if k not in dict(row)]
    return tarr(row)


def post_set(rng):
    """Primed posts (ID 9100001..) and the IDs a reader may point at."""
    posts = []
    ids = list(range(9100001, 9100001 + rng.randint(1, 4)))
    for pid in ids:
        kind = rng.choice(['plain', 'att_orphan', 'att_child', 'att_self', 'att_missing_parent', 'att_status'])
        over = {}
        if kind != 'plain':
            over['post_type'] = hx('attachment')
            over['post_status'] = hx('inherit')
        if kind == 'att_child' and pid > ids[0]:
            # Parents always have a lower ID: a parent cycle recurses forever in PHP too.
            over['post_parent'] = rng.choice([i for i in ids if i < pid])
        elif kind == 'att_self':
            over['post_parent'] = pid
        elif kind == 'att_missing_parent':
            over['post_parent'] = 9200001
        elif kind == 'att_status':
            over['post_status'] = hx(rng.choice(['private', 'trash', 'draft', 'auto-draft', 'publish']))
        posts.append({'id': pid, 'row': post_row(rng, pid, **over),
                      'trash_status': rng.choice([None, 'draft'.encode().hex(), '', 'private'.encode().hex()])})
    return posts, ids


def post_object(rng, ids, mixed=True):
    """A post object argument: class, filter and ID vary."""
    cls = rng.choice(['WP_Post', 'stdClass']) if mixed else 'WP_Post'
    props = [('post_status', hx(rng.choice(['publish', 'draft', 'inherit']))),
             ('post_type', hx(rng.choice(['post', 'page', 'attachment']))),
             ('post_mime_type', hx('image/png')),
             ('post_parent', rng.choice([0, 9100001, hx('9100001'), 9200001, hx('0')]))]
    if rng.random() < .85:
        props.insert(0, ('ID', rng.choice(ids + [9300001, hx('9300001')])))
    flt = rng.choice([None, 'raw', 'display', 'sample', 'edit', ''])
    if flt is not None:
        props.append(('filter', hx(flt)))
    return {'obj': {'class': cls, 'props': tarr(props)}}


def post_arg(rng, ids):
    pick = rng.random()
    if pick < .45:
        return rng.choice(ids)
    if pick < .55:
        return rng.choice([9200001, 9100001 + 90, 0, -1])
    if pick < .65:
        return hx(rng.choice([str(rng.choice(ids)), ' ' + str(ids[0]), str(ids[0]) + ' ', '1e3', 'abc', '', '0', '9200002', '0x1A']))
    if pick < .75:
        return rng.choice([None, False, True, tarr([]), {'array': [[0, 1]]}, 9100001.5])
    return post_object(rng, ids)


def post_read_item(rng, function):
    posts, ids = post_set(rng)
    item = {'posts': posts, 'arg': post_arg(rng, ids),
            'global': post_object(rng, ids) if rng.random() < .3 else None}
    if function == 'get_post_field':
        field = rng.choice(['post_title', 'post_content', 'post_status', 'ID', 'post_parent', 'post_type', 'menu_order',
                            'post_name', 'missing_field', 'filter', 'post_mime_type'])
        item['field'] = field.encode().hex()
        item['context'] = rng.choice(POST_CONTEXTS).encode().hex()
        item['rich'] = rng.random() < .5
        item['trace'] = post_trace(rng, field)
    elif function == 'get_post_status' and rng.random() < .3:
        item['trace'] = [b'get_post_status'.hex()]
    return item


ATT_FILES = ['2026/11/pic.jpg', '/abs/path/pic.png', 'C:\\x\\y.gif', 'doc.pdf', 'file.JPG', 'noext', '', '0', 'a.php',
             'clip.mp3', 'movie.MP4', 'data.import', 'sub/dir/x.webp', 'x.y.z.HEIC', 'trailing.jpg\n', '1:\\w.png', 'a.htm', 'z.js']
ATT_MIMES = ['image/jpeg', 'application/pdf', 'import', '', 'audio/mpeg', 'video/mp4', 'image/png', 'text/plain']


def attachment_set(rng, with_metadata=False):
    posts = []
    ids = list(range(9100001, 9100001 + rng.randint(1, 3)))
    for pid in ids:
        meta = []
        if rng.random() < .85:
            meta.append([b'_wp_attached_file'.hex(), hx(rng.choice(ATT_FILES))])
        if with_metadata or rng.random() < .3:
            val = rng.choice([
                tarr([('width', 100), ('height', 50), ('file', hx('2026/11/pic.jpg')),
                      ('sizes', tarr([('thumbnail', tarr([('file', hx('pic-150x150.jpg'))]))]))]),
                tarr([('width', 1), ('sizes', hx('notarray'))]),
                tarr([]), hx('plain'), hx(''), tarr([('original_image', hx('orig.jpg'))])])
            meta.append([b'_wp_attachment_metadata'.hex(), val])
        row = post_row(rng, pid, post_type=hx('attachment'), post_status=hx('inherit'),
                       post_mime_type=hx(rng.choice(ATT_MIMES)),
                       post_excerpt=hx(rng.choice(POST_TEXT)))
        posts.append({'id': pid, 'row': row, 'trash_status': None, 'meta': meta})
    return posts, ids


def attachment_upload(rng):
    return tarr([('basedir', hx(rng.choice(['/srv/uploads', '/var/www/wp-content/uploads', '']))),
                 ('error', rng.choice([False, False, False, hx('cannot create')]))])


META_KEYS = ['enclosure', 'color', 'size', '5', '_private', 'Enclosure', 'a b']
ENCLOSURES = ['http://x.test/a.mp3\n123\naudio/mpeg', '  http://x.test/b.mp4  \n9', '', 'only-url', '\nleading-newline',
              'tab\t', 'u\r\nrest']


def meta_all_set(rng):
    posts = []
    ids = list(range(9100001, 9100001 + rng.randint(1, 3)))
    for pid in ids:
        meta = []
        for key in rng.sample(META_KEYS, rng.randint(0, 4)):
            pool = ENCLOSURES if key == 'enclosure' else ['red', '', '10', 'a\nb', 'x']
            meta.append([key.encode().hex(), [hx(rng.choice(pool)) for _ in range(rng.randint(1, 3))]])
        posts.append({'id': pid, 'row': post_row(rng, pid, pinged=hx(rng.choice(PINGED))), 'trash_status': None,
                      'meta_all': meta})
    return posts, ids


PINGED = ['', 'http://a.test/', '  http://a.test/ \n http://b.test/\r\n', 'a\tb  c', '\x0chttp://f.test/\x0c', ' ', 'x\ny\n\nz',
          '0', 'http://a.test/\x0bhttp://b.test/']


TO_PING = ['', 'http://a.test/x', ' http://a.test/  https://B.test/?q=1&b=2\n', 'ftp://nope.test javascript:alert(1)',
           'HTTP://UP.test/a b', 'http://', 'https://x.test/<script>', 'a\thttp://t.test/\r\nhttps://u.test/', 'http://a.test/\x0bx']


def page_set(rng):
    """Pages whose parents point anywhere (loops are fine: get_post_ancestors breaks them)."""
    ids = list(range(9100001, 9100001 + rng.randint(2, 5)))
    posts = []
    for pid in ids:
        parent = rng.choice([0, 0, rng.choice(ids), hx(str(rng.choice(ids))), 9200001])
        posts.append({'id': pid, 'row': post_row(rng, pid, post_type=hx('page'), post_status=hx('publish'),
                                                 post_parent=parent,
                                                 post_name=hx(rng.choice(['about', 'team', '', '0', 'x-y', 'caf\u00e9'])),
                                                 to_ping=hx(rng.choice(TO_PING))),
                      'trash_status': None})
    return posts, ids


URL_FILES = ['2026/11/pic.jpg', '/srv/uploads/2026/11/abs.png', '/var/www/wp-content/uploads/2024/01/in.jpg', 'old/wp-content/uploads/2019/05/p.png',
             'wp-content/uploads/z.gif', 'a/wp-content/uploads//b/c.webp', 'doc.pdf', '', '0', 'x/y/Ünï cödé.jpg', '/srv/uploadsX/near.jpg',
             '/srv/uploads/2026/11/dup/srv/uploads/x.jpg', 'noext']
GUIDS = ['http://guid.test/a.jpg', '', '0', 'http://guid.test/wp-content/uploads/g.png']


def url_upload(rng):
    return tarr([('basedir', hx(rng.choice(['/srv/uploads', '/var/www/wp-content/uploads', '']))),
                 ('baseurl', hx(rng.choice(['http://site.test/wp-content/uploads', 'https://cdn.test/up/', '']))),
                 ('error', rng.choice([False, False, False, hx('cannot create')]))])


def url_set(rng):
    posts = []
    ids = list(range(9100001, 9100001 + rng.randint(1, 3)))
    for pid in ids:
        meta = []
        if rng.random() < .9:
            meta.append([b'_wp_attached_file'.hex(), hx(rng.choice(URL_FILES))])
        if rng.random() < .6:
            meta.append([b'_wp_attachment_metadata'.hex(), rng.choice([
                tarr([('width', 10), ('original_image', hx('orig-big.jpg'))]),
                tarr([('width', 10), ('original_image', hx(''))]),
                tarr([('width', 10)]), tarr([('original_image', hx('sub/o.png'))]), tarr([])])])
        row = post_row(rng, pid, post_type=hx(rng.choice(['attachment', 'attachment', 'attachment', 'post'])),
                       post_status=hx('inherit'), post_mime_type=hx(rng.choice(['image/jpeg', 'image/png', 'application/pdf', 'import', ''])),
                       guid=hx(rng.choice(GUIDS)))
        posts.append({'id': pid, 'row': row, 'trash_status': None, 'meta': meta})
    return posts, ids


def _pt_value(value):
    """A PHP value in the golden transport: strings as hex, arrays as pair lists."""
    if isinstance(value, str):
        return {'hex': value.encode().hex()}
    if isinstance(value, dict):
        return {'array': [[k if isinstance(k, int) else {'hex': k.encode().hex()}, _pt_value(v)] for k, v in value.items()]}
    if isinstance(value, list):
        return {'array': [[i, _pt_value(v)] for i, v in enumerate(value)]}
    return value


PT_STRUCTURES = ['', '', '/%postname%/', '/%year%/%monthnum%/%postname%/', '/index.php/%postname%/', '/blog/%postname%',
                 'nope', '/%category%/%postname%/', '0']
PT_NAMES = ['book', 'movie', 'event', 'a' * 20, 'a' * 21, '', '0', 'My Type!', 'x-y_z', 'UPPER', 'page', 'post', 'revision']
PT_ARGS = [
    ('public', [True, False, 0, 1, '1', '0', None]),
    ('publicly_queryable', [True, False, None, '0']),
    ('show_ui', [True, False, None, 0]),
    ('show_in_menu', [True, False, 'tools.php', None]),
    ('show_in_nav_menus', [True, False, None]),
    ('show_in_admin_bar', [True, False, None]),
    ('exclude_from_search', [True, False, None]),
    ('embeddable', [True, False, None]),
    ('hierarchical', [True, False]),
    ('label', ['Books', 'Films & TV']),
    ('labels', [{'name': 'Books', 'singular_name': 'Book'}, {'menu_name': 'Library', 'add_new': 'Add'}, {'name_admin_bar': 'Bk'}]),
    ('description', ['A type', '']),
    ('capability_type', ['post', 'page', 'book', ['story', 'stories'], ['x'], 'media']),
    ('capabilities', [{'edit_post': 'x_edit', 'read_post': 'x_read', 'delete_post': 'x_del', 'create_posts': 'make'}, {'publish_posts': 'pub'}]),
    ('map_meta_cap', [True, False, None]),
    ('supports', [False, [], ['title', 'editor'], {0: 'title', 'editor': {'notes': True}, 1: 'excerpt'}, ['author', 'revisions'],
                  ['thumbnail', 'comments']]),
    ('taxonomies', [['category'], ['category', 'post_tag', 'nonexistent'], []]),
    ('has_archive', [True, False, 'archive-slug', 1]),
    ('rewrite', [True, False, {'slug': 'x'}, {'slug': '', 'with_front': False}, {'feeds': True, 'pages': False, 'ep_mask': 5}, {'slug': '0'},
                 'string', {'slug': 'films', 'with_front': True, 'feeds': False}]),
    ('query_var', [True, False, 'qv', 'Q V!']),
    ('can_export', [True, False]),
    ('delete_with_user', [True, False, None]),
    ('show_in_rest', [True, False]),
    ('rest_base', ['books', False]),
    ('rest_namespace', ['my/v1', False]),
    ('menu_position', [5, 30, None]),
    ('menu_icon', ['dashicons-book', None]),
    ('register_meta_box_cb', ['my_meta_cb', None, False]),
    ('_builtin', [True, False]),
    ('_edit_link', ['x.php?p=%d', '']),
    ('template', [[['core/paragraph']], []]),
    ('template_lock', ['all', False]),
    ('permalink_epmask', [3, 1]),
    ('foo', ['bar', 1]),
    ('name', ['override']),
]


def _pt_args(rng):
    if rng.random() < .08:
        return {'hex': rng.choice(['public=1&label=Str', 'hierarchical=1&rewrite=0', '']).encode().hex()}
    args = {}
    for key, options in rng.sample(PT_ARGS, rng.choice([0, 1, 2, 3, 4, 6])):
        args[key] = rng.choice(options)
    return _pt_value(args)


TAXBASE = ['/index.php/', 'index.php/', '/', '//', 'topics', 'a/b', '0', '', '/index.php', 'x/index.php/', ' ', 'caf\u00e9', '%tag%', '\n/']


def rewrite_program(rng):
    """A run of rewrite registrations (endpoints, feeds, rules, tags, permastructs)."""
    steps = []
    for _ in range(rng.randint(1, 7)):
        kind = rng.choice(['endpoint', 'endpoint', 'feed', 'external', 'rule', 'rule', 'tag', 'tag', 'remove_tag', 'permastruct', 'permastruct', 'remove_permastruct'])
        h = lambda text: text.encode().hex()
        if kind == 'endpoint':
            steps.append({'op': kind, 'name': h(rng.choice(['ep', 'json', 'amp', 'ep'])), 'places': rng.choice([1, 4, 64, 0, 4095]),
                          'query_var': rng.choice([True, None, False, h('qv'), h('')])})
        elif kind == 'feed':
            steps.append({'op': kind, 'name': h(rng.choice(['podcast', 'rss2', 'json', 'feed'])), 'callback': h(rng.choice(['do_feed_cb', 'other_cb']))})
        elif kind == 'external':
            steps.append({'op': kind, 'regex': h(rng.choice(['^x/?$', '^y$'])), 'query': h(rng.choice(['wp-admin/x.php', 'foo.php?a=1']))})
        elif kind == 'rule':
            query = rng.choice([h('index.php?a=1'), h('index.php'), h('index.php?x=$matches[1]'), h('other.php?b=2'), h('wp-x.php'), _pt_value({'a': 1, 'b': 'x y'}), _pt_value({})])
            steps.append({'op': kind, 'regex': h(rng.choice(['^a/?$', '^b/([0-9]+)/?$', '^a/?$'])), 'query': query, 'after': h(rng.choice(['bottom', 'top', 'nope', '']))})
        elif kind == 'tag':
            steps.append({'op': kind, 'tag': h(rng.choice(['%custom%', '%custom%', '%a%', '%ab%', 'nopct', '%', '%x%y%', '%year%', '%postname%'])),
                          'regex': h(rng.choice(['([0-9]+)', '(.+?)'])), 'query': h(rng.choice(['', 'c=', 'name=']))})
        elif kind == 'remove_tag':
            steps.append({'op': kind, 'tag': h(rng.choice(['%custom%', '%year%', '%nope%', '%author%']))})
        elif kind == 'permastruct':
            args = rng.choice([_pt_value({}), _pt_value({'with_front': False}), _pt_value({'ep_mask': 5, 'paged': False, 'feed': False, 'walk_dirs': False, 'extra': 1}),
                               False, True, None, 0, _pt_value({'forcomments': True, 'endpoints': False})])
            steps.append({'op': kind, 'name': h(rng.choice(['book', 'movie', 'book'])), 'struct': h(rng.choice(['book/%book%', 'm/%movie%', '%x%'])), 'args': args})
        else:
            steps.append({'op': kind, 'name': h(rng.choice(['book', 'movie', 'nope']))})
    return {'structure': rng.choice(PT_STRUCTURES).encode().hex(), 'steps': steps}


PREPARE_QUERIES = [
    'SELECT * FROM t WHERE a = %s', 'SELECT * FROM t WHERE a = %d AND b = %s', 'UPDATE t SET a = %s, b = %d, c = %f WHERE id = %d',
    "SELECT * FROM t WHERE a = '%s'", 'SELECT * FROM t WHERE a = "%s" AND b = "%s"', 'SELECT %% FROM t WHERE a LIKE %s', 'SELECT 100%',
    'SELECT * FROM %i WHERE %i = %s', 'SELECT * FROM %1$i WHERE a = %2$s AND b = %2$s', 'SELECT %1$s, %2$s, %1$s',
    'SELECT %1$s %1$i', 'SELECT %5s|%-5s|%05d|%+d', 'SELECT %.2f|%10.3F|%f', "SELECT %'x8s|%'#6d", 'SELECT %x %y %', 'SELECT %s%s%s',
    'no placeholders here', '', 'SELECT %%s %%d', 'SELECT %%%s', 'SELECT %d%%', 'SELECT %3$s %1$s', 'SELECT %5.1s', 'SELECT %s AND %s AND %s AND %s',
    "WHERE a LIKE '%%%s%%'", 'WHERE a = %1$s', 'SELECT %2$d', 'SELECT %i', 'SELECT %-8d|%08.3f|%+.1f',
]
PREPARE_VALUES = [1, 0, -5, 42, 1.5, -2.25, 100.0, 0.1, 3.14159265358979, 1000.0, "O'Reilly", '50%', 'abc', '12abc', '', '0', ' 7', '1e3', 'a\nb', 'caf\u00e9',
                  None, True, False, 'tab\there', 'back\\slash', 'quote"d', 'a`b', '%s', 'x' * 12]


def prepare_program(rng):
    query = rng.choice(PREPARE_QUERIES)
    count = rng.choice([0, 1, 1, 2, 2, 3, 3, 4, 5])
    args = []
    for _ in range(count):
        value = rng.choice(PREPARE_VALUES)
        if rng.random() < .04:
            value = [1, 2]
        args.append(_pt_value(value) if isinstance(value, str) else (_pt_value(value) if isinstance(value, list) else value))
    return {'query': None if rng.random() < .03 else query.encode().hex(), 'args': args, 'as_array': count == 1 and rng.random() < .3 or (count > 1 and rng.random() < .3)}


def post_type_program(rng, function):
    structure = rng.choice(PT_STRUCTURES)
    if function == 'create_initial_post_types':
        return {'structure': structure.encode().hex(), 'attachment_pages': rng.choice([True, False])}
    name = rng.choice(PT_NAMES)
    steps = []
    if rng.random() < .3:
        steps.append({'op': 'register', 'name': rng.choice(['pre_a', 'pre_b']).encode().hex(), 'args': _pt_args(rng)})
    steps.append({'op': 'register', 'name': name.encode().hex(), 'args': _pt_args(rng)})
    if function == 'unregister_post_type':
        steps.append({'op': 'unregister', 'name': rng.choice([name, name, 'pre_a', 'nonexistent', 'post']).encode().hex()})
        if rng.random() < .2:
            steps.append({'op': 'register', 'name': name.encode().hex(), 'args': _pt_args(rng)})
    args_filter = dyn_filter = None
    if function == 'register_post_type' and rng.random() < .25:
        extra = _pt_value(rng.choice([{'description': 'Filtered'}, {'public': True, 'rewrite': {'slug': 'filtered'}}, {'supports': ['title']}]))
        if rng.random() < .5:
            args_filter = extra
        else:
            dyn_filter = extra
            steps = steps[-1:]
    return {'structure': structure.encode().hex(), 'steps': steps, 'args_filter': args_filter, 'dyn_filter': dyn_filter}


def _wpdb_hex(s):
    return s.encode('utf-8').hex() if isinstance(s, str) else s.hex()


def wpdb_api_program(rng, function):
    if function == 'wpdb::get_table_from_query':
        queries = [
            b"SELECT * FROM wp_posts WHERE ID = 1",
            b"  SELECT post_title FROM `wp_posts` WHERE post_status = 'publish';",
            b"(SELECT * FROM wp_posts) UNION (SELECT * FROM wp_postmeta)",
            b"SET STATEMENT max_statement_time=10 FOR SELECT * FROM wp_options",
            b"SELECT COUNT(DISTINCT id) FROM wp_comments WHERE comment_approved = '1'",
            b"SELECT * FROM (SELECT ID FROM wp_users) AS sub",
            b"INSERT INTO wp_posts (post_title) VALUES ('hi')",
            b"INSERT LOW_PRIORITY IGNORE INTO `wp_postmeta` VALUES (1, 2, 'k', 'v')",
            b"INSERT DELAYED wp_options SET option_name = 'a'",
            b"INSERT HIGH_PRIORITY INTO `db`.`wp_terms` (name) VALUES ('x')",
            b"REPLACE INTO `wp_options` VALUES (1, 'a', 'b', 'yes')",
            b"REPLACE DELAYED wp_links SET link_name = 'x'",
            b"UPDATE wp_posts SET post_title = 'x' WHERE ID = 1",
            b"UPDATE LOW_PRIORITY IGNORE `wp_usermeta` SET meta_value = '1'",
            b"DELETE FROM wp_posts WHERE ID = 1",
            b"DELETE LOW_PRIORITY QUICK IGNORE FROM `wp_comments` WHERE comment_ID = 5",
            b"DELETE t1 FROM wp_posts AS t1 WHERE t1.ID = 1",
            b"SHOW TABLE STATUS WHERE Name = 'wp_posts'",
            b'SHOW FULL TABLES FROM `db` WHERE Name = "wp_options"',
            b"SHOW TABLES LIKE 'wp\\_123\\_%'",
            b"SHOW TABLE STATUS LIKE 'wp\\_posts'",
            b'SHOW FULL TABLES WHERE Name LIKE "wp\\_user%"',
            b"DESCRIBE wp_posts",
            b"DESC `wp_options`",
            b"EXPLAIN SELECT * FROM wp_users",
            b"EXPLAIN EXTENDED SELECT * FROM `wp_terms`",
            b"EXPLAIN wp_postmeta",
            b"HANDLER wp_posts OPEN",
            b"LOCK TABLES `wp_options` WRITE",
            b"UNLOCK TABLE wp_options",
            b"RENAME TABLE wp_old TO wp_new",
            b"OPTIMIZE TABLE `wp_posts`",
            b"ANALYZE LOCAL TABLE wp_comments",
            b"REPAIR TABLE wp_links",
            b"CHECK TABLE wp_users",
            b"CHECKSUM TABLE wp_options",
            b"TRUNCATE TABLE `wp_postmeta`",
            b"TRUNCATE wp_termmeta",
            b"CREATE TABLE IF NOT EXISTS `wp_custom` (id INT)",
            b"CREATE TEMPORARY TABLE wp_tmp (a INT)",
            b"ALTER IGNORE TABLE wp_posts ADD COLUMN x INT",
            b"DROP TABLE IF EXISTS `wp_old`",
            b"CREATE UNIQUE INDEX idx_a ON wp_posts (post_name)",
            b"DROP INDEX idx_a ON `wp_posts`",
            b"LOAD DATA LOCAL INFILE '/tmp/x' INTO TABLE wp_posts",
            b"GRANT SELECT ON TABLE wp_posts TO 'u'",
            b"REVOKE ALL ON TABLE `wp_users` FROM 'u'",
            b"SHOW COLUMNS FROM `wp_posts`",
            b"SHOW INDEX FROM wp_options",
            b"SHOW CREATE TABLE wp_users",
            b"SELECT 1 + 1",
            b"SET NAMES utf8mb4",
            b"BEGIN",
            b"COMMIT",
            b"",
            b"   ;;;---###",
            b"SELECT * FROM `wp_\xc3\xa9posts`;--",
            b"SHOW TABLES WHERE Name = 'wp_\xc3\xb6_tbl'",
            b"SHOW TABLES LIKE 'wp\\_caf\xc3\xa9\\_%'",
            b"UPDATE wp_posts SET post_content = 'func(a, b)' WHERE ID = 1",
            b"SELECT COALESCE(a, b, c) FROM `my$db`.`wp_123-tbl`#",
        ]
        if rng.random() < 0.7:
            q = rng.choice(queries)
            if rng.random() < 0.3:
                q = rng.choice([b"  ", b"\n\t(", b""]) + q + rng.choice([b";", b";--", b"#", b"/", b""])
        else:
            kw = rng.choice([b"SELECT a FROM", b"INSERT INTO", b"UPDATE", b"DELETE FROM",
                             b"DESCRIBE", b"DROP TABLE", b"SHOW COLUMNS FROM", b"CREATE TABLE",
                             b"ALTER TABLE", b"TRUNCATE", b"SET", b"CALL"])
            tbl = rng.choice([b"wp_posts", b"`wp_options`", b"db.wp_users", b"`my_db`.`t1`",
                              b"wp_\xc3\xa9", b"123", b""])
            q = kw + b" " + tbl + rng.choice([b"", b" WHERE id=1", b";", b" (x INT)"])
        return {'query': q.hex()}

    if function == 'wpdb::get_charset_collate':
        cs = rng.choice([None, '', '0', 'utf8', 'utf8mb4', 'latin1', 'ascii'])
        co = rng.choice([None, '', '0', 'utf8mb4_unicode_ci', 'utf8mb4_unicode_520_ci', 'latin1_swedish_ci'])
        return {
            'charset': None if cs is None else _wpdb_hex(cs),
            'collate': None if co is None else _wpdb_hex(co),
        }

    if function == 'wpdb::init_charset':
        return {
            'connected': rng.choice([True, False]),
            'server_info': _wpdb_hex(rng.choice([
                '4.0.27', '5.0.6', '5.5.0', '5.6.0', '8.0.35', '5.5.5-10.4.12-MariaDB', '10.11.6-MariaDB'
            ])),
            'db_charset': _wpdb_hex('utf8mb4'),
            'db_collate': _wpdb_hex(''),
        }

    if function == 'wpdb::get_blog_prefix':
        bp = rng.choice([None, '', 'wp_', 'site1_', 'custom_prefix_'])
        return {
            'base_prefix': None if bp is None else _wpdb_hex(bp),
            'blogid': rng.choice([0, 1, 2, 5, 42]),
            'arg_blog_id': rng.choice([None, 0, 1, 2, 7]),
        }

    if function == 'wpdb::tables':
        bp = rng.choice([None, '', 'wp_', 'wp2_', 'my_'])
        return {
            'base_prefix': None if bp is None else _wpdb_hex(bp),
            'blogid': rng.choice([0, 1, 3]),
            'scope': rng.choice(['all', 'blog', 'global', 'ms_global', 'old', 'unknown', '']),
            'use_prefix': rng.choice([True, False]),
            'arg_blog_id': rng.choice([0, 1, 2, 9]),
            'extra_tables': rng.choice([[], ['custom_tbl']]),
        }

    if function == 'wpdb::set_prefix':
        bp = rng.choice([None, '', 'wp_', 'old_'])
        new_p = rng.choice(['wp_', 'wp2_', 'Test_01_', '', 'bad-prefix', 'bad.prefix',
                            'bad prefix', 'wp$1_', '123_', 'a', 'has;semi'])
        return {
            'base_prefix': None if bp is None else _wpdb_hex(bp),
            'prefix': _wpdb_hex(rng.choice(['', 'prev_'])),
            'blogid': rng.choice([0, 1, 2]),
            'new_prefix': _wpdb_hex(new_p),
            'set_table_names': rng.choice([True, False]),
        }

    if function == 'wpdb::set_blog_id':
        return {
            'base_prefix': _wpdb_hex(rng.choice(['wp_', 'site_', ''])),
            'blogid': rng.choice([0, 1, 2, 10]),
            'siteid': rng.choice([0, 1, 3]),
            'new_blog_id': rng.choice([0, 1, 2, 5, 99]),
            'network_id': rng.choice([0, 1, 4]),
        }

    if function in ('wpdb::_escape', 'wpdb::escape'):
        def rand_val(depth=0):
            if depth < 2 and rng.random() < 0.35:
                kind = rng.choice(['list', 'assoc'])
                if kind == 'list':
                    return [rand_val(depth + 1) for _ in range(rng.randint(0, 3))]
                return {'__assoc': [
                    [rng.choice([0, 1, {'__hex': _wpdb_hex(rng.choice(['a', "o'b", 'k%1', 'nested']))}]),
                     rand_val(depth + 1)]
                    for _ in range(rng.randint(0, 3))
                ]}
            samples = [
                b"hello", b"it's \"quoted\"", b"back\\slash", b"100% legit %s %d",
                b"line1\nline2\r\nend", b"nul\x00byte", b"sub\x1abyte", b"",
                b"caf\xc3\xa9 'test'",
            ]
            c = rng.choice(['str', 'str', 'str', 'int', 'float', 'bool'])
            if c == 'str':
                return {'__hex': rng.choice(samples).hex()}
            if c == 'int':
                return rng.choice([0, 1, -42, 1337])
            if c == 'float':
                return rng.choice([1.5, -2.25, 0.75])
            return rng.choice([True, False])
        return {
            'connected': True if function == 'wpdb::escape' else rng.choice([True, True, False]),
            'data': rand_val(),
        }

    if function == 'wpdb::escape_by_ref':
        samples = [
            {'__hex': b"plain".hex()},
            {'__hex': b"O'Reilly \"books\" \\ path".hex()},
            {'__hex': b"50% off %s\nnext\r\x00\x1a".hex()},
            {'__hex': b"".hex()},
            0, 42, -7, 1.5, -3.25, 0.125, True, False, None,
            [1, 2],
        ]
        return {
            'connected': rng.choice([True, True, False]),
            'data': rng.choice(samples),
        }

    if function == 'wpdb::show_errors':
        return {
            'show_errors': rng.choice([True, False]),
            'steps': [rng.choice([None, True, False]) for _ in range(rng.randint(1, 4))],
        }

    if function == 'wpdb::hide_errors':
        return {
            'show_errors': rng.choice([True, False]),
            'steps': [rng.choice(['hide', 'show']) for _ in range(rng.randint(1, 4))],
        }

    if function == 'wpdb::suppress_errors':
        return {
            'suppress_errors': rng.choice([True, False]),
            'steps': [rng.choice([None, True, False]) for _ in range(rng.randint(1, 4))],
        }

    if function == 'wpdb::flush':
        return {
            'rows_affected': rng.choice([0, 1, 5, 100]),
            'num_rows': rng.choice([0, 2, 10]),
            'last_error': _wpdb_hex(rng.choice(['', 'Table does not exist', 'Syntax error'])),
            'num_queries': rng.choice([0, 3, 17]),
            'insert_id': rng.choice([0, 42, 999]),
        }

    if function == 'wpdb::print_error':
        return {
            'show_errors': rng.choice([True, False]),
            'suppress_errors': rng.choice([True, False]),
            'last_query': _wpdb_hex(rng.choice([
                '', 'SELECT * FROM wp_posts WHERE ID = 1',
                "SELECT 'a' < 'b' & \"c\" > 'd'",
                'INSERT INTO `wp_options` VALUES ("x", "<script>")',
            ])),
            'error': _wpdb_hex(rng.choice([
                "Table 'wp.missing' doesn't exist",
                'You have an error in your SQL syntax near "<tag>" & \'q\'',
                'Duplicate entry "1" for key PRIMARY',
                'Simple error',
            ])),
        }

    if function == 'wpdb::bail':
        return {
            'show_errors': rng.choice([True, False]),
            'message': _wpdb_hex(rng.choice([
                'Error establishing a database connection',
                '<h1>Database error</h1>',
                'Connection refused',
                '',
            ])),
            'code': rng.choice(['500', 'db_connect_fail', 'db_select_fail', 'custom_err']),
        }

    if function == 'wpdb::placeholder_escape':
        return {'calls': rng.choice([1, 2, 3, 5])}

    if function == 'wpdb::remove_placeholder_escape':
        parts = [b'SELECT * FROM wp_posts WHERE post_title LIKE ', b'<PH>', b'foo', b'bar',
                 b'<PH><PH>', b'%', b'100<PH>', b' AND x = ', b"''", b'']
        q = b''.join(rng.choice(parts) for _ in range(rng.randint(1, 6)))
        return {'query': q.hex()}

    if function == 'wpdb::process_field_formats':
        field_pool = ['ID', 'post_title', 'post_author', 'meta_value', 'price', 'flag', 'extra']
        chosen_fields = rng.sample(field_pool, rng.randint(0, 5))
        data_entries = []
        for f in chosen_fields:
            v = rng.choice([{'__hex': b'hello'.hex()}, 42, 1.5, None, True, {'__hex': b''.hex()}])
            data_entries.append([{'__hex': _wpdb_hex(f)}, v])
        ft_choices = [
            {},
            {'ID': _wpdb_hex('%d'), 'post_author': _wpdb_hex('%d'), 'price': _wpdb_hex('%f')},
            {'post_title': _wpdb_hex('%s'), 'flag': _wpdb_hex('%d')},
        ]
        fmt_choices = [
            None,
            {'__hex': b''.hex()},
            {'__hex': b'0'.hex()},
            {'__hex': b'%d'.hex()},
            {'__hex': b'%f'.hex()},
            {'__hex': b'%s'.hex()},
            [],
            [{'__hex': b'%d'.hex()}],
            [{'__hex': b'%s'.hex()}, {'__hex': b'%d'.hex()}],
            [{'__hex': b'%d'.hex()}, {'__hex': b'%f'.hex()}, {'__hex': b'%s'.hex()}],
            [{'__hex': b'%d'.hex()}, {'__hex': b''.hex()}, {'__hex': b'%f'.hex()}],
            [{'__hex': b''.hex()}],
        ]
        return {
            'field_types': rng.choice(ft_choices),
            'data': {'__assoc': data_entries},
            'format': rng.choice(fmt_choices),
        }

    if function in ('wpdb::has_cap', 'wpdb::supports_collation', 'wpdb::db_version', 'wpdb::check_database_version'):
        versions = [
            '3.23.58', '4.0.27', '4.1.0', '4.1.22-standard', '5.0.6', '5.0.7',
            '5.5.0', '5.5.5-10.4.12-MariaDB', '5.5.62-0ubuntu0.14.04.1',
            '5.6.0', '5.7.44-log', '8.0.35', '8.4.0-MySQL', '10.11.6-MariaDB-1:10.11.6+maria~ubu2204',
            '11.2.2-MariaDB',
        ]
        item = {'server_info': _wpdb_hex(rng.choice(versions))}
        if function == 'wpdb::has_cap':
            item['cap'] = _wpdb_hex(rng.choice([
                'collation', 'COLLATION', 'group_concat', 'subqueries',
                'set_charset', 'utf8mb4', 'UTF8MB4', 'utf8mb4_520',
                'identifier_placeholders', 'unknown_cap', '',
            ]))
        elif function == 'wpdb::check_database_version':
            item['required'] = _wpdb_hex(rng.choice([
                '5.0', '5.5.5', '5.6', '5.7', '8.0', '8.0.35', '8.4', '9.0', '12.0',
            ]))
        return item

    if function == 'wpdb::timer_start':
        return {'initial': rng.choice([None, 0.0, 123.5])}

    if function == 'wpdb::timer_stop':
        return {'delta': rng.choice([0, 1, 2, 5, 10, 42, 120])}

    if function == 'wpdb::log_query':
        entries = []
        for _ in range(rng.randint(1, 3)):
            entries.append({
                'query': _wpdb_hex(rng.choice([
                    'SELECT * FROM wp_posts', 'SELECT 1', 'UPDATE wp_options SET option_value = 1', '',
                ])),
                'time': rng.choice([0.125, 0.5, 1.25, 2.75]),
                'callstack': _wpdb_hex(rng.choice(['WP_Query->get_posts', 'get_option', ''])),
                'start': rng.choice([1700000000.25, 1700000100.5, 1700000200.75]),
                'data': rng.choice([
                    [],
                    {'__assoc': [[{'__hex': _wpdb_hex('src')}, {'__hex': _wpdb_hex('main')}]]},
                    {'__assoc': [[{'__hex': _wpdb_hex('n')}, 7]]},
                ]),
            })
        return {
            'filter_tag': rng.choice([None, 'audited', 'slow']),
            'entries': entries,
        }

    if function in ('wpdb::__get', 'wpdb::__set', 'wpdb::__isset', 'wpdb::__unset'):
        members = [
            'col_meta', 'table_charset', 'check_current_query', 'allow_unsafe_unquoted_parameters',
            'dbuser', 'dbpassword', 'dbname', 'dbhost', 'reconnect_retries', 'use_mysqli',
            'has_connected', 'checking_collation', 'custom_prop',
        ]
        ops = []
        for _ in range(rng.randint(2, 6)):
            name = rng.choice(members)
            if function == 'wpdb::__get':
                op = rng.choice(['get', 'get', 'set'])
            elif function == 'wpdb::__set':
                op = rng.choice(['set', 'get', 'isset'])
            elif function == 'wpdb::__isset':
                op = rng.choice(['isset', 'set', 'unset', 'isset'])
            else:
                op = rng.choice(['unset', 'isset', 'set', 'get'])
            step = {'op': op, 'name': name}
            if op == 'set':
                step['value'] = rng.choice([
                    {'__hex': _wpdb_hex('val')}, 123, True, False, None,
                ])
            ops.append(step)
        # Always read/check a final member so state mutations are observed.
        final_name = rng.choice(members)
        ops.append({'op': 'isset', 'name': final_name})
        if final_name not in ('dbuser', 'dbpassword', 'dbname', 'dbhost') or any(
            o['op'] == 'set' and o['name'] == final_name for o in ops
        ):
            ops.append({'op': 'get', 'name': final_name})
        return {'ops': ops}

    if function == 'wpdb::strip_invalid_text':
        byte_samples = [
            b"plain ascii text",
            b"short",
            b"caf\xc3\xa9 na\xc3\xafve",
            "hello \U0001F600 world \U0001F389".encode('utf-8'),
            b"bad\xffbyte\xfeinside",
            b"overlong\xc0\xafseq",
            b"surrogate\xed\xa0\x80end",
            b"trunc\xe2\x82end",
            b"3byte\xe2\x82\xacand4byte\xf0\x9f\x98\x80!",
            b"line1\nline2\xff\nline3",
            b"",
            b"a" * 50,
        ]
        fields = []
        for idx in range(rng.randint(1, 3)):
            cs = rng.choice([False, 'latin1', 'utf8', 'utf8mb3', 'utf8mb4'])
            if rng.random() < 0.15:
                val = rng.choice([42, None, True, 1.5])
            else:
                val = {'__hex': rng.choice(byte_samples).hex()}
            length = rng.choice([
                False,
                {'type': 'byte', 'length': rng.choice([0, 4, 8, 12, 100])},
                {'type': 'char', 'length': rng.choice([0, 3, 6, 10, 100])},
            ])
            f = {
                'name': f'col_{idx}',
                'value': val,
                'charset': False if cs is False else _wpdb_hex(cs),
                'length': length,
            }
            if rng.random() < 0.3:
                f['ascii'] = False
            fields.append(f)
        return {'fields': fields}

    if function == 'wpdb::get_caller':
        return {
            'via_wpdb': rng.choice([True, False]),
            'outer': rng.choice(['wprs_caller_entry_a', 'wprs_caller_entry_b']),
        }

    schema_presets = [
        {
            'wp_posts': [
                {'Field': 'ID', 'Type': 'bigint(20) unsigned', 'Collation': None},
                {'Field': 'post_title', 'Type': 'varchar(10)', 'Collation': 'utf8mb4_unicode_520_ci'},
                {'Field': 'post_content', 'Type': 'longtext', 'Collation': 'utf8mb4_unicode_520_ci'},
                {'Field': 'post_name', 'Type': 'varchar(200)', 'Collation': 'utf8mb4_unicode_520_ci'},
            ],
        },
        {
            'wp_utf8': [
                {'Field': 'id', 'Type': 'int(11)', 'Collation': None},
                {'Field': 'title', 'Type': 'char(6)', 'Collation': 'utf8_general_ci'},
                {'Field': 'body', 'Type': 'text', 'Collation': 'utf8mb3_bin'},
            ],
        },
        {
            'wp_mixed': [
                {'Field': 'a', 'Type': 'varchar(8)', 'Collation': 'utf8_general_ci'},
                {'Field': 'b', 'Type': 'tinytext', 'Collation': 'utf8mb4_general_ci'},
                {'Field': 'c', 'Type': 'mediumtext', 'Collation': 'latin1_swedish_ci'},
            ],
        },
        {
            'wp_latin1': [
                {'Field': 'id', 'Type': 'int(11)', 'Collation': None},
                {'Field': 'note', 'Type': 'varchar(8)', 'Collation': 'latin1_swedish_ci'},
            ],
        },
        {
            'wp_bin': [
                {'Field': 'id', 'Type': 'int(11)', 'Collation': None},
                {'Field': 'raw', 'Type': 'varbinary(16)', 'Collation': None},
                {'Field': 'blobcol', 'Type': 'blob', 'Collation': None},
                {'Field': 'tinyb', 'Type': 'tinyblob', 'Collation': None},
                {'Field': 'medb', 'Type': 'mediumblob', 'Collation': None},
                {'Field': 'longb', 'Type': 'longblob', 'Collation': None},
                {'Field': 'fixb', 'Type': 'binary(4)', 'Collation': None},
                {'Field': 'lbl', 'Type': 'varchar(20)', 'Collation': 'utf8mb4_general_ci'},
            ],
        },
        {
            'wp_nums': [
                {'Field': 'id', 'Type': 'bigint(20)', 'Collation': None},
                {'Field': 'dt', 'Type': 'datetime', 'Collation': None},
            ],
        },
        {
            'wp_ascii_mix': [
                {'Field': 'a', 'Type': 'varchar(12)', 'Collation': 'utf8mb4_general_ci'},
                {'Field': 'b', 'Type': 'varchar(12)', 'Collation': 'ucs2_general_ci'},
            ],
        },
        {
            'wp_safe': [
                {'Field': 'id', 'Type': 'int(11)', 'Collation': None},
                {'Field': 'k', 'Type': 'varchar(12)', 'Collation': 'utf8mb4_bin'},
                {'Field': 'v', 'Type': 'text', 'Collation': 'utf8mb4_general_ci'},
            ],
        },
    ]

    def merged_schema():
        s = {}
        for p in schema_presets:
            s.update(p)
        return s

    all_tables = ['wp_posts', 'wp_utf8', 'wp_mixed', 'wp_latin1', 'wp_bin', 'wp_nums', 'wp_ascii_mix', 'wp_safe', 'wp_missing']

    if function == 'wpdb::get_table_charset':
        return {
            'schema': merged_schema(),
            'table': rng.choice(all_tables),
            'pre_filter': rng.choice([None, None, None, {'__hex': _wpdb_hex('latin1')}, {'__hex': _wpdb_hex('utf8mb4')}, False]),
        }

    if function == 'wpdb::get_col_charset':
        tbl = rng.choice(all_tables)
        col = rng.choice(['ID', 'id', 'post_title', 'title', 'a', 'b', 'c', 'note', 'raw', 'dt', 'missing_col'])
        return {
            'schema': merged_schema(),
            'is_mysql': rng.choice([True, True, True, False]),
            'table': tbl,
            'column': col,
            'pre_filter': rng.choice([None, None, None, {'__hex': _wpdb_hex('utf8')}, False]),
        }

    if function == 'wpdb::get_col_length':
        tbl = rng.choice(all_tables)
        col = rng.choice(['ID', 'id', 'post_title', 'post_content', 'title', 'body', 'b', 'c',
                          'raw', 'blobcol', 'tinyb', 'medb', 'longb', 'fixb', 'dt', 'missing_col'])
        return {
            'schema': merged_schema(),
            'is_mysql': rng.choice([True, True, True, False]),
            'table': tbl,
            'column': col,
        }

    if function in ('wpdb::process_field_charsets', 'wpdb::process_field_lengths', 'wpdb::process_fields'):
        tbl = rng.choice(['wp_posts', 'wp_utf8', 'wp_latin1', 'wp_missing'])
        if tbl == 'wp_posts':
            cols = ['ID', 'post_title', 'post_name']
        elif tbl == 'wp_utf8':
            cols = ['id', 'title', 'body']
        elif tbl == 'wp_latin1':
            cols = ['id', 'note']
        else:
            cols = ['ID', 'title']
        vals = [
            {'__hex': b'short'.hex()},
            {'__hex': b'this string is way longer than ten chars'.hex()},
            {'__hex': "ok \U0001F600".encode('utf-8').hex()},
            {'__hex': b"bad\xffbyte".hex()},
            42,
            None,
        ]
        chosen = rng.sample(cols, rng.randint(1, len(cols)))
        data = {'__assoc': [[{'__hex': _wpdb_hex(c)}, rng.choice(vals)] for c in chosen]}
        fmt = rng.choice([None, {'__hex': b'%s'.hex()}, {'__hex': b'%d'.hex()},
                          [{'__hex': b'%d'.hex()}, {'__hex': b'%s'.hex()}]])
        return {
            'schema': merged_schema(),
            'table': tbl,
            'field_types': {'ID': _wpdb_hex('%d'), 'id': _wpdb_hex('%d')},
            'data': data,
            'format': fmt,
        }

    if function == 'wpdb::check_safe_collation':
        tbl = rng.choice(['wp_posts', 'wp_utf8', 'wp_latin1', 'wp_nums', 'wp_safe', 'wp_missing'])
        qs = [
            f"SELECT * FROM {tbl} WHERE x = 'plain'".encode('utf-8'),
            f"SELECT * FROM {tbl} WHERE x = 'caf\u00e9'".encode('utf-8'),
            f"SHOW FULL COLUMNS FROM {tbl} -- caf\u00e9".encode('utf-8'),
            f"DESCRIBE {tbl} -- caf\u00e9".encode('utf-8'),
            f"CREATE TABLE {tbl} (a VARCHAR(10)) -- caf\u00e9".encode('utf-8'),
            "SELECT 'caf\u00e9'".encode('utf-8'),
            f"UPDATE {tbl} SET a = '\U0001F600'".encode('utf-8'),
        ]
        return {'schema': merged_schema(), 'query': rng.choice(qs).hex()}

    if function == 'wpdb::strip_invalid_text_from_query':
        tbl = rng.choice(['wp_posts', 'wp_utf8', 'wp_bin', 'wp_latin1', 'wp_missing'])
        qs = [
            f"SELECT * FROM {tbl} WHERE a = 'hello'".encode('utf-8'),
            f"SELECT * FROM {tbl} WHERE a = 'hi \U0001F600'".encode('utf-8'),
            f"SELECT * FROM {tbl} WHERE a = '".encode('utf-8') + b"bad\xff\xfe'",
            f"SHOW TABLES LIKE '{tbl}' -- ".encode('utf-8') + b"\xff",
            "SELECT 'hi \U0001F600'".encode('utf-8'),
            b"SELECT 'bad\xff'",
        ]
        return {
            'schema': merged_schema(),
            'charset': _wpdb_hex(rng.choice(['utf8', 'utf8mb4', 'latin1'])),
            'query': rng.choice(qs).hex(),
        }

    if function == 'wpdb::strip_invalid_text_for_column':
        tbl = rng.choice(['wp_posts', 'wp_utf8', 'wp_latin1', 'wp_nums', 'wp_missing'])
        col = rng.choice(['ID', 'id', 'post_title', 'title', 'body', 'note', 'dt'])
        val = rng.choice([
            {'__hex': b'hello'.hex()},
            {'__hex': b'too long value for varchar'.hex()},
            {'__hex': "hi \U0001F600 there".encode('utf-8').hex()},
            {'__hex': b'bad\xffdata'.hex()},
            123,
            None,
        ])
        return {
            'schema': merged_schema(),
            'table': tbl,
            'column': col,
            'value': val,
        }

    def sql_rows_case():
        presets = [
            (
                "SELECT 'alpha' AS k, '10' AS v UNION ALL SELECT 'beta', '20' UNION ALL SELECT 'alpha', '30'",
                [
                    [['k', _wpdb_hex('alpha')], ['v', _wpdb_hex('10')]],
                    [['k', _wpdb_hex('beta')], ['v', _wpdb_hex('20')]],
                    [['k', _wpdb_hex('alpha')], ['v', _wpdb_hex('30')]],
                ],
                ['k', 'v'],
            ),
            (
                "SELECT '1' AS id, '' AS empty_s, NULL AS nil_v UNION ALL SELECT '2', '0', 'ok'",
                [
                    [['id', _wpdb_hex('1')], ['empty_s', _wpdb_hex('')], ['nil_v', None]],
                    [['id', _wpdb_hex('2')], ['empty_s', _wpdb_hex('0')], ['nil_v', _wpdb_hex('ok')]],
                ],
                ['id', 'empty_s', 'nil_v'],
            ),
            (
                "SELECT NULL AS k, 'first_null' AS v UNION ALL SELECT '', 'empty_k' UNION ALL SELECT 'x', 'y'",
                [
                    [['k', None], ['v', _wpdb_hex('first_null')]],
                    [['k', _wpdb_hex('')], ['v', _wpdb_hex('empty_k')]],
                    [['k', _wpdb_hex('x')], ['v', _wpdb_hex('y')]],
                ],
                ['k', 'v'],
            ),
            (
                "SELECT 'only' AS a WHERE 0",
                [],
                ['a'],
            ),
        ]
        return rng.choice(presets)

    if function == 'wpdb::get_var':
        sql, rows, _ = sql_rows_case()
        return {
            'query': rng.choice([None, _wpdb_hex(sql)]),
            'rows': rows,
            'x': rng.choice([0, 1, 2, 5]),
            'y': rng.choice([0, 1, 2, 5]),
        }

    if function == 'wpdb::get_row':
        sql, rows, _ = sql_rows_case()
        return {
            'query': rng.choice([None, _wpdb_hex(''), _wpdb_hex(sql), _wpdb_hex(sql)]),
            'rows': rows,
            'output': rng.choice(['OBJECT', 'object', 'ARRAY_A', 'ARRAY_N', 'INVALID']),
            'y': rng.choice([0, 1, 2, 4]),
        }

    if function == 'wpdb::get_col':
        sql, rows, _ = sql_rows_case()
        return {
            'query': rng.choice([None, _wpdb_hex(sql)]),
            'rows': rows,
            'x': rng.choice([0, 1, 2, 4]),
        }

    if function == 'wpdb::get_results':
        sql, rows, _ = sql_rows_case()
        return {
            'query': rng.choice([None, _wpdb_hex(''), _wpdb_hex(sql), _wpdb_hex(sql)]),
            'rows': rows,
            'output': rng.choice(['OBJECT', 'object', 'OBJECT_K', 'ARRAY_A', 'ARRAY_N', 'BOGUS']),
        }

    if function in ('wpdb::insert', 'wpdb::replace', 'wpdb::_insert_replace_helper', 'wpdb::update', 'wpdb::delete'):
        tbl = rng.choice(['wp_posts', 'wp_utf8', 'wp_missing'])
        data_choices = [
            {'__assoc': [[{'__hex': _wpdb_hex('post_title')}, {'__hex': _wpdb_hex('Hello')}]]},
            {'__assoc': [[{'__hex': _wpdb_hex('ID')}, 7], [{'__hex': _wpdb_hex('post_title')}, {'__hex': _wpdb_hex("O'Brien")}]]},
            {'__assoc': [[{'__hex': _wpdb_hex('post_title')}, None], [{'__hex': _wpdb_hex('post_name')}, {'__hex': _wpdb_hex('slug-1')}]]},
            {'__assoc': [[{'__hex': _wpdb_hex('post_title')}, {'__hex': _wpdb_hex('way too long for 10 chars')}]]},
            {'__assoc': [[{'__hex': _wpdb_hex('title')}, {'__hex': _wpdb_hex('ok')}]]},
            {'__assoc': [[{'__hex': _wpdb_hex('title')}, {'__hex': "bad \U0001F600".encode('utf-8').hex()}]]},
        ]
        where_choices = [
            {'__assoc': [[{'__hex': _wpdb_hex('ID')}, 1]]},
            {'__assoc': [[{'__hex': _wpdb_hex('ID')}, 2], [{'__hex': _wpdb_hex('post_name')}, None]]},
            {'__assoc': [[{'__hex': _wpdb_hex('post_title')}, {'__hex': _wpdb_hex('hi')}]]},
        ]
        item = {
            'schema': merged_schema(),
            'table': tbl,
            'field_types': {'ID': _wpdb_hex('%d'), 'id': _wpdb_hex('%d')},
            'affected': rng.choice([0, 1, 2]),
            'ret_insert_id': rng.choice([0, 15, 99]),
        }
        if function in ('wpdb::insert', 'wpdb::replace', 'wpdb::_insert_replace_helper'):
            item['data'] = rng.choice(data_choices)
            item['format'] = rng.choice([None, {'__hex': b'%s'.hex()}, [{'__hex': b'%d'.hex()}, {'__hex': b'%s'.hex()}]])
            if function == 'wpdb::_insert_replace_helper':
                item['type'] = rng.choice(['INSERT', 'REPLACE', 'insert', 'DELETE', 'BOGUS'])
        elif function == 'wpdb::update':
            item['data'] = rng.choice(data_choices + ['not_an_array'])
            item['where'] = rng.choice(where_choices + ['not_an_array'])
            item['format'] = rng.choice([None, {'__hex': b'%s'.hex()}])
            item['where_format'] = rng.choice([None, {'__hex': b'%d'.hex()}])
        else:
            item['where'] = rng.choice(where_choices + ['not_an_array'])
            item['where_format'] = rng.choice([None, {'__hex': b'%d'.hex()}])
        return item

    if function == 'wpdb::query':
        sql, rows, _ = sql_rows_case()
        kind = rng.choice(['select', 'select', 'not_ready', 'empty', 'filter_empty', 'filter_rewrite', 'invalid_utf8'])
        if kind == 'select':
            return {'ready': True, 'query': _wpdb_hex(sql), 'rows': rows}
        if kind == 'not_ready':
            return {'ready': False, 'query': _wpdb_hex(sql), 'rows': rows}
        if kind == 'empty':
            return {'ready': True, 'query': _wpdb_hex(''), 'rows': []}
        if kind == 'filter_empty':
            return {'ready': True, 'query': _wpdb_hex(sql), 'query_filter': _wpdb_hex(''), 'rows': []}
        if kind == 'filter_rewrite':
            return {
                'ready': True,
                'query': _wpdb_hex('SELECT 999'),
                'query_filter': _wpdb_hex("SELECT 'rewritten' AS r"),
                'rows': [[['r', _wpdb_hex('rewritten')]]],
            }
        return {
            'ready': True,
            'charset': _wpdb_hex('utf8'),
            'query': b"SELECT 'bad\xff'".hex(),
            'rows': [],
        }

    if function == 'wpdb::_do_query':
        return {
            'connected': rng.choice([True, False]),
            'query': _wpdb_hex(rng.choice(['SELECT 1', "SELECT 'a' AS x"])),
            'savequeries': False,
        }

    if function == 'wpdb::set_sql_mode':
        safe_modes = ['NO_ENGINE_SUBSTITUTION', 'ANSI_QUOTES', 'PIPES_AS_CONCAT',
                      'IGNORE_SPACE', 'REAL_AS_FLOAT', 'NO_BACKSLASH_ESCAPES', 'ALLOW_INVALID_DATES']
        bad_modes = ['NO_ZERO_DATE', 'ONLY_FULL_GROUP_BY', 'STRICT_TRANS_TABLES',
                     'STRICT_ALL_TABLES', 'TRADITIONAL', 'ANSI']
        chosen = rng.sample(safe_modes, rng.randint(1, 3)) + rng.sample(bad_modes, rng.randint(0, 3))
        rng.shuffle(chosen)
        return {
            'modes': chosen,
            'add_incompatible': rng.choice([None, 'PIPES_AS_CONCAT', 'ANSI_QUOTES']),
        }

    if function == 'wpdb::set_charset':
        pair = rng.choice([
            (None, None),
            ('utf8mb4', 'utf8mb4_unicode_ci'),
            ('utf8mb4', 'utf8mb4_unicode_520_ci'),
            ('utf8mb4', ''),
            ('latin1', 'latin1_swedish_ci'),
            ('latin1', ''),
            ('ascii', 'ascii_general_ci'),
            ('ascii', ''),
            ('', ''),
        ])
        def_pair = rng.choice([('utf8mb4', 'utf8mb4_unicode_ci'), ('latin1', 'latin1_swedish_ci'), ('utf8mb4', '')])
        return {
            'server_info': _wpdb_hex(rng.choice(['4.0.27', '8.0.35', '8.0.35'])),
            'charset': _wpdb_hex(def_pair[0]),
            'collate': _wpdb_hex(def_pair[1]),
            'arg_charset': None if pair[0] is None else _wpdb_hex(pair[0]),
            'arg_collate': None if pair[1] is None else _wpdb_hex(pair[1]),
        }

    if function == 'wpdb::select':
        ok = rng.choice([True, False, False])
        return {
            'ok': ok,
            'dbuser': _wpdb_hex('test_user'),
            'dbname': _wpdb_hex('real_db' if ok else rng.choice(['nonexistent_wprs_db_1', 'missing<db>&"x"'])),
            'after_template_redirect': rng.choice([False, False, True]),
        }

    if function == 'wpdb::close':
        return {'connected': rng.choice([True, False])}

    if function == 'wpdb::db_connect':
        ok = rng.choice([True, False, False])
        return {
            'ok': ok,
            'dbuser': _wpdb_hex('test_user'),
            'dbpassword': _wpdb_hex('test_pass'),
            'dbname': _wpdb_hex('test_db'),
            'dbhost': _wpdb_hex('real_host' if ok else rng.choice(['127.0.0.1:1', '127.0.0.1:2'])),
            'allow_bail': rng.choice([True, False]),
        }

    if function == 'wpdb::check_connection':
        ping_ok = rng.choice([True, False])
        return {
            'connected': ping_ok,
            'ping_ok': ping_ok,
            'reconnect_ok': False,
            'retries': 0,
            'dbhost': _wpdb_hex('127.0.0.1:1'),
            'allow_bail': False,
            'after_template_redirect': rng.choice([True, False]),
        }

    if function == 'wpdb::__construct':
        return {
            'ok': True,
            'dbuser': _wpdb_hex('real_user'),
            'dbpassword': _wpdb_hex('real_pass'),
            'dbname': _wpdb_hex('real_db'),
            'dbhost': _wpdb_hex('real_host'),
            'wp_debug': False,
            'wp_debug_display': False,
        }

    if function == 'wpdb::db_server_info':
        return {'server_info': _wpdb_hex('8.0.35')}

    if function in ('wpdb::load_col_info', 'wpdb::get_col_info'):
        col_sets = [
            (['col_a', 'col_b'], "SELECT 1 AS col_a, 'hi' AS col_b"),
            (['id', 'title', 'slug'], "SELECT 1 AS id, 't' AS title, 's' AS slug"),
            (['only_one'], "SELECT 'x' AS only_one"),
        ]
        names, sql = rng.choice(col_sets)
        cols = [{'name': n, 'table': '', 'def': '', 'max_length': 0, 'not_null': 0,
                 'primary_key': 0, 'multiple_key': 0, 'unique_key': 0, 'numeric': 0,
                 'blob': 0, 'type': 'string', 'unsigned': 0, 'zerofill': 0} for n in names]
        item = {'query': _wpdb_hex(sql), 'cols': cols}
        if function == 'wpdb::get_col_info':
            item['info_type'] = rng.choice(['name', 'table'])
            item['offset'] = rng.choice([-1, 0, len(names) - 1])
        return item

    raise KeyError(f'Unknown wpdb_api_program function: {function}')


def user_rewrite_program(rng, function):
    users = [
        {'ID': 810001, 'user_login': 'alice_test', 'user_email': 'alice@example.test'},
        {'ID': 810002, 'user_login': 'bob_test', 'user_email': 'bob@example.test'},
        {'ID': 810003, 'user_login': 'carol_test', 'user_email': 'carol@example.test'},
    ]
    meta = [
        {'user_id': 810001, 'key': 'wp_capabilities', 'value': {'__assoc': [[{'__hex': _wpdb_hex('administrator')}, True]]}},
        {'user_id': 810001, 'key': 'custom_caps', 'value': {'__assoc': [[{'__hex': _wpdb_hex('editor')}, True], [{'__hex': _wpdb_hex('custom_cap')}, True]]}},
        {'user_id': 810002, 'key': 'wp_capabilities', 'value': {'__assoc': [[{'__hex': _wpdb_hex('subscriber')}, True], [{'__hex': _wpdb_hex('edit_posts')}, False]]}},
        {'user_id': 810003, 'key': 'wp_capabilities', 'value': {'__hex': _wpdb_hex('not_an_array')}},
    ]

    def rand_id_arg():
        kind = rng.choice(['id', 'id_str', 'login', 'missing_id', 'missing_login', 'zero', 'obj', 'obj_no_id'])
        if kind == 'id':
            return {'scalar': rng.choice([810001, 810002, 810003])}
        if kind == 'id_str':
            return {'scalar': {'__hex': _wpdb_hex(rng.choice(['810001', '810002']))}}
        if kind == 'login':
            return {'scalar': {'__hex': _wpdb_hex(rng.choice(['alice_test', 'bob_test']))}}
        if kind == 'missing_id':
            return {'scalar': 899999}
        if kind == 'missing_login':
            return {'scalar': {'__hex': _wpdb_hex('nobody_here')}}
        if kind == 'zero':
            return {'scalar': 0}
        if kind == 'obj':
            return {'object': {'__assoc': [
                [{'__hex': _wpdb_hex('ID')}, rng.choice([810001, 810002, 810003])],
                [{'__hex': _wpdb_hex('user_login')}, {'__hex': _wpdb_hex('obj_user')}],
            ]}}
        return {'object': {'__assoc': [[{'__hex': _wpdb_hex('user_login')}, {'__hex': _wpdb_hex('no_id')}]]}}

    if function == 'WP_User::__construct':
        id_arg = rand_id_arg()
        name = {'__hex': _wpdb_hex(rng.choice(['', 'alice_test', 'bob_test', 'missing']))}
        return {
            'prefix': 'wp_', 'blog_id': 1, 'users': users, 'meta': meta,
            'id_arg': id_arg, 'name': name, 'site_id': rng.choice([0, 1, 2, -3]),
        }

    if function in ('WP_User::__set', 'WP_User::__unset'):
        keys = ['id', 'user_email', 'display_name', 'custom_prop', 'nickname']
        ops = []
        for _ in range(rng.randint(1, 4)):
            op = rng.choice(['set', 'unset']) if function == 'WP_User::__unset' else rng.choice(['set', 'set', 'unset'])
            k = rng.choice(keys)
            step = {'op': op, 'key': k}
            if op == 'set':
                step['value'] = rng.choice([42, 810002, {'__hex': _wpdb_hex('new_val')}, True]) if k != 'id' else rng.choice([0, 7, 810002])
            ops.append(step)
        return {'prefix': 'wp_', 'blog_id': 1, 'users': users, 'meta': meta, 'id_arg': rand_id_arg(), 'ops': ops}

    if function == 'WP_User::__call':
        method = rng.choice(['_init_caps', '_init_caps', 'unknown_method', 'foo'])
        args = []
        if method == '_init_caps':
            args = rng.choice([[], [{'__hex': _wpdb_hex('')}], [{'__hex': _wpdb_hex('custom_caps')}], [{'__hex': _wpdb_hex('wp_capabilities')}]])
        return {'prefix': 'wp_', 'blog_id': 1, 'users': users, 'meta': meta, 'id_arg': rand_id_arg(), 'method': method, 'args': args}

    if function == 'WP_User::_init_caps':
        return {
            'prefix': 'wp_', 'blog_id': 1, 'users': users, 'meta': meta,
            'id_arg': rand_id_arg(),
            'cap_key': rng.choice(['', '0', 'wp_capabilities', 'custom_caps', 'empty_caps']),
        }

    if function == 'WP_User::for_blog':
        return {
            'prefix': 'wp_', 'blog_id': 1, 'users': users, 'meta': meta,
            'id_arg': rand_id_arg(), 'arg_blog_id': rng.choice([0, 1, 2, -5, 10]),
        }

    if function == 'WP_User::for_site':
        return {
            'prefix': 'wp_', 'blog_id': 1, 'users': users, 'meta': meta,
            'id_arg': rand_id_arg(), 'arg_site_id': rng.choice([0, 1, 2, -4, 7]),
        }

    if function == 'WP_User::get_caps_data':
        return {
            'prefix': 'wp_', 'blog_id': 1, 'users': users, 'meta': meta,
            'id_arg': rand_id_arg(), 'cap_key': rng.choice(['wp_capabilities', 'custom_caps', 'missing_key']),
        }

    if function == 'WP_User::get_site_id':
        return {
            'prefix': 'wp_', 'blog_id': 1, 'users': users, 'meta': meta,
            'id_arg': rand_id_arg(),
            'site_id': rng.choice([0, 1, 3, -2]),
            'switch_site': rng.choice([None, 0, 1, 5, -9]),
        }

    if function == 'WP_User::level_reduction':
        items = [
            'level_0', 'level_1', 'level_5', 'level_9', 'level_10', 'LEVEL_7', 'Level_10',
            'level_11', 'level_-1', 'level_', 'read', 'edit_posts', 'my_level_5', 'level_5_extra', '',
        ]
        return {'max': rng.choice([-1, 0, 2, 5, 10, 15]), 'item': _wpdb_hex(rng.choice(items))}

    structs = [
        '', '/%postname%/', '/%year%/%monthnum%/%postname%/', '/%category%/%postname%/',
        '/blog/%postname%', '/index.php/%year%/%postname%/', '/index.php/%author%/%post_id%/',
        '/archives/%post_id%', '/%tag%/%postname%/', '/plain-no-tags/',
    ]

    if function == 'WP_Rewrite::__construct':
        return {'structure': _wpdb_hex(rng.choice(structs))}

    if function == 'WP_Rewrite::iis7_url_rewrite_rules':
        homes = [
            'http://example.test', 'https://example.test/blog',
            'http://example.test/?a=1&b=2', 'http://example.test/"quoted"',
            "http://example.test/'single'",
        ]
        return {
            'structure': _wpdb_hex(rng.choice(structs)),
            'home': _wpdb_hex(rng.choice(homes)),
            'add_parent_tags': rng.choice([True, False]),
            'filter_suffix': rng.choice([None, None, _wpdb_hex('\n<!-- filtered -->')]),
        }

    if function == 'WP_Rewrite::set_permalink_structure':
        return {
            'initial': _wpdb_hex(rng.choice(structs)),
            'next': _wpdb_hex(rng.choice(structs)),
        }

    if function == 'WP_Rewrite::set_category_base':
        bases = ['', 'category', 'topics', 'sections/cat']
        return {
            'structure': _wpdb_hex(rng.choice(structs)),
            'initial': _wpdb_hex(rng.choice(bases)),
            'next': _wpdb_hex(rng.choice(bases)),
        }

    if function == 'WP_Rewrite::set_tag_base':
        bases = ['', 'tag', 'labels', 'topics/tag']
        return {
            'structure': _wpdb_hex(rng.choice(structs)),
            'initial': _wpdb_hex(rng.choice(bases)),
            'next': _wpdb_hex(rng.choice(bases)),
        }

    if function == 'WP_Rewrite::refresh_rewrite_rules':
        return {
            'structure': _wpdb_hex(rng.choice(['', '/%postname%/', '/%year%/%monthnum%/%postname%/'])),
            'wp_loaded': rng.choice([True, False]),
            'hard': rng.choice([True, False]),
            'allow_hard': rng.choice([True, False]),
        }

    if function == 'WP_Rewrite::page_uri_index':
        presets = [
            [],
            [
                {'ID': 820001, 'post_name': _wpdb_hex('about'), 'post_parent': 0, 'post_type': 'page', 'post_status': 'publish'},
                {'ID': 820002, 'post_name': _wpdb_hex('contact'), 'post_parent': 0, 'post_type': 'page', 'post_status': 'publish'},
            ],
            [
                {'ID': 820001, 'post_name': _wpdb_hex('parent'), 'post_parent': 0, 'post_type': 'page', 'post_status': 'publish'},
                {'ID': 820002, 'post_name': _wpdb_hex('child'), 'post_parent': 820001, 'post_type': 'page', 'post_status': 'publish'},
                {'ID': 820003, 'post_name': _wpdb_hex('grandchild'), 'post_parent': 820002, 'post_type': 'page', 'post_status': 'publish'},
                {'ID': 820004, 'post_name': _wpdb_hex('photo'), 'post_parent': 820002, 'post_type': 'attachment', 'post_status': 'inherit'},
            ],
            [
                {'ID': 820001, 'post_name': _wpdb_hex('draft-skip'), 'post_parent': 0, 'post_type': 'page', 'post_status': 'auto-draft'},
                {'ID': 820002, 'post_name': _wpdb_hex('real-page'), 'post_parent': 0, 'post_type': 'page', 'post_status': 'publish'},
                {'ID': 820003, 'post_name': _wpdb_hex('img-one'), 'post_parent': 820002, 'post_type': 'attachment', 'post_status': 'inherit'},
                {'ID': 820004, 'post_name': _wpdb_hex('img-two'), 'post_parent': 820002, 'post_type': 'attachment', 'post_status': 'inherit'},
            ],
            [
                {'ID': 820001, 'post_name': _wpdb_hex('company'), 'post_parent': 0, 'post_type': 'page', 'post_status': 'publish'},
                {'ID': 820002, 'post_name': _wpdb_hex('team'), 'post_parent': 820001, 'post_type': 'page', 'post_status': 'publish'},
                {'ID': 820003, 'post_name': _wpdb_hex('careers'), 'post_parent': 820001, 'post_type': 'page', 'post_status': 'publish'},
                {'ID': 820004, 'post_name': _wpdb_hex('hello%20world'), 'post_parent': 820003, 'post_type': 'page', 'post_status': 'publish'},
            ],
        ]
        return {'rows': rng.choice(presets)}

    raise KeyError(f'Unknown user_rewrite_program function: {function}')


def programs(function):
    rng = random.Random(20261123 + list(COUNTS).index(function))
    out = []
    for _ in range(COUNTS[function]):
        if function == 'is_serialized':
            item = {'hex': pieces(rng, SERIAL, 7).hex(), 'strict': rng.random() < .5}
        elif function == 'is_serialized_string':
            item = {'hex': pieces(rng, SERIAL, 7).hex()}
        elif function == 'bool_from_yn':
            item = {'hex': pieces(rng, YN, 3).hex()}
        elif function == 'wp_is_stream':
            item = {'hex': (pieces(rng, WRAPPERS, 2) + rng.choice([b'://', b':/', b'', b'://x'])
                            + pieces(rng, PATH, 3)).hex()}
        elif function == 'wp_normalize_path':
            item = {'hex': path(rng).hex()}
        elif function == 'path_is_absolute':
            special = [b'file:///', b'file:///tmp', b'file:///nonexistent-wprs', b'file://', b'php://memory',
                       b'C:\\x', b'c:\\', b'C:/x', b'1:\\x']
            item = {'hex': (rng.choice(special) if rng.random() < .15 else path(rng, False)).hex()}
        elif function == 'path_join':
            item = {'base': path(rng, False).hex(), 'hex': path(rng, False).hex()}
        elif function == 'validate_file':
            file = path(rng)
            allowed = [path(rng).hex() for _ in range(rng.choice([0, 0, 0, 1, 2, 3]))]
            if allowed and rng.random() < .4:
                allowed[0] = rng.choice([file, file.replace(b'/', b'\\'), file + b'/']).hex()
            item = {'hex': file.hex(), 'allowed': allowed}
        elif function == 'wp_is_uuid':
            version = rng.choice([None, None, None, 4, 4, 3, 5, '4', '4.0', ' 4', 'abc', '', '04'])
            if isinstance(version, str):
                version = {'hex': version.encode().hex()}
            item = {'hex': uuid(rng).hex(), 'version': version}
        elif function in ('wp_get_mime_types', 'wp_get_ext_types'):
            item = {}
        elif function == 'wp_check_filetype':
            stem = rng.choice(['a', 'file', 'x.tar', '.', '', 'a.b', 'dir/x', 'a.jpg', 'é'])
            ext = rng.choice(EXTS)
            ext = rng.choice([ext, ext, ext.upper(), ext.capitalize()])
            name = f'{stem}.{ext}' if rng.random() < .9 else stem + ext
            name += rng.choice(['', '', '', '', '\n', '\n\n', ' ', '.', '.php'])
            picks = []
            if rng.random() < .6:
                picks = rng.sample(range(MIME_COUNT), rng.randrange(1, 30))
            elif rng.random() < .75:
                picks = list(range(MIME_COUNT))
            item = {'hex': name.encode().hex(), 'picks': picks}
        elif function == 'wp_ext2type':
            ext = rng.choice(EXTS + ['aac', 'flac', 'numbers', 'ods', 'pptx', 'sldm', 'tar', 'rar', 'xcf', 'oxps'])
            ext = rng.choice([ext, ext.upper(), ext + rng.choice(['\n', ' ', '.'])]) if rng.random() < .4 else ext
            item = {'hex': ext.encode().hex()}
        elif function in ('wp_get_default_extension_for_mime_type', 'wp_is_heic_image_mime_type'):
            item = {'hex': rng.choice(MIMES).encode().hex()}
        elif function == 'wp_fuzzy_number_match':
            def number():
                value = rng.choice([0, 1, 2, -1, 5, 10, 100]) + rng.randrange(-16, 17) / 8
                kind = rng.random()
                if kind < .3:
                    return int(value)
                if kind < .6:
                    return float(value)
                text = rng.choice([str(value), f' {value}', f'{value}abc', 'abc', '', '.5', '5.', '1e1', '-0',
                                   f'{value} ', '0x1A', 'INF', '1e999'])
                return {'hex': text.encode().hex()}
            precision = rng.choice([1, 1, 0, 2, 0.5, 0.125, 3.0, -1])
            item = {'expected': number(), 'actual': number(), 'precision': precision}
        elif function == 'human_readable_duration':
            if rng.random() < .5:
                parts = [rng.choice(DURATION[:9]) for _ in range(rng.choice([1, 2, 2, 3, 3, 4]))]
                text = ':'.join(parts)
                if rng.random() < .3:
                    text = rng.choice(['-', ' ', '\n', ' -', '--', '\x0c']) + text + rng.choice(['', '\n', ' '])
            else:
                text = pieces(rng, DURATION, 9).decode()
            item = {'hex': text.encode().hex()}
        elif function in ('wp_parse_list', 'wp_parse_id_list'):
            if rng.random() < .5:
                value = {'hex': pieces(rng, LIST, 9).hex()}
            elif rng.random() < .2:
                value = rng.choice([0, 5, -7, 1.5, True, False])
            else:
                value = {'array': [[key(rng), php_value(rng) if rng.random() < .3 else
                                    rng.choice([{'hex': pieces(rng, LIST, 3).hex()}, rng.randrange(-20, 20),
                                                rng.choice([1.5, -2.0, 3.75]), True, False, None])]
                                   for _ in range(rng.randrange(0, 7))]}
            item = {'value': value}
        elif function == 'wp_is_numeric_array':
            item = {'value': php_array(rng, list_only=rng.random() < .3) if rng.random() < .85 else scalar_value(rng)}
        elif function == 'wp_array_slice_assoc':
            keys = [rng.choice([key(rng), key(rng), None, True, False, 2.0]) for _ in range(rng.randrange(0, 6))]
            item = {'array': php_array(rng, most=7), 'keys': {'array': [[i, k] for i, k in enumerate(keys)]}}
        elif function in ('_wp_array_get', '_wp_array_set'):
            array = php_array(rng, most=6) if rng.random() < .9 else scalar_value(rng)
            path = [rng.choice([key(rng), key(rng), key(rng), None, True, 1.5]) for _ in range(rng.randrange(0, 4))]
            path = {'array': [[i, k] for i, k in enumerate(path)]} if rng.random() < .93 else key(rng)
            item = {'array': array, 'path': path, 'value': scalar_value(rng)}
        elif function == 'wp_checkdate':
            def part():
                if rng.random() < .3:
                    return rng.choice([1, 2, 12, 13, 0, -1, 29, 30, 31, 2000, 1900, 2024, 32767, 32768, 2.5])
                return {'hex': rng.choice(DATE).encode().hex()}
            item = {'month': part(), 'day': part(), 'year': part(), 'source': {'hex': '2024-01-01'.encode().hex()}}
        elif function == 'wp_list_pluck':
            field, index = key(rng), rng.choice([None, None, key(rng), key(rng), {'hex': ''}, 0])
            rows = []
            for i in range(rng.randrange(0, 6)):
                row = php_array(rng, depth=2, most=4)
                if rng.random() < .85:
                    row['array'].append([field, scalar_value(rng)])
                if index is not None and rng.random() < .6:
                    row['array'].append([index, rng.choice([key(rng), True, False, None, 3])])
                rows.append([key(rng) if rng.random() < .4 else i, row])
            item = {'list': {'array': rows} if rng.random() < .95 else scalar_value(rng), 'field': field,
                    'index_key': index}
        elif function == 'maybe_serialize':
            if rng.random() < .5:
                item = {'value': {'hex': serialized_text(rng).hex()}}
            else:
                item = {'value': php_value(rng)}
        elif function == 'maybe_unserialize':
            item = {'value': {'hex': serialized_text(rng).hex()} if rng.random() < .93 else php_value(rng)}
        elif function in ('wp_filter_object_list', 'wp_list_filter'):
            rows = [[rng.choice(KEYS[:9]) if rng.random() < .3 else i, filter_row(rng)]
                    for i in range(rng.randrange(0, 7))]
            args = [[rng.choice(FILTER_KEYS), filter_value(rng)] for _ in range(rng.choice([0, 1, 1, 2, 2, 3]))]
            operator = rng.choice(['and', 'AND', 'or', 'OR', 'not', 'NOT', 'Not', 'xor', '', ' and'])
            item = {'list': {'array': [[k if isinstance(k, int) else {'hex': k.encode().hex()}, v]
                                       for k, v in rows]} if rng.random() < .95 else scalar_value(rng),
                    'args': {'array': [[k if isinstance(k, int) else {'hex': k.encode().hex()}, v]
                                       for k, v in args]},
                    'operator': {'hex': operator.encode().hex()}}
            if function == 'wp_filter_object_list':
                item['field'] = rng.choice([False, False, False, {'hex': '61'}, {'hex': '6e616d65'}, 0, 1,
                                            {'hex': ''}, {'hex': '30'}, None, True])
        elif function == '_wp_to_kebab_case':
            item = {'hex': ''.join(rng.choice(KEBAB) for _ in range(rng.randrange(0, 8))).encode().hex()}
        elif function in ('number_format_i18n', 'size_format'):
            value = number_value(rng)
            if function == 'size_format' and rng.random() < .08:
                value = rng.choice([True, False, None, {'hex': '616263'}, {'hex': '3561626339'}, {'hex': ''},
                                    {'hex': '3078314130'}, {'hex': '312e35656b'}])
            item = {'value': value, 'decimals': decimals_value(rng)}
        elif function in ('__return_true', '__return_false', '__return_zero',
                          '__return_empty_array', '__return_null', '__return_empty_string'):
            item = {}
        elif function == '_cleanup_header_comment':
            hdr_bits = ['Plugin Name: My Plugin', ' */', ' ?>', '*/ extra', '?> trailing',
                        '\n', '  ', '\t', '1.0.0', '/* comment */', 'v2 ?>\nnext line */ end', 'café']
            s = ''.join(rng.choices(hdr_bits, k=rng.randrange(0, 6)))
            item = {'hex': s.encode().hex()}
        elif function == '_wp_mysql_week':
            cols = ['post_date', 'wp_posts.post_date', 'post_date_gmt', 'comment_date']
            starts = [0, 1, 2, 3, 4, 5, 6, 7, -1, '0', '1', '3', '6', '7', '', None, False, True]
            st = rng.choice(starts)
            if isinstance(st, str):
                st = {'hex': st.encode().hex()}
            item = {'hex': rng.choice(cols).encode().hex(), 'start_of_week': st}
        elif function == 'get_tag_regex':
            tags = ['', '0', 'video', 'audio', 'DIV', 'my-tag', 'a:b', 'x_1', 'h1', 'script <bad>', 'p!@#']
            t = tags[len(out)] if len(out) < len(tags) else ''.join(rng.choices(tags[2:], k=rng.randrange(0, 3)))
            item = {'hex': t.encode().hex()}
        elif function == 'wp_unique_id':
            p_pool = ['', 'wp-', 'id_', 'block-', '0', 'café-']
            item = {
                'start': len(out) * 3,
                'prefixes': [rng.choice(p_pool).encode().hex() for _ in range(3)],
            }
        elif function == 'wp_unique_prefixed_id':
            if not out:
                prior_map = {}
            else:
                prior_map = dict(out[-1]['_after'])
            p_pool = ['', 'p-', 'block-', '0', 123, None, True, False]
            chosen = []
            after = dict(prior_map)
            for _ in range(3):
                p = rng.choice(p_pool)
                if isinstance(p, str):
                    chosen.append({'hex': p.encode().hex()})
                    k = p
                else:
                    chosen.append(p)
                    k = ''
                after[k] = after.get(k, 0) + 1
            item = {
                'prior': [[k.encode().hex(), v] for k, v in prior_map.items()],
                'prefixes': chosen,
                '_after': after,
            }
        elif function == 'wp_unique_id_from_values':
            if len(out) == 0:
                arr = {'array': []}
            else:
                arr = php_array(rng, depth=1, most=5)
            p_pool = ['', 'wp-', 'style_', 'custom-']
            item = {'data': arr, 'prefix': rng.choice(p_pool).encode().hex()}
        elif function in ('_deprecated_function', '_deprecated_class', '_doing_it_wrong'):
            names = ['old_func', 'WP_Old_Class', 'my_helper', '']
            vers = ['2.5.0', '6.4.0', '7.1.0', '']
            reps = ['new_func()', 'WP_New_Class', '', 'alt_helper']
            if function == '_doing_it_wrong':
                item = {
                    'name': rng.choice(names).encode().hex(),
                    'message': rng.choice(['Do not pass empty data.', 'Invalid argument.', '']).encode().hex(),
                    'version': rng.choice(vers).encode().hex(),
                }
            elif function == '_deprecated_function':
                item = {
                    'name': rng.choice(names).encode().hex(),
                    'version': rng.choice(vers).encode().hex(),
                    'replacement': rng.choice(reps).encode().hex(),
                }
            else:
                item = {
                    'class': rng.choice(names).encode().hex(),
                    'version': rng.choice(vers).encode().hex(),
                    'replacement': rng.choice(reps).encode().hex(),
                }
        elif function == '_deprecated_constructor':
            item = {
                'class': rng.choice(['WP_Widget', 'WP_User_Search', 'Custom_Class']).encode().hex(),
                'version': rng.choice(['4.3.0', '4.5.0', '6.0.0']).encode().hex(),
                'parent': rng.choice(['', 'WP_Parent', 'Base_Class']).encode().hex(),
            }
        elif function in ('_deprecated_file', '_deprecated_hook'):
            names = ['wp-includes/old.php', 'old_filter_hook', 'my_action', '']
            vers = ['2.5.0', '4.6.0', '6.9.0']
            reps = ['', 'wp-includes/new.php', 'new_filter_hook']
            msgs = ['', 'Use the new API.', 'Removed in 7.0.']
            key_name = 'file' if function == '_deprecated_file' else 'hook'
            item = {
                key_name: rng.choice(names).encode().hex(),
                'version': rng.choice(vers).encode().hex(),
                'replacement': rng.choice(reps).encode().hex(),
                'message': rng.choice(msgs).encode().hex(),
            }
        elif function == '_deprecated_argument':
            item = {
                'name': rng.choice(['get_bloginfo', 'wp_title', 'add_option']).encode().hex(),
                'version': rng.choice(['3.0.0', '5.5.0', '6.8.0']).encode().hex(),
                'message': rng.choice(['', 'Use show_in_rest instead.', 'Deprecated parameter.']).encode().hex(),
            }
        elif function in ('wp_has_noncharacters', '_wp_has_noncharacters_fallback',
                          '_wp_is_valid_utf8_fallback', '_wp_scrub_utf8_fallback',
                          '_wp_utf8_encode_fallback', '_wp_utf8_decode_fallback',
                          '_wp_json_convert_string'):
            utf8_chunks = [
                b'plain ascii', b'', 'café résumé'.encode(), '日本語'.encode(), '😀🎉'.encode(),
                b'\xef\xb7\x90', b'\xef\xb7\xaf', b'\xef\xbf\xbe', b'\xef\xbf\xbf',
                b'\xf0\x9f\xbf\xbe', b'\xf0\xaf\xbf\xbf', b'\xf1\x8f\xbf\xbe', b'\xf4\x8f\xbf\xbf',
                b'\xc0\xaf', b'\xc1\xbf', b'\xe0\x80\x80', b'\xed\xa0\x80', b'\xf4\x90\x80\x80',
                b'\xe2\x8c', b'\xf0\x9f\x98', b'\xfc', b'\xff', b'\x80', b'Pi\xf1a',
            ]
            if len(out) < len(utf8_chunks):
                raw = utf8_chunks[len(out)]
            else:
                raw = b''.join(rng.choices(utf8_chunks, k=rng.randrange(1, 5)))
            item = {'hex': raw.hex()}
        elif function == '_wp_scan_utf8':
            utf8_chunks = [
                b'hello', b'', 'café'.encode(), '日本'.encode(), '😀'.encode(),
                b'\xef\xb7\x90', b'\xef\xbf\xbf', b'\xf0\x9f\xbf\xbe', b'\xf4\x8f\xbf\xbf',
                b'\xc0', b'\xe2\x8c', b'\xf0\x9f\x98', b'\xed\xa0\x80', b'Pi\xf1a',
            ]
            raw = b''.join(rng.choices(utf8_chunks, k=rng.randrange(0, 5)))
            at = rng.randrange(0, len(raw) + 1) if raw and rng.random() < .6 else 0
            max_b = rng.choice([None, None, 0, 1, 2, 4, 8, 20])
            max_cp = rng.choice([None, None, 0, 1, 2, 3, 5, 10])
            item = {'hex': raw.hex(), 'at': at, 'max_bytes': max_b, 'max_code_points': max_cp}
        elif function == '_wp_utf8_codepoint_count':
            utf8_chunks = [
                b'text', b'', b'test\x90wp\xe2\x80\xc0test', 'café 😀 日本'.encode(),
                b'\xed\xa0\x80', b'\xf0\x9f', b'a\xc0b\xe0\xa0c',
            ]
            raw = b''.join(rng.choices(utf8_chunks, k=rng.randrange(0, 4)))
            off = rng.choice([0, 0, -1, 1, 2, len(raw), len(raw) + 2])
            max_l = rng.choice([None, None, 0, 1, 3, 5, 10, 100])
            item = {'hex': raw.hex(), 'byte_offset': off, 'max_byte_length': max_l}
        elif function == '_wp_utf8_codepoint_span':
            utf8_chunks = [
                b'text', b'', b'test\x90wp\xe2\x80\xc0test', 'café 😀 日本'.encode(),
                b'\xed\xa0\x80', b'\xf0\x9f', b'a\xc0b\xe0\xa0c',
            ]
            raw = b''.join(rng.choices(utf8_chunks, k=rng.randrange(0, 4)))
            off = rng.randrange(0, len(raw) + 1) if raw else 0
            max_cp = rng.choice([0, 1, 2, 3, 5, 10, 50])
            item = {'hex': raw.hex(), 'byte_offset': off, 'max_code_points': max_cp}
        elif function == '_wp_filter_build_unique_id':
            cbs = [
                {'hex': b'my_function'.hex()},
                {'hex': b'Class::static_method'.hex()},
                {'hex': b''.hex()},
                {'object': 1},
                {'object_method_id': 1, 'method': {'hex': b'handle'.hex()}},
                {'object_method_id': 1, 'method': 123},
                {'array': [[0, {'hex': b'MyClass'.hex()}], [1, {'hex': b'my_method'.hex()}]]},
                {'array': [[0, {'hex': b'MyClass'.hex()}], [1, 456]]},
                {'array': [[0, {'hex': b'MyClass'.hex()}]]},
                {'array': [[0, 123], [1, {'hex': b'my_method'.hex()}]]},
                {'array': []},
                None,
                True,
                False,
                42,
            ]
            cb = cbs[len(out) % len(cbs)] if len(out) < len(cbs) else rng.choice(cbs)
            item = {
                'hook_name': rng.choice(['init', 'the_content', '']).encode().hex(),
                'priority': rng.choice([0, 10, -5, 99]),
                'callback': cb,
            }
        elif function in ('plugin_basename', 'plugin_dir_path', 'plugin_dir_url',
                          'register_activation_hook', 'register_deactivation_hook'):
            files = [
                '/virtual/wp-content/plugins/akismet/akismet.php',
                '/virtual/wp-content/plugins/hello.php',
                '/virtual/wp-content/mu-plugins/load.php',
                '/virtual/wp-content/mu-plugins/sub/mu.php',
                '/real/target/my-plugin/plugin.php',
                '/real/nested/deep/file.php',
                '/other/dir/custom.php',
                'relative/plugin.php',
                'single.php',
                '/virtual/wp-content/plugins//double//slash.php',
                'C:\\virtual\\wp-content\\plugins\\win\\win.php',
            ]
            paths_pool = [
                [],
                [['/virtual/wp-content/plugins/my-plugin', '/real/target/my-plugin']],
                [
                    ['/virtual/wp-content/plugins/a', '/real/nested'],
                    ['/virtual/wp-content/plugins/b', '/real/nested/deep'],
                ],
            ]
            f_str = files[len(out) % len(files)] if len(out) < len(files) else rng.choice(files)
            pp = [[a.encode().hex(), b.encode().hex()] for a, b in rng.choice(paths_pool)]
            item = {'hex': f_str.encode().hex(), 'plugin_paths': pp}
            if function == 'plugin_dir_url':
                item['filter'] = rng.choice([None, None, 'https://cdn.example/plugins/custom'.encode().hex()])
        elif function == 'plugins_url':
            paths = ['', 'js/script.js', '/css/style.css', 'img\\icon.png', '0']
            plugins = [
                '',
                '/virtual/wp-content/plugins/akismet/akismet.php',
                '/virtual/wp-content/plugins/hello.php',
                '/virtual/wp-content/mu-plugins/mu.php',
                '/virtual/wp-content/mu-plugins/sub/mu.php',
                '/real/target/my-plugin/plugin.php',
            ]
            paths_pool = [
                [],
                [['/virtual/wp-content/plugins/my-plugin', '/real/target/my-plugin']],
            ]
            pp = [[a.encode().hex(), b.encode().hex()] for a, b in rng.choice(paths_pool)]
            item = {
                'path': rng.choice(paths).encode().hex(),
                'plugin': rng.choice(plugins).encode().hex(),
                'plugin_paths': pp,
                'filter': rng.choice([None, None, None, 'https://filtered.example/plugin'.encode().hex()]),
            }
        elif function == 'wp_register_plugin_realpath':
            candidates = [
                ('/virtual/wp-content/plugins/hello.php', '/virtual/wp-content/plugins/hello.php'),
                ('/virtual/wp-content/mu-plugins/mu.php', '/virtual/wp-content/mu-plugins/mu.php'),
                ('/virtual/existing/wp-load.php', '/virtual/existing/wp-load.php'),
                ('/virtual/wp-content/plugins/missing/plugin.php', None),
                ('/virtual/wp-content/plugins/sub/deep/plugin.php', None),
                ('/other/dir/plugin.php', None),
            ]
            f_str, r_str = candidates[len(out) % len(candidates)] if len(out) < len(candidates) else rng.choice(candidates)
            init_pp = [] if rng.random() < .6 else [
                ['/virtual/wp-content/plugins/existing'.encode().hex(), '/real/existing'.encode().hex()]
            ]
            item = {
                'hex': f_str.encode().hex(),
                'realpath': None if r_str is None else r_str.encode().hex(),
                'plugin_paths': init_pp,
            }
        elif function == 'register_uninstall_hook':
            files = [
                '/virtual/wp-content/plugins/akismet/akismet.php',
                '/virtual/wp-content/plugins/hello.php',
                '/real/target/my-plugin/plugin.php',
            ]
            cbs = [
                {'hex': b'my_uninstall_fn'.hex()},
                {'array': [[0, {'hex': b'My_Plugin'.hex()}], [1, {'hex': b'uninstall'.hex()}]]},
                {'object_method_id': 1, 'method': {'hex': b'bad_uninstall'.hex()}},
            ]
            inits = [
                {'array': []},
                {'array': [[{'hex': b'akismet/akismet.php'.hex()}, {'hex': b'my_uninstall_fn'.hex()}]]},
                {'array': [[{'hex': b'akismet/akismet.php'.hex()}, {'hex': b'other_fn'.hex()}]]},
            ]
            pp = [['/virtual/wp-content/plugins/my-plugin'.encode().hex(), '/real/target/my-plugin'.encode().hex()]]
            item = {
                'hex': rng.choice(files).encode().hex(),
                'callback': cbs[len(out) % len(cbs)] if len(out) < len(cbs) else rng.choice(cbs),
                'initial': rng.choice(inits),
                'plugin_paths': pp,
            }
        elif function in ('add_action', 'remove_action', 'remove_all_actions', 'has_action',
                          'current_action', 'doing_action', 'apply_filters_ref_array',
                          'do_action_ref_array', '_wp_call_all_hook',
                          'apply_filters_deprecated', 'do_action_deprecated'):
            arg_choices = [
                [],
                [{'hex': b'v1'.hex()}],
                [{'hex': b'v1'.hex()}, {'hex': b'v2'.hex()}, 42],
            ]
            item = {
                'hook': rng.choice(['test_hook', 'other_hook']),
                'prio_a': rng.choice([-5, 0, 10, 20]),
                'prio_b': rng.choice([0, 10, 15, 30]),
                'acc_a': rng.choice([0, 1, 2, 3, -1]),
                'acc_b': rng.choice([0, 1, 2, 3]),
                'add_a': rng.choice([True, True, False]),
                'add_b': rng.choice([True, False]),
                'add_nested': rng.choice([True, False]),
                'add_all': rng.choice([False, False, True]) if function != '_wp_call_all_hook' else True,
                'args': rng.choice(arg_choices if function != 'apply_filters_deprecated' else arg_choices[1:]),
                'rem_prio': rng.choice([None, 0, 10, 20]),
                'check_cb': rng.choice([None, 'a', 'b', 'missing']),
                'check_prio': rng.choice([None, 0, 10, 20]),
                'version': rng.choice(['4.6.0', '6.0.0']).encode().hex(),
                'replacement': rng.choice(['', 'new_hook']).encode().hex(),
                'message': rng.choice(['', 'Use new_hook instead.']).encode().hex(),
            }
        elif function == '_wp_json_sanity_check':
            item = {'value': php_value(rng), 'depth': rng.choice([512, 10, 3, 2, 1, 0, -1])}
        elif function == '_http_build_query':
            p_val = rng.choice([None, '', 'p_', 'item'])
            s_val = rng.choice([None, '&', '&amp;', ';'])
            item = {
                'data': php_array(rng, 0, 4),
                'prefix': None if p_val is None else p_val.encode().hex(),
                'sep': None if s_val is None else s_val.encode().hex(),
                'key': rng.choice(['', '0', 'root', 'a b']).encode().hex(),
                'urlencode': rng.choice([True, False]),
            }
        elif function == 'remove_query_arg':
            urls = [
                'http://example.com/?a=1&b=2&c=3',
                'https://example.com/path?foo=bar&baz=1#frag',
                '/wp-admin/edit.php?post_type=page&paged=2&deleted=1',
                'a=1&b=2',
                'http://example.com/',
                'http://example.com/?a=1&a=2#top',
            ]
            keys = ['a', 'b', 'foo', 'deleted', 'missing', 'post_type']
            if rng.random() < .5:
                k = {'hex': rng.choice(keys).encode().hex()}
            else:
                picked = rng.sample(keys, rng.randrange(0, 4))
                k = {'array': [[i, {'hex': s.encode().hex()}] for i, s in enumerate(picked)]}
            item = {'key': k, 'query': rng.choice(urls).encode().hex()}
        elif function == 'wp_removable_query_args':
            extras = [None, 'custom_arg', 'my-notice', '0', '']
            e = extras[len(out) % len(extras)] if len(out) < len(extras) else rng.choice(extras)
            item = {'extra': None if e is None else e.encode().hex()}
        elif function == 'add_magic_quotes':
            s_pool = ["it's", 'say "hi"', 'a\\b', "x\x00y", 'plain', "'''\"\"\"\\\\\\"]
            entries = []
            for i in range(rng.randrange(0, 5)):
                k = key(rng)
                r = rng.random()
                if r < .5:
                    v = {'hex': rng.choice(s_pool).encode().hex()}
                elif r < .7:
                    v = {'array': [[0, {'hex': rng.choice(s_pool).encode().hex()}], [1, 42]]}
                else:
                    v = scalar_value(rng)
                entries.append([k, v])
            item = {'array': {'array': entries}}
        elif function == 'wp_parse_args':
            str_args = ['', 'a=1&b=two', 'x=hello+world&y[]=1&y[]=2', 'flag=0&empty=']
            if rng.random() < .5:
                args = {'hex': rng.choice(str_args).encode().hex()}
            else:
                args = php_array(rng, 0, 4)
            defaults = php_array(rng, 0, 4) if rng.random() < .8 else {'array': []}
            item = {'args': args, 'defaults': defaults}
        elif function == 'wp_recursive_ksort':
            item = {'array': php_array(rng, 0, 5)}
        elif function == 'wp_list_sort':
            fields = ['name', 'age', 'score']
            list_entries = []
            for i in range(rng.randrange(0, 6)):
                k = i if rng.random() < .5 else {'hex': f'k{i}'.encode().hex()}
                row = [
                    [{'hex': b'name'.hex()}, {'hex': rng.choice(['alice', 'Bob', 'charlie', 'alice', '10', '2']).encode().hex()}],
                    [{'hex': b'age'.hex()}, rng.choice([1, 2, 10, 20, None, '5', '15'])],
                    [{'hex': b'score'.hex()}, rng.choice([0, 1.5, 2.5, 10, -3])],
                ]
                list_entries.append([k, {'array': row}])
            if rng.random() < .4:
                orderby = {'hex': rng.choice(fields + ['']).encode().hex()}
            else:
                picked = rng.sample(fields, rng.randrange(0, 3))
                orderby = {'array': [[{'hex': f.encode().hex()}, {'hex': rng.choice(['ASC', 'DESC', 'asc', 'desc', 'other']).encode().hex()}] for f in picked]}
            item = {
                'list': {'array': list_entries},
                'orderby': orderby,
                'order': rng.choice(['ASC', 'DESC', 'asc', 'desc', '']).encode().hex(),
                'preserve_keys': rng.choice([True, False]),
            }
        elif function == 'wp_extract_urls':
            snippets = [
                'Visit https://example.com/a?x=1&amp;y=2 and http://foo.org/bar.',
                'Link: "https://a.example/one" \'http://b.example/two\' //cdn.example.com/x.js',
                'Dup https://example.com/a and https://example.com/a; trailing.',
                'Parens https://en.wikipedia.org/wiki/Foo_(bar) and (https://example.com/baz).',
                'Entities http://example.com/?a=1&#039;b&quot;c; end',
                'No urls here just plain text 123',
                'ftp://files.example.org:21/dir/file.tar.gz',
            ]
            s = snippets[len(out) % len(snippets)] if len(out) < len(snippets) else ' '.join(rng.choices(snippets, k=rng.randrange(1, 3)))
            item = {'hex': s.encode().hex()}
        elif function == '_wp_json_prepare_data':
            item = {'value': php_value(rng)}
        elif function == 'wp_check_jsonp_callback':
            vals = [
                {'hex': b'myCallback'.hex()}, {'hex': b'foo.bar_123'.hex()}, {'hex': b''.hex()},
                {'hex': b'alert(1)'.hex()}, {'hex': b'a-b'.hex()}, {'hex': b'a b'.hex()},
                {'hex': b'foo;bar'.hex()}, {'hex': 'café'.encode().hex()}, 123, True, None, {'array': []},
            ]
            item = {'value': vals[len(out) % len(vals)] if len(out) < len(vals) else rng.choice(vals)}
        elif function == 'wp_json_encode':
            flags_pool = [0, 1, 2, 4, 8, 16, 32, 64, 128, 256, 1024, 64 | 256, 1 | 2 | 4 | 8]
            val = php_value(rng) if rng.random() < .8 else {'hex': (b'bad\xff\xfe' + b'/<>&\'"').hex()}
            item = {
                'value': val,
                'flags': rng.choice(flags_pool),
                'depth': rng.choice([512, 4, 2, 1, 0]),
            }
        elif function in ('force_ssl_admin', 'wp_suspend_cache_invalidation'):
            choices = [None, True, False] if function == 'force_ssl_admin' else [True, False]
            item = {'ops': [rng.choice(choices) for _ in range(rng.randrange(1, 6))]}
        elif function == '_wp_timezone_choice_usort_callback':
            entries = [
                ('Etc', 'UTC', 'Etc', 'UTC', ''),
                ('Etc', 'GMT+1', 'Etc', 'GMT+1', ''),
                ('Etc', 'GMT+10', 'Etc', 'GMT+10', ''),
                ('Etc', 'GMT-2', 'Etc', 'GMT-2', ''),
                ('Etc', 'GMT-12', 'Etc', 'GMT-12', ''),
                ('America', 'New_York', 'America', 'New York', ''),
                ('America', 'Argentina', 'America', 'Argentina', 'Buenos Aires'),
                ('America', 'Argentina', 'America', 'Argentina', 'Cordoba'),
                ('Europe', 'London', 'Europe', 'London', ''),
                ('Asia', 'Tokyo', 'Asia', 'Tokyo', ''),
            ]
            def tz_obj(t):
                return {'array': [
                    [{'hex': b'continent'.hex()}, {'hex': t[0].encode().hex()}],
                    [{'hex': b'city'.hex()}, {'hex': t[1].encode().hex()}],
                    [{'hex': b't_continent'.hex()}, {'hex': t[2].encode().hex()}],
                    [{'hex': b't_city'.hex()}, {'hex': t[3].encode().hex()}],
                    [{'hex': b't_subcity'.hex()}, {'hex': t[4].encode().hex()}],
                ]}
            item = {'a': tz_obj(rng.choice(entries)), 'b': tz_obj(rng.choice(entries))}
        elif function in ('wp_find_hierarchy_loop_tortoise_hare', 'wp_find_hierarchy_loop'):
            n = rng.randrange(2, 7)
            parents = [[i, rng.choice([0, 0] + list(range(1, n + 1)))] for i in range(1, n + 1)]
            start = rng.randrange(0, n + 1)
            if function == 'wp_find_hierarchy_loop_tortoise_hare':
                ov = [[rng.randrange(1, n + 1), rng.randrange(0, n + 1)]] if rng.random() < .5 else []
                item = {
                    'parents': {'array': parents},
                    'start': start,
                    'override': {'array': ov},
                    'return_loop': False,
                }
            else:
                sp = rng.choice([None, 0, rng.randrange(1, n + 1)])
                item = {'parents': {'array': parents}, 'start': start, 'start_parent': sp}
        elif function == '_validate_cache_id':
            vals = [0, 1, -5, 42, {'hex': b'0'.hex()}, {'hex': b'16'.hex()}, {'hex': b'-3'.hex()},
                    {'hex': b'16.3'.hex()}, {'hex': b'016'.hex()}, {'hex': b' 16'.hex()},
                    {'hex': b'16a'.hex()}, {'hex': b''.hex()}, 16.3, True, False, None, {'array': []}]
            item = {'value': vals[len(out) % len(vals)] if len(out) < len(vals) else rng.choice(vals)}
        elif function in ('xmlrpc_getposttitle', 'xmlrpc_getpostcategory', 'xmlrpc_removepostdata'):
            samples = [
                '<title>Hello World</title><category>news,tech</category>Body text',
                '<TITLE>Multi\nLine</TITLE>  <CATEGORY>,a,b,c,</CATEGORY>  ',
                '<title></title><category></category>Only empty tags',
                'No tags at all',
                '  <title>One</title> middle <category>cat1</category>  ',
            ]
            s = samples[len(out) % len(samples)] if len(out) < len(samples) else rng.choice(samples)
            item = {'hex': s.encode().hex()}
            if function == 'xmlrpc_getposttitle':
                item['default'] = rng.choice(['Untitled', 'Default Title', '']).encode().hex()
            elif function == 'xmlrpc_getpostcategory':
                item['default'] = {'hex': rng.choice(['1', 'Uncategorized']).encode().hex()}
        elif function in ('wp_get_wp_version', 'wp_get_default_update_php_url', 'wp_get_default_update_https_url'):
            item = {}
        elif function in ('is_wp_version_compatible', 'is_php_version_compatible'):
            vers = [
                '', '0', '5.0', '6.0.0', '7.0', '7.1', '7.1.0', '7.1.4', '7.1.4.0', '7.1.5',
                '7.2', '7.2.0', '8.0', '8.4', '8.4.21', '8.4.22', '8.5', '9.0',
                '7.1.4-alpha', '7.1.4-beta1', '7.1.4-RC1', '7.1.4-pl1', ' 7.1.0 ',
                None, False,
            ]
            v = vers[len(out) % len(vers)] if len(out) < len(vers) else rng.choice(vers)
            item = {'required': {'hex': v.encode().hex()} if isinstance(v, str) else v}
        elif function in ('wp_get_update_php_url', 'wp_get_update_https_url',
                          'wp_get_direct_php_update_url', 'wp_get_direct_update_https_url',
                          'wp_get_update_php_annotation', 'wp_update_php_annotation',
                          'wp_direct_php_update_button'):
            envs = [None, '', 'https://host.example/update-php', 'https://wordpress.org/support/update-php/']
            filters = [None, '', 'https://filtered.example/upgrade', 'https://wordpress.org/support/update-php/']
            item = {
                'env': None if (e := rng.choice(envs)) is None else e.encode().hex(),
                'filter': None if (fl := rng.choice(filters)) is None else fl.encode().hex(),
            }
            if function == 'wp_update_php_annotation':
                item['before'] = rng.choice(['<p class="description">', '<div>', '']).encode().hex()
                item['after'] = rng.choice(['</p>', '</div>', '']).encode().hex()
                item['display'] = rng.choice([True, False])
        elif function in ('wp_get_admin_notice', 'wp_admin_notice'):
            msgs = ['Saved!', '<b>Bold</b> <script>x</script>', '', 'Line 1 & 2']
            types = ['', 'error', 'success', 'warning', 'info', 'error warning', '  info  ']
            ids = ['', 'my-notice', '  id-1  ']
            extra_cls = [[], ['custom'], ['one', 'two']]
            attrs = [
                [],
                [[{'hex': b'data-x'.hex()}, {'hex': b'val"1'.hex()}]],
                [[{'hex': b'hidden'.hex()}, True], [{'hex': b'disabled'.hex()}, False]],
                [[0, {'hex': b'data-bare'.hex()}], [{'hex': b'role'.hex()}, {'hex': b'alert'.hex()}]],
            ]
            args_entries = [
                [{'hex': b'type'.hex()}, {'hex': rng.choice(types).encode().hex()}],
                [{'hex': b'dismissible'.hex()}, rng.choice([True, False])],
                [{'hex': b'id'.hex()}, {'hex': rng.choice(ids).encode().hex()}],
                [{'hex': b'additional_classes'.hex()}, {'array': [[i, {'hex': c.encode().hex()}] for i, c in enumerate(rng.choice(extra_cls))]}],
                [{'hex': b'attributes'.hex()}, {'array': rng.choice(attrs)}],
                [{'hex': b'paragraph_wrap'.hex()}, rng.choice([True, False])],
            ]
            item = {
                'message': rng.choice(msgs).encode().hex(),
                'args': {'array': args_entries},
                'filter_type': None if rng.random() < .7 else rng.choice(['warning', 'bad type']).encode().hex(),
                'filter_markup': None if rng.random() < .8 else '<div class="notice"><p>Overridden</p></div>'.encode().hex(),
            }
        elif function == 'wp_fast_hash':
            msgs = ['', 'abc', 'hello world', '0' * 128, 'a' * 300, 'émoji 🚀', '\x00\x01\xff']
            s = msgs[len(out) % len(msgs)] if len(out) < len(msgs) else ''.join(rng.choices('abcXYZ0123_-! ', k=rng.randrange(0, 64)))
            item = {'hex': s.encode('latin-1' if '\xff' in s else 'utf-8').hex()}
        elif function == 'wp_verify_fast_hash':
            msgs = ['', 'abc', 'secret-token-123456', 'a' * 200]
            s = msgs[len(out) % len(msgs)] if len(out) < len(msgs) else ''.join(rng.choices('abcXYZ0123_-', k=rng.randrange(0, 48)))
            match = rng.choice([True, False])
            item = {
                'hex': s.encode().hex(),
                'match': match,
                'hash': b'$generic$AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA'.hex(),
            }
        elif function == 'wp_timezone_string':
            tzs = ['', 'UTC', 'Europe/Rome', 'America/New_York', 'Asia/Tokyo', 'Pacific/Auckland', None]
            offs = [0, 0.0, 1, -1, 5.5, -5.5, 5.75, -9.5, 8.75, 12.75, -12, '3.5', '-0.5', '', None]
            tz = rng.choice(tzs)
            off = rng.choice(offs)
            item = {
                'timezone_string': {'hex': tz.encode().hex()} if isinstance(tz, str) else tz,
                'gmt_offset': {'hex': off.encode().hex()} if isinstance(off, str) else off,
            }
        elif function == 'get_weekstartend':
            dates = [
                '2024-01-01 00:00:00', '2024-02-29 12:34:56', '2023-12-31 23:59:59',
                '2025-07-04 08:00:00', '2020-03-01 00:00:00', '1999-12-31 15:00:00',
                '2026-11-23 01:00:00', '2024-06-15 10:20:30',
            ]
            sows = ['', 0, 1, 2, 3, 4, 5, 6, '0', '1', '6', 'abc', None]
            sow = rng.choice(sows)
            item = {
                'mysql': rng.choice(dates).encode().hex(),
                'start_of_week': {'hex': sow.encode().hex()} if isinstance(sow, str) else sow,
                'default_start_of_week': rng.choice([0, 1, 6]),
            }
        elif function == 'wp_maybe_decline_date':
            dates = [
                '1 January 2024', '15. February 2024', 'March 3, 2024', 'April 21st, 2024',
                'May 1-5, 2024', 'June 2nd', '2024-07-04', 'August', ' 12 December 2024 ', '',
            ]
            fmts = ['', 'j F Y', 'd. F Y', 'F j, Y', 'F jS', 'Y-m-d', 'l, j F Y']
            item = {
                'date': rng.choice(dates).encode().hex(),
                'format': rng.choice(fmts).encode().hex(),
                'decline_on': rng.choice([False, True]),
            }
        elif function == 'wp_date':
            fmts = ['Y-m-d H:i:s', 'D, d M Y H:i:s O', 'c', 'r', 'F j, Y g:i a', 'l, d-M-y H:i:s P', 'U', 'W o L t z N w S', '\\Y=Y \\m=m']
            tss = [0, 1700000000, 1709164800, 1720000000, -86400, '1700000000', 'bad', False]
            tzs = [None, 'UTC', 'America/New_York', 'Asia/Tokyo', '+05:30', '-04:00']
            ts = rng.choice(tss)
            item = {
                'format': rng.choice(fmts).encode().hex(),
                'timestamp': {'hex': ts.encode().hex()} if isinstance(ts, str) else ts,
                'timezone': rng.choice(tzs),
                'site_tz': rng.choice(['', 'UTC', 'America/New_York', 'Europe/London']),
                'site_offset': rng.choice([0.0, 2.0, -5.5, 8.0]),
                'filter_prefix': None if rng.random() < 0.7 else b'D:'.hex(),
            }
        elif function == 'date_i18n':
            fmts = ['Y-m-d H:i:s', 'F j, Y', 'U', 'D, d M Y H:i:s', 'g:i A', 'Y/m/d']
            tss = [0, 1700000000, 1720000000, '1700000000']
            ts = rng.choice(tss)
            item = {
                'format': rng.choice(fmts).encode().hex(),
                'timestamp': {'hex': ts.encode().hex()} if isinstance(ts, str) else ts,
                'gmt': rng.choice([False, True]),
                'site_tz': rng.choice(['', 'UTC', 'America/New_York', 'Asia/Tokyo']),
                'site_offset': rng.choice([0.0, 3.0, -4.0, 5.5]),
                'filter_prefix': None if rng.random() < 0.7 else b'I:'.hex(),
            }
        elif function == 'mysql2date':
            dates = [
                '', '0', 'not-a-date', '2024-01-15 12:30:45', '2024-07-15 08:00:00',
                '2024-02-29 23:59:59', '2000-01-01 00:00:00', '1999-12-31 18:15:00',
            ]
            fmts = ['Y-m-d H:i:s', 'F j, Y', 'G', 'U', 'c', 'r', 'd/m/Y g:i a']
            item = {
                'format': rng.choice(fmts).encode().hex(),
                'date': rng.choice(dates).encode().hex(),
                'translate': rng.choice([True, False]),
                'site_tz': rng.choice(['', 'UTC', 'America/New_York', 'Europe/Berlin']),
                'site_offset': rng.choice([0.0, 2.0, -5.0, 5.5]),
            }
        elif function == 'current_time':
            kinds = ['timestamp_diff', 'O', 'P', 'Z']
            item = {
                'type': rng.choice(kinds).encode().hex(),
                'gmt': rng.choice([False, True]),
                'site_tz': rng.choice(['', 'UTC']),
                'site_offset': rng.choice([0.0, 2.0, -5.0, 5.5, -9.5, 8.75]),
            }
        elif function == 'is_new_day':
            vals = ['', '01.01.24', '02.01.24', 1, '1', None, False]
            a, b = rng.choice(vals), rng.choice(vals)
            item = {
                'currentday': {'hex': a.encode().hex()} if isinstance(a, str) else a,
                'previousday': {'hex': b.encode().hex()} if isinstance(b, str) else b,
            }
        elif function == 'wp_get_raw_referer':
            refs = [None, '', 'http://example.com/a', 'http://example.com/a\\\'b', '/wp-admin/edit.php?s=1', ['arr']]
            r1, r2 = rng.choice(refs), rng.choice(refs[:-1])
            def enc_ref(v):
                if isinstance(v, str):
                    return {'hex': v.encode().hex()}
                if isinstance(v, list):
                    return {'array': [[0, {'hex': b'x'.hex()}]]}
                return v
            item = {'request': enc_ref(r1), 'server': enc_ref(r2)}
        elif function == 'wp_referer_field':
            uris = ['/wp-admin/edit.php', '/wp-admin/edit.php?post_type=page&_wp_http_referer=old', '/a?b=1&c=2', '/path?x="quoted"']
            item = {
                'request_uri': rng.choice(uris).encode().hex(),
                'display': rng.choice([True, False]),
            }
        elif function == 'wp_nonce_url':
            urls = [
                'http://example.com/wp-admin/post.php?post=1&action=trash',
                'http://example.com/wp-admin/post.php?post=1&amp;action=trash',
                '/admin.php',
                '/admin.php?a=1&b=2#frag',
            ]
            names = ['_wpnonce', 'my_nonce', 'n']
            item = {
                'url': rng.choice(urls).encode().hex(),
                'name': rng.choice(names).encode().hex(),
            }
        elif function == 'wp_nonce_field':
            names = ['_wpnonce', 'custom_nonce', 'a"b<c']
            uris = ['/wp-admin/options.php', '/wp-admin/edit.php?_wp_http_referer=x&p=1']
            item = {
                'name': rng.choice(names).encode().hex(),
                'referer': rng.choice([True, False]),
                'display': rng.choice([True, False]),
                'request_uri': rng.choice(uris).encode().hex(),
            }
        elif function == 'mbstring_binary_safe_encoding':
            item = {'reset': rng.choice([False, True])}
        elif function == 'reset_mbstring_encoding':
            item = {}
        elif function == 'is_lighttpd_before_150':
            sws = ['', 'Apache/2.4.58', 'nginx/1.25.0', 'lighttpd', 'lighttpd/', 'lighttpd/1.4.0', 'lighttpd/1.4.73',
                   'lighttpd/1.5.0', 'lighttpd/1.5.1', 'lighttpd/2.0.0', 'lighttpd/1.5.0-rc1', 'Lighttpd/1.4.0']
            item = {'server_software': rng.choice(sws).encode().hex()}
        elif function == 'apache_mod_loaded':
            mods = ['mod_rewrite', 'mod_headers', 'mod_ssl', '']
            item = {
                'mod': rng.choice(mods).encode().hex(),
                'default': rng.choice([False, True]),
                'is_apache': rng.choice([False, True]),
            }
        elif function == 'iis7_supports_permalinks':
            item = {
                'is_iis7': rng.choice([False, True]),
                'has_rewrite': rng.choice([False, True]),
                'filter': rng.choice([None, False, True]),
            }
        elif function == '_mce_set_direction':
            inits = [
                [],
                [[{'hex': b'plugins'.hex()}, {'hex': b'lists,paste'.hex()}]],
                [[{'hex': b'plugins'.hex()}, {'hex': b'lists,directionality'.hex()}]],
                [[{'hex': b'toolbar1'.hex()}, {'hex': b'bold,italic'.hex()}]],
                [[{'hex': b'toolbar1'.hex()}, {'hex': b'bold,ltr,italic'.hex()}]],
                [[{'hex': b'toolbar1'.hex()}, {'hex': b'bold,ultrawide'.hex()}]],
                [[{'hex': b'plugins'.hex()}, {'hex': b'link'.hex()}], [{'hex': b'toolbar1'.hex()}, {'hex': b'bold'.hex()}]],
                [[{'hex': b'plugins'.hex()}, {'hex': b''.hex()}], [{'hex': b'toolbar1'.hex()}, {'hex': b''.hex()}]],
            ]
            item = {
                'mce_init': {'array': rng.choice(inits)},
                'is_rtl': rng.choice([False, True]),
            }
        elif function in ('_config_wp_home', '_config_wp_siteurl'):
            urls = ['', 'http://example.com', 'https://example.com/', 'http://localhost:8080/blog']
            item = {'url': rng.choice(urls).encode().hex()}
        elif function == 'wp_is_serving_rest_request':
            item = {}
        elif function == '_device_can_upload':
            uas = [
                'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)',
                'Mozilla/5.0 (iPhone; CPU iPhone OS 5_1 like Mac OS X) Mobile/9B179',
                'Mozilla/5.0 (iPhone; CPU iPhone OS 6_0 like Mac OS X) Mobile/10A403',
                'Mozilla/5.0 (iPhone; CPU iPhone OS 17_4 like Mac OS X) Mobile/15E148',
                'Mozilla/5.0 (iPad; CPU OS 4_3_5 like Mac OS X) Mobile/8L1',
                'Mozilla/5.0 (iPad; CPU OS 16_0 like Mac OS X) Mobile/15E148',
                'Mozilla/5.0 (iPod touch; CPU iPhone OS 5_0 like Mac OS X) Mobile/9A334',
                'Mozilla/5.0 (iPhone; no os version) Mobile/15E148',
                'Mozilla/5.0 (Linux; Android 14; Pixel 8) Mobile',
            ]
            ua = rng.choice(uas)
            is_mobile = any(k in ua for k in ('Mobile', 'Android', 'Silk/', 'Kindle', 'BlackBerry', 'Opera Mini', 'Opera Mobi'))
            item = {'ua': ua.encode().hex(), 'is_mobile': is_mobile}
        elif function == 'wp_post_preview_js':
            item = {
                'is_preview': rng.choice([False, True]),
                'post_id': rng.choice([None, 0, 1, 42, 999]),
            }
        elif function == 'wp_generate_uuid4':
            item = {}
        elif function == '_wp_check_existing_file_names':
            fnames = ['photo.jpg', 'img.png', 'doc.pdf', '.hidden', 'a+b.jpg', 'noext', '0.jpg']
            file_lists = [
                [],
                ['photo-150x150.jpg', 'other.jpg'],
                ['photo-scaled.jpg'],
                ['photo-ROTATED.JPG'],
                ['photo-150x150.png'],
                ['img-100x200.png', 'doc-scaled.pdf'],
                ['a+b-300x300.jpg'],
                ['noext-10x10'],
                ['photo-custom.jpg'],
            ]
            item = {
                'filename': rng.choice(fnames).encode().hex(),
                'files': [f.encode().hex() for f in rng.choice(file_lists)],
            }
        elif function == '_wp_check_alternate_file_names':
            item = {
                'disk': [f.encode().hex() for f in rng.choice([[], ['a.jpg'], ['b.png']])],
                'filenames': [f.encode().hex() for f in rng.choice([['a.jpg'], ['c.jpg', 'd.jpg'], ['photo.jpg']])],
                'files': [f.encode().hex() for f in rng.choice([[], ['photo-150x150.jpg'], ['other.jpg']])],
            }
        elif function == 'wp_mkdir_p':
            rels = ['a', 'a/b/c', 'a//b///c/', 'bad/../escape', 'pre_file', 'pre_file/sub']
            rel = rng.choice(rels)
            item = {
                'rel': rel.encode().hex(),
                'pre_file': 'pre_file' if 'pre_file' in rel else None,
            }
        elif function in ('wp_is_writable', 'win_is_writable'):
            item = {'kind': rng.choice(['dir', 'dir_slash', 'file', 'missing', 'missing_nested'])}
        elif function == 'wp_filesize':
            contents = [None, b'', b'hello', b'0123456789' * 10]
            pres = [None, 0, 42, -5, '123', 'bad']
            posts = [None, 0, 99, -10, '77', 'bad']
            c = rng.choice(contents)
            p = rng.choice(pres)
            q = rng.choice(posts)
            item = {
                'content': None if c is None else c.hex(),
                'pre': {'hex': p.encode().hex()} if isinstance(p, str) else p,
                'post': {'hex': q.encode().hex()} if isinstance(q, str) else q,
            }
        elif function == 'wp_delete_file':
            item = {
                'exists': rng.choice([False, True]),
                'block': rng.choice([False, True]),
            }
        elif function == 'wp_delete_file_from_directory':
            item = {'where': rng.choice(['inside', 'outside', 'traversal', 'missing'])}
        elif function == 'get_allowed_mime_types':
            item = {
                'unfiltered': rng.choice([False, True]),
                'add_ext': rng.choice([None, 'xyz']),
            }
        elif function == 'get_file_data':
            contents = [
                b"<?php\n/*\n * Plugin Name: My Plugin\n * Version: 1.2.3\n * Author: Alice\n */\n",
                b"<?php\r/*\rPlugin Name: CR Only\rVersion: 2.0\r*/\r",
                b"<?php // Plugin Name: Inline Header ?>\n# Version: 0.1\n",
                b"No headers here at all\n",
                b"<?php\n/*\n * Plugin Name: Test /* comment */\n * Extra Header: Found!\n */\n",
            ]
            hdrs = [[{'hex': b'Name'.hex()}, {'hex': b'Plugin Name'.hex()}], [{'hex': b'Version'.hex()}, {'hex': b'Version'.hex()}]]
            ctx_val = rng.choice(['', 'plugin'])
            item = {
                'content': rng.choice(contents).hex(),
                'headers': {'array': hdrs},
                'context': ctx_val.encode().hex(),
                'extra': None if not ctx_val else rng.choice([None, b'Extra Header'.hex()]),
            }
        elif function == 'wp_trigger_error':
            item = {
                'function_name': rng.choice(['', 'my_func', 'WP_Test::run']).encode().hex(),
                'message': rng.choice(['Something broke', 'Bad <b>tag</b> <code>x</code>', '']).encode().hex(),
                'level': rng.choice([1024, 512, 16384]),
                'allow': rng.choice([True, False]),
                'wp_debug': False,
            }
        elif function == 'wp_json_file_decode':
            contents = [
                None,
                b'{"a":1,"b":"two","c":[true,null,3]}',
                b'[1, 2, 3]',
                b'"just a string"',
                b'{invalid json',
                b'',
            ]
            c = rng.choice(contents)
            item = {
                'content': None if c is None else c.hex(),
                'associative': rng.choice([False, True]),
            }
        elif function == '_get_non_cached_ids':
            id_lists = [
                [],
                [1, 2, 3],
                [1, '2', 2, 3, '3', 4],
                [1, 'bad', 2.5, None, '5'],
                [10, 20, 30],
            ]
            def enc_id(v):
                return {'hex': v.encode().hex()} if isinstance(v, str) else v
            item = {
                'ids': [enc_id(v) for v in rng.choice(id_lists)],
                'cached': rng.choice([[], [1, 3], [2, 10]]),
                'group': rng.choice(['posts', 'terms']).encode().hex(),
            }
        elif function == 'wp_cache_set_last_changed':
            item = {
                'group': rng.choice(['posts', 'terms', 'users']).encode().hex(),
                'prev': rng.choice([None, b'0.10000000 1600000000'.hex()]),
            }
        elif function == 'wp_cache_get_last_changed':
            item = {
                'group': rng.choice(['posts', 'terms', 'comments']).encode().hex(),
                'existing': rng.choice([None, b'0.55555500 1650000000'.hex()]),
            }
        elif function == 'wp_timezone':
            tzs = ['', 'UTC', 'America/New_York', 'Europe/Berlin', 'Asia/Tokyo', 'Pacific/Auckland']
            offs = [0, -5, 5.5, 8.75, -3.5, 12]
            tz = rng.choice(tzs)
            item = {
                'site_tz': {'hex': tz.encode().hex()},
                'site_offset': rng.choice(offs),
                'ts': rng.choice([1705320000, 1721044800]),
            }
        elif function == 'current_datetime':
            tzs = ['', 'UTC', 'Asia/Tokyo', 'Asia/Kolkata', 'Pacific/Honolulu', 'America/Phoenix']
            offs = [0, -5, 5.5, 8.75, -3.5]
            tz = rng.choice(tzs)
            item = {
                'site_tz': {'hex': tz.encode().hex()},
                'site_offset': rng.choice(offs),
            }
        elif function == 'wp_get_referer':
            refs = [None, {'hex': b''.hex()}, {'hex': b'/wp-admin/edit.php'.hex()},
                    {'hex': b'http://example.com/page/'.hex()},
                    {'hex': b'http://evil.com/phish'.hex()},
                    {'hex': b'/same-page'.hex()},
                    {'hex': b'http://example.com/same-page'.hex()},
                    {'hex': b'relative/path'.hex()},
                    {'hex': b'javascript:alert(1)'.hex()}]
            item = {
                'request': rng.choice(refs),
                'server': rng.choice(refs),
                'request_uri': rng.choice(['/same-page', '/wp-admin/index.php', '/dir/sub']).encode().hex(),
                'home_url': b'http://example.com'.hex(),
            }
        elif function == 'wp_get_original_referer':
            refs = [None, {'hex': b''.hex()}, {'hex': b'/wp-admin/users.php'.hex()},
                    {'hex': b'http://example.com/orig'.hex()},
                    {'hex': b'http://evil.com/x'.hex()},
                    {'hex': b'ftp://example.com/x'.hex()}]
            item = {
                'request': rng.choice(refs),
                'request_uri': rng.choice(['/wp-admin/edit.php', '/test']).encode().hex(),
                'home_url': b'http://example.com'.hex(),
            }
        elif function == 'wp_original_referer_field':
            refs = [None, {'hex': b'/orig'.hex()}, {'hex': b'http://example.com/prev'.hex()}, {'hex': b'http://evil.com/x'.hex()}]
            item = {
                'display': rng.choice([True, False]),
                'jump_back_to': rng.choice(['current', 'previous']).encode().hex(),
                'orig': rng.choice(refs),
                'request': rng.choice(refs),
                'server': rng.choice(refs),
                'request_uri': rng.choice(['/curr?a=1&b="x"', '/wp-admin/post.php']).encode().hex(),
                'home_url': b'http://example.com'.hex(),
            }
        elif function in ('_wp_die_process_input', '_json_wp_die_handler', '_jsonp_wp_die_handler',
                          '_xml_wp_die_handler', '_scalar_wp_die_handler'):
            msgs = [
                {'hex': b'Something went wrong'.hex()},
                {'hex': b'Error with <tags> & "quotes" \'single\''.hex()},
                {'hex': b''.hex()},
                {'wp_error': []},
                {'wp_error': [
                    {'code': {'hex': b'bad_req'.hex()}, 'message': {'hex': b'Invalid input'.hex()},
                     'data': {'array': [[{'hex': b'status'.hex()}, 400], [{'hex': b'title'.hex()}, {'hex': b'Bad Request'.hex()}]]}},
                ]},
                {'wp_error': [
                    {'code': {'hex': b'err1'.hex()}, 'message': {'hex': b'First error'.hex()}, 'data': None},
                    {'code': {'hex': b'err2'.hex()}, 'message': {'hex': b'Second error'.hex()}, 'data': {'hex': b'extra'.hex()}},
                ]},
            ]
            arg_opts = [
                {'array': [[{'hex': b'exit'.hex()}, False]]},
                {'array': [[{'hex': b'exit'.hex()}, False], [{'hex': b'response'.hex()}, 403], [{'hex': b'code'.hex()}, {'hex': b'forbidden'.hex()}]]},
                {'array': [[{'hex': b'exit'.hex()}, False], [{'hex': b'charset'.hex()}, {'hex': b'utf8'.hex()}], [{'hex': b'text_direction'.hex()}, {'hex': b'rtl'.hex()}]]},
                {'array': [[{'hex': b'exit'.hex()}, False], [{'hex': b'text_direction'.hex()}, {'hex': b'invalid'.hex()}]]},
            ]
            item = {
                'message': rng.choice(msgs),
                'title': rng.choice(['', 'Custom Title', 'Title <1> & "2"']).encode().hex(),
                'args': rng.choice(arg_opts),
                'is_rtl': False,
                'wp_debug_display': True,
            }
            if function == '_jsonp_wp_die_handler':
                item['jsonp'] = rng.choice(['myCallback', 'app.handleError', '_cb1']).encode().hex()
        elif function == 'wp_send_json':
            vals = [
                {'array': [[{'hex': b'ok'.hex()}, True], [{'hex': b'n'.hex()}, 42]]},
                {'array': [[0, {'hex': b'a'.hex()}], [1, {'hex': b'b'.hex()}]]},
                {'hex': b'hello'.hex()},
                None,
                123,
            ]
            item = {'response': rng.choice(vals), 'flags': rng.choice([0, 64])}
        elif function == 'wp_send_json_success':
            vals = [None, {'hex': b'saved'.hex()}, 42, {'array': [[{'hex': b'id'.hex()}, 7]]}]
            has_val = rng.choice([False, True])
            item = {'has_value': has_val, 'value': rng.choice(vals) if has_val else None, 'flags': rng.choice([0, 64])}
        elif function == 'wp_send_json_error':
            vals = [
                None,
                {'hex': b'failed'.hex()},
                {'array': [[{'hex': b'reason'.hex()}, {'hex': b'denied'.hex()}]]},
                {'wp_error': [
                    {'code': {'hex': b'c1'.hex()}, 'message': {'hex': b'm1'.hex()}, 'data': None},
                    {'code': {'hex': b'c2'.hex()}, 'message': {'hex': b'm2'.hex()}, 'data': None},
                ]},
            ]
            has_val = rng.choice([False, True])
            item = {'has_value': has_val, 'value': rng.choice(vals) if has_val else None, 'flags': rng.choice([0, 64])}
        elif function == 'get_temp_dir':
            item = {}
        elif function == '_wp_upload_dir':
            item = {
                'time': rng.choice([None, b'2023/07'.hex(), b'2025/11'.hex()]),
                'upload_path': rng.choice(['', 'wp-content/uploads', 'custom/media', '/virtual/abspath/abs-uploads']).encode().hex(),
                'upload_url_path': rng.choice(['', 'http://cdn.example.com/files']).encode().hex(),
                'ym': rng.choice([True, False]),
            }
        elif function == 'wp_upload_dir':
            item = {
                'time': rng.choice([None, b'2024/02'.hex(), b'2022/12'.hex()]),
                'ym': rng.choice([True, False]),
                'filter_tag': rng.choice([False, True]),
            }
        elif function == 'wp_get_upload_dir':
            item = {'ym': rng.choice([False, True])}
        elif function == 'wp_unique_filename':
            existing_sets = [
                [],
                ['photo.jpg'],
                ['photo.jpg', 'photo-1.jpg'],
                ['doc.txt', 'doc-1.txt', 'doc-2.txt'],
                ['banner-100x200.png', 'banner.png'],
                ['pic-scaled.jpg'],
            ]
            names = ['photo.jpg', 'photo.JPG', 'doc.txt', 'banner-100x200.png', 'pic-scaled.jpg',
                     'img-rotated.png', 'noext', 'my file (1).txt', '.hidden']
            use_pre = rng.choice([False, True])
            item = {
                'existing': [e.encode().hex() for e in rng.choice(existing_sets)],
                'filename': rng.choice(names).encode().hex(),
                'use_pre_filter': use_pre,
                'pre_files': [e.encode().hex() for e in rng.choice(existing_sets)] if use_pre else [],
                'use_post_filter': rng.choice([False, True]),
            }
        elif function == 'wp_upload_bits':
            item = {
                'name': rng.choice(['', 'hello.txt', 'bad.exe', 'note.txt']).encode().hex(),
                'bits': rng.choice([b'hello world', b'12345']).hex(),
                'unfiltered': False,
                'filter_error': rng.choice([None, b'Blocked by filter'.hex()]),
            }
        elif function == 'recurse_dirsize':
            item = {
                'target': rng.choice(['root', 'sub', 'missing']),
                'exclude': rng.choice([None, 'sub', 'sub_arr', 'root']),
                'pre_override': rng.choice([None, 999]),
                'cached': rng.choice([None, 42]),
            }
        elif function == 'wp_guess_url':
            cases = [
                ('/virtual/abspath/wp-admin/index.php', '/blog/wp-admin/index.php', '/blog/wp-admin/index.php'),
                ('/virtual/abspath/wp-login.php', '/wp-login.php?action=login', '/wp-login.php'),
                ('/virtual/abspath/index.php', '/index.php', '/site/index.php'),
                ('/virtual/abspath/sub/file.php', '/site/sub/file.php', '/site/sub/file.php'),
                ('/virtual/index.php', '/index.php', '/index.php'),
                ('/other/dir/script.php', '/foo/bar', '/foo/bar'),
            ]
            sf, ru, ps = rng.choice(cases)
            item = {
                'script_filename': sf.encode().hex(),
                'request_uri': ru.encode().hex(),
                'php_self': ps.encode().hex(),
                'http_host': rng.choice(['example.com', 'localhost:8080']).encode().hex(),
                'is_ssl': rng.choice([False, True]),
            }
        elif function == 'is_main_site':
            item = {'site_id': rng.choice([None, 1, 2]), 'network_id': rng.choice([None, 1, 2])}
        elif function == 'get_main_site_id':
            item = {'network_id': rng.choice([None, 1, 2])}
        elif function == 'is_main_network':
            item = {'network_id': rng.choice([None, 1, 2])}
        elif function == 'get_main_network_id':
            item = {}
        elif function == 'is_site_meta_supported':
            item = {}
        elif function == 'wp_auth_check':
            item = {
                'response': {'array': [[{'hex': b'existing'.hex()}, 1]]},
                'logged_in': rng.choice([False, True]),
                'grace': rng.choice([False, True]),
            }
        elif function == 'get_num_queries':
            item = {'n': rng.choice([0, 1, 5, 42, 100])}
        elif function == 'wp_protect_special_option':
            opts = ['alloptions', 'notoptions', 'blogname', 'siteurl', '', 'ALLOPTIONS',
                    ' alloptions', 'alloptions ', 'notoptions2', '0', 'option_a']
            item = {'option': rng.choice(opts).encode().hex()}
        elif function == 'form_option':
            vals = [None, '', '0', 'hello', '<script>"&\'</script>', 'a & b "c" \'d\'',
                    '123', 'line1\nline2', 'café']
            v = rng.choice(vals)
            item = {
                'option': rng.choice(['test_opt', 'blogname', 'absent_opt']).encode().hex(),
                'has_row': v is not None,
                'value': '' if v is None else v.encode().hex(),
            }
        elif function == 'register_setting':
            group = rng.choice(['general', 'reading', 'writing', 'misc', 'privacy', 'custom'])
            name = rng.choice(['opt_a', 'opt_b', 'my_setting'])
            args_kind = rng.choice(['empty', 'full', 'array_no_items', 'array_with_items',
                                    'callable_str', 'query_str', 'with_default_false', 'with_default_null'])
            if args_kind == 'empty':
                args = {'array': []}
            elif args_kind == 'full':
                args = {'array': [
                    [{'hex': b'type'.hex()}, {'hex': b'integer'.hex()}],
                    [{'hex': b'label'.hex()}, {'hex': b'My Label'.hex()}],
                    [{'hex': b'description'.hex()}, {'hex': b'Desc'.hex()}],
                    [{'hex': b'sanitize_callback'.hex()}, {'hex': b'intval'.hex()}],
                    [{'hex': b'show_in_rest'.hex()}, True],
                    [{'hex': b'default'.hex()}, 42],
                ]}
            elif args_kind == 'array_no_items':
                args = {'array': [
                    [{'hex': b'type'.hex()}, {'hex': b'array'.hex()}],
                    [{'hex': b'show_in_rest'.hex()}, True],
                ]}
            elif args_kind == 'array_with_items':
                args = {'array': [
                    [{'hex': b'type'.hex()}, {'hex': b'array'.hex()}],
                    [{'hex': b'show_in_rest'.hex()}, {'array': [
                        [{'hex': b'schema'.hex()}, {'array': [
                            [{'hex': b'items'.hex()}, {'array': [[{'hex': b'type'.hex()}, {'hex': b'string'.hex()}]]}],
                        ]}],
                    ]}],
                ]}
            elif args_kind == 'callable_str':
                args = {'hex': b'trim'.hex()}
            elif args_kind == 'query_str':
                args = {'hex': b'type=boolean&label=Flag&description=A+flag'.hex()}
            elif args_kind == 'with_default_false':
                args = {'array': [[{'hex': b'default'.hex()}, False]]}
            else:
                args = {'array': [[{'hex': b'default'.hex()}, None]]}
            item = {
                'group': group.encode().hex(),
                'name': name.encode().hex(),
                'args': args,
                'filter_args': rng.choice([False, True]),
            }
        elif function == 'unregister_setting':
            setup = rng.choice([False, True, True])
            s_group = rng.choice(['general', 'reading', 'misc', 'privacy', 'custom'])
            s_name = rng.choice(['opt_a', 'opt_b'])
            u_group = s_group if rng.random() < 0.7 else rng.choice(['general', 'reading', 'misc', 'privacy', 'other'])
            u_name = s_name if rng.random() < 0.8 else 'missing_opt'
            item = {
                'setup': setup,
                'setup_group': s_group.encode().hex(),
                'setup_name': s_name.encode().hex(),
                'with_sanitize': rng.choice([False, True]),
                'with_default': rng.choice([False, True]),
                'unreg_group': u_group.encode().hex(),
                'unreg_name': u_name.encode().hex(),
                'deprecated': rng.choice(['', 'trim']).encode().hex(),
            }
        elif function == 'get_registered_settings':
            count = rng.choice([0, 1, 2, 3])
            items = []
            for j in range(count):
                items.append({
                    'group': rng.choice(['general', 'reading', 'custom']).encode().hex(),
                    'name': f'setting_{j}'.encode().hex(),
                    'type': rng.choice(['string', 'integer', 'boolean']).encode().hex(),
                })
            item = {'items': items}
        elif function == 'filter_default_option':
            has_reg = rng.choice([False, True, True])
            def_val = rng.choice([42, False, None, {'hex': b'reg_default'.hex()}, {'array': [[0, 1]]}])
            passed_val = rng.choice([False, {'hex': b'caller_default'.hex()}, 99])
            item = {
                'register': has_reg,
                'reg_name': 'my_opt'.encode().hex(),
                'reg_default': def_val,
                'option': rng.choice(['my_opt', 'other_opt']).encode().hex(),
                'default_value': passed_val,
                'passed_default': rng.choice([False, True]),
            }
        elif function == 'register_initial_settings':
            item = {}
        elif function == 'wp_prime_option_caches_by_group':
            rows = [
                {'name': 'opt_a', 'value': 'val_a', 'autoload': 'off'},
                {'name': 'opt_b', 'value': 'val_b', 'autoload': 'off'},
                {'name': 'opt_c', 'value': 'val_c', 'autoload': 'yes'},
            ]
            item = {
                'rows': rows,
                'groups': {
                    'grp1': ['opt_a', 'opt_b', 'opt_missing'],
                    'grp2': ['opt_c'],
                    'empty': [],
                },
                'target_group': rng.choice(['grp1', 'grp2', 'empty', 'unknown']).encode().hex(),
                'installing': rng.choice([False, True]),
            }
        elif function in ('get_network_option', 'add_network_option', 'update_network_option', 'delete_network_option'):
            net_ids = [None, 0, 1, 2, 5, {'hex': b'1'.hex()}, {'hex': b'3'.hex()},
                       {'hex': b'abc'.hex()}, {'hex': b''.hex()}, {'hex': b'0'.hex()},
                       False, True, {'array': []}, {'array': [[0, 1]]}]
            rows = []
            if rng.random() < 0.6:
                rows.append({'name': 'net_opt', 'value': rng.choice(['old', '0', '', '123']), 'autoload': 'off'})
            item = {
                'rows': rows,
                'network_id': rng.choice(net_ids),
                'option': rng.choice(['net_opt', 'other_opt', '']).encode().hex(),
                'value': rng.choice([{'hex': b'new_val'.hex()}, {'hex': b'old'.hex()}, 123, False, {'array': [[0, 1]]}]),
                'default': rng.choice([False, {'hex': b'fallback'.hex()}, 99]),
            }
        elif function == 'wp_prime_network_option_caches':
            rows = [
                {'name': 'n1', 'value': 'v1', 'autoload': 'off'},
                {'name': 'n2', 'value': 'v2', 'autoload': 'yes'},
            ]
            item = {
                'rows': rows,
                'network_id': rng.choice([None, 0, 1, 2, {'hex': b'abc'.hex()}]),
                'options': rng.choice([[], ['n1'], ['n1', 'n2', 'n3'], ['n3']]),
                'installing': rng.choice([False, True]),
            }
        elif function == 'wp_load_core_site_options':
            item = {
                'network_id': rng.choice([None, 0, 1, 2]),
                'installing': rng.choice([False, True]),
            }
        elif function == 'get_all_user_settings':
            item = {
                'user_id': rng.choice([0, 1, 1, 1]),
                'cached': rng.choice([None, {'array': [[{'hex': b'k'.hex()}, {'hex': b'v'.hex()}]]}]),
                'cookie': rng.choice([None, 'editor=tinymce&hidetb=1', 'a=1&b=foo-bar_2&bad=!@#',
                                      '=leading_eq', 'no_equals', '']),
                'option': rng.choice([None, '', 'editor=html&mfold=o', '0', 'a=1&b=2']),
            }
        elif function == 'get_user_setting':
            item = {
                'user_id': rng.choice([0, 1, 1]),
                'cookie': rng.choice([None, 'editor=tinymce&hidetb=1', 'mfold=f']),
                'option': rng.choice([None, 'editor=html&imgsize=medium']),
                'name': rng.choice(['editor', 'hidetb', 'mfold', 'missing']).encode().hex(),
                'default': rng.choice([False, {'hex': b'fallback'.hex()}, {'hex': b''.hex()}]),
            }
        elif function == 'wp_set_all_user_settings':
            item = {
                'user_id': rng.choice([0, 1, 1, 1]),
                'settings': rng.choice([
                    {'array': []},
                    {'array': [[{'hex': b'editor'.hex()}, {'hex': b'tinymce'.hex()}],
                               [{'hex': b'hidetb'.hex()}, {'hex': b'1'.hex()}]]},
                    {'array': [[{'hex': b'bad!key'.hex()}, {'hex': b'val$123_a-b'.hex()}],
                               [{'hex': b'0'.hex()}, {'hex': b'skip'.hex()}],
                               [{'hex': b'!!!'.hex()}, {'hex': b'skip2'.hex()}]]},
                ]),
            }
        elif function == 'set_user_setting':
            item = {
                'user_id': rng.choice([0, 1, 1]),
                'option': rng.choice([None, 'editor=html']),
                'name': rng.choice(['editor', 'hidetb', 'bad!name', '0']).encode().hex(),
                'value': rng.choice(['tinymce', '1', 'a-b_c!@#', '']).encode().hex(),
            }
        elif function == 'delete_user_setting':
            item = {
                'user_id': rng.choice([0, 1, 1]),
                'option': rng.choice([None, 'editor=html&hidetb=1&mfold=o']),
                'names': rng.choice([
                    {'hex': b'editor'.hex()},
                    {'hex': b'missing'.hex()},
                    {'array': [[0, {'hex': b'editor'.hex()}], [1, {'hex': b'mfold'.hex()}]]},
                    {'array': [[0, {'hex': b'nope'.hex()}]]},
                ]),
            }
        elif function == 'delete_all_user_settings':
            item = {
                'user_id': rng.choice([0, 1]),
                'option': rng.choice(['', 'editor=html&hidetb=1']).encode().hex(),
            }
        elif function == 'wp_user_settings':
            item = {
                'is_admin': rng.choice([False, True, True]),
                'doing_ajax': rng.choice([False, False, True]),
                'user_id': rng.choice([0, 1, 1]),
                'option': rng.choice(['', 'editor=html', 'editor=tinymce&hidetb=1']).encode().hex(),
                'option_time': rng.choice([0, 1000, 2000]),
                'cookie': rng.choice([None, 'editor=html', 'editor=tinymce&bad-char=!@', 'mfold=o']),
                'cookie_time': rng.choice([None, '500', '1500', '2500abc', '0']),
            }
        elif function == '_get_meta_table':
            types = ['post', 'comment', 'term', 'user', 'blog', 'custom', '', 'postmeta', '0', 'site']
            item = {'type': types[len(out) % len(types)].encode().hex()}
        elif function == '_wp_register_meta_args_allowed_list':
            item = {
                'args': rng.choice([
                    {'array': []},
                    {'array': [[{'hex': b'type'.hex()}, {'hex': b'string'.hex()}],
                               [{'hex': b'extra'.hex()}, 42],
                               [{'hex': b'single'.hex()}, True]]},
                    {'array': [[{'hex': b'label'.hex()}, {'hex': b'L'.hex()}],
                               [{'hex': b'bogus'.hex()}, {'hex': b'x'.hex()}],
                               [0, {'hex': b'zero'.hex()}]]},
                ]),
                'default_args': rng.choice([
                    {'array': []},
                    {'array': [[{'hex': b'type'.hex()}, {'hex': b'string'.hex()}],
                               [{'hex': b'single'.hex()}, False],
                               [{'hex': b'label'.hex()}, {'hex': b''.hex()}]]},
                    {'array': [[0, True], [{'hex': b'extra'.hex()}, None]]},
                ]),
            }
        elif function == 'sanitize_meta':
            item = {
                'meta_key': rng.choice(['k1', 'color', '_priv']).encode().hex(),
                'meta_value': rng.choice([{'hex': b'hello'.hex()}, {'hex': b''.hex()}, 42]),
                'object_type': rng.choice(['post', 'user', 'term', 'comment']).encode().hex(),
                'object_subtype': rng.choice(['', 'post', 'page', '0']).encode().hex(),
                'add_general': rng.choice([False, True]),
                'add_subtype': rng.choice([False, True]),
            }
        elif function == 'register_meta':
            ot = rng.choice(['post', 'user', 'term', 'comment'])
            mk = rng.choice(['wprs_m1', '_wprs_priv', 'wprs_arr', 'wprs_rev'])
            st = rng.choice(['', 'post', 'page', 'attachment'])
            args_choices = [
                {'array': [[{'hex': b'type'.hex()}, {'hex': b'string'.hex()}],
                           [{'hex': b'single'.hex()}, True],
                           [{'hex': b'object_subtype'.hex()}, {'hex': st.encode().hex()}],
                           [{'hex': b'extra_dropped'.hex()}, 99]]},
                {'array': [[{'hex': b'type'.hex()}, {'hex': b'integer'.hex()}],
                           [{'hex': b'default'.hex()}, 7],
                           [{'hex': b'single'.hex()}, True]]},
                {'array': [[{'hex': b'type'.hex()}, {'hex': b'integer'.hex()}],
                           [{'hex': b'default'.hex()}, {'hex': b'not-an-int'.hex()}]]},
                {'array': [[{'hex': b'type'.hex()}, {'hex': b'array'.hex()}],
                           [{'hex': b'show_in_rest'.hex()}, True]]},
                {'array': [[{'hex': b'type'.hex()}, {'hex': b'array'.hex()}],
                           [{'hex': b'show_in_rest'.hex()},
                            {'array': [[{'hex': b'schema'.hex()},
                                        {'array': [[{'hex': b'items'.hex()},
                                                    {'array': [[{'hex': b'type'.hex()}, {'hex': b'string'.hex()}]]}]]}]]}]]},
                {'array': [[{'hex': b'revisions_enabled'.hex()}, True],
                           [{'hex': b'object_subtype'.hex()}, {'hex': st.encode().hex()}]]},
            ]
            idx = len(out)
            old_cb = (idx % 8 == 7)
            item = {
                'object_type': ot.encode().hex(),
                'meta_key': mk.encode().hex(),
                'args': {'hex': b'sanitize_text_field'.hex()} if old_cb else rng.choice(args_choices),
                'args_callable': old_cb,
                'deprecated': {'hex': b'__return_true'.hex()} if (idx % 16 == 15) else None,
                'deprecated_callable': (idx % 16 == 15),
                'filter_args': rng.choice([False, True]),
                'check_subtype': st.encode().hex(),
            }
        elif function == 'unregister_meta_key':
            item = {
                'object_type': rng.choice(['post', 'user', 'term']).encode().hex(),
                'meta_key': rng.choice(['wprs_u1', 'wprs_u2']).encode().hex(),
                'object_subtype': rng.choice(['', 'post', 'page']).encode().hex(),
                'register_first': rng.choice([False, True, True]),
            }
        elif function == 'get_registered_meta_keys':
            item = {
                'register': [
                    {'object_type': b'post'.hex(), 'meta_key': b'wprs_g1'.hex(),
                     'args': {'array': [[{'hex': b'single'.hex()}, True]]}},
                    {'object_type': b'post'.hex(), 'meta_key': b'wprs_g2'.hex(),
                     'args': {'array': [[{'hex': b'object_subtype'.hex()}, {'hex': b'page'.hex()}],
                                        [{'hex': b'label'.hex()}, {'hex': b'Page Key'.hex()}]]}},
                ] if rng.choice([True, False]) else [],
                'object_type': rng.choice(['post', 'user', 'term']).encode().hex(),
                'object_subtype': rng.choice(['', 'post', 'page']).encode().hex(),
            }
        elif function == 'registered_meta_key_exists':
            item = {
                'register': [
                    {'object_type': b'post'.hex(), 'meta_key': b'wprs_e1'.hex(),
                     'args': {'array': []}},
                    {'object_type': b'post'.hex(), 'meta_key': b'wprs_e2'.hex(),
                     'args': {'array': [[{'hex': b'object_subtype'.hex()}, {'hex': b'page'.hex()}]]}},
                ],
                'object_type': rng.choice(['post', 'user']).encode().hex(),
                'meta_key': rng.choice(['wprs_e1', 'wprs_e2', 'missing']).encode().hex(),
                'object_subtype': rng.choice(['', 'post', 'page']).encode().hex(),
            }
        elif function == 'filter_default_metadata':
            item = {
                'installing': rng.choice([False, False, True]),
                'subtypes': [{'object_type': b'post'.hex(), 'object_id': 990001, 'subtype': b'page'.hex()}],
                'register': [
                    {'object_type': b'post'.hex(), 'meta_key': b'wprs_d_all'.hex(),
                     'args': {'array': [[{'hex': b'default'.hex()}, {'hex': b'global-def'.hex()}]]}},
                    {'object_type': b'post'.hex(), 'meta_key': b'wprs_d_sub'.hex(),
                     'args': {'array': [[{'hex': b'object_subtype'.hex()}, {'hex': b'page'.hex()}],
                                        [{'hex': b'default'.hex()}, {'hex': b'page-def'.hex()}]]}},
                    {'object_type': b'post'.hex(), 'meta_key': b'wprs_d_none'.hex(),
                     'args': {'array': [[{'hex': b'single'.hex()}, True]]}},
                ],
                'value': rng.choice([{'hex': b''.hex()}, {'array': []}]),
                'object_id': rng.choice([990001, 990002]),
                'meta_key': rng.choice(['wprs_d_all', 'wprs_d_sub', 'wprs_d_none', 'missing']).encode().hex(),
                'single': rng.choice([False, True]),
                'meta_type': rng.choice(['post', 'user']).encode().hex(),
            }
        elif function == 'get_metadata_default':
            item = {
                'meta_type': rng.choice(['post', 'user', 'term']).encode().hex(),
                'object_id': rng.choice([1, 990001]),
                'meta_key': rng.choice(['k1', 'k2']).encode().hex(),
                'single': rng.choice([False, True]),
                'filter_value': rng.choice([
                    None,
                    {'hex': b'custom'.hex()},
                    {'array': [[0, {'hex': b'a'.hex()}], [1, {'hex': b'b'.hex()}]]},
                    {'array': [[{'hex': b'assoc'.hex()}, 1]]},
                    {'array': []},
                ]),
            }
        elif function == 'get_metadata_raw':
            st = rng.choice(['post', 'user', 'term', 'comment'])
            item = {
                'seed_type': st.encode().hex(),
                'seed': [
                    {'object_id': 990001, 'key': b'k1'.hex(), 'value': {'hex': b'v1'.hex()}},
                    {'object_id': 990001, 'key': b'k1'.hex(), 'value': {'hex': b'v2'.hex()}},
                    {'object_id': 990001, 'key': b'arr'.hex(),
                     'value': {'array': [[{'hex': b'x'.hex()}, 1], [{'hex': b'y'.hex()}, {'hex': b'z'.hex()}]]}},
                    {'object_id': 990001, 'key': b'empty'.hex(), 'value': {'hex': b''.hex()}},
                ],
                'meta_type': rng.choice([{'hex': st.encode().hex()}, {'hex': b''.hex()}, {'hex': b'bogus'.hex()}]),
                'object_id': rng.choice([990001, 990002, 0, -5, {'hex': b'abc'.hex()}, {'hex': b'990001'.hex()}]),
                'meta_key': rng.choice(['k1', 'arr', 'empty', 'missing', '']).encode().hex(),
                'single': rng.choice([False, True]),
                'short_circuit': rng.choice([None, None, None, {'hex': b'sc'.hex()},
                                             {'array': [[0, {'hex': b'first'.hex()}], [1, {'hex': b'second'.hex()}]]}]),
            }
        elif function == 'get_metadata':
            st = rng.choice(['post', 'user', 'term', 'comment'])
            item = {
                'seed_type': st.encode().hex(),
                'seed': [
                    {'object_id': 990001, 'key': b'k1'.hex(), 'value': {'hex': b'v1'.hex()}},
                    {'object_id': 990001, 'key': b'k1'.hex(), 'value': {'hex': b'v2'.hex()}},
                ],
                'register': [
                    {'object_type': st.encode().hex(), 'meta_key': b'wprs_defk'.hex(),
                     'args': {'array': [[{'hex': b'default'.hex()}, {'hex': b'fallback-val'.hex()}]]}},
                ],
                'meta_type': {'hex': st.encode().hex()},
                'object_id': rng.choice([990001, 990002, 0, {'hex': b'bad'.hex()}]),
                'meta_key': rng.choice(['k1', 'wprs_defk', 'missing', '']).encode().hex(),
                'single': rng.choice([False, True]),
            }
        elif function == 'get_registered_metadata':
            item = {
                'object_type': b'post'.hex(),
                'object_id': 990001,
                'subtype': rng.choice(['post', 'page']).encode().hex(),
                'seed': [
                    {'object_id': 990001, 'key': b'wprs_r1'.hex(), 'value': {'hex': b'val1'.hex()}},
                    {'object_id': 990001, 'key': b'wprs_r1'.hex(), 'value': {'hex': b'val2'.hex()}},
                    {'object_id': 990001, 'key': b'wprs_unreg'.hex(), 'value': {'hex': b'hidden'.hex()}},
                ],
                'register': [
                    {'object_type': b'post'.hex(), 'meta_key': b'wprs_r1'.hex(),
                     'args': {'array': [[{'hex': b'single'.hex()}, True]]}},
                    {'object_type': b'post'.hex(), 'meta_key': b'wprs_r2'.hex(),
                     'args': {'array': [[{'hex': b'object_subtype'.hex()}, {'hex': b'page'.hex()}],
                                        [{'hex': b'single'.hex()}, False],
                                        [{'hex': b'default'.hex()}, {'hex': b'pdef'.hex()}]]}},
                ],
                'meta_key': rng.choice(['wprs_r1', 'wprs_r2', 'wprs_unreg', '']).encode().hex(),
            }
        elif function == 'metadata_exists':
            st = rng.choice(['post', 'user', 'term', 'comment'])
            item = {
                'seed_type': st.encode().hex(),
                'seed': [
                    {'object_id': 990001, 'key': b'present'.hex(), 'value': {'hex': b'v'.hex()}},
                    {'object_id': 990001, 'key': b'empty_val'.hex(), 'value': {'hex': b''.hex()}},
                ],
                'meta_type': rng.choice([{'hex': st.encode().hex()}, {'hex': b''.hex()}]),
                'object_id': rng.choice([990001, 990002, 0, {'hex': b'x'.hex()}]),
                'meta_key': rng.choice(['present', 'empty_val', 'absent']).encode().hex(),
                'short_circuit': rng.choice([None, None, None, True, False]),
            }
        elif function == 'get_metadata_by_mid':
            st = rng.choice(['post', 'user', 'term', 'comment'])
            use_seeded = rng.choice([True, True, False])
            item = {
                'seed_type': st.encode().hex(),
                'seed': [
                    {'object_id': 990001, 'key': b'k_mid'.hex(),
                     'value': rng.choice([{'hex': b'plain'.hex()}, {'array': [[0, {'hex': b'a'.hex()}]]}])},
                ],
                'meta_type': rng.choice([{'hex': st.encode().hex()}, {'hex': b''.hex()}, {'hex': b'bogus'.hex()}]),
                'use_seeded_mid': use_seeded,
                'meta_id': rng.choice([0, -1, 1.5, {'hex': b'abc'.hex()}, 99999999]),
            }
        elif function == 'update_metadata_by_mid':
            st = rng.choice(['post', 'user', 'term', 'comment'])
            use_seeded = rng.choice([True, True, False])
            item = {
                'seed_type': st.encode().hex(),
                'seed': [
                    {'object_id': 990001, 'key': b'k_upd'.hex(), 'value': {'hex': b'old'.hex()}},
                ],
                'meta_type': {'hex': st.encode().hex()},
                'use_seeded_mid': use_seeded,
                'meta_id': rng.choice([0, -1, 1.5, 99999999]),
                'meta_value': rng.choice([{'hex': b'new'.hex()}, {'hex': b'old'.hex()},
                                          {'array': [[{'hex': b'a'.hex()}, 1]]}]),
                'meta_key': rng.choice([False, False, {'hex': b'k_renamed'.hex()}, 123]),
                'record_postmeta_hooks': (st == 'post'),
            }
        elif function == 'delete_metadata_by_mid':
            st = rng.choice(['post', 'user', 'term', 'comment'])
            use_seeded = rng.choice([True, True, False])
            item = {
                'seed_type': st.encode().hex(),
                'seed': [
                    {'object_id': 990001, 'key': b'k_del'.hex(), 'value': {'hex': b'v'.hex()}},
                ],
                'meta_type': {'hex': st.encode().hex()},
                'use_seeded_mid': use_seeded,
                'meta_id': rng.choice([0, -1, 1.5, 99999999]),
                'record_hooks': (st in ('post', 'comment')),
            }
        elif function == 'delete_metadata':
            st = rng.choice(['post', 'user', 'term', 'comment'])
            item = {
                'seed_type': st.encode().hex(),
                'seed': [
                    {'object_id': 990001, 'key': b'k1'.hex(), 'value': {'hex': b'v1'.hex()}},
                    {'object_id': 990001, 'key': b'k1'.hex(), 'value': {'hex': b'v2'.hex()}},
                    {'object_id': 990002, 'key': b'k1'.hex(), 'value': {'hex': b'v1'.hex()}},
                    {'object_id': 990001, 'key': b"o'k".hex(), 'value': {'hex': b"o'v".hex()}},
                ],
                'meta_type': rng.choice([{'hex': st.encode().hex()}, {'hex': b''.hex()}]),
                'object_id': rng.choice([990001, 990002, 0, {'hex': b'bad'.hex()}]),
                'meta_key': rng.choice([{'hex': b'k1'.hex()}, {'hex': b"o\\'k".hex()},
                                        {'hex': b'missing'.hex()}, {'hex': b''.hex()}]),
                'meta_value': rng.choice([{'hex': b''.hex()}, {'hex': b'v1'.hex()}, {'hex': b"o\\'v".hex()},
                                          False, None]),
                'delete_all': rng.choice([False, False, True]),
            }
        elif function == 'update_meta_cache':
            st = rng.choice(['post', 'user', 'term', 'comment'])
            item = {
                'seed_type': st.encode().hex(),
                'seed': [
                    {'object_id': 990001, 'key': b'k1'.hex(), 'value': {'hex': b'a'.hex()}},
                    {'object_id': 990001, 'key': b'k1'.hex(), 'value': {'hex': b'b'.hex()}},
                    {'object_id': 990002, 'key': b'k2'.hex(), 'value': {'hex': b'c'.hex()}},
                ],
                'meta_type': rng.choice([{'hex': st.encode().hex()}, {'hex': b''.hex()}, {'hex': b'bogus'.hex()}]),
                'object_ids': rng.choice([
                    {'array': [[0, 990001], [1, 990002]]},
                    {'array': [[0, 990001], [1, 990003]]},
                    {'hex': b'990001, 990002'.hex()},
                    {'array': []},
                    {'hex': b''.hex()},
                ]),
                'short_circuit': rng.choice([None, None, None, False, True]),
            }
        elif function == 'get_meta_sql':
            mq_choices = [
                {'array': [[0, {'array': [[{'hex': b'key'.hex()}, {'hex': b'color'.hex()}],
                                          [{'hex': b'value'.hex()}, {'hex': b'blue'.hex()}]]}]]},
                {'array': [[0, {'array': [[{'hex': b'key'.hex()}, {'hex': b'price'.hex()}],
                                          [{'hex': b'value'.hex()}, {'hex': b'10'.hex()}],
                                          [{'hex': b'compare'.hex()}, {'hex': b'>='.hex()}],
                                          [{'hex': b'type'.hex()}, {'hex': b'NUMERIC'.hex()}]]}]]},
                {'array': [[0, {'array': [[{'hex': b'key'.hex()}, {'hex': b'featured'.hex()}],
                                          [{'hex': b'compare'.hex()}, {'hex': b'EXISTS'.hex()}]]}]]},
                {'array': [[0, {'array': [[{'hex': b'key'.hex()}, {'hex': b'hidden'.hex()}],
                                          [{'hex': b'compare'.hex()}, {'hex': b'NOT EXISTS'.hex()}]]}]]},
                {'array': [[{'hex': b'relation'.hex()}, {'hex': b'OR'.hex()}],
                           [0, {'array': [[{'hex': b'key'.hex()}, {'hex': b'a'.hex()}],
                                          [{'hex': b'value'.hex()}, {'hex': b'1'.hex()}]]}],
                           [1, {'array': [[{'hex': b'key'.hex()}, {'hex': b'b'.hex()}],
                                          [{'hex': b'value'.hex()}, {'hex': b'2'.hex()}]]}]]},
                {'array': []},
            ]
            mt = rng.choice(['post', 'user', 'term', 'comment', 'bogus'])
            pt = {'post': 'wp_posts', 'user': 'wp_users', 'term': 'wp_terms',
                  'comment': 'wp_comments', 'bogus': 'wp_posts'}[mt]
            pid = {'post': 'ID', 'user': 'ID', 'term': 'term_id',
                   'comment': 'comment_ID', 'bogus': 'ID'}[mt]
            item = {
                'meta_query': rng.choice(mq_choices),
                'type': mt.encode().hex(),
                'primary_table': pt.encode().hex(),
                'primary_id_column': pid.encode().hex(),
            }
        elif function == 'wp_metadata_lazyloader':
            ops = ['queue', 'reset', 'trigger', 'deprecated_term', 'deprecated_comment']
            op = ops[len(out) % len(ops)]
            ot = rng.choice(['term', 'comment', 'blog', 'post']) if op in ('queue', 'reset') else (
                'term' if op == 'deprecated_term' else (
                    'comment' if op == 'deprecated_comment' else rng.choice(['term', 'comment'])))
            item = {
                'op': op.encode().hex(),
                'object_type': ot.encode().hex(),
                'object_ids': [990001, 990002, 990001],
                'trigger_id': rng.choice([990001, 990002]),
                'seed': [
                    {'object_id': 990001, 'key': b'k1'.hex(), 'value': {'hex': b'lazy1'.hex()}},
                    {'object_id': 990002, 'key': b'k1'.hex(), 'value': {'hex': b'lazy2'.hex()}},
                ] if ot in ('term', 'comment') else [],
            }
        elif function == 'wp_get_server_protocol':
            protos = [None, '', 'HTTP/1.0', 'HTTP/1.1', 'HTTP/2', 'HTTP/2.0', 'HTTP/3',
                      'HTTP/1.2', 'http/1.1', 'HTTP/2.1', 'FTP/1.0', ' HTTP/1.1']
            p = rng.choice(protos)
            item = {'server_protocol': None if p is None else p.encode().hex()}
        elif function == 'wp_convert_hr_to_bytes':
            vals = ['0', '-1', '128', '1K', '1k', '64M', '64m', '256M', '1G', '2g',
                    ' 512M ', '128MB', '2GB', '10KB', '1.5M', 'abc', '', '999999999999G',
                    '100gm', '100mk', '42k', '+64M', '-64M', '0G', '8g']
            item = {'value': rng.choice(vals).encode().hex()}
        elif function == 'wp_is_ini_value_changeable':
            # Standard PHP 8 ini access levels: INI_ALL=7, INI_PERDIR=2, INI_SYSTEM=4
            ini_table = [
                ('memory_limit', 7), ('display_errors', 7), ('max_execution_time', 7),
                ('error_reporting', 7), ('upload_max_filesize', 2), ('post_max_size', 2),
                ('file_uploads', 4), ('expose_php', 4), ('allow_url_fopen', 4),
            ]
            names = [k for k, _ in ini_table] + ['nonexistent_setting_xyz', '']
            item = {
                'setting': rng.choice(names).encode().hex(),
                'ini_all': [{'k': k.encode().hex(), 'a': a} for k, a in ini_table],
            }
        elif function == 'status_header':
            code = rng.choice([200, 201, 301, 302, 400, 403, 404, 418, 500, 503, 999, 0])
            desc = rng.choice(['', 'Custom OK', '0', 'Not Found Here'])
            proto = rng.choice([None, 'HTTP/1.0', 'HTTP/1.1', 'HTTP/2', 'HTTP/3', 'BOGUS'])
            suf = rng.choice([None, ' [filtered]'])
            item = {
                'code': code,
                'description': desc.encode().hex(),
                'server_protocol': None if proto is None else proto.encode().hex(),
                'filter_suffix': None if suf is None else suf.encode().hex(),
            }
        elif function == 'wp_get_nocache_headers':
            item = {
                'add_extra': rng.choice([False, True]),
                'override_lm': rng.choice([False, True]),
            }
        elif function == 'get_dirsize':
            item = {
                'target': rng.choice(['root', 'sub', 'missing']),
                'cached': rng.choice([None, 42, 0]),
            }
        elif function == 'clean_dirsize_cache':
            base_cache = {'array': [
                [{'hex': b'/a/b/c'.hex()}, 100],
                [{'hex': b'/a/b'.hex()}, 200],
                [{'hex': b'/a'.hex()}, 300],
                [{'hex': b'/'.hex()}, 400],
                [{'hex': b'/other'.hex()}, 500],
                [{'hex': b'plain'.hex()}, 600],
            ]}
            paths = [
                {'hex': b'/a/b/c'.hex()},
                {'hex': b'/a/b/c/'.hex()},
                {'hex': b'/a/b'.hex()},
                {'hex': b'plain'.hex()},
                {'hex': b'/missing/path'.hex()},
                {'hex': b''.hex()},
                {'hex': b'0'.hex()},
                None,
                False,
                123,
            ]
            item = {
                'path': rng.choice(paths),
                'cache': rng.choice([base_cache, {'array': []}, False]),
            }
        elif function == '_delete_option_fresh_site':
            init = rng.choice([None, '1', '0', 'yes'])
            item = {
                'initial': None if init is None else init.encode().hex(),
                'initial_autoload': rng.choice(['on', 'off']),
            }
        elif function == 'wp_raise_memory_limit':
            ctx = rng.choice(['admin', 'image', 'cron', 'custom'])
            cur = rng.choice(['128M', '256M', '512M', '-1'])
            ov = rng.choice([None, '384M', '128M', '-1', '512M'])
            item = {
                'context': ctx.encode().hex(),
                'current_limit': cur.encode().hex(),
                'wp_max_limit': b'256M'.hex(),
                'filter_override': None if ov is None else ov.encode().hex(),
            }
        elif function == 'wp_debug_backtrace_summary':
            item = {
                'ignore_class': rng.choice([None, b'WprsBtHelper'.hex(), b'WP_Hook'.hex(), b'OtherClass'.hex()]),
                'skip_frames': rng.choice([0, 1, 2]),
                'pretty': rng.choice([True, False]),
                'via_hook': rng.choice([False, True]),
            }
        elif function == 'wp_auth_check_load':
            is_admin = rng.choice([False, True, True, True])
            logged_in = False if not is_admin else rng.choice([False, True])
            screen_id = rng.choice(['dashboard', 'edit-post', 'update', 'update-core',
                                    'upgrade', 'network', 'options-general'])
            item = {
                'is_admin': is_admin,
                'logged_in': logged_in,
                'screen_id': screen_id.encode().hex(),
                'filter_val': rng.choice([None, True, False]),
            }
        elif function == 'wp_auth_check_html':
            item = {
                'login_url': rng.choice([
                    'http://example.com/wp-login.php',
                    'https://example.com/wp-login.php',
                    'https://auth.example.com/wp-login.php',
                ]).encode().hex(),
                'http_host': rng.choice(['example.com', 'other.example.com']).encode().hex(),
                'is_ssl': rng.choice([False, True]),
                'filter_same': rng.choice([None, True, False]),
            }
        elif function == 'wp_maybe_load_widgets':
            item = {'filter_val': rng.choice([None, True, False])}
        elif function == 'wp_widgets_add_menu':
            sub_choices = [
                {'array': []},
                {'array': [
                    [{'hex': b'themes.php'.hex()}, {'array': [
                        [5, {'array': [[0, {'hex': b'Themes'.hex()}]]}],
                        [15, {'array': [[0, {'hex': b'Editor'.hex()}]]}],
                    ]}],
                ]},
            ]
            item = {
                'supports_widgets': rng.choice([False, True]),
                'is_block_theme': True,
                'submenu': rng.choice(sub_choices),
            }
        elif function == 'wp_schedule_delete_old_privacy_export_files':
            item = {'already_scheduled': rng.choice([False, True])}
        elif function == 'wp_schedule_personal_data_cleanup_requests':
            item = {'already_scheduled': rng.choice([False, True])}
        elif function == 'is_blog_installed':
            item = {
                'cached': rng.choice([False, True]),
                'has_siteurl': True,
                'siteurl_autoload': rng.choice([True, False]),
            }
        elif function in ('post_type_exists', 'is_post_type_hierarchical', 'get_post_type_object'):
            pts = [
                'post', 'page', 'attachment', 'revision', 'nav_menu_item',
                'custom_css', 'customize_changeset', 'oembed_cache', 'user_request',
                'wp_block', 'wp_template', 'wp_template_part', 'wp_global_styles',
                'wp_navigation', 'wp_font_family', 'wp_font_face',
                'nonexistent', '', 'POST', 'page ', '123',
            ]
            val = rng.choice(pts + [None, True, False, 0, 1, {'array': []}])
            if isinstance(val, str):
                val = {'hex': val.encode().hex()}
            item = {'post_type': val}
        elif function == 'add_post_type_support':
            pt = rng.choice(['post', 'page', 'attachment', 'revision', 'custom_pt', 'wp_font_face'])
            feat_choice = rng.choice([
                {'hex': b'excerpt'.hex()},
                {'hex': b'custom-feat'.hex()},
                {'hex': b'title'.hex()},
                {'array': [[0, {'hex': b'feat-a'.hex()}], [1, {'hex': b'feat-b'.hex()}]]},
            ])
            args_choice = rng.choice([
                [],
                [{'hex': b'arg1'.hex()}],
                [{'array': [[{'hex': b'notes'.hex()}, True]]}],
                [True, 42],
            ])
            item = {'post_type': pt.encode().hex(), 'feature': feat_choice, 'args': args_choice}
        elif function == 'remove_post_type_support':
            pt = rng.choice(['post', 'page', 'attachment', 'revision', 'wp_block', 'nonexistent'])
            feat = rng.choice(['title', 'editor', 'author', 'thumbnail', 'autosave', 'nonexistent'])
            item = {'post_type': pt.encode().hex(), 'feature': feat.encode().hex()}
        elif function == 'get_all_post_type_supports':
            pt = rng.choice([
                'post', 'page', 'attachment', 'attachment:audio', 'attachment:video',
                'revision', 'nav_menu_item', 'custom_css', 'customize_changeset',
                'oembed_cache', 'user_request', 'wp_block', 'wp_template',
                'wp_template_part', 'wp_global_styles', 'wp_navigation',
                'wp_font_family', 'wp_font_face', 'nonexistent', '',
            ])
            item = {'post_type': pt.encode().hex()}
        elif function == 'get_post_types_by_support':
            feat = rng.choice([
                {'hex': b'title'.hex()},
                {'hex': b'editor'.hex()},
                {'hex': b'revisions'.hex()},
                {'hex': b'thumbnail'.hex()},
                {'hex': b'nonexistent'.hex()},
                {'array': [[0, {'hex': b'title'.hex()}], [1, {'hex': b'revisions'.hex()}]]},
                {'array': [[0, {'hex': b'author'.hex()}], [1, {'hex': b'comments'.hex()}]]},
                {'array': [[0, {'hex': b'slug'.hex()}], [1, {'hex': b'excerpt'.hex()}]]},
            ])
            op = rng.choice(['and', 'or', 'not'])
            item = {'feature': feat, 'operator': op.encode().hex()}
        elif function == 'register_post_status':
            st = rng.choice(['custom_status', 'My-Status!', 'archive', 'review_1', ''])
            args_choices = [
                {'array': []},
                {'array': [[{'hex': b'public'.hex()}, True], [{'hex': b'label'.hex()}, {'hex': b'Custom'.hex()}]]},
                {'array': [[{'hex': b'protected'.hex()}, True], [{'hex': b'date_floating'.hex()}, True]]},
                {'array': [[{'hex': b'private'.hex()}, True], [{'hex': b'exclude_from_search'.hex()}, True]]},
                {'array': [[{'hex': b'internal'.hex()}, True], [{'hex': b'show_in_admin_status_list'.hex()}, True]]},
                {'array': [[{'hex': b'public'.hex()}, False], [{'hex': b'publicly_queryable'.hex()}, True]]},
                {'hex': b'public=1&label=FromString'.hex()},
            ]
            item = {'status': st.encode().hex(), 'args': rng.choice(args_choices)}
        elif function == 'get_post_status_object':
            sts = [
                'publish', 'future', 'draft', 'pending', 'private', 'trash',
                'auto-draft', 'inherit', 'request-pending', 'request-confirmed',
                'request-failed', 'request-completed', 'nonexistent', '',
            ]
            val = rng.choice(sts + [None, True, False, 0, 1, {'array': []}])
            if isinstance(val, str):
                val = {'hex': val.encode().hex()}
            item = {'status': val}
        elif function == 'get_post_stati':
            args_choices = [
                {'array': []},
                {'array': [[{'hex': b'public'.hex()}, True]]},
                {'array': [[{'hex': b'protected'.hex()}, True]]},
                {'array': [[{'hex': b'private'.hex()}, True]]},
                {'array': [[{'hex': b'internal'.hex()}, True]]},
                {'array': [[{'hex': b'internal'.hex()}, False], [{'hex': b'show_in_admin_all_list'.hex()}, True]]},
                {'array': [[{'hex': b'exclude_from_search'.hex()}, True], [{'hex': b'date_floating'.hex()}, True]]},
            ]
            item = {
                'args': rng.choice(args_choices),
                'output': rng.choice(['names', 'objects']).encode().hex(),
                'operator': rng.choice(['and', 'or', 'not']).encode().hex(),
            }
        elif function in ('get_post_statuses', 'get_page_statuses'):
            item = {}
        elif function == 'is_post_status_viewable':
            sts = [
                'publish', 'future', 'draft', 'pending', 'private', 'trash',
                'auto-draft', 'inherit', 'request-pending', 'nonexistent', '',
            ]
            val = rng.choice(sts + [None, True, False, 123])
            if isinstance(val, str):
                val = {'hex': val.encode().hex()}
            item = {'status': val, 'filter_val': rng.choice([None, True, False, 1, 0])}
        elif function == 'register_post_meta':
            pt = rng.choice(['post', 'page', '', 'attachment'])
            mk = rng.choice(['my_key', '_private_key', 'score', 'tags_meta'])
            args_choices = [
                {'array': []},
                {'array': [[{'hex': b'single'.hex()}, True], [{'hex': b'type'.hex()}, {'hex': b'string'.hex()}]]},
                {'array': [[{'hex': b'show_in_rest'.hex()}, True], [{'hex': b'default'.hex()}, {'hex': b'hello'.hex()}]]},
                {'array': [[{'hex': b'single'.hex()}, False], [{'hex': b'type'.hex()}, {'hex': b'integer'.hex()}]]},
            ]
            item = {'post_type': pt.encode().hex(), 'meta_key': mk.encode().hex(), 'args': rng.choice(args_choices)}
        elif function == 'unregister_post_meta':
            pt = rng.choice(['post', 'page', '', 'attachment'])
            mk = rng.choice(['my_key', 'other_key', '_hidden'])
            item = {'post_type': pt.encode().hex(), 'meta_key': mk.encode().hex(), 'pre_register': rng.choice([True, False])}
        elif function == '_count_posts_cache_key':
            pt = rng.choice(['post', 'page', 'attachment', 'nonexistent', ''])
            perm = rng.choice(['', 'readable', 'editable'])
            uid = rng.choice([0, 1])
            can_read = rng.choice([True, False]) if uid == 1 else False
            item = {'type': pt.encode().hex(), 'perm': perm.encode().hex(), 'user_id': uid, 'can_read_private': can_read}
        elif function == 'get_post_mime_types':
            item = {'add_custom': (len(out) % 2 == 1)}
        elif function == 'wp_match_mime_types':
            wild_choices = [
                {'hex': b'image'.hex()},
                {'hex': b'image/jpeg'.hex()},
                {'hex': b'image/*'.hex()},
                {'hex': b'audio, video'.hex()},
                {'hex': b'application/pdf, text/plain'.hex()},
                {'hex': b'msword'.hex()},
                {'hex': b'image/jp*'.hex()},
                {'hex': b'*'.hex()},
                {'array': [[0, {'hex': b'image'.hex()}], [1, {'hex': b'audio/mpeg'.hex()}]]},
                {'array': [[0, {'hex': b'text/plain, text/csv'.hex()}], [1, {'hex': b'application/pdf'.hex()}]]},
            ]
            real_choices = [
                {'hex': b'image/jpeg, image/png, audio/mpeg, video/mp4, application/pdf'.hex()},
                {'hex': b'application/msword, text/plain, text/csv, image/gif'.hex()},
                {'array': [
                    [0, {'hex': b'image/jpeg'.hex()}],
                    [1, {'hex': b'image/jpg'.hex()}],
                    [2, {'hex': b'audio/mpeg'.hex()}],
                    [3, {'hex': b'application/vnd.ms-excel'.hex()}],
                ]},
                {'hex': b''.hex()},
            ]
            item = {'wild': rng.choice(wild_choices), 'real': rng.choice(real_choices)}
        elif function == 'wp_post_mime_type_where':
            mime_choices = [
                {'hex': b'image'.hex()},
                {'hex': b'image/jpeg'.hex()},
                {'hex': b'image/*'.hex()},
                {'hex': b'image/'.hex()},
                {'hex': b'image, audio/mpeg'.hex()},
                {'hex': b'application/vnd.openxmlformats-officedocument.wordprocessingml.document'.hex()},
                {'hex': b'image/svg+xml'.hex()},
                {'hex': b'image/***'.hex()},
                {'hex': b'%'.hex()},
                {'hex': b'%/%'.hex()},
                {'hex': b''.hex()},
                {'hex': b'image/jpeg; DROP TABLE wp_posts'.hex()},
                {'array': [[0, {'hex': b'image'.hex()}], [1, {'hex': b'video/mp4'.hex()}]]},
                {'array': [[0, {'hex': b'audio/mpeg'.hex()}], [1, {'hex': b'%'.hex()}]]},
            ]
            alias = rng.choice(['', 'p', 'wp_posts'])
            item = {'mimes': rng.choice(mime_choices), 'alias': alias.encode().hex()}
        elif function == 'get_extended':
            samples = [
                'Hello world',
                '  Hello world  ',
                'Intro<!--more-->Body',
                '  Intro  <!--more Read more-->  Body  ',
                'Line 1\nLine 2<!--more-->Line 3\nLine 4',
                '  \nIntro\n  <!--more  Custom text  -->\n  Body\n  ',
                '<!--more-->Only extended',
                'Only main<!--more-->',
                'First<!--more a-->Second<!--more b-->Third',
                'Broken <!--more\nnext line--> tag',
                '',
                '   \t\n  ',
                'Intro <!--more-->\n\nBody\n',
            ]
            item = {'post': rng.choice(samples).encode().hex()}
        elif function == '_wp_relative_upload_path':
            paths = [
                '/var/www/uploads/2026/11/photo.jpg',
                '/var/www/uploads///2026/11/photo.jpg',
                '/var/www/uploads',
                '/var/www/uploads/',
                '/other/dir/photo.jpg',
                '2026/11/photo.jpg',
                '',
            ]
            fp = rng.choice([None, 'rel/', 'custom-'])
            item = {
                'path': rng.choice(paths).encode().hex(),
                'filter_prefix': fp.encode().hex() if fp is not None else None,
            }
        elif function == '_truncate_post_slug':
            slugs = [
                'hello-world',
                'hello-world---',
                'a' * 250,
                ('word-' * 50),
                '%e4%b8%ad%e6%96%87-%e6%b5%8b%e8%af%95-' * 10,
                'caf%c3%a9-latte-extra-long',
                'hello+world-test',
                '---',
                '',
            ]
            item = {'slug': rng.choice(slugs).encode().hex(), 'length': rng.choice([5, 10, 20, 50, 200])}
        elif function in ('get_page_children', 'get_page_hierarchy', '_page_traverse_name'):
            trees = [
                [],
                [
                    {'id': 1, 'parent': 0, 'name': b'home'.hex()},
                    {'id': 2, 'parent': 1, 'name': b'about'.hex()},
                    {'id': 3, 'parent': 2, 'name': b'team'.hex()},
                    {'id': 4, 'parent': 1, 'name': b'contact'.hex()},
                    {'id': 5, 'parent': 0, 'name': b'blog'.hex()},
                    {'id': 6, 'parent': 5, 'name': b'news'.hex()},
                ],
                [
                    {'id': 10, 'parent': 0, 'name': b'root-a'.hex()},
                    {'id': 20, 'parent': 30, 'name': b'orphan-child'.hex()},
                    {'id': 30, 'parent': 10, 'name': b'mid'.hex()},
                    {'id': 40, 'parent': 10, 'name': b'sibling'.hex()},
                ],
            ]
            item = {'page_id': rng.choice([0, 1, 2, 5, 10, 99]), 'pages': rng.choice(trees)}
        elif function == 'wp_resolve_post_date':
            cases = [
                ('2026-11-23 10:30:00', '', 'UTC'),
                ('2026-02-29 10:30:00', '', 'UTC'),
                ('2024-02-29 10:30:00', '', 'UTC'),
                ('2026-13-01 00:00:00', '', 'UTC'),
                ('not-a-date', '', 'UTC'),
                ('', '2026-11-23 10:30:00', 'UTC'),
                ('0000-00-00 00:00:00', '2026-11-23 10:30:00', 'UTC'),
                ('', '2026-11-23 10:30:00', 'America/New_York'),
                ('0000-00-00 00:00:00', '2026-07-15 12:00:00', 'Asia/Tokyo'),
                ('2026-1-5 08:00:00', '', 'UTC'),
                ('2026-00-10 00:00:00', '', 'UTC'),
                ('', 'invalid-gmt', 'UTC'),
            ]
            pd, pdg, tz = rng.choice(cases)
            item = {'post_date': pd.encode().hex(), 'post_date_gmt': pdg.encode().hex(), 'tz': tz.encode().hex()}
        elif function == 'wp_cache_set_posts_last_changed':
            prev = rng.choice([None, '0.10000000 1600000000', '0.50000000 1700000000'])
            item = {'prev': prev.encode().hex() if prev is not None else None}
        elif function == 'sanitize_post_field':
            field = rng.choice(POST_FIELDS)
            item = {'field': field.encode().hex(), 'value': post_field_value(rng, field),
                    'post_id': rng.choice([0, 1, 42, 9100001, hx('5')]),
                    'context': rng.choice(POST_CONTEXTS).encode().hex(),
                    'rich': rng.random() < .5, 'trace': post_trace(rng, field)}
        elif function == 'sanitize_post':
            fields = rng.sample(POST_FIELDS, rng.randint(2, 7))
            as_object = rng.random() < .6
            cls = rng.choice(['stdClass', 'WP_Post'])
            known = ['ID', 'post_parent', 'menu_order', 'post_content', 'post_title', 'post_excerpt', 'post_password',
                     'post_status', 'post_name', 'post_date', 'post_author', 'comment_status', 'guid', 'post_type',
                     'post_mime_type', 'to_ping', 'post_modified_gmt', 'filter']
            if as_object and cls == 'WP_Post':
                fields = [f for f in fields if f in known]
            ctx = rng.choice(POST_CONTEXTS)
            pairs = [(f, post_field_value(rng, f)) for f in fields]
            if rng.random() < .3:
                pairs = [(k, hx(ctx) if k == 'filter' else v) for k, v in pairs] or pairs
            if rng.random() < .25:
                pairs = [(k, v) for k, v in pairs if k != 'ID']
            if as_object and cls == 'WP_Post':
                pairs = [(k, v) for k, v in pairs if k != 'filter' or isinstance(v, dict)]
            item = {'post': tarr(pairs), 'as_object': as_object, 'class': cls, 'context': ctx.encode().hex(),
                    'rich': rng.random() < .5, 'trace': post_trace(rng, rng.choice(fields or ['post_title']))}
        elif function in ('get_post_field', 'get_post_status', 'get_post_type', 'get_post_mime_type',
                          'wp_get_post_parent_id'):
            item = post_read_item(rng, function)
        elif function == 'get_post_type_labels':
            keys = ['name', 'singular_name', 'menu_name', 'all_items', 'archives', 'template_name', 'name_admin_bar',
                    'add_new_item', 'edit_item', 'not_found']
            labels = [(k, rng.choice([hx(rng.choice(['Books', 'Book', 'Livres', '', '0', 'A & B'])), None]))
                      for k in rng.sample(keys, rng.randint(0, 6))]
            item = {'name': rng.choice(['post', 'page', 'book', 'my_cpt']).encode().hex(),
                    'label': rng.choice([None, hx('Library')['hex'], '', b'0'.hex()]),
                    'hierarchical': rng.random() < .5, 'labels': tarr(labels),
                    'mode': rng.choice([None, None, 'extend', 'drop', 'array'])}
        elif function == 'get_post_type_capabilities':
            ctype = rng.choice([hx('post'), hx('page'), hx('book'), hx(''),
                                {'array': [[0, hx('story')], [1, hx('stories')]]},
                                {'array': [[0, hx('movie')], [1, hx('films')]]}])
            names = ['edit_post', 'read_post', 'delete_post', 'edit_posts', 'edit_others_posts', 'publish_posts',
                     'read', 'create_posts', 'delete_private_posts', 'custom_cap', 'edit_published_posts']
            caps = [(k, hx(rng.choice(['x_' + k, 'manage_options', 'edit_theme_options', 'read']))) for k in rng.sample(names, rng.randint(0, 5))]
            prior = [(rng.choice(['old_edit', 'edit_book', '7']), hx(rng.choice(['edit_post', 'read_post'])))
                     for _ in range(rng.randint(0, 2))]
            item = {'capability_type': ctype, 'map_meta_cap': rng.random() < .6, 'capabilities': tarr(caps),
                    'prior': tarr(prior)}
        elif function == '_post_type_meta_capabilities':
            core = ['read_post', 'delete_post', 'edit_post', 'edit_posts', 'read', 'create_posts']
            caps = [(rng.choice(core), hx(rng.choice(['edit_book', 'read_book', 'delete_book', '5', 'edit_book', 'x']))) for _ in range(rng.randint(0, 6))]
            caps = list({k: v for k, v in caps}.items()) if rng.random() < .5 else caps
            prior = [(rng.choice(['old_edit', 'edit_book', '7']), hx(rng.choice(['edit_post', 'read_post'])))
                     for _ in range(rng.randint(0, 2))]
            item = {'capabilities': tarr(caps), 'prior': tarr(prior)}
        elif function == 'get_attached_file':
            posts, ids = attachment_set(rng)
            item = {'posts': posts, 'id': rng.choice(ids + [9200001, 0]), 'unfiltered': rng.random() < .3,
                    'upload': attachment_upload(rng),
                    'trace': [b'get_attached_file'.hex()] if rng.random() < .3 else []}
        elif function == 'wp_get_attachment_caption':
            posts, ids = attachment_set(rng)
            if rng.random() < .25:
                posts[0]['row'] = post_row(rng, ids[0], post_type=hx('post'), post_excerpt=hx('Excerpt'))
            item = {'posts': posts, 'id': rng.choice(ids + [9200001, 0]),
                    'global': post_object(rng, ids) if rng.random() < .3 else None,
                    'trace': [b'wp_get_attachment_caption'.hex()] if rng.random() < .4 else []}
        elif function == 'wp_get_attachment_metadata':
            posts, ids = attachment_set(rng, True)
            item = {'posts': posts, 'id': rng.choice(ids + [9200001, 0]), 'unfiltered': rng.random() < .3,
                    'global': post_object(rng, ids) if rng.random() < .3 else None,
                    'meta_mode': rng.choice([None, None, 'scalar', 'badsizes', 'extra'])}
            if item['meta_mode'] is None:
                del item['meta_mode']
        elif function == 'wp_attachment_is':
            posts, ids = attachment_set(rng)
            item = {'posts': posts, 'type': rng.choice(['image', 'audio', 'video', 'pdf', 'jpg', 'application', 'text', 'mp3', 'JPG', '']).encode().hex(),
                    'arg': rng.choice([rng.choice(ids), 9200001, post_object(rng, ids)]),
                    'upload': attachment_upload(rng), 'ext_mode': rng.choice([None, 'extend']),
                    'global': post_object(rng, ids) if rng.random() < .2 else None}
        elif function in ('get_post_custom_keys', 'get_enclosed', 'get_post_custom_values'):
            posts, ids = meta_all_set(rng)
            post_id = rng.choice([rng.choice(ids), rng.choice(ids), 0, 9200001, -9100001, hx(str(ids[0])), hx('abc'), None, False])
            item = {'posts': posts, 'post_id': post_id,
                    'global': post_object(rng, ids) if rng.random() < .4 else None}
            if function == 'get_post_custom_values':
                item['key'] = rng.choice([hx(rng.choice(META_KEYS)), hx(''), hx('0'), 5, 0, None, hx('missing')])
        elif function == 'get_pung':
            posts, ids = meta_all_set(rng)
            item = {'posts': posts, 'arg': post_arg(rng, ids), 'global': post_object(rng, ids) if rng.random() < .3 else None}
        elif function == 'is_post_publicly_viewable':
            posts, ids = post_set(rng)
            item = {'posts': posts, 'arg': post_arg(rng, ids), 'global': post_object(rng, ids) if rng.random() < .3 else None}
            if rng.random() < .3:
                item['type_filter'] = rng.random() < .5
            if rng.random() < .3:
                item['status_filter'] = rng.random() < .5
        elif function == 'wp_transition_post_status':
            sts = ['publish', 'draft', 'pending', 'private', 'future', 'trash', 'new', 'auto-draft', 'inherit', 'bogus', '']
            props = [('ID', rng.choice([1, 9100001, hx('7')])),
                     ('post_type', hx(rng.choice(['post', 'page', 'attachment', 'bogus', '']))),
                     ('post_status', hx(rng.choice(sts)))]
            item = {'new': rng.choice(sts).encode().hex(), 'old': rng.choice(sts).encode().hex(),
                    'post': {'obj': {'class': rng.choice(['WP_Post', 'stdClass']), 'props': tarr(props)}}}
        elif function in ('get_page_uri', 'get_post_ancestors', 'get_to_ping'):
            posts, ids = page_set(rng)
            item = {'posts': posts, 'arg': post_arg(rng, ids), 'global': post_object(rng, ids) if rng.random() < .25 else None}
        elif function == 'update_post_cache':
            n = rng.randint(0, 4)
            posts, ids = [], []
            for _ in range(n):
                pid = rng.choice([9100001, 9100002, 9100003, hx('9100004'), 9100001])
                flt = rng.choice([None, 'raw', 'display', ''])
                props = [('ID', pid), ('post_title', hx(rng.choice(POST_TEXT))), ('post_parent', rng.choice([0, hx('5'), 7])),
                         ('post_status', hx('publish'))]
                if flt is not None:
                    props.append(('filter', hx(flt)))
                posts.append({'obj': {'class': rng.choice(['WP_Post', 'stdClass']), 'props': tarr(props)}})
                ids.append(int(pid['hex'] and bytes.fromhex(pid['hex']).decode()) if isinstance(pid, dict) else pid)
            pre = [{'id': i, 'title': 'OLD'.encode().hex()} for i in rng.sample([9100001, 9100002, 9100003], rng.randint(0, 2))]
            probe = sorted(set(ids + [p['id'] for p in pre] + [9100003]))
            item = {'objs': posts, 'precache': pre, 'probe': probe}
        elif function == 'clean_attachment_cache':
            prime = rng.sample([9100001, 9100002, 9100003], rng.randint(1, 3))
            item = {'prime': prime, 'id': rng.choice([rng.choice(prime), hx(str(prime[0])), 9100009, 0, -9100001, None, True]),
                    'clean_terms': rng.random() < .5, 'suspend': rng.random() < .25}
        elif function == 'update_postmeta_cache':
            primed = [{'id': i, 'key': 'color'.encode().hex(), 'value': 'red'.encode().hex()}
                      for i in rng.sample([9100001, 9100002], rng.randint(0, 2))]
            ids = rng.choice([
                {'array': [[0, 9100001], [1, 9100002], [2, 9100003]]}, {'array': [[0, hx('9100003')], [1, 9100001]]},
                {'array': [[0, 9100003], [1, 9100003]]}, tarr([]), hx('9100001,9100002'), 9100003, None, False,
                {'array': [[0, 0], [1, -5]]}])
            item = {'ids': ids, 'primed': primed, 'touched': [9100001, 9100002, 9100003]}
        elif function == 'wp_create_initial_post_meta':
            item = {'pre': len(out) == 1}
        elif function in ('wp_get_attachment_url', 'wp_get_original_image_url'):
            posts, ids = url_set(rng)
            item = {'posts': posts, 'id': rng.choice(ids + ids + [9200001, 0]), 'upload': url_upload(rng),
                    'global': post_object(rng, ids) if rng.random() < .25 else None}
        elif function == 'wpdb::prepare':
            item = prepare_program(rng)
        elif function in ('wpdb::esc_like', 'wpdb::quote_identifier', 'wpdb::_escape_identifier_value',
                          'wpdb::_weak_escape', 'wpdb::check_ascii', 'wpdb::parse_db_host'):
            alphabet = ['a', 'Z', '0', '1', '9', '_', '%', '\\', "'", '"', '`', '\n', ' ', '\u00e9', '\x00', '\x1a', '-', '.']
            if function == 'wpdb::parse_db_host':
                alphabet = ['localhost', '127.0.0.1', ':', ':', '/', '[', ']', '3306', '0', 'ab', 'ff', '::1', 'tmp/mysql.sock', '.', '99999999999999999999', '-', ' ', 'x']
            item = {'hex': pieces(rng, alphabet, 7).hex()}
        elif function.startswith('wpdb::'):
            item = wpdb_api_program(rng, function)
        elif function == 'wp_queue_posts_for_term_meta_lazyload':
            types = ['post', 'page', 'attachment', 'wp_template', 'wp_template_part', 'wp_block', 'nope', 'nav_menu_item', 'revision']
            posts = [{'id': rng.randint(900000, 900040), 'type': rng.choice(types).encode().hex(), 'kind': rng.choice(['post', 'post', 'post', 'array', 'int'])}
                     for _ in range(rng.randint(0, 6))]
            cache = []
            for post in posts:
                for tax in ('category', 'post_tag', 'post_format', 'wp_theme', 'nav_menu'):
                    if rng.random() < .45:
                        terms = [rng.choice([rng.randint(1, 30), {'s': str(rng.randint(1, 30))}, {'o': rng.randint(1, 30)}, 'junk']) for _ in range(rng.randint(0, 3))]
                        cache.append({'taxonomy': tax.encode().hex(), 'post_id': post['id'], 'terms': terms, 'raw': rng.random() < .1})
            item = {'posts': posts, 'cache': cache}
        elif function == 'WP_Rewrite::mod_rewrite_rules':
            h = lambda text: text.encode().hex()
            item = {'structure': h(rng.choice(PT_STRUCTURES)),
                    'home': h(rng.choice(['http://example.test', 'http://example.test/', 'http://example.test/blog', 'http://example.test/blog/', 'https://example.test:8080/a/b',
                                          'http://example.test/x?y=1', 'http://example.test/sub/dir/'])),
                    'external': [[h(rng.choice(['^x/(.+?)/y$', 'wp-content/.+?/z', '^plain$'])), h(rng.choice(['x.php?a=$1', 'y.php', 'wp-admin/z.php?q=1']))] for _ in range(rng.choice([0, 0, 1, 2]))],
                    'filter': rng.choice([None, None, h('#extra\n')]), 'deprecated': rng.random() < .25}
        elif function.startswith(('WP_User::', 'WP_Rewrite::')):
            item = user_rewrite_program(rng, function)
        elif function == 'add_rewrite_endpoint':
            item = rewrite_program(rng)
        elif function == '_wp_filter_taxonomy_base':
            item = {'hex': pieces(rng, TAXBASE, 4).hex()}
        elif function in ('register_post_type', 'unregister_post_type', 'create_initial_post_types'):
            item = post_type_program(rng, function)
        elif function in ('taxonomy_exists', 'is_taxonomy_hierarchical'):
            vals = [
                {'hex': b'category'.hex()}, {'hex': b'post_tag'.hex()},
                {'hex': b'nav_menu'.hex()}, {'hex': b'link_category'.hex()},
                {'hex': b'post_format'.hex()}, {'hex': b'wp_theme'.hex()},
                {'hex': b'wp_template_part_area'.hex()}, {'hex': b'wp_pattern_category'.hex()},
                {'hex': b'nonexistent'.hex()}, {'hex': b''.hex()},
                0, 1, True, False, None, {'array': []},
            ]
            item = {'taxonomy': rng.choice(vals)}
        elif function == 'is_taxonomy_viewable':
            if rng.random() < 0.25:
                item = {'obj_publicly_queryable': rng.choice([True, False])}
            else:
                vals = [
                    {'hex': b'category'.hex()}, {'hex': b'post_tag'.hex()},
                    {'hex': b'nav_menu'.hex()}, {'hex': b'post_format'.hex()},
                    {'hex': b'wp_theme'.hex()}, {'hex': b'wp_pattern_category'.hex()},
                    {'hex': b'unknown'.hex()}, {'hex': b''.hex()}, 0, False,
                ]
                item = {'taxonomy': rng.choice(vals)}
        elif function == 'get_taxonomies':
            arg_opts = [
                {'array': []},
                {'array': [[{'hex': b'public'.hex()}, True]]},
                {'array': [[{'hex': b'public'.hex()}, False]]},
                {'array': [[{'hex': b'hierarchical'.hex()}, True]]},
                {'array': [[{'hex': b'show_ui'.hex()}, True]]},
                {'array': [[{'hex': b'show_in_rest'.hex()}, True]]},
                {'array': [[{'hex': b'public'.hex()}, True], [{'hex': b'hierarchical'.hex()}, False]]},
                {'array': [[{'hex': b'public'.hex()}, False], [{'hex': b'show_ui'.hex()}, True]]},
            ]
            item = {
                'args': rng.choice(arg_opts),
                'output': rng.choice(['names', 'objects']).encode().hex(),
                'operator': rng.choice(['and', 'or', 'not']).encode().hex(),
            }
        elif function == 'is_object_in_taxonomy':
            obj_types = [
                {'hex': b'post'.hex()}, {'hex': b'page'.hex()},
                {'hex': b'nav_menu_item'.hex()}, {'hex': b'link'.hex()},
                {'hex': b'wp_template'.hex()}, {'hex': b'wp_block'.hex()},
                {'hex': b'unknown'.hex()},
                {'array': [[0, {'hex': b'post'.hex()}], [1, {'hex': b'wp_block'.hex()}]]},
            ]
            taxes = [
                {'hex': b'category'.hex()}, {'hex': b'post_tag'.hex()},
                {'hex': b'post_format'.hex()}, {'hex': b'nav_menu'.hex()},
                {'hex': b'link_category'.hex()}, {'hex': b'wp_theme'.hex()},
                {'hex': b'wp_pattern_category'.hex()}, {'hex': b'unknown'.hex()},
            ]
            item = {'object_type': rng.choice(obj_types), 'taxonomy': rng.choice(taxes)}
        elif function == 'register_taxonomy':
            names = [
                'genre', 'book_author', 'topic', '',
                'a' * 33, 'x' * 32, 'my_custom_tax',
            ]
            obj_types = [
                {'hex': b'post'.hex()},
                {'array': [[0, {'hex': b'post'.hex()}], [1, {'hex': b'page'.hex()}], [2, {'hex': b'post'.hex()}]]},
                {'hex': b'page'.hex()},
            ]
            args_opts = [
                {'array': []},
                {'array': [[{'hex': b'hierarchical'.hex()}, True], [{'hex': b'label'.hex()}, {'hex': b'Genres'.hex()}]]},
                {'array': [[{'hex': b'public'.hex()}, False], [{'hex': b'show_ui'.hex()}, True], [{'hex': b'show_in_rest'.hex()}, True]]},
                {'array': [[{'hex': b'public'.hex()}, True], [{'hex': b'query_var'.hex()}, {'hex': b'custom_qv'.hex()}], [{'hex': b'show_admin_column'.hex()}, True]]},
                {'array': [[{'hex': b'public'.hex()}, False], [{'hex': b'show_ui'.hex()}, False], [{'hex': b'show_in_menu'.hex()}, True]]},
                {'hex': b'hierarchical=1&public=0&show_ui=1'.hex()},
            ]
            fd = rng.choice([None, 'Filtered description'])
            item = {
                'taxonomy': rng.choice(names).encode().hex(),
                'object_type': rng.choice(obj_types),
                'args': rng.choice(args_opts),
                'filter_desc': fd.encode().hex() if fd is not None else None,
            }
        elif function == 'unregister_taxonomy':
            cases = [
                ({'hex': b'category'.hex()}, False),
                ({'hex': b'post_tag'.hex()}, False),
                ({'hex': b'nonexistent'.hex()}, False),
                ({'hex': b'custom_unreg'.hex()}, True),
                ({'hex': b'custom_unreg_2'.hex()}, False),
                (123, False),
            ]
            tax, pre = rng.choice(cases)
            item = {'taxonomy': tax, 'pre_register': pre}
        elif function in ('register_taxonomy_for_object_type', 'unregister_taxonomy_for_object_type'):
            taxes = ['category', 'post_tag', 'wp_theme', 'nonexistent']
            ots = ['post', 'page', 'attachment', 'wp_template', 'nonexistent_pt']
            item = {
                'taxonomy': rng.choice(taxes).encode().hex(),
                'object_type': rng.choice(ots).encode().hex(),
            }
        elif function == '_get_custom_object_labels':
            names = ['genre', 'topic', 'book']
            lbls = [None, {'hex': b'Genres'.hex()}, {'hex': b''.hex()}]
            labels_opts = [
                {'array': []},
                {'array': [[{'hex': b'name'.hex()}, {'hex': b'Custom Name'.hex()}]]},
                {'array': [[{'hex': b'name'.hex()}, {'hex': b'Books'.hex()}], [{'hex': b'singular_name'.hex()}, {'hex': b'Book'.hex()}]]},
                {'array': [[{'hex': b'menu_name'.hex()}, {'hex': b'Menu Books'.hex()}]]},
            ]
            defaults = {
                'array': [
                    [{'hex': b'name'.hex()}, {'array': [[0, {'hex': b'Tags'.hex()}], [1, {'hex': b'Categories'.hex()}]]}],
                    [{'hex': b'singular_name'.hex()}, {'array': [[0, {'hex': b'Tag'.hex()}], [1, {'hex': b'Category'.hex()}]]}],
                    [{'hex': b'all_items'.hex()}, {'array': [[0, {'hex': b'All Tags'.hex()}], [1, {'hex': b'All Categories'.hex()}]]}],
                    [{'hex': b'parent_item'.hex()}, {'array': [[0, None], [1, {'hex': b'Parent Category'.hex()}]]}],
                ]
            }
            item = {
                'name': rng.choice(names).encode().hex(),
                'label': rng.choice(lbls),
                'hierarchical': rng.choice([True, False]),
                'labels': rng.choice(labels_opts),
                'defaults': defaults,
            }
        elif function == 'get_taxonomy_labels':
            names = ['genre', 'topic', 'category']
            lbls = [None, {'hex': b'Topics'.hex()}]
            labels_opts = [
                {'array': []},
                {'array': [[{'hex': b'name'.hex()}, {'hex': b'Genres'.hex()}], [{'hex': b'singular_name'.hex()}, {'hex': b'Genre'.hex()}]]},
                {'array': [[{'hex': b'template_name'.hex()}, {'hex': b'Custom Archive'.hex()}]]},
            ]
            ov = rng.choice([None, 'Overridden All'])
            item = {
                'name': rng.choice(names).encode().hex(),
                'label': rng.choice(lbls),
                'hierarchical': rng.choice([True, False]),
                'labels': rng.choice(labels_opts),
                'helps': rng.choice([None, {'hex': b'Use commas'.hex()}]),
                'no_tagcloud': rng.choice([None, {'hex': b'Nothing here'.hex()}]),
                'filter_override': ov.encode().hex() if ov is not None else None,
            }
        elif function == 'register_term_meta':
            taxes = ['', 'category', 'post_tag', 'genre']
            keys = ['color', 'icon', 'sort_order', '']
            args_opts = [
                {'array': []},
                {'array': [[{'hex': b'type'.hex()}, {'hex': b'string'.hex()}], [{'hex': b'single'.hex()}, True]]},
                {'array': [[{'hex': b'type'.hex()}, {'hex': b'integer'.hex()}], [{'hex': b'default'.hex()}, 5], [{'hex': b'single'.hex()}, True]]},
                {'array': [[{'hex': b'show_in_rest'.hex()}, True]]},
            ]
            item = {
                'taxonomy': rng.choice(taxes).encode().hex(),
                'meta_key': rng.choice(keys).encode().hex(),
                'args': rng.choice(args_opts),
            }
        elif function == 'unregister_term_meta':
            taxes = ['', 'category', 'post_tag']
            keys = ['color', 'icon', 'missing_key']
            item = {
                'taxonomy': rng.choice(taxes).encode().hex(),
                'meta_key': rng.choice(keys).encode().hex(),
                'pre_register': rng.choice([True, False]),
            }
        elif function == 'sanitize_term_field':
            fields = ['name', 'slug', 'description', 'term_id', 'parent', 'count', 'term_group', 'term_taxonomy_id', 'object_id']
            field = rng.choice(fields)
            if field in ('term_id', 'parent', 'count', 'term_group', 'term_taxonomy_id', 'object_id'):
                val = rng.choice([-5, 0, 1, 42, {'hex': b'17'.hex()}, {'hex': b'-3'.hex()}, {'hex': b'abc'.hex()}])
            else:
                val = {'hex': rng.choice([
                    'Hello World', '<b>Bold & "quoted"</b>', "It's a 'test' <script>",
                    'plain-slug', 'line1\r\nline2', '',
                ]).encode().hex()}
            ctx = rng.choice(['raw', 'edit', 'db', 'display', 'rss', 'attribute', 'js', 'EDIT', 'other'])
            suf = rng.choice([None, '-filtered']) if (ctx.lower() == 'db' and field == 'slug') else None
            item = {
                'field': field.encode().hex(),
                'value': val,
                'term_id': rng.choice([0, 1, 42]),
                'taxonomy': rng.choice(['category', 'post_tag']).encode().hex(),
                'context': ctx.encode().hex(),
                'nicename_suffix': suf.encode().hex() if suf is not None else None,
            }
        elif function == 'sanitize_term':
            term = {
                'array': [
                    [{'hex': b'term_id'.hex()}, rng.choice([1, -2, 10])],
                    [{'hex': b'name'.hex()}, {'hex': rng.choice(['News & Events', '<b>Tag</b>', "O'Reilly"]).encode().hex()}],
                    [{'hex': b'slug'.hex()}, {'hex': b'news-events'.hex()}],
                    [{'hex': b'description'.hex()}, {'hex': b'A <a href="x">desc</a> & more'.hex()}],
                    [{'hex': b'parent'.hex()}, rng.choice([0, -1, 5])],
                    [{'hex': b'count'.hex()}, rng.choice([0, 3, -4])],
                ]
            }
            item = {
                'term': term,
                'as_object': rng.choice([True, False]),
                'taxonomy': rng.choice(['category', 'post_tag']).encode().hex(),
                'context': rng.choice(['raw', 'edit', 'db', 'display', 'rss', 'attribute', 'js']).encode().hex(),
            }
        elif function == 'get_term_field':
            if rng.random() < 0.2:
                term = None
            else:
                term = {
                    'array': [
                        [{'hex': b'term_id'.hex()}, 7],
                        [{'hex': b'taxonomy'.hex()}, {'hex': b'category'.hex()}],
                        [{'hex': b'name'.hex()}, {'hex': b'Tech & "Science"'.hex()}],
                        [{'hex': b'slug'.hex()}, {'hex': b'tech-science'.hex()}],
                        [{'hex': b'description'.hex()}, {'hex': b'<p>About tech</p>'.hex()}],
                        [{'hex': b'parent'.hex()}, 2],
                    ]
                }
            item = {
                'field': rng.choice(['name', 'slug', 'description', 'parent', 'nonexistent']).encode().hex(),
                'term': term,
                'context': rng.choice(['raw', 'display', 'edit', 'attribute', 'js']).encode().hex(),
            }
        elif function == 'get_term_to_edit':
            if rng.random() < 0.2:
                term = None
            else:
                term = {
                    'array': [
                        [{'hex': b'term_id'.hex()}, 7],
                        [{'hex': b'taxonomy'.hex()}, {'hex': b'category'.hex()}],
                        [{'hex': b'name'.hex()}, {'hex': b'Tech & "Science"'.hex()}],
                        [{'hex': b'slug'.hex()}, {'hex': b'tech-science'.hex()}],
                        [{'hex': b'description'.hex()}, {'hex': b'<p>About & tech</p>'.hex()}],
                        [{'hex': b'parent'.hex()}, -3],
                    ]
                }
            item = {'term': term, 'taxonomy': rng.choice(['category', 'post_tag']).encode().hex()}
        elif function == 'term_is_ancestor_of':
            nodes = [
                {'id': 10, 'parent': 0},
                {'id': 20, 'parent': 10},
                {'id': 30, 'parent': 20},
                {'id': 40, 'parent': 10},
                {'id': 50, 'parent': 0},
            ]
            ids = [0, 10, 20, 30, 40, 50, 99]
            item = {'term1': rng.choice(ids), 'term2': rng.choice(ids), 'nodes': nodes}
        elif function == '_get_term_children':
            trees = [
                [],
                [
                    {'id': 10, 'parent': 0},
                    {'id': 20, 'parent': 10},
                    {'id': 30, 'parent': 20},
                    {'id': 40, 'parent': 10},
                    {'id': 50, 'parent': 0},
                    {'id': 60, 'parent': 50},
                ],
            ]
            item = {'term_id': rng.choice([0, 10, 20, 30, 50, 99]), 'nodes': rng.choice(trees)}
        elif function == 'wp_defer_term_counting':
            seqs = [
                [None],
                [True, None, False, None],
                [False, True, True, None, False],
                [None, True, False, True, None],
            ]
            item = {'steps': rng.choice(seqs)}
        elif function == 'wp_cache_set_terms_last_changed':
            prev = rng.choice([None, '0.10000000 1600000000', '0.50000000 1700000000'])
            item = {'prev': prev.encode().hex() if prev is not None else None}
        elif function == 'wp_check_term_meta_support_prefilter':
            item = {
                'db_version': rng.choice([30000, 34369, 34370, 34371, 60000]),
                'check': rng.choice([None, True, False, 123, {'hex': b'ok'.hex()}]),
            }
        elif function == 'wp_get_split_terms':
            opt = rng.choice([
                {'array': []},
                {'array': [[10, {'array': [[{'hex': b'category'.hex()}, 101], [{'hex': b'post_tag'.hex()}, 102]]}], [20, {'array': [[{'hex': b'category'.hex()}, 201]]}]]},
            ])
            item = {'split_terms': opt, 'old_term_id': rng.choice([0, 10, 20, 30])}
        elif function == 'wp_get_split_term':
            opt = rng.choice([
                {'array': []},
                {'array': [[10, {'array': [[{'hex': b'category'.hex()}, 101], [{'hex': b'post_tag'.hex()}, 102]]}], [20, {'array': [[{'hex': b'category'.hex()}, 201]]}]]},
            ])
            item = {
                'split_terms': opt,
                'old_term_id': rng.choice([0, 10, 20, 30]),
                'taxonomy': rng.choice(['category', 'post_tag', 'nav_menu']).encode().hex(),
            }
        elif function == 'update_term_cache':
            terms = [
                {'term_id': 901, 'name': b'Alpha'.hex(), 'object_id': 55},
                {'term_id': 902, 'name': b'Beta'.hex(), 'object_id': None},
                {'term_id': 901, 'name': b'AlphaDuplicate'.hex(), 'object_id': 77},
            ]
            item = {'terms': rng.choice([[], terms]), 'query_id': rng.choice([901, 902, 999])}
        elif function == 'create_initial_taxonomies':
            item = {'run': len(out)}
        elif function in ('get_term', 'wp_get_term_taxonomy_parent_id', 'is_term_publicly_viewable',
                          'get_object_term_cache', 'clean_object_term_cache'):
            taxes = ['category', 'post_tag', 'nav_menu', 'link_category', 'post_format']
            names = ['Plain', 'A &amp; B', 'Quote "x"', "O'Neil", '<b>bold</b>', 'caf\u00e9', '']
            primed = []
            for k in range(rng.randrange(1, 5)):
                primed.append({'id': 8101 + k, 'taxonomy': rng.choice(taxes).encode().hex(),
                               'name': rng.choice(names).encode().hex(), 'parent': rng.choice([0, 0, 8101, 5])})
            tax_hex = lambda: rng.choice(taxes + ['nonexistent']).encode().hex()
            pid = lambda: rng.choice([p['id'] for p in primed])
            rels = [{'id': 7001 + k, 'taxonomy': rng.choice(taxes).encode().hex(),
                     'ids': [rng.choice([p['id'] for p in primed]) for _ in range(rng.randrange(0, 3))]}
                    for k in range(rng.randrange(1, 4))]
            if function == 'get_term':
                kind = rng.choice(['id', 'id', 'obj', 'wpterm', 'rawobj', 'empty'])
                filt = rng.choice(['raw', 'display', 'edit', 'db', 'attribute', 'js', 'rss', 'bogus']).encode().hex()
                if kind == 'empty':
                    term = {'id': 0}
                elif kind == 'id':
                    term = {'id': pid()}
                else:
                    t = rng.choice(primed)
                    spec = {'id': t['id'], 'taxonomy': t['taxonomy'], 'name': rng.choice(names).encode().hex(),
                            'parent': t['parent']}
                    if kind == 'wpterm':
                        spec['wp_term'] = True
                    if kind == 'rawobj':
                        spec['filter'] = b'display'.hex()
                    term = {'object': spec}
                tax = rng.choice(['', '', 'category', 'post_tag', 'nonexistent'])
                if kind == 'id' and tax in ('', 'nonexistent'):
                    pass
                elif kind == 'id' and tax not in [bytes.fromhex(p['taxonomy']).decode() for p in primed if p['id'] == term['id']]:
                    tax = bytes.fromhex(next(p['taxonomy'] for p in primed if p['id'] == term['id'])).decode()
                item = {'primed': primed, 'term': term, 'taxonomy': tax.encode().hex(), 'filter': filt}
            elif function == 'wp_get_term_taxonomy_parent_id':
                t = rng.choice(primed)
                tax = rng.choice([t['taxonomy'], t['taxonomy'], b''.hex(), b'nonexistent'.hex()])
                item = {'primed': primed, 'term_id': rng.choice([t['id'], t['id'], 0]), 'taxonomy': tax}
            elif function == 'is_term_publicly_viewable':
                t = rng.choice(primed)
                if rng.random() < .5:
                    term = {'id': t['id']}
                else:
                    term = {'object': {'id': t['id'], 'taxonomy': t['taxonomy'], 'name': t['name'], 'parent': 0,
                                       'wp_term': rng.random() < .5}}
                item = {'primed': primed, 'term': term}
            elif function == 'get_object_term_cache':
                same = rng.choice(taxes).encode().hex()
                for row in primed + rels:
                    row['taxonomy'] = same
                r = rng.choice(rels)
                item = {'primed': primed, 'rel': rels, 'id': rng.choice([r['id'], r['id'], 7999]),
                        'taxonomy': same}
            else:
                oids = rng.choice([[r['id'] for r in rels], [rels[0]['id']], rels[0]['id'], [9999]])
                item = {'rel': rels, 'object_ids': oids, 'suspend': rng.random() < .2,
                        'object_type': rng.choice(['post', 'page', 'nav_menu_item', 'attachment', 'nope']).encode().hex()}
        elif function == 'wp_lazyload_term_meta':
            item = {'term_ids': rng.choice([[], [1], [1, 2, 3], [5, 2, 5, 8]])}
        else:
            code = rng.choice(CODES)
            if rng.random() < .3:
                code = {'hex': rng.choice([str(code), f' {code}', f'{code}abc', 'abc', '', f'{code}.9', '0x1f4',
                                           '1e2', f'+{code}']).encode().hex()}
            item = {'code': code}
        out.append(item)
    if function == 'wp_unique_prefixed_id':
        for item in out:
            item.pop('_after', None)
    return out
