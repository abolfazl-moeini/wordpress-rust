//! `wprs vectors <function>`: replay oracle vectors read as JSON lines from
//! stdin and write one JSON result per line to stdout.
//!
//! To add a vector, add one line to `VECTORS` (keep it next to related names)
//! and, if it needs more than a call, a small function below the table.

use serde_json::{Value as Json, json};
use std::error::Error;

type Result<T> = std::result::Result<T, Box<dyn Error>>;
type Replay = fn(&str, Json) -> Result<Json>;

/// Every replayable function, by the name the oracle script passes.
const VECTORS: &[(&str, Replay)] = &[
    // Theme JSON and global styles.
    ("theme-css-front", theme_css_front),
    ("theme-css-styles", theme_css_styles),
    ("theme-css-body", |_, input| {
        Ok(json!(wprs_theme::stylesheet::body(&merged_theme(input)?)?))
    }),
    ("theme-css-root-layout", |_, input| {
        Ok(json!(wprs_theme::stylesheet::root_layout(&merged_theme(
            input
        )?)?))
    }),
    ("theme-css-presets", |_, input| {
        Ok(json!(wprs_theme::stylesheet::presets(&merged_theme(
            input
        )?)?))
    }),
    ("theme-css-variables", |_, input| {
        Ok(json!(wprs_theme::stylesheet::variables(&merged_theme(
            input
        )?)?))
    }),
    ("theme-json", |_, input| {
        Ok(wprs_theme::theme_json::resolve(input)?)
    }),
    ("theme-json-constants", |_, _| {
        Ok(wprs_theme::theme_json::constants().clone())
    }),
    ("theme-pattern", theme_pattern),
    // HTML API and blocks.
    ("WP_HTML_Decoder::decode", |_, input| {
        Ok(crate::html_vectors::replay(input)?)
    }),
    ("WP_HTML_Tag_Processor::next_token", |_, input| {
        Ok(crate::tag_vectors::replay(input)?)
    }),
    ("do_blocks", |_, input| {
        Ok(crate::render_vectors::replay(input)?)
    }),
    ("filter_block_content", |_, input| {
        Ok(crate::block_vectors::replay_filter(input)?)
    }),
    ("parse_blocks", |_, input| {
        Ok(crate::block_vectors::replay(input)?)
    }),
    // Formatting.
    ("wptexturize", texturize),
    ("wpautop", texturize),
    ("shortcode_unautop", texturize),
    ("capital_P_dangit", texturize),
    ("ent2ncr", texturize),
    ("convert_chars", texturize),
    ("wp_trim_words", texturize),
    ("convert_smilies", texturize),
    // formatting.php string helpers.
    ("trailingslashit", strings),
    ("untrailingslashit", strings),
    ("backslashit", strings),
    ("zeroise", strings),
    ("sanitize_hex_color", strings),
    ("sanitize_hex_color_no_hash", strings),
    ("maybe_hash_hex_color", strings),
    ("tag_escape", strings),
    ("sanitize_mime_type", strings),
    ("sanitize_locale_name", strings),
    ("seems_utf8", strings),
    ("wp_basename", strings),
    ("url_shorten", strings),
    ("convert_invalid_entities", strings),
    ("remove_accents", strings),
    ("utf8_uri_encode", strings),
    ("_split_str_by_whitespace", strings),
    ("normalize_whitespace", strings),
    ("wp_make_link_relative", strings),
    ("sanitize_sql_orderby", strings),
    ("wp_html_excerpt", strings),
    ("sanitize_key", strings),
    ("links_add_target", url),
    ("htmlentities2", url),
    ("esc_textarea", url),
    ("esc_xml", url),
    ("esc_js", url),
    ("wp_specialchars_decode", url),
    ("wp_slash", url),
    ("wp_unslash", url),
    ("stripslashes_deep", url),
    ("stripslashes_from_strings_only", url),
    ("urlencode_deep", url),
    ("rawurlencode_deep", url),
    ("urldecode_deep", url),
    ("map_deep", url),
    ("WP_Http::make_absolute_url", url),
    ("links_add_base_url", url),
    ("_links_add_base", url),
    ("wp_parse_str", url),
    ("sanitize_title_for_query", url),
    ("balanceTags", url),
    ("human_time_diff", url),
    ("wp_targeted_link_rel_callback", url),
    ("wp_targeted_link_rel", url),
    ("sanitize_trackback_urls", url),
    ("iso8601_timezone_to_offset", url),
    ("iso8601_to_datetime", url),
    ("format_to_edit", url),
    ("format_for_editor", url),
    ("wp_pre_kses_less_than_callback", url),
    ("_wp_iso_convert", url),
    ("wp_iso_descrambler", url),
    ("_wp_emoji_list", url),
    ("wp_encode_emoji", url),
    ("wp_staticize_emoji", url),
    ("wp_staticize_emoji_for_email", url),
    ("get_gmt_from_date", url),
    ("get_date_from_gmt", url),
    ("wp_sprintf", url),
    ("wp_sprintf_l", url),
    ("sanitize_file_name", url),
    ("esc_sql", url),
    ("wp_init_targeted_link_rel_filters", url),
    ("wp_remove_targeted_link_rel_filters", url),
    ("wp_pre_kses_block_attributes", url),
    ("wp_kses_version", url),
    ("wp_kses_stripslashes", url),
    ("wp_kses_html_error", url),
    ("wp_kses_array_lc", url),
    ("_wp_add_global_attributes", url),
    ("_wp_kses_decode_entities_chr", url),
    ("_wp_kses_decode_entities_chr_hexdec", url),
    ("wp_kses_named_entities", url),
    ("wp_kses_xml_named_entities", url),
    ("wp_kses_normalize_entities2", url),
    ("wp_kses_normalize_entities3", url),
    ("_wp_kses_allow_note_mention_span", url),
    ("_wp_kses_sanitize_note_mention_classes", url),
    ("_wp_kses_restricts_attribute_values", url),
    ("_wp_kses_directive_binds_value_restricted_attribute", url),
    ("_wp_kses_allow_pdf_objects", url),
    ("wp_kses_check_attr_val", url),
    ("safecss_filter_attr", url),
    ("wp_kses_allowed_html", url),
    ("wp_kses_hook", url),
    ("wp_kses_attr_check", url),
    ("wp_kses_attr", url),
    ("wp_kses_split2", url),
    ("_wp_kses_split_callback", url),
    ("wp_kses_split", url),
    ("wp_kses", url),
    ("wp_kses_post", url),
    ("wp_kses_post_deep", url),
    ("wp_filter_kses", url),
    ("wp_filter_post_kses", url),
    ("wp_filter_nohtml_kses", url),
    ("kses_init_filters", url),
    ("kses_remove_filters", url),
    ("kses_init", url),
    ("wp_rel_callback", url),
    ("wp_rel_nofollow_callback", url),
    ("wp_rel_nofollow", url),
    ("wp_rel_ugc", url),
    ("get_url_in_content", url),
    ("antispambot", url),
    // Context-free functions.php helpers.
    ("is_serialized", functions_php),
    ("is_serialized_string", functions_php),
    ("bool_from_yn", functions_php),
    ("wp_is_stream", functions_php),
    ("wp_normalize_path", functions_php),
    ("path_is_absolute", functions_php),
    ("path_join", functions_php),
    ("validate_file", functions_php),
    ("wp_is_uuid", functions_php),
    ("get_status_header_desc", functions_php),
    ("wp_get_mime_types", functions_php),
    ("wp_get_ext_types", functions_php),
    ("wp_check_filetype", functions_php),
    ("wp_ext2type", functions_php),
    ("wp_get_default_extension_for_mime_type", functions_php),
    ("wp_is_heic_image_mime_type", functions_php),
    ("wp_fuzzy_number_match", functions_php),
    ("human_readable_duration", functions_php),
    ("wp_parse_list", functions_php),
    ("_wp_to_kebab_case", functions_php),
    ("number_format_i18n", functions_php),
    ("size_format", functions_php),
    ("wp_parse_id_list", functions_php),
    ("wp_is_numeric_array", functions_php),
    ("wp_array_slice_assoc", functions_php),
    ("_wp_array_get", functions_php),
    ("_wp_array_set", functions_php),
    ("wp_checkdate", functions_php),
    ("wp_list_pluck", functions_php),
    ("maybe_serialize", functions_php),
    ("maybe_unserialize", functions_php),
    ("wp_filter_object_list", functions_php),
    ("wp_list_filter", functions_php),
    ("__return_true", functions_php),
    ("__return_false", functions_php),
    ("__return_zero", functions_php),
    ("__return_empty_array", functions_php),
    ("__return_null", functions_php),
    ("__return_empty_string", functions_php),
    ("_cleanup_header_comment", functions_php),
    ("_wp_mysql_week", functions_php),
    ("get_tag_regex", functions_php),
    ("wp_unique_id", functions_php),
    ("wp_unique_prefixed_id", functions_php),
    ("wp_unique_id_from_values", functions_php),
    ("_deprecated_function", functions_php),
    ("_deprecated_constructor", functions_php),
    ("_deprecated_class", functions_php),
    ("_deprecated_file", functions_php),
    ("_deprecated_argument", functions_php),
    ("_deprecated_hook", functions_php),
    ("_doing_it_wrong", functions_php),
    ("wp_has_noncharacters", functions_php),
    ("_wp_has_noncharacters_fallback", functions_php),
    ("_wp_scan_utf8", functions_php),
    ("_wp_is_valid_utf8_fallback", functions_php),
    ("_wp_scrub_utf8_fallback", functions_php),
    ("_wp_utf8_codepoint_count", functions_php),
    ("_wp_utf8_codepoint_span", functions_php),
    ("_wp_utf8_encode_fallback", functions_php),
    ("_wp_utf8_decode_fallback", functions_php),
    ("_wp_filter_build_unique_id", functions_php),
    ("plugin_basename", functions_php),
    ("wp_register_plugin_realpath", functions_php),
    ("plugin_dir_path", functions_php),
    ("plugin_dir_url", functions_php),
    ("plugins_url", functions_php),
    ("register_activation_hook", functions_php),
    ("register_deactivation_hook", functions_php),
    ("register_uninstall_hook", functions_php),
    ("add_action", functions_php),
    ("remove_action", functions_php),
    ("remove_all_actions", functions_php),
    ("has_action", functions_php),
    ("current_action", functions_php),
    ("doing_action", functions_php),
    ("apply_filters_ref_array", functions_php),
    ("do_action_ref_array", functions_php),
    ("_wp_call_all_hook", functions_php),
    ("apply_filters_deprecated", functions_php),
    ("do_action_deprecated", functions_php),
    ("_wp_json_convert_string", functions_php),
    ("_wp_json_sanity_check", functions_php),
    ("_http_build_query", functions_php),
    ("remove_query_arg", functions_php),
    ("wp_removable_query_args", functions_php),
    ("add_magic_quotes", functions_php),
    ("wp_parse_args", functions_php),
    ("wp_recursive_ksort", functions_php),
    ("wp_list_sort", functions_php),
    ("wp_extract_urls", functions_php),
    ("_wp_json_prepare_data", functions_php),
    ("wp_check_jsonp_callback", functions_php),
    ("wp_json_encode", functions_php),
    ("force_ssl_admin", functions_php),
    ("wp_suspend_cache_invalidation", functions_php),
    ("_wp_timezone_choice_usort_callback", functions_php),
    ("wp_find_hierarchy_loop_tortoise_hare", functions_php),
    ("wp_find_hierarchy_loop", functions_php),
    ("_validate_cache_id", functions_php),
    ("xmlrpc_getposttitle", functions_php),
    ("xmlrpc_getpostcategory", functions_php),
    ("xmlrpc_removepostdata", functions_php),
    ("wp_get_wp_version", functions_php),
    ("is_wp_version_compatible", functions_php),
    ("is_php_version_compatible", functions_php),
    ("wp_get_default_update_php_url", functions_php),
    ("wp_get_default_update_https_url", functions_php),
    ("wp_get_update_php_url", functions_php),
    ("wp_get_update_https_url", functions_php),
    ("wp_get_direct_php_update_url", functions_php),
    ("wp_get_direct_update_https_url", functions_php),
    ("wp_get_update_php_annotation", functions_php),
    ("wp_update_php_annotation", functions_php),
    ("wp_direct_php_update_button", functions_php),
    ("wp_get_admin_notice", functions_php),
    ("wp_admin_notice", functions_php),
    ("wp_fast_hash", functions_php),
    ("wp_verify_fast_hash", functions_php),
    ("wp_timezone_string", functions_php),
    ("get_weekstartend", functions_php),
    ("wp_maybe_decline_date", functions_php),
    ("wp_date", functions_php),
    ("date_i18n", functions_php),
    ("mysql2date", functions_php),
    ("current_time", functions_php),
    ("is_new_day", functions_php),
    ("wp_get_raw_referer", functions_php),
    ("wp_referer_field", functions_php),
    ("wp_nonce_url", functions_php),
    ("wp_nonce_field", functions_php),
    ("mbstring_binary_safe_encoding", functions_php),
    ("reset_mbstring_encoding", functions_php),
    ("is_lighttpd_before_150", functions_php),
    ("apache_mod_loaded", functions_php),
    ("iis7_supports_permalinks", functions_php),
    ("_mce_set_direction", functions_php),
    ("_config_wp_home", functions_php),
    ("_config_wp_siteurl", functions_php),
    ("wp_is_serving_rest_request", functions_php),
    ("_device_can_upload", functions_php),
    ("wp_post_preview_js", functions_php),
    ("wp_generate_uuid4", functions_php),
    ("_wp_check_existing_file_names", functions_php),
    ("_wp_check_alternate_file_names", functions_php),
    ("wp_mkdir_p", functions_php),
    ("wp_is_writable", functions_php),
    ("win_is_writable", functions_php),
    ("wp_filesize", functions_php),
    ("wp_delete_file", functions_php),
    ("wp_delete_file_from_directory", functions_php),
    ("get_allowed_mime_types", functions_php),
    ("get_file_data", functions_php),
    ("wp_trigger_error", functions_php),
    ("wp_json_file_decode", functions_php),
    ("_get_non_cached_ids", functions_php),
    ("wp_cache_set_last_changed", functions_php),
    ("wp_cache_get_last_changed", functions_php),
    ("wp_timezone", functions_php),
    ("current_datetime", functions_php),
    ("wp_get_referer", functions_php),
    ("wp_get_original_referer", functions_php),
    ("wp_original_referer_field", functions_php),
    ("_wp_die_process_input", functions_php),
    ("_json_wp_die_handler", functions_php),
    ("_jsonp_wp_die_handler", functions_php),
    ("_xml_wp_die_handler", functions_php),
    ("_scalar_wp_die_handler", functions_php),
    ("wp_send_json", functions_php),
    ("wp_send_json_success", functions_php),
    ("wp_send_json_error", functions_php),
    ("get_temp_dir", functions_php),
    ("_wp_upload_dir", functions_php),
    ("wp_upload_dir", functions_php),
    ("wp_get_upload_dir", functions_php),
    ("wp_unique_filename", functions_php),
    ("wp_upload_bits", functions_php),
    ("recurse_dirsize", functions_php),
    ("wp_guess_url", functions_php),
    ("is_main_site", functions_php),
    ("get_main_site_id", functions_php),
    ("is_main_network", functions_php),
    ("get_main_network_id", functions_php),
    ("is_site_meta_supported", functions_php),
    ("wp_auth_check", functions_php),
    ("get_num_queries", functions_php),
    // shortcodes.php pure helpers.
    ("get_shortcode_regex", shortcodes),
    ("get_shortcode_atts_regex", shortcodes),
    ("shortcode_parse_atts", shortcodes),
    ("unescape_invalid_shortcodes", shortcodes),
    ("get_shortcode_tags_in_content", shortcodes),
    ("has_shortcode", shortcodes),
    ("strip_shortcodes", shortcodes),
    ("do_shortcodes_in_html_tags", shortcodes),
    ("do_shortcode", shortcodes),
    ("add_shortcode", shortcodes),
    ("remove_shortcode", shortcodes),
    ("remove_all_shortcodes", shortcodes),
    ("shortcode_exists", shortcodes),
    ("shortcode_atts", shortcodes),
    ("_filter_do_shortcode_context", shortcodes),
    ("apply_shortcodes", shortcodes),
    ("do_shortcode_tag", shortcodes),
    // Hooks, cache, options and transients.
    ("hooks", |_, input| Ok(crate::hook_vectors::replay(input)?)),
    ("cache", |_, input| Ok(crate::cache_vectors::replay(input)?)),
    ("options", |_, input| {
        Ok(crate::option_vectors::replay(input)?)
    }),
    ("wp_protect_special_option", option_api),
    ("form_option", option_api),
    ("register_setting", option_api),
    ("unregister_setting", option_api),
    ("get_registered_settings", option_api),
    ("filter_default_option", option_api),
    ("register_initial_settings", option_api),
    ("wp_prime_option_caches_by_group", option_api),
    ("get_network_option", option_api),
    ("add_network_option", option_api),
    ("update_network_option", option_api),
    ("delete_network_option", option_api),
    ("wp_prime_network_option_caches", option_api),
    ("wp_load_core_site_options", option_api),
    ("wp_user_settings", option_api),
    ("get_user_setting", option_api),
    ("set_user_setting", option_api),
    ("delete_user_setting", option_api),
    ("get_all_user_settings", option_api),
    ("wp_set_all_user_settings", option_api),
    ("delete_all_user_settings", option_api),
    ("transients", |_, input| {
        Ok(crate::transient_vectors::replay(input)?)
    }),
    ("autoload", |_, input| {
        Ok(crate::autoload_vectors::replay(input)?)
    }),
    ("sanitize-option", |_, input| {
        Ok(crate::sanitize_option_vectors::replay(input)?)
    }),
    // URLs and KSES.
    ("wp_allowed_protocols", url),
    ("esc_url", url),
    ("sanitize_url", url),
    ("esc_url_raw", url),
    ("wp_parse_url", url),
    ("_deep_replace", url),
    ("wp_kses_no_null", url),
    ("wp_kses_decode_entities", url),
    ("wp_kses_bad_protocol", url),
    ("wp_kses_bad_protocol_once", url),
    ("wp_kses_bad_protocol_once2", url),
    ("wp_kses_hair", url),
    ("wp_kses_hair_parse", url),
    ("wp_kses_attr_parse", url),
    ("wp_kses_one_attr", url),
    ("wp_kses_uri_attributes", url),
    ("wp_kses_data", url),
    // Escaping.
    ("wp_strip_all_tags", escaping),
    ("wp_pre_kses_less_than", escaping),
    ("_sanitize_text_fields", escaping),
    ("sanitize_text_field", escaping),
    ("sanitize_textarea_field", escaping),
    ("_wp_specialchars", escaping),
    ("_canonical_charset", escaping),
    ("esc_html", escaping),
    ("esc_attr", escaping),
    // Entities, UTF-8 and email.
    ("wp_kses_normalize_entities", entities),
    ("valid_unicode", entities),
    ("wp_check_invalid_utf8", |_, input| {
        Ok(crate::sanitize_option_vectors::replay_utf8_request(input)?)
    }),
    ("wp_is_valid_utf8", utf8),
    ("wp_scrub_utf8", utf8),
    ("_is_utf8_charset", utf8),
    ("sanitize_email", email),
    ("is_email", email),
    // Database and PHP values.
    ("db_determine_charset", db_determine_charset),
    ("db_sql_modes", db_sql_modes),
    ("stored_value", |_, input| {
        let bytes = wprs_php::encode_stored(&wprs_php::Value::from_json(input))?;
        Ok(json!(String::from_utf8(bytes)?))
    }),
    ("absint", absint),
    ("wp_validate_boolean", |_, input| {
        Ok(json!(wprs_php::wp_validate_boolean(
            &wprs_php::Value::from_json(input)
        )))
    }),
    // WXR parsing and PHP serialization reader (SPEC §5.3, §6.19).
    ("php-unserialize", php_unserialize_vector),
    ("wxr-parse", wxr_parse_vector),
];

