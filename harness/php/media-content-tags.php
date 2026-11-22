<?php
// media.php content tag oracle: runs wp_filter_content_tags,
// apply_filters('the_content') and wp_get_loading_optimization_attributes
// programs, compared with `wprs content-tags-check`. Each program starts
// from fresh request-level counters (the media.php function statics) and a
// fresh main query; `in_the_loop` sets the main query's loop flag per call.
require_once ABSPATH . 'wp-admin/includes/image.php';
$programs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$out = [];
$write_temp = static function (array $call, string $suffix = '.bin'): array {
    $dir = sys_get_temp_dir() . '/wprs-php-media-helper-' . getmypid();
    @mkdir($dir, 0777, true);
    $path = $dir . '/sample' . $suffix;
    if (!empty($call['missing'])) {
        @unlink($path);
        return [$dir, $path];
    }
    file_put_contents($path, hex2bin($call['hex'] ?? ''));
    return [$dir, $path];
};
$cleanup_temp = static function (string $dir): void {
    foreach (glob($dir . '/*') ?: [] as $f) {
        @unlink($f);
    }
    @rmdir($dir);
};
foreach ($programs as $program) {
    wp_increase_content_media_count(-wp_increase_content_media_count(0));
    wp_high_priority_element_flag(true);
    wp_omit_loading_attr_threshold(true);
    $GLOBALS['_wp_additional_image_sizes'] = [];
    _wp_add_additional_image_sizes();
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
            case 'add_image_size':
                add_image_size(
                    $call['name'],
                    $call['width'] ?? 0,
                    $call['height'] ?? 0,
                    !empty($call['crop'])
                );
                $results[] = null;
                break;
            case 'has_image_size':
                $results[] = has_image_size($call['name']);
                break;
            case 'remove_image_size':
                $results[] = remove_image_size($call['name']);
                break;
            case 'set_post_thumbnail_size':
                set_post_thumbnail_size(
                    $call['width'] ?? 0,
                    $call['height'] ?? 0,
                    !empty($call['crop'])
                );
                $results[] = null;
                break;
            case 'get_image_tag':
                $results[] = get_image_tag(
                    $call['id'],
                    $call['alt'] ?? '',
                    $call['title'] ?? '',
                    $call['align'] ?? '',
                    $call['size'] ?? 'medium'
                );
                break;
            case 'attachment_url_to_postid_probe':
                global $wpdb;
                $inserted = [];
                try {
                    foreach ($call['rows'] ?? [] as $row) {
                        $pid = (int) ($row['post_id'] ?? 0);
                        $file = (string) ($row['file'] ?? '');
                        if ($pid > 0) {
                            $wpdb->insert($wpdb->postmeta, [
                                'post_id' => $pid,
                                'meta_key' => '_wp_attached_file',
                                'meta_value' => $file,
                            ]);
                            $inserted[] = $pid;
                        }
                    }
                    $ids = [];
                    foreach ($call['urls'] ?? [] as $u) {
                        $ids[] = attachment_url_to_postid($u);
                    }
                    $results[] = $ids;
                } finally {
                    foreach ($inserted as $pid) {
                        $wpdb->delete($wpdb->postmeta, [
                            'post_id' => $pid,
                            'meta_key' => '_wp_attached_file',
                        ]);
                    }
                }
                break;
            case 'expand_dimensions':
                $results[] = wp_expand_dimensions(
                    $call['ew'], $call['eh'], $call['mw'], $call['mh']
                );
                break;
            case 'webp_info':
                [$dir, $path] = $write_temp($call, '.webp');
                $results[] = wp_get_webp_info($path);
                $cleanup_temp($dir);
                break;
            case 'avif_info':
                [$dir, $path] = $write_temp($call, '.avif');
                $results[] = wp_get_avif_info($path);
                $cleanup_temp($dir);
                break;
            case 'getimagesize':
                [$dir, $path] = $write_temp($call);
                $results[] = wp_getimagesize($path);
                $cleanup_temp($dir);
                break;
            case 'file_is_valid_image':
                [$dir, $path] = $write_temp($call);
                $results[] = file_is_valid_image($path);
                $cleanup_temp($dir);
                break;
            case 'file_is_displayable_image':
                [$dir, $path] = $write_temp($call);
                $results[] = file_is_displayable_image($path);
                $cleanup_temp($dir);
                break;
            case 'exif_frac2dec':
                $results[] = wp_exif_frac2dec($call['value']);
                break;
            case 'exif_date2ts':
                $results[] = @wp_exif_date2ts($call['value']);
                break;
            case 'image_alttext':
                [$dir, $path] = $write_temp($call, '.jpg');
                $results[] = @wp_get_image_alttext($path);
                $cleanup_temp($dir);
                break;
            case 'read_image_metadata':
                [$dir, $path] = $write_temp($call, '.jpg');
                $results[] = wp_read_image_metadata($path);
                $cleanup_temp($dir);
                break;
            case 'image_encode_quality':
                $dq = array_key_exists('default_quality', $call) ? $call['default_quality'] : null;
                $results[] = wp_get_image_encode_quality($call['mime'], [], $dq);
                break;
            case 'image_editor_output_format':
                $results[] = wp_get_image_editor_output_format(
                    $call['filename'] ?? '',
                    $call['mime'] ?? ''
                );
                break;
            case 'image_editor_probe':
                [$dir, $path] = $write_temp($call, $call['ext'] ?? '.png');
                $ed = wp_get_image_editor($path);
                if (is_wp_error($ed)) {
                    $results[] = ['error' => $ed->get_error_code()];
                } else {
                    $inv = static function ($method, ...$args) use ($ed) {
                        $rm = new ReflectionMethod($ed, $method);
                        $rm->setAccessible(true);
                        return $rm->invoke($ed, ...$args);
                    };
                    $op_out = [];
                    foreach ($call['ops'] ?? [] as $op) {
                        switch ($op['op'] ?? '') {
                            case 'test':
                                $op_out[] = (bool) $ed::test();
                                break;
                            case 'supports_mime_type':
                                $op_out[] = (bool) $ed::supports_mime_type($op['mime'] ?? '');
                                break;
                            case 'get_default_quality':
                                $op_out[] = $inv('get_default_quality', $op['mime']);
                                break;
                            case 'get_quality':
                                $op_out[] = $ed->get_quality();
                                break;
                            case 'set_quality':
                                $q = array_key_exists('quality', $op) ? $op['quality'] : null;
                                $r = $ed->set_quality($q);
                                $op_out[] = is_wp_error($r) ? ['error' => $r->get_error_code()] : true;
                                break;
                            case 'get_extension':
                                $m = array_key_exists('mime', $op) ? $op['mime'] : null;
                                $op_out[] = $inv('get_extension', $m);
                                break;
                            case 'get_mime_type':
                                $e = array_key_exists('ext', $op) ? $op['ext'] : null;
                                $op_out[] = $inv('get_mime_type', $e);
                                break;
                            case 'get_output_format':
                                $f = array_key_exists('filename', $op) ? $op['filename'] : null;
                                $m = array_key_exists('mime', $op) ? $op['mime'] : null;
                                $op_out[] = $inv('get_output_format', $f, $m);
                                break;
                            case 'get_suffix':
                                $op_out[] = $ed->get_suffix();
                                break;
                            case 'get_size':
                                $op_out[] = $ed->get_size();
                                break;
                            case 'update_size':
                                $w = array_key_exists('width', $op) ? $op['width'] : null;
                                $h = array_key_exists('height', $op) ? $op['height'] : null;
                                $op_out[] = (bool) $inv('update_size', $w, $h);
                                break;
                            case 'generate_filename':
                                $s = array_key_exists('suffix', $op) ? $op['suffix'] : null;
                                $e = array_key_exists('ext', $op) ? $op['ext'] : null;
                                $op_out[] = basename($ed->generate_filename($s, null, $e));
                                break;
                            case 'resize':
                                $r = $ed->resize($op['width'] ?? null, $op['height'] ?? null, !empty($op['crop']));
                                if (is_wp_error($r)) {
                                    $op_out[] = ['error' => true];
                                } else {
                                    $sz = $ed->get_size();
                                    $op_out[] = ['ok' => true, 'width' => $sz['width'], 'height' => $sz['height']];
                                }
                                break;
                            case 'crop':
                                $r = $ed->crop(
                                    $op['src_x'] ?? 0,
                                    $op['src_y'] ?? 0,
                                    $op['src_w'] ?? 0,
                                    $op['src_h'] ?? 0,
                                    $op['dst_w'] ?? null,
                                    $op['dst_h'] ?? null,
                                    !empty($op['src_abs'])
                                );
                                if (is_wp_error($r)) {
                                    $op_out[] = ['error' => true];
                                } else {
                                    $sz = $ed->get_size();
                                    $op_out[] = ['ok' => true, 'width' => $sz['width'], 'height' => $sz['height']];
                                }
                                break;
                            case 'rotate':
                                $r = $ed->rotate($op['angle'] ?? 0);
                                if (is_wp_error($r)) {
                                    $op_out[] = ['error' => true];
                                } else {
                                    $sz = $ed->get_size();
                                    $op_out[] = ['ok' => true, 'width' => $sz['width'], 'height' => $sz['height']];
                                }
                                break;
                            case 'flip':
                                $ed->flip(!empty($op['horz']), !empty($op['vert']));
                                $sz = $ed->get_size();
                                $op_out[] = ['ok' => true, 'width' => $sz['width'], 'height' => $sz['height']];
                                break;
                            case 'make_subsize':
                                $r = $ed->make_subsize([
                                    'width' => $op['width'] ?? 0,
                                    'height' => $op['height'] ?? 0,
                                    'crop' => !empty($op['crop']),
                                ]);
                                if (is_wp_error($r)) {
                                    $op_out[] = ['error' => true];
                                } else {
                                    $op_out[] = [
                                        'file' => $r['file'],
                                        'width' => $r['width'],
                                        'height' => $r['height'],
                                        'mime-type' => $r['mime-type'],
                                        'exists' => file_exists($dir . '/' . $r['file']),
                                    ];
                                }
                                break;
                            case 'multi_resize':
                                $res = $ed->multi_resize($op['sizes'] ?? []);
                                $mapped = [];
                                foreach ($res as $name => $r) {
                                    $mapped[$name] = [
                                        'file' => $r['file'],
                                        'width' => $r['width'],
                                        'height' => $r['height'],
                                        'mime-type' => $r['mime-type'],
                                        'exists' => file_exists($dir . '/' . $r['file']),
                                    ];
                                }
                                $op_out[] = $mapped;
                                break;
                            case 'save':
                                $dest = array_key_exists('dest', $op) && $op['dest'] !== null
                                    ? str_replace('<TMP>', $dir, $op['dest'])
                                    : null;
                                $m = array_key_exists('mime', $op) ? $op['mime'] : null;
                                $r = $ed->save($dest, $m);
                                if (is_wp_error($r)) {
                                    $op_out[] = ['error' => true];
                                } else {
                                    $op_out[] = [
                                        'path' => str_replace($dir, '<TMP>', $r['path']),
                                        'file' => $r['file'],
                                        'width' => $r['width'],
                                        'height' => $r['height'],
                                        'mime-type' => $r['mime-type'],
                                        'exists' => file_exists($r['path']),
                                    ];
                                }
                                break;
                            case 'stream':
                                $m = array_key_exists('mime', $op) ? $op['mime'] : null;
                                ob_start();
                                @$ed->stream($m);
                                $raw = ob_get_clean();
                                $sinfo = $raw !== '' ? @getimagesizefromstring($raw) : false;
                                if (is_array($sinfo)) {
                                    $op_out[] = [
                                        'width' => $sinfo[0],
                                        'height' => $sinfo[1],
                                        'mime' => $sinfo['mime'],
                                    ];
                                } else {
                                    $op_out[] = ['error' => true];
                                }
                                break;
                        }
                    }
                    $results[] = $op_out;
                }
                $cleanup_temp($dir);
                break;
            case 'image_to_edit_probe':
                $tag = $call['tag'] ?? '0';
                $dir = sys_get_temp_dir() . '/wprs-php-img-edit-' . getmypid() . '-' . $tag;
                if (is_dir($dir)) {
                    $cleanup_temp($dir);
                }
                @mkdir($dir, 0777, true);
                foreach ($call['files'] ?? [] as $fname => $hex) {
                    $dest = $dir . '/' . $fname;
                    @mkdir(dirname($dest), 0777, true);
                    file_put_contents($dest, hex2bin($hex));
                }
                foreach ($call['attachments'] ?? [] as $item) {
                    $id = (int) ($item['id'] ?? 0);
                    if ($id <= 0) {
                        continue;
                    }
                    $post_type = $item['post_type'] ?? 'attachment';
                    $mime = $item['mime'] ?? ($post_type === 'attachment' ? 'image/jpeg' : '');
                    $file = isset($item['file']) ? str_replace('<TMP>', $dir, $item['file']) : '';
                    $post_obj = new WP_Post((object) [
                        'ID' => $id,
                        'post_author' => '1',
                        'post_date' => '2020-01-15 10:00:00',
                        'post_date_gmt' => '2020-01-15 10:00:00',
                        'post_content' => '',
                        'post_title' => $item['title'] ?? 'Edit fixture',
                        'post_excerpt' => '',
                        'post_status' => $post_type === 'attachment' ? 'inherit' : 'publish',
                        'comment_status' => 'open',
                        'ping_status' => 'closed',
                        'post_password' => '',
                        'post_name' => $item['slug'] ?? 'edit-fixture',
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
                        $meta_cache['_wp_attached_file'] = [$file];
                    }
                    if (array_key_exists('meta', $item) && $item['meta'] !== null) {
                        $meta_cache['_wp_attachment_metadata'] = [serialize($item['meta'])];
                    }
                    wp_cache_set($id, $meta_cache, 'post_meta');
                }
                $op_out = [];
                foreach ($call['ops'] ?? [] as $op) {
                    $id = (int) ($op['id'] ?? 0);
                    $size = array_key_exists('size', $op) ? $op['size'] : 'full';
                    switch ($op['op'] ?? '') {
                        case '_load_image_to_edit_path':
                            $r = _load_image_to_edit_path($id, $size);
                            $op_out[] = is_string($r) ? str_replace($dir, '<TMP>', $r) : false;
                            break;
                        case 'load_image_to_edit':
                            $r = @load_image_to_edit($id, $op['mime'] ?? '', $size);
                            if (is_gd_image($r)) {
                                $op_out[] = ['width' => imagesx($r), 'height' => imagesy($r)];
                                imagedestroy($r);
                            } else {
                                $op_out[] = false;
                            }
                            break;
                        case '_copy_image_file':
                            $r = @_copy_image_file($id);
                            if (is_string($r) && file_exists($r)) {
                                $op_out[] = [
                                    'path' => str_replace($dir, '<TMP>', $r),
                                    'size' => filesize($r),
                                ];
                            } else {
                                $op_out[] = false;
                            }
                            break;
                    }
                }
                $cleanup_temp($dir);
                $results[] = $op_out;
                break;
        }
    }
    $out[] = $results;
}
echo json_encode($out, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES);
