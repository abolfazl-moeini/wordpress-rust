<?php
/**
 * Golden generator for WP_REST_Edit_Site_Export_Controller::export
 * (`GET /wp-block-editor/v1/export`) and `wp_generate_block_templates_export_file()`.
 *
 * Usage: wp eval-file harness/php/rest-edit-site-export-golden.php <inputs.json> <output.json>
 */

function wprs_run_edit_site_export($input) {
    $op = $input['op'];
    if ($op === 'ignored_paths') {
        $results = array();
        foreach ($input['paths'] as $path) {
            $results[$path] = wp_is_theme_directory_ignored($path);
        }
        return $results;
    }

    if ($op === 'strip_theme_attr') {
        $out = traverse_and_serialize_blocks(
            parse_blocks($input['content']),
            '_remove_theme_attribute_from_template_part_block'
        );
        return array('content' => $out);
    }

    if ($op === 'export_zip') {
        wp_set_current_user(1);
        $stylesheet = $input['stylesheet'];
        $user_theme_json = $input['user_theme_json'] ?? null;

        // Temporarily insert a user global styles post if requested.
        $created_gs_id = null;
        if (is_array($user_theme_json)) {
            $gs_id = WP_Theme_JSON_Resolver::get_user_global_styles_post_id();
            $orig_post = $gs_id ? get_post($gs_id) : null;
            if ($orig_post) {
                $orig_content = $orig_post->post_content;
                wp_update_post(array(
                    'ID'           => $gs_id,
                    'post_content' => wp_slash(wp_json_encode($user_theme_json)),
                ));
                $created_gs_id = array('id' => $gs_id, 'orig' => $orig_content);
            }
            WP_Theme_JSON_Resolver::clean_cached_data();
        } else {
            WP_Theme_JSON_Resolver::clean_cached_data();
        }

        $zip_path = wp_generate_block_templates_export_file();

        // Restore any modified user global styles post.
        if (is_array($created_gs_id)) {
            wp_update_post(array(
                'ID'           => $created_gs_id['id'],
                'post_content' => wp_slash($created_gs_id['orig']),
            ));
            WP_Theme_JSON_Resolver::clean_cached_data();
        }

        if (is_wp_error($zip_path)) {
            return array('error' => $zip_path->get_error_code(), 'message' => $zip_path->get_error_message());
        }

        $zip = new ZipArchive();
        $ok = $zip->open($zip_path);
        if ($ok !== true) {
            @unlink($zip_path);
            return array('error' => 'zip_open_failed');
        }

        $has_templates_dir = ($zip->locateName('templates/') !== false);
        $has_parts_dir = ($zip->locateName('parts/') !== false);
        $templates = array();
        $parts = array();
        $theme_json = null;

        for ($i = 0; $i < $zip->numFiles; $i++) {
            $name = $zip->getNameIndex($i);
            if (str_starts_with($name, 'templates/') && str_ends_with($name, '.html')) {
                $templates[$name] = $zip->getFromIndex($i);
            } elseif (str_starts_with($name, 'parts/') && str_ends_with($name, '.html')) {
                $parts[$name] = $zip->getFromIndex($i);
            } elseif ($name === 'theme.json') {
                $theme_json = $zip->getFromIndex($i);
            }
        }
        $zip->close();
        @unlink($zip_path);

        ksort($templates);
        ksort($parts);

        $theme_name = basename(get_stylesheet());
        return array(
            'content_type'        => 'application/zip',
            'content_disposition' => 'attachment; filename=' . $theme_name . '.zip',
            'has_templates_dir'   => $has_templates_dir,
            'has_parts_dir'       => $has_parts_dir,
            'template_keys'       => array_keys($templates),
            'part_keys'           => array_keys($parts),
            'templates'           => $templates,
            'parts'               => $parts,
            'theme_json'          => $theme_json,
        );
    }

    return array('error' => 'unknown_op');
}

$in_path  = $args[0];
$out_path = $args[1];
$spec     = json_decode(file_get_contents($in_path), true);
$function = $spec['function'];
$out      = array();

foreach ($spec['cases'] as $case) {
    $out[] = array(
        'id'       => $case['id'],
        'input'    => $case['input'],
        'expected' => wprs_run_edit_site_export($case['input']),
    );
}

$doc = array(
    'reference_version' => get_bloginfo('version'),
    'reference'         => 'wp-includes/rest-api/endpoints/class-wp-rest-edit-site-export-controller.php::' . $function,
    'function'          => $function,
    'cases'             => $out,
);
file_put_contents($out_path, json_encode($doc, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES) . "\n");
echo "wrote " . count($out) . " cases for " . $function . "\n";
