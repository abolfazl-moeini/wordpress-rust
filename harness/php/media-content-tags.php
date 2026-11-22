<?php
// media.php content tag oracle: runs wp_filter_content_tags,
// apply_filters('the_content') and wp_get_loading_optimization_attributes
// programs, compared with `wprs content-tags-check`. Each program starts
// from fresh request-level counters (the media.php function statics) and a
// fresh main query; `in_the_loop` sets the main query's loop flag per call.
$programs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$out = [];
foreach ($programs as $program) {
    wp_increase_content_media_count(-wp_increase_content_media_count(0));
    wp_high_priority_element_flag(true);
    wp_omit_loading_attr_threshold(true);
    wp_cache_flush();
    wp_set_current_user(0);
    $GLOBALS['wp_the_query'] = new WP_Query();
    $GLOBALS['wp_query'] = $GLOBALS['wp_the_query'];
    $results = [];
    foreach ($program as $call) {
        $GLOBALS['wp_query']->in_the_loop = !empty($call['in_the_loop']);
        $context = $call['context'] ?? null;
        if (isset($call['post'])) {
            $GLOBALS['post'] = get_post($call['post']);
            setup_postdata($GLOBALS['post']);
        }
        switch ($call['fn']) {
            case 'filter':
                $results[] = wp_filter_content_tags($call['content'], $context);
                break;
            case 'the_content':
                $results[] = apply_filters('the_content', $call['content']);
                break;
            case 'attrs':
                $results[] = (object) wp_get_loading_optimization_attributes(
                    $call['tag'], $call['attr'], $context ?? false);
                break;
            case 'seed':
                foreach ($call['attachments'] ?? [] as $item) {
                    $id = (int) ($item['id'] ?? 0);
                    if ($id <= 0) {
                        continue;
                    }
                    $post_type = $item['post_type'] ?? 'attachment';
                    $mime = $item['mime'] ?? ($post_type === 'attachment' ? 'image/jpeg' : '');
                    $file = $item['file'] ?? '';
                    $post_obj = new WP_Post((object) [
                        'ID' => $id,
                        'post_author' => '1',
                        'post_date' => '2020-01-15 10:00:00',
                        'post_date_gmt' => '2020-01-15 10:00:00',
                        'post_content' => '',
                        'post_title' => $item['title'] ?? 'Sized fixture',
                        'post_excerpt' => $item['excerpt'] ?? '',
                        'post_status' => $post_type === 'attachment' ? 'inherit' : 'publish',
                        'comment_status' => 'open',
                        'ping_status' => 'closed',
                        'post_password' => '',
                        'post_name' => $item['slug'] ?? 'sized-fixture',
                        'to_ping' => '',
                        'pinged' => '',
                        'post_modified' => '2020-01-15 10:00:00',
                        'post_modified_gmt' => '2020-01-15 10:00:00',
                        'post_content_filtered' => '',
                        'post_parent' => 0,
                        'guid' => $item['guid'] ?? content_url('uploads/' . $file),
                        'menu_order' => 0,
                        'post_type' => $post_type,
                        'post_mime_type' => $mime,
                        'comment_count' => '0',
                        'filter' => 'raw',
                    ]);
                    wp_cache_set($id, $post_obj, 'posts');
                    $meta_cache = [];
                    if (array_key_exists('file', $item)) {
                        $meta_cache['_wp_attached_file'] = [$item['file']];
                    }
                    if (array_key_exists('meta', $item) && $item['meta'] !== null) {
                        $meta_cache['_wp_attachment_metadata'] = [serialize($item['meta'])];
                    }
                    if (array_key_exists('alt', $item)) {
                        $meta_cache['_wp_attachment_image_alt'] = [$item['alt']];
                    }
                    if (array_key_exists('thumbnail_id', $item)) {
                        $meta_cache['_thumbnail_id'] = [(string) $item['thumbnail_id']];
                    }
                    wp_cache_set($id, $meta_cache, 'post_meta');
                }
                $results[] = true;
                break;
            case 'attachment_image':
                $results[] = wp_get_attachment_image(
                    $call['id'],
                    $call['size'] ?? 'thumbnail',
                    !empty($call['icon']),
                    $call['attr'] ?? ''
                );
                break;
            case 'post_thumbnail':
                $results[] = get_the_post_thumbnail(
                    $call['post_id'],
                    $call['size'] ?? 'post-thumbnail',
                    $call['attr'] ?? ''
                );
                break;
            case 'attachment_image_src':
                $results[] = wp_get_attachment_image_src(
                    $call['id'],
                    $call['size'] ?? 'thumbnail',
                    !empty($call['icon'])
                );
                break;
            case 'attachment_image_url':
                $results[] = wp_get_attachment_image_url(
                    $call['id'],
                    $call['size'] ?? 'thumbnail',
                    !empty($call['icon'])
                );
                break;
            case 'attachment_image_srcset':
                $results[] = wp_get_attachment_image_srcset(
                    $call['id'],
                    $call['size'] ?? 'medium',
                    $call['meta'] ?? null
                );
                break;
            case 'attachment_image_sizes':
                $results[] = wp_get_attachment_image_sizes(
                    $call['id'],
                    $call['size'] ?? 'medium',
                    $call['meta'] ?? null
                );
                break;
            case 'calculate_srcset':
                $results[] = wp_calculate_image_srcset(
                    $call['size'],
                    $call['src'],
                    $call['meta'],
                    $call['id'] ?? 0
                );
                break;
            case 'calculate_sizes':
                $results[] = wp_calculate_image_sizes(
                    $call['size'],
                    $call['src'] ?? null,
                    $call['meta'] ?? null,
                    $call['id'] ?? 0
                );
                break;
            case 'add_srcset_and_sizes':
                $results[] = wp_image_add_srcset_and_sizes(
                    $call['image'],
                    $call['meta'],
                    $call['id'] ?? 0
                );
                break;
            case 'src_get_dimensions':
                $results[] = wp_image_src_get_dimensions(
                    $call['src'],
                    $call['meta'],
                    $call['id'] ?? 0
                );
                break;
            case 'file_matches_meta':
                $results[] = wp_image_file_matches_image_meta(
                    $call['location'],
                    $call['meta'],
                    $call['id'] ?? 0
                );
                break;
            case 'size_from_meta':
                $results[] = _wp_get_image_size_from_meta(
                    $call['size_name'],
                    $call['meta']
                );
                break;
            case 'relative_path':
                $results[] = _wp_get_attachment_relative_path($call['file']);
                break;
            case 'matches_ratio':
                $results[] = wp_image_matches_ratio(
                    $call['w1'], $call['h1'], $call['w2'], $call['h2']
                );
                break;
            case 'hwstring':
                $results[] = image_hwstring($call['width'], $call['height']);
                break;
            case 'make_intermediate_size':
                $dir = sys_get_temp_dir() . '/wprs-php-imis-' . getmypid();
                @mkdir($dir, 0777, true);
                $filename = $call['filename'] ?? 'sample.png';
                $path = $dir . '/' . $filename;
                if (!empty($call['png_hex'])) {
                    file_put_contents($path, hex2bin($call['png_hex']));
                }
                $res = image_make_intermediate_size(
                    $path,
                    $call['width'] ?? 0,
                    $call['height'] ?? 0,
                    $call['crop'] ?? false
                );
                if (is_array($res)) {
                    $out_path = $dir . '/' . $res['file'];
                    if (!is_file($out_path) || empty($res['filesize'])) {
                        throw new RuntimeException('PHP intermediate size file missing');
                    }
                    $res['filesize'] = '<filesize>';
                }
                foreach (glob($dir . '/*') ?: [] as $f) {
                    @unlink($f);
                }
                @rmdir($dir);
                $results[] = $res;
                break;
        }
    }
    $out[] = $results;
}
echo json_encode($out, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES);