/// Run the vectors command: one JSON value per stdin line in, one per line out.
pub fn run(function: &str) -> Result<()> {
    use std::io::{BufRead, Write};
    let replay = VECTORS
        .iter()
        .find(|(name, _)| *name == function)
        .map(|(_, replay)| *replay);
    let mut output = std::io::BufWriter::new(std::io::stdout().lock());
    for line in std::io::stdin().lock().lines() {
        let input: Json = serde_json::from_str(&line?)?;
        let Some(replay) = replay else {
            return Err(format!("Function {function} is not implemented").into());
        };
        let value = replay(function, input)?;
        let mut encoder = serde_json::Serializer::new(&mut output);
        serde::Serialize::serialize(&value, serde_stacker::Serializer::new(&mut encoder))?;
        writeln!(output)?;
    }
    output.flush()?;
    Ok(())
}

fn merged_theme(input: Json) -> Result<Json> {
    Ok(wprs_theme::theme_json::resolve(input)?["merged"].clone())
}

fn theme_css_front(_: &str, input: Json) -> Result<Json> {
    Ok(
        match wprs_theme::theme_json::resolve(input).and_then(|data| {
            Ok(json!({
                "base": wprs_theme::stylesheet::global_base(&data["merged"])?,
                "blocks": wprs_theme::stylesheet::block_node_styles(&data["merged"])?,
            }))
        }) {
            Ok(value) => value,
            Err(error) => json!({"error": error.to_string()}),
        },
    )
}

