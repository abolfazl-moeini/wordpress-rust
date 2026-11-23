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
            case 'media_helpers_probe':
                global $wpdb;
                $GLOBALS['post'] = null;
                $registered_taxes = [];
                foreach ($call['taxonomies'] ?? [] as $t) {
                    register_taxonomy($t['name'], $t['objects']);
                    $registered_taxes[] = $t['name'];
                }
                foreach ($call['attachments'] ?? [] as $item) {
                    $id = (int) $item['id'];
                    $file = $item['file'] ?? '';
                    $mime = $item['mime'] ?? '';
                    $post_obj = new WP_Post((object) [
                        'ID' => $id,
                        'post_author' => '1',
                        'post_date' => '2020-01-15 10:00:00',
                        'post_date_gmt' => '2020-01-15 10:00:00',
                        'post_content' => '',
                        'post_title' => 'Helper fixture',
                        'post_excerpt' => '',
                        'post_status' => 'inherit',
                        'comment_status' => 'open',
                        'ping_status' => 'closed',
                        'post_password' => '',
                        'post_name' => 'helper-fixture-' . $id,
                        'to_ping' => '',
                        'pinged' => '',
                        'post_modified' => '2020-01-15 10:00:00',
                        'post_modified_gmt' => '2020-01-15 10:00:00',
                        'post_content_filtered' => '',
                        'post_parent' => 0,
                        'guid' => content_url('uploads/' . $file),
                        'menu_order' => 0,
                        'post_type' => 'attachment',
                        'post_mime_type' => $mime,
                        'comment_count' => '0',
                        'filter' => 'raw',
                    ]);
                    wp_cache_set($id, $post_obj, 'posts');
                    $meta_cache = [];
                    if ($file !== '') {
                        $meta_cache['_wp_attached_file'] = [$file];
                    }
                    wp_cache_set($id, $meta_cache, 'post_meta');
                }
                $parent_id = (int) ($call['parent_id'] ?? 0);
                $db_ids = [];
                if ($parent_id > 0) {
                    $db_ids[] = $parent_id;
                    foreach ($call['children'] ?? [] as $ch) {
                        $db_ids[] = (int) $ch['id'];
                    }
                    $id_list = implode(',', $db_ids);
                    $wpdb->query("DELETE FROM {$wpdb->posts} WHERE ID IN ({$id_list})");
                    $wpdb->insert($wpdb->posts, [
                        'ID' => $parent_id,
                        'post_author' => 1,
                        'post_date' => '2020-01-15 10:00:00',
                        'post_date_gmt' => '2020-01-15 10:00:00',
                        'post_content' => '',
                        'post_title' => 'Parent post',
                        'post_excerpt' => '',
                        'post_status' => 'publish',
                        'comment_status' => 'open',
                        'ping_status' => 'open',
                        'post_password' => '',
                        'post_name' => 'parent-post-' . $parent_id,
                        'to_ping' => '',
                        'pinged' => '',
                        'post_modified' => '2020-01-15 10:00:00',
                        'post_modified_gmt' => '2020-01-15 10:00:00',
                        'post_content_filtered' => '',
                        'post_parent' => 0,
                        'guid' => home_url('/?p=' . $parent_id),
                        'menu_order' => 0,
                        'post_type' => 'post',
                        'post_mime_type' => '',
                        'comment_count' => 0,
                    ]);
                    foreach ($call['children'] ?? [] as $ch) {
                        $cid = (int) $ch['id'];
                        $ptype = $ch['post_type'] ?? 'attachment';
                        $wpdb->insert($wpdb->posts, [
                            'ID' => $cid,
                            'post_author' => 1,
                            'post_date' => '2020-01-15 10:00:00',
                            'post_date_gmt' => '2020-01-15 10:00:00',
                            'post_content' => '',
                            'post_title' => 'Child ' . $cid,
                            'post_excerpt' => '',
                            'post_status' => $ptype === 'attachment' ? 'inherit' : 'publish',
                            'comment_status' => 'open',
                            'ping_status' => 'closed',
                            'post_password' => '',
                            'post_name' => 'child-' . $cid,
                            'to_ping' => '',
                            'pinged' => '',
                            'post_modified' => '2020-01-15 10:00:00',
                            'post_modified_gmt' => '2020-01-15 10:00:00',
                            'post_content_filtered' => '',
                            'post_parent' => $parent_id,
                            'guid' => home_url('/?p=' . $cid),
                            'menu_order' => (int) ($ch['menu_order'] ?? 0),
                            'post_type' => $ptype,
                            'post_mime_type' => $ch['mime'] ?? '',
                            'comment_count' => 0,
                        ]);
                    }
                    foreach ($db_ids as $did) {
                        clean_post_cache($did);
                    }
                }
                $op_out = [];
                foreach ($call['ops'] ?? [] as $op) {
                    switch ($op['op'] ?? '') {
                        case 'wp_get_audio_extensions':
                            $op_out[] = array_values(wp_get_audio_extensions());
                            break;
                        case 'wp_get_video_extensions':
                            $op_out[] = array_values(wp_get_video_extensions());
                            break;
                        case 'wp_max_upload_size':
                            $op_out[] = (int) wp_max_upload_size();
                            break;
                        case 'wp_get_attachment_id3_keys':
                            $att = get_post((int) ($op['id'] ?? 0));
                            $op_out[] = wp_get_attachment_id3_keys($att, $op['context'] ?? 'display');
                            break;
                        case 'get_attachment_taxonomies':
                            if (isset($op['array'])) {
                                $r = get_attachment_taxonomies($op['array'], 'names');
                            } else {
                                $r = get_attachment_taxonomies((int) ($op['id'] ?? 0), 'names');
                            }
                            $op_out[] = array_values($r);
                            break;
                        case 'get_attached_media':
                            $rows = get_attached_media($op['type'] ?? '', (int) ($op['post'] ?? 0));
                            $mapped = [];
                            foreach ($rows as $k => $p) {
                                $mapped[] = [
                                    'key' => (int) $k,
                                    'id' => (int) $p->ID,
                                    'mime' => (string) $p->post_mime_type,
                                    'menu_order' => (int) $p->menu_order,
                                ];
                            }
                            $op_out[] = $mapped;
                            break;
                    }
                }
                if ($db_ids) {
                    $id_list = implode(',', $db_ids);
                    $wpdb->query("DELETE FROM {$wpdb->posts} WHERE ID IN ({$id_list})");
                    foreach ($db_ids as $did) {
                        clean_post_cache($did);
                    }
                }
                foreach ($registered_taxes as $tname) {
                    unregister_taxonomy($tname);
                }
                $results[] = $op_out;
                break;
            case 'adjacent_image_links_probe':
                global $wpdb;
                $GLOBALS['post'] = null;
                $parent_id = (int) ($call['parent_id'] ?? 0);
                $db_ids = [];
                if ($parent_id > 0) {
                    $db_ids[] = $parent_id;
                    foreach ($call['children'] ?? [] as $ch) {
                        $db_ids[] = (int) $ch['id'];
                    }
                    $id_list = implode(',', $db_ids);
                    $wpdb->query("DELETE FROM {$wpdb->postmeta} WHERE post_id IN ({$id_list})");
                    $wpdb->query("DELETE FROM {$wpdb->posts} WHERE ID IN ({$id_list})");
                    $wpdb->insert($wpdb->posts, [
                        'ID' => $parent_id,
                        'post_author' => 1,
                        'post_date' => '2020-01-15 10:00:00',
                        'post_date_gmt' => '2020-01-15 10:00:00',
                        'post_content' => '',
                        'post_title' => 'Gallery Parent',
                        'post_excerpt' => '',
                        'post_status' => 'publish',
                        'comment_status' => 'open',
                        'ping_status' => 'open',
                        'post_password' => '',
                        'post_name' => 'gallery-parent-' . $parent_id,
                        'to_ping' => '',
                        'pinged' => '',
                        'post_modified' => '2020-01-15 10:00:00',
                        'post_modified_gmt' => '2020-01-15 10:00:00',
                        'post_content_filtered' => '',
                        'post_parent' => 0,
                        'guid' => home_url('/?p=' . $parent_id),
                        'menu_order' => 0,
                        'post_type' => 'post',
                        'post_mime_type' => '',
                        'comment_count' => 0,
                    ]);
                    foreach ($call['children'] ?? [] as $ch) {
                        $cid = (int) $ch['id'];
                        $ptype = $ch['post_type'] ?? 'attachment';
                        $file = $ch['file'] ?? '';
                        $wpdb->insert($wpdb->posts, [
                            'ID' => $cid,
                            'post_author' => 1,
                            'post_date' => '2020-01-15 10:00:00',
                            'post_date_gmt' => '2020-01-15 10:00:00',
                            'post_content' => '',
                            'post_title' => $ch['title'] ?? '',
                            'post_excerpt' => '',
                            'post_status' => $ptype === 'attachment' ? 'inherit' : 'publish',
                            'comment_status' => 'open',
                            'ping_status' => 'closed',
                            'post_password' => '',
                            'post_name' => 'adj-' . $cid,
                            'to_ping' => '',
                            'pinged' => '',
                            'post_modified' => '2020-01-15 10:00:00',
                            'post_modified_gmt' => '2020-01-15 10:00:00',
                            'post_content_filtered' => '',
                            'post_parent' => $parent_id,
                            'guid' => content_url('uploads/' . $file),
                            'menu_order' => (int) ($ch['menu_order'] ?? 0),
                            'post_type' => $ptype,
                            'post_mime_type' => $ch['mime'] ?? '',
                            'comment_count' => 0,
                        ]);
                        if ($file !== '') {
                            $wpdb->insert($wpdb->postmeta, [
                                'post_id' => $cid,
                                'meta_key' => '_wp_attached_file',
                                'meta_value' => $file,
                            ]);
                        }
                        if (isset($ch['meta'])) {
                            $wpdb->insert($wpdb->postmeta, [
                                'post_id' => $cid,
                                'meta_key' => '_wp_attachment_metadata',
                                'meta_value' => maybe_serialize($ch['meta']),
                            ]);
                        }
                    }
                    foreach ($db_ids as $did) {
                        clean_post_cache($did);
                    }
                }
                $op_out = [];
                foreach ($call['ops'] ?? [] as $op) {
                    $cur_id = (int) ($op['current'] ?? 0);
                    $GLOBALS['post'] = $cur_id > 0 ? get_post($cur_id) : null;
                    $size = array_key_exists('size', $op) ? $op['size'] : 'thumbnail';
                    $text = array_key_exists('text', $op) ? $op['text'] : false;
                    switch ($op['op'] ?? '') {
                        case 'get_adjacent_image_link':
                            $prev = (bool) ($op['prev'] ?? true);
                            $op_out[] = get_adjacent_image_link($prev, $size, $text);
                            break;
                        case 'adjacent_image_link':
                            $prev = (bool) ($op['prev'] ?? true);
                            ob_start();
                            adjacent_image_link($prev, $size, $text);
                            $op_out[] = ob_get_clean();
                            break;
                        case 'get_previous_image_link':
                            $op_out[] = get_previous_image_link($size, $text);
                            break;
                        case 'previous_image_link':
                            ob_start();
                            previous_image_link($size, $text);
                            $op_out[] = ob_get_clean();
                            break;
                        case 'get_next_image_link':
                            $op_out[] = get_next_image_link($size, $text);
                            break;
                        case 'next_image_link':
                            ob_start();
                            next_image_link($size, $text);
                            $op_out[] = ob_get_clean();
                            break;
                        default:
                            $op_out[] = '';
                    }
                }
                $GLOBALS['post'] = null;
                if ($db_ids) {
                    $id_list = implode(',', $db_ids);
                    $wpdb->query("DELETE FROM {$wpdb->postmeta} WHERE post_id IN ({$id_list})");
                    $wpdb->query("DELETE FROM {$wpdb->posts} WHERE ID IN ({$id_list})");
                    foreach ($db_ids as $did) {
                        clean_post_cache($did);
                    }
                }
                $results[] = $op_out;
                break;
            case 'media_embedded_probe':
                $op_out = [];
                foreach ($call['ops'] ?? [] as $op) {
                    $content = $op['content'] ?? '';
                    $types = array_key_exists('types', $op) ? $op['types'] : null;
                    $op_out[] = array_values(get_media_embedded_in_content($content, $types));
                }
                $results[] = $op_out;
                break;
            case 'maybe_generate_metadata_probe':
                global $wpdb;
                require_once ABSPATH . 'wp-admin/includes/image.php';
                $dir = sys_get_temp_dir() . '/wprs-php-maybe-gen-' . getmypid() . '-' . ($call['tag'] ?? '0');
                $cleanup_temp($dir);
                mkdir($dir, 0755, true);
                $png = hex2bin($call['png_hex'] ?? '');
                $valid_file = $dir . '/photo.png';
                file_put_contents($valid_file, $png);
                $missing_file = $dir . '/missing.png';
                $ids = [9251, 9252, 9253, 9254, 9255];
                $id_list = implode(',', $ids);
                $wpdb->query("DELETE FROM {$wpdb->posts} WHERE ID IN ({$id_list})");
                $wpdb->query("DELETE FROM {$wpdb->postmeta} WHERE post_id IN ({$id_list})");
                foreach ($ids as $id) {
                    delete_transient('wp_generating_att_' . $id);
                    clean_post_cache($id);
                    $wpdb->insert($wpdb->posts, [
                        'ID' => $id,
                        'post_author' => 1,
                        'post_date' => '2020-01-15 10:00:00',
                        'post_date_gmt' => '2020-01-15 10:00:00',
                        'post_content' => '',
                        'post_title' => 'Maybe gen ' . $id,
                        'post_excerpt' => '',
                        'post_status' => 'inherit',
                        'comment_status' => 'open',
                        'ping_status' => 'closed',
                        'post_password' => '',
                        'post_name' => 'maybe-gen-' . $id,
                        'to_ping' => '',
                        'pinged' => '',
                        'post_modified' => '2020-01-15 10:00:00',
                        'post_modified_gmt' => '2020-01-15 10:00:00',
                        'post_content_filtered' => '',
                        'post_parent' => 0,
                        'guid' => home_url('/?attachment_id=' . $id),
                        'menu_order' => 0,
                        'post_type' => 'attachment',
                        'post_mime_type' => 'image/png',
                        'comment_count' => 0,
                    ]);
                }
                // 9251: valid file, no metadata -> should generate
                update_post_meta(9251, '_wp_attached_file', $valid_file);
                // 9252: valid file, already has metadata -> should keep existing
                update_post_meta(9252, '_wp_attached_file', $valid_file);
                update_post_meta(9252, '_wp_attachment_metadata', ['width' => 11, 'height' => 22, 'file' => 'existing.png']);
                // 9253: valid file, empty _wp_attachment_metadata row -> should NOT regenerate
                update_post_meta(9253, '_wp_attached_file', $valid_file);
                update_post_meta(9253, '_wp_attachment_metadata', '');
                // 9254: missing file, no metadata -> should NOT generate
                update_post_meta(9254, '_wp_attached_file', $missing_file);
                // 9255: valid file, no metadata, lock transient set -> should NOT generate
                update_post_meta(9255, '_wp_attached_file', $valid_file);
                set_transient('wp_generating_att_9255', $valid_file);
                foreach ($ids as $id) {
                    clean_post_cache($id);
                }
                wp_maybe_generate_attachment_metadata(null);
                wp_maybe_generate_attachment_metadata((object) ['ID' => 0]);
                $probe_out = [];
                foreach ($ids as $id) {
                    wp_maybe_generate_attachment_metadata(get_post($id));
                    $meta = wp_get_attachment_metadata($id);
                    $norm = is_array($meta) ? [
                        'width' => $meta['width'] ?? null,
                        'height' => $meta['height'] ?? null,
                        'file' => isset($meta['file']) ? str_replace($dir, '<TMP>', $meta['file']) : null,
                    ] : $meta;
                    $probe_out[] = [
                        'id' => $id,
                        'meta' => $norm,
                        'lock_set' => (bool) get_transient('wp_generating_att_' . $id),
                    ];
                }
                $wpdb->query("DELETE FROM {$wpdb->posts} WHERE ID IN ({$id_list})");
                $wpdb->query("DELETE FROM {$wpdb->postmeta} WHERE post_id IN ({$id_list})");
                foreach ($ids as $id) {
                    delete_transient('wp_generating_att_' . $id);
                    clean_post_cache($id);
                }
                $cleanup_temp($dir);
                $results[] = $probe_out;
                break;
            case 'post_galleries_probe':
                $db_ids = [];
                foreach (($call['attachments'] ?? []) as $att) {
                    $db_ids[] = (int) $att['id'];
                }
                foreach (($call['posts'] ?? []) as $p) {
                    $db_ids[] = (int) $p['id'];
                }
                if (!empty($db_ids)) {
                    $id_list = implode(',', $db_ids);
                    $wpdb->query("DELETE FROM {$wpdb->postmeta} WHERE post_id IN ({$id_list})");
                    $wpdb->query("DELETE FROM {$wpdb->posts} WHERE ID IN ({$id_list})");
                    foreach (($call['attachments'] ?? []) as $att) {
                        $id = (int) $att['id'];
                        $file = (string) ($att['file'] ?? '');
                        $wpdb->insert($wpdb->posts, [
                            'ID' => $id,
                            'post_author' => 1,
                            'post_date' => '2020-01-15 10:00:00',
                            'post_date_gmt' => '2020-01-15 10:00:00',
                            'post_content' => '',
                            'post_title' => (string) ($att['title'] ?? ''),
                            'post_excerpt' => '',
                            'post_status' => 'inherit',
                            'comment_status' => 'open',
                            'ping_status' => 'closed',
                            'post_password' => '',
                            'post_name' => 'gal-att-' . $id,
                            'to_ping' => '',
                            'pinged' => '',
                            'post_modified' => '2020-01-15 10:00:00',
                            'post_modified_gmt' => '2020-01-15 10:00:00',
                            'post_content_filtered' => '',
                            'post_parent' => (int) ($att['parent'] ?? 0),
                            'guid' => 'http://127.0.0.1/wp-content/uploads/' . $file,
                            'menu_order' => (int) ($att['menu_order'] ?? 0),
                            'post_type' => 'attachment',
                            'post_mime_type' => 'image/jpeg',
                            'comment_count' => 0,
                        ]);
                        if ($file !== '') {
                            update_post_meta($id, '_wp_attached_file', $file);
                        }
                        if (isset($att['meta'])) {
                            update_post_meta($id, '_wp_attachment_metadata', $att['meta']);
                        }
                    }
                    foreach (($call['posts'] ?? []) as $p) {
                        $id = (int) $p['id'];
                        $wpdb->insert($wpdb->posts, [
                            'ID' => $id,
                            'post_author' => 1,
                            'post_date' => '2020-01-15 10:00:00',
                            'post_date_gmt' => '2020-01-15 10:00:00',
                            'post_content' => (string) ($p['content'] ?? ''),
                            'post_title' => (string) ($p['title'] ?? ''),
                            'post_excerpt' => '',
                            'post_status' => 'publish',
                            'comment_status' => 'open',
                            'ping_status' => 'open',
                            'post_password' => '',
                            'post_name' => 'gal-post-' . $id,
                            'to_ping' => '',
                            'pinged' => '',
                            'post_modified' => '2020-01-15 10:00:00',
                            'post_modified_gmt' => '2020-01-15 10:00:00',
                            'post_content_filtered' => '',
                            'post_parent' => 0,
                            'guid' => 'http://127.0.0.1/?p=' . $id,
                            'menu_order' => 0,
                            'post_type' => 'post',
                            'post_mime_type' => '',
                            'comment_count' => 0,
                        ]);
                    }
                    foreach ($db_ids as $did) {
                        clean_post_cache($did);
                    }
                }
                $probe_out = [];
                foreach (($call['ops'] ?? []) as $op) {
                    $fn = $op['fn'] ?? '';
                    $post_id = (int) ($op['post_id'] ?? 0);
                    $html = (bool) ($op['html'] ?? true);
                    if ($fn === 'get_post_galleries') {
                        $probe_out[] = get_post_galleries($post_id, $html);
                    } elseif ($fn === 'get_post_gallery') {
                        $probe_out[] = get_post_gallery($post_id, $html);
                    } elseif ($fn === 'get_post_galleries_images') {
                        $probe_out[] = get_post_galleries_images($post_id);
                    } elseif ($fn === 'get_post_gallery_images') {
                        $probe_out[] = get_post_gallery_images($post_id);
                    } elseif ($fn === 'gallery_shortcode') {
                        $probe_out[] = gallery_shortcode($op['attr'] ?? []);
                    } else {
                        $probe_out[] = null;
                    }
                }
                if (!empty($db_ids)) {
                    $id_list = implode(',', $db_ids);
                    $wpdb->query("DELETE FROM {$wpdb->postmeta} WHERE post_id IN ({$id_list})");
                    $wpdb->query("DELETE FROM {$wpdb->posts} WHERE ID IN ({$id_list})");
                    foreach ($db_ids as $did) {
                        clean_post_cache($did);
                    }
                }
                $results[] = $probe_out;
                break;
            case 'media_shortcodes_probe':
                $probe_out = [];
                foreach (($call['ops'] ?? []) as $op) {
                    $fn = $op['fn'] ?? '';
                    $attr = $op['attr'] ?? [];
                    if ($fn === 'wp_mediaelement_fallback') {
                        $probe_out[] = wp_mediaelement_fallback((string) ($op['url'] ?? ''));
                    } elseif ($fn === 'img_caption_shortcode') {
                        $probe_out[] = img_caption_shortcode($attr, (string) ($op['content'] ?? ''));
                    } elseif ($fn === 'wp_audio_shortcode') {
                        $probe_out[] = wp_audio_shortcode($attr);
                    } elseif ($fn === 'wp_video_shortcode') {
                        $probe_out[] = wp_video_shortcode($attr);
                    } else {
                        $probe_out[] = null;
                    }
                }
                $results[] = $probe_out;
                break;
            case 'playlist_probe':
                $db_ids = [];
                foreach (($call['attachments'] ?? []) as $att) {
                    $db_ids[] = (int) $att['id'];
                }
                foreach (($call['posts'] ?? []) as $p) {
                    $db_ids[] = (int) $p['id'];
                }
                if (!empty($db_ids)) {
                    $id_list = implode(',', $db_ids);
                    $wpdb->query("DELETE FROM {$wpdb->postmeta} WHERE post_id IN ({$id_list})");
                    $wpdb->query("DELETE FROM {$wpdb->posts} WHERE ID IN ({$id_list})");
                    foreach (($call['attachments'] ?? []) as $att) {
                        $id = (int) $att['id'];
                        $parent = (int) ($att['parent'] ?? 0);
                        $title = (string) ($att['title'] ?? '');
                        $excerpt = (string) ($att['excerpt'] ?? '');
                        $content = (string) ($att['content'] ?? '');
                        $file = (string) ($att['file'] ?? '');
                        $mime = (string) ($att['mime'] ?? 'audio/mpeg');
                        $menu_order = (int) ($att['menu_order'] ?? 0);
                        $wpdb->insert($wpdb->posts, [
                            'ID' => $id,
                            'post_author' => 1,
                            'post_date' => '2020-01-15 10:00:00',
                            'post_date_gmt' => '2020-01-15 10:00:00',
                            'post_content' => $content,
                            'post_title' => $title,
                            'post_excerpt' => $excerpt,
                            'post_status' => 'inherit',
                            'comment_status' => 'open',
                            'ping_status' => 'closed',
                            'post_password' => '',
                            'post_name' => 'pl-att-' . $id,
                            'to_ping' => '',
                            'pinged' => '',
                            'post_modified' => '2020-01-15 10:00:00',
                            'post_modified_gmt' => '2020-01-15 10:00:00',
                            'post_content_filtered' => '',
                            'post_parent' => $parent,
                            'guid' => 'http://127.0.0.1/wp-content/uploads/' . $file,
                            'menu_order' => $menu_order,
                            'post_type' => 'attachment',
                            'post_mime_type' => $mime,
                            'comment_count' => 0,
                        ]);
                        if ($file !== '') {
                            update_post_meta($id, '_wp_attached_file', $file);
                        }
                        if (isset($att['meta'])) {
                            update_post_meta($id, '_wp_attachment_metadata', $att['meta']);
                        }
                        if (!empty($att['thumb_id'])) {
                            update_post_meta($id, '_thumbnail_id', (int) $att['thumb_id']);
                        }
                    }
                    foreach (($call['posts'] ?? []) as $p) {
                        $id = (int) $p['id'];
                        $wpdb->insert($wpdb->posts, [
                            'ID' => $id,
                            'post_author' => 1,
                            'post_date' => '2020-01-15 10:00:00',
                            'post_date_gmt' => '2020-01-15 10:00:00',
                            'post_content' => (string) ($p['content'] ?? ''),
                            'post_title' => (string) ($p['title'] ?? ''),
                            'post_excerpt' => '',
                            'post_status' => 'publish',
                            'comment_status' => 'open',
                            'ping_status' => 'open',
                            'post_password' => '',
                            'post_name' => 'pl-post-' . $id,
                            'to_ping' => '',
                            'pinged' => '',
                            'post_modified' => '2020-01-15 10:00:00',
                            'post_modified_gmt' => '2020-01-15 10:00:00',
                            'post_content_filtered' => '',
                            'post_parent' => 0,
                            'guid' => 'http://127.0.0.1/?p=' . $id,
                            'menu_order' => 0,
                            'post_type' => 'post',
                            'post_mime_type' => '',
                            'comment_count' => 0,
                        ]);
                    }
                    foreach ($db_ids as $did) {
                        clean_post_cache($did);
                    }
                }
                $probe_out = [];
                foreach (($call['ops'] ?? []) as $op) {
                    $fn = $op['fn'] ?? '';
                    if ($fn === 'wp_underscore_playlist_templates') {
                        ob_start();
                        wp_underscore_playlist_templates();
                        $probe_out[] = ob_get_clean();
                    } elseif ($fn === 'wp_playlist_scripts') {
                        wp_playlist_scripts((string) ($op['type'] ?? 'audio'));
                        $probe_out[] = [
                            'style_enqueued' => wp_style_is('wp-mediaelement', 'enqueued'),
                            'script_enqueued' => wp_script_is('wp-playlist', 'enqueued'),
                            'wp_footer_has' => has_action('wp_footer', 'wp_underscore_playlist_templates') !== false,
                            'admin_footer_has' => has_action('admin_footer', 'wp_underscore_playlist_templates') !== false,
                        ];
                    } elseif ($fn === 'wp_playlist_shortcode') {
                        global $wp_query;
                        $prev_feed = $wp_query->is_feed;
                        if (!empty($op['is_feed'])) {
                            $wp_query->is_feed = true;
                        }
                        $probe_out[] = wp_playlist_shortcode($op['attr'] ?? []);
                        $wp_query->is_feed = $prev_feed;
                    } else {
                        $probe_out[] = null;
                    }
                }
                if (!empty($db_ids)) {
                    $id_list = implode(',', $db_ids);
                    $wpdb->query("DELETE FROM {$wpdb->postmeta} WHERE post_id IN ({$id_list})");
                    $wpdb->query("DELETE FROM {$wpdb->posts} WHERE ID IN ({$id_list})");
                    foreach ($db_ids as $did) {
                        clean_post_cache($did);
                    }
                }
                $results[] = $probe_out;
                break;
            case 'media_misc_probe':
                $probe_out = [];
                foreach (($call['ops'] ?? []) as $op) {
                    $fn = $op['fn'] ?? '';
                    if ($fn === 'wp_get_chromium_major_version') {
                        $had_ua = array_key_exists('HTTP_USER_AGENT', $_SERVER);
                        $prev_ua = $had_ua ? $_SERVER['HTTP_USER_AGENT'] : null;
                        if (array_key_exists('ua', $op) && $op['ua'] !== null) {
                            $_SERVER['HTTP_USER_AGENT'] = (string) $op['ua'];
                        } else {
                            unset($_SERVER['HTTP_USER_AGENT']);
                        }
                        $probe_out[] = wp_get_chromium_major_version();
                        if ($had_ua) {
                            $_SERVER['HTTP_USER_AGENT'] = $prev_ua;
                        } else {
                            unset($_SERVER['HTTP_USER_AGENT']);
                        }
                    } elseif ($fn === 'wp_add_crossorigin_attributes') {
                        $probe_out[] = wp_add_crossorigin_attributes((string) ($op['html'] ?? ''));
                    } elseif ($fn === 'wp_set_client_side_media_processing_flag') {
                        $had_host = array_key_exists('HTTP_HOST', $_SERVER);
                        $prev_host = $had_host ? $_SERVER['HTTP_HOST'] : null;
                        $had_ua = array_key_exists('HTTP_USER_AGENT', $_SERVER);
                        $prev_ua = $had_ua ? $_SERVER['HTTP_USER_AGENT'] : null;
                        $_SERVER['HTTP_HOST'] = (string) ($op['host'] ?? '127.0.0.1:8081');
                        if (array_key_exists('ua', $op) && $op['ua'] !== null) {
                            $_SERVER['HTTP_USER_AGENT'] = (string) $op['ua'];
                        } else {
                            unset($_SERVER['HTTP_USER_AGENT']);
                        }
                        $scripts = wp_scripts();
                        $prev_before = $scripts->get_data('wp-block-editor', 'before');
                        if (isset($scripts->registered['wp-block-editor'])) {
                            unset($scripts->registered['wp-block-editor']->extra['before']);
                        }
                        wp_set_client_side_media_processing_flag();
                        $after = $scripts->get_data('wp-block-editor', 'before');
                        $probe_out[] = is_array($after)
                            ? array_values(array_filter($after, 'is_string'))
                            : [];
                        if (isset($scripts->registered['wp-block-editor'])) {
                            if ($prev_before === false) {
                                unset($scripts->registered['wp-block-editor']->extra['before']);
                            } else {
                                $scripts->registered['wp-block-editor']->extra['before'] = $prev_before;
                            }
                        }
                        if ($had_host) {
                            $_SERVER['HTTP_HOST'] = $prev_host;
                        } else {
                            unset($_SERVER['HTTP_HOST']);
                        }
                        if ($had_ua) {
                            $_SERVER['HTTP_USER_AGENT'] = $prev_ua;
                        } else {
                            unset($_SERVER['HTTP_USER_AGENT']);
                        }
                    } elseif ($fn === 'wp_start_cross_origin_isolation_output_buffer') {
                        $had_ua = array_key_exists('HTTP_USER_AGENT', $_SERVER);
                        $prev_ua = $had_ua ? $_SERVER['HTTP_USER_AGENT'] : null;
                        if (array_key_exists('ua', $op) && $op['ua'] !== null) {
                            $_SERVER['HTTP_USER_AGENT'] = (string) $op['ua'];
                        } else {
                            unset($_SERVER['HTTP_USER_AGENT']);
                        }
                        $html = (string) ($op['html'] ?? '');
                        ob_start();
                        $level_before = ob_get_level();
                        wp_start_cross_origin_isolation_output_buffer();
                        if (ob_get_level() > $level_before) {
                            echo $html;
                            ob_end_flush();
                            $out_html = ob_get_clean();
                            $probe_out[] = ['started' => true, 'html' => $out_html];
                        } else {
                            ob_end_clean();
                            $probe_out[] = ['started' => false, 'html' => $html];
                        }
                        if ($had_ua) {
                            $_SERVER['HTTP_USER_AGENT'] = $prev_ua;
                        } else {
                            unset($_SERVER['HTTP_USER_AGENT']);
                        }
                    } elseif ($fn === 'wp_show_heic_upload_error') {
                        $probe_out[] = wp_show_heic_upload_error($op['settings'] ?? []);
                    } elseif ($fn === 'wpview_media_sandbox_styles') {
                        $probe_out[] = wpview_media_sandbox_styles();
                    } elseif ($fn === 'wp_get_media_creation_timestamp') {
                        require_once ABSPATH . 'wp-admin/includes/media.php';
                        $probe_out[] = wp_get_media_creation_timestamp($op['metadata'] ?? []);
                    } elseif ($fn === 'wp_add_id3_tag_data') {
                        require_once ABSPATH . 'wp-admin/includes/media.php';
                        $meta = is_array($op['metadata'] ?? null) ? $op['metadata'] : [];
                        $data = is_array($op['data'] ?? null) ? $op['data'] : [];
                        wp_add_id3_tag_data($meta, $data);
                        $probe_out[] = $meta;
                    } elseif ($fn === 'wp_read_video_metadata') {
                        require_once ABSPATH . 'wp-admin/includes/media.php';
                        $probe_out[] = wp_read_video_metadata((string) ($op['path'] ?? ''));
                    } elseif ($fn === '_cleanup_image_add_caption') {
                        require_once ABSPATH . 'wp-admin/includes/media.php';
                        $probe_out[] = _cleanup_image_add_caption([(string) ($op['text'] ?? '')]);
                    } elseif ($fn === 'image_add_caption') {
                        require_once ABSPATH . 'wp-admin/includes/media.php';
                        $probe_out[] = image_add_caption(
                            (string) ($op['html'] ?? ''),
                            (int) ($op['id'] ?? 0),
                            (string) ($op['caption'] ?? ''),
                            (string) ($op['title'] ?? ''),
                            (string) ($op['align'] ?? ''),
                            (string) ($op['url'] ?? ''),
                            $op['size'] ?? 'medium',
                            (string) ($op['alt'] ?? '')
                        );
                    } elseif ($fn === 'get_image_send_to_editor') {
                        require_once ABSPATH . 'wp-admin/includes/media.php';
                        $probe_out[] = get_image_send_to_editor(
                            (int) ($op['id'] ?? 0),
                            (string) ($op['caption'] ?? ''),
                            (string) ($op['title'] ?? ''),
                            (string) ($op['align'] ?? ''),
                            (string) ($op['url'] ?? ''),
                            $op['rel'] ?? false,
                            $op['size'] ?? 'medium',
                            (string) ($op['alt'] ?? '')
                        );
                    } elseif ($fn === 'image_media_send_to_editor') {
                        require_once ABSPATH . 'wp-admin/includes/media.php';
                        $probe_out[] = image_media_send_to_editor(
                            (string) ($op['html'] ?? ''),
                            (int) ($op['id'] ?? 0),
                            is_array($op['attachment'] ?? null) ? $op['attachment'] : []
                        );
                    } elseif ($fn === 'media_send_to_editor') {
                        $script = 'define("ABSPATH", ' . var_export(ABSPATH, true) . ');'
                            . 'require_once ABSPATH . "wp-load.php";'
                            . 'require_once ABSPATH . "wp-admin/includes/media.php";'
                            . 'media_send_to_editor(' . var_export((string) ($op['html'] ?? ''), true) . ');';
                        $cmd = escapeshellarg(PHP_BINARY) . ' -r ' . escapeshellarg($script);
                        $probe_out[] = (string) shell_exec($cmd);
                    } else {
                        $probe_out[] = null;
                    }
                }
                $results[] = $probe_out;
                break;
        }
    }
    $out[] = $results;
}
echo json_encode($out, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES);