fn theme_css_styles(_: &str, input: Json) -> Result<Json> {
    Ok(
        match wprs_theme::theme_json::resolve(input)
            .and_then(|data| wprs_theme::stylesheet::styles(&data["merged"]))
        {
            Ok(css) => json!(css),
            Err(error) => json!({"error": error.to_string()}),
        },
    )
}

fn theme_pattern(_: &str, input: Json) -> Result<Json> {
    let slug = input.as_str().ok_or("theme-pattern needs a slug string")?;
    Ok(json!(wprs_theme::patterns::get(slug)?))
}

fn texturize(function: &str, input: Json) -> Result<Json> {
    Ok(crate::texturize_vectors::replay(function, input)?)
}

fn shortcodes(function: &str, input: Json) -> Result<Json> {
    Ok(crate::shortcodes_vectors::replay(function, input)?)
}

fn functions_php(function: &str, input: Json) -> Result<Json> {
    Ok(crate::functions_php_vectors::replay(function, input)?)
}

fn option_api(function: &str, input: Json) -> Result<Json> {
    Ok(crate::option_api_vectors::replay(function, &input)?)
}

fn strings(function: &str, input: Json) -> Result<Json> {
    Ok(crate::strings_vectors::replay(function, input)?)
}

fn url(function: &str, input: Json) -> Result<Json> {
    Ok(crate::url_vectors::replay(function, input)?)
}

fn escaping(function: &str, input: Json) -> Result<Json> {
    Ok(crate::escaping_vectors::replay(function, input)?)
}

fn entities(function: &str, input: Json) -> Result<Json> {
    Ok(crate::sanitize_option_vectors::replay_entities(
        function, input,
    )?)
}

fn utf8(function: &str, input: Json) -> Result<Json> {
    Ok(crate::sanitize_option_vectors::replay_utf8(
        function, input,
    )?)
}

fn email(function: &str, input: Json) -> Result<Json> {
    Ok(crate::sanitize_option_vectors::replay_email(
        function, input,
    )?)
}

fn db_determine_charset(_: &str, input: Json) -> Result<Json> {
    let wprs_php::Value::Array(array) = &wprs_php::Value::from_json(input) else {
        return Err("Database charset vector must be an array".into());
    };
    let strings = array
        .iter()
        .map(|(_, value)| match value {
            wprs_php::Value::String(bytes) => {
                std::str::from_utf8(bytes).map_err(|_| "Invalid UTF-8 in charset vector")
            }
            _ => Err("Charset vector values must be strings"),
        })
        .collect::<std::result::Result<Vec<_>, _>>()?;
    if strings.len() != 2 {
        return Err("Database charset vector needs charset/collate".into());
    }
    let (charset, collate) = wprs_db::determine_charset(strings[0], strings[1]);
    Ok(json!({"charset":charset, "collate":collate}))
}

fn db_sql_modes(_: &str, input: Json) -> Result<Json> {
    let wprs_php::Value::String(bytes) = &wprs_php::Value::from_json(input) else {
        return Err("SQL mode vector must be a string".into());
    };
    let mut modes = wprs_db::compatible_sql_modes(std::str::from_utf8(bytes)?);
    modes.sort();
    Ok(json!(modes))
}

fn absint(_: &str, input: Json) -> Result<Json> {
    Ok(match wprs_php::absint(&wprs_php::Value::from_json(input)) {
        wprs_php::Value::Int(value) => json!(value),
        wprs_php::Value::Float(value) => json!(value),
        _ => unreachable!("absint returns an int or float"),
    })
}

fn php_unserialize_vector(_: &str, input: Json) -> Result<Json> {
    let raw = input
        .as_str()
        .ok_or("php-unserialize vector expects a string")?;
    let bytes = raw.as_bytes();
    let is_ser_strict = wprs_php::is_serialized(bytes, true);
    let is_ser_loose = wprs_php::is_serialized(bytes, false);
    match wprs_php::php_unserialize(bytes) {
        Ok(val) => {
            let stored = wprs_php::encode_stored(&val)
                .ok()
                .and_then(|b| String::from_utf8(b).ok());
            Ok(json!({
                "ok": true,
                "is_serialized_strict": is_ser_strict,
                "is_serialized_loose": is_ser_loose,
                "value": crate::php_json(&val),
                "stored": stored,
            }))
        }
        Err(err) => Ok(json!({
            "ok": false,
            "is_serialized_strict": is_ser_strict,
            "is_serialized_loose": is_ser_loose,
            "error": err.to_string(),
        })),
    }
}

fn wxr_parse_vector(_: &str, input: Json) -> Result<Json> {
    let bytes = if let Some(path) = input.get("path").and_then(Json::as_str) {
        std::fs::read(path)?
    } else if let Some(xml) = input.get("xml").and_then(Json::as_str) {
        xml.as_bytes().to_vec()
    } else {
        return Err("wxr-parse vector expects {\"path\": ...} or {\"xml\": ...}".into());
    };
    match crate::wxr::parser::parse_wxr(&bytes) {
        Ok(doc) => Ok(json!({
            "ok": true,
            "data": serde_json::to_value(doc)?,
        })),
        Err(err) => Ok(json!({
            "ok": false,
            "code": err.code(),
        })),
    }
}

#[cfg(test)]
mod tests {
    use super::VECTORS;

    #[test]
    fn vector_names_are_unique() {
        let mut names: Vec<_> = VECTORS.iter().map(|(name, _)| *name).collect();
        names.sort_unstable();
        let count = names.len();
        names.dedup();
        assert_eq!(names.len(), count, "duplicate name in VECTORS");
    }
}
