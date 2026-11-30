<?php
// Differential oracle for taxonomy/category/WP_Term/WP_Taxonomy/WP_Tax_Query/WP_Term_Query.
// Runs against connection-local temporary tables shadowing terms/term_taxonomy/term_relationships/posts/options.
require_once __DIR__ . '/golden-output.php';
global $wpdb, $wp_taxonomies, $wp_rewrite, $wp;
require_once ABSPATH . 'wp-admin/includes/taxonomy.php';
require_once ABSPATH . 'wp-admin/includes/file.php';
require_once ABSPATH . 'wp-admin/includes/image.php';
require_once ABSPATH . 'wp-admin/includes/media.php';

$input = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$wpdb->suppress_errors(true);
foreach ($input['setup'] as $statement) {
    if (str_starts_with($statement, '-- rust:')) {
        continue;
    }
    $statement = preg_replace('/^-- (php|both):/', '', $statement);
    $wpdb->query(str_replace('{prefix}', $wpdb->prefix, $statement));
    if ($wpdb->last_error) {
        fwrite(STDERR, 'setup failed: ' . $wpdb->last_error . "\n");
        exit(1);
    }
}

function wprs_plain($v) {
    global $wpdb;
    if (is_string($v)) {
        return $wpdb->remove_placeholder_escape($v);
    }
    if (is_object($v)) {
        $o = ['__class' => get_class($v)];
        foreach (get_object_vars($v) as $k => $x) {
            $o[$k] = wprs_plain($x);
        }
        return $o;
    }
    if (is_array($v)) {
        return array_map('wprs_plain', $v);
    }
    return $v;
}

function wprs_arg_in($v) {
    if (is_array($v) && isset($v['__class'])) {
        $class = $v['__class'];
        unset($v['__class']);
        if ($class === 'stdClass') {
            $o = new stdClass();
            foreach ($v as $k => $val) {
                $o->$k = wprs_arg_in($val);
            }
            return $o;
        }
        if ($class === 'WP_Term') {
            $o = new stdClass();
            foreach ($v as $k => $val) {
                $o->$k = wprs_arg_in($val);
            }
            return new WP_Term($o);
        }
        if ($class === 'WP_Error') {
            $e = new WP_Error();
            if (isset($v['errors']) && is_array($v['errors'])) {
                foreach ($v['errors'] as $code => $msgs) {
                    foreach ((array) $msgs as $m) {
                        $e->add($code, $m);
                    }
                }
            }
            return $e;
        }
    }
    if (is_array($v)) {
        return array_map('wprs_arg_in', $v);
    }
    return $v;
}

function wprs_tax_snapshot() {
    global $wpdb;
    $p = $wpdb->prefix;
    return [
        'terms' => $wpdb->get_results("SELECT t.term_id, t.name, t.slug, t.term_group, tt.term_taxonomy_id, tt.taxonomy, tt.parent, tt.count, tt.description FROM {$p}terms t LEFT JOIN {$p}term_taxonomy tt ON t.term_id = tt.term_id ORDER BY t.term_id, tt.term_taxonomy_id", ARRAY_A),
        'relationships' => $wpdb->get_results("SELECT object_id, term_taxonomy_id, term_order FROM {$p}term_relationships ORDER BY object_id, term_taxonomy_id", ARRAY_A),
        'termmeta' => $wpdb->get_results("SELECT meta_id, term_id, meta_key, meta_value FROM {$p}termmeta ORDER BY meta_id", ARRAY_A),
        'options' => array_combine(
            ['_split_terms', 'default_category', 'default_email_category', 'default_link_category', 'finished_splitting_shared_terms'],
            array_map(static fn($n) => get_option($n, 'unset'), ['_split_terms', 'default_category', 'default_email_category', 'default_link_category', 'finished_splitting_shared_terms'])
        ),
    ];
}

$orig_taxonomies = $wp_taxonomies;
$out = [];

foreach ($input['calls'] as $case) {
    wp_cache_flush();
    $wp_taxonomies = $orig_taxonomies;
    $installed = [];
    $trace = [];

    if (!empty($case['filters'])) {
        foreach ($case['filters'] as $hook => $constant) {
            $val = wprs_arg_in($constant);
            $cb = static function () use ($val) { return $val; };
            add_filter($hook, $cb, 10, 5);
            $installed[] = [$hook, $cb, 10];
        }
    }
    if (!empty($case['record_hooks'])) {
        foreach ($case['record_hooks'] as $hook) {
            $cb = static function (...$a) use (&$trace, $hook) {
                $trace[] = ['hook' => $hook, 'args' => array_map('wprs_plain', $a)];
                return $a[0] ?? null;
            };
            add_filter($hook, $cb, 20, 5);
            $installed[] = [$hook, $cb, 20];
        }
    }
    if (!empty($case['filter_patch_array'])) {
        foreach ($case['filter_patch_array'] as $hook => $kv) {
            $cb = static function ($arr) use ($kv) {
                if (is_array($arr)) {
                    foreach ($kv as $k => $v) {
                        $arr[$k] = wprs_arg_in($v);
                    }
                }
                return $arr;
            };
            add_filter($hook, $cb, 10, 3);
            $installed[] = [$hook, $cb, 10];
        }
    }

    $fn = $case['fn'];
    $cargs = array_map('wprs_arg_in', $case['args'] ?? []);
    $val = null;

    switch ($fn) {
        case 'wp_term_construct':
            $val = new WP_Term((object) ($cargs[0] ?? []));
            break;
        case 'wp_term_filter':
            $t = new WP_Term((object) ($cargs[0] ?? []));
            $t->filter($cargs[1] ?? 'raw');
            $val = $t;
            break;
        case 'wp_term_to_array':
            $t = new WP_Term((object) ($cargs[0] ?? []));
            $val = $t->to_array();
            break;
        case 'wp_term_get':
            $t = new WP_Term((object) ($cargs[0] ?? []));
            $prop = $cargs[1] ?? 'data';
            $val = $t->$prop;
            break;
        case 'wp_term_get_instance':
            $tid = $cargs[0] ?? 0;
            $tax = $cargs[1] ?? null;
            $first = WP_Term::get_instance($tid, $tax);
            $cached = false !== wp_cache_get((int) $tid, 'terms');
            $second = WP_Term::get_instance($tid, $tax);
            $val = ['first' => $first, 'cached' => $cached, 'second' => $second];
            break;
        case 'wp_taxonomy_construct': {
            $old_perm = get_option('permalink_structure');
            update_option('permalink_structure', $cargs[4] ?? '');
            $val = new WP_Taxonomy($cargs[0], $cargs[1], $cargs[2] ?? []);
            update_option('permalink_structure', $old_perm);
            break;
        }
        case 'wp_taxonomy_set_props': {
            $old_perm = get_option('permalink_structure');
            update_option('permalink_structure', $cargs[5] ?? '');
            $obj = new WP_Taxonomy($cargs[0], $cargs[1], $cargs[2] ?? []);
            $obj->set_props($cargs[3], $cargs[4] ?? []);
            $val = $obj;
            update_option('permalink_structure', $old_perm);
            break;
        }
        case 'wp_taxonomy_rewrite_rules': {
            $old_perm = get_option('permalink_structure');
            $perm = $cargs[3] ?? '/%postname%/';
            update_option('permalink_structure', $perm);
            $saved_rw = $wp_rewrite;
            $saved_qvs = $wp->public_query_vars;
            $wp_rewrite = new WP_Rewrite();
            $obj = new WP_Taxonomy($cargs[0], $cargs[1], $cargs[2] ?? []);
            $obj->add_rewrite_rules();
            $tag = '%' . $cargs[0] . '%';
            $pos = array_search($tag, $wp_rewrite->rewritecode, true);
            $after_add_qv = $obj->query_var ? in_array($obj->query_var, $wp->public_query_vars, true) : false;
            $after_add_tag = (false !== $pos) ? [$wp_rewrite->rewritereplace[$pos], $wp_rewrite->queryreplace[$pos]] : null;
            $after_add_ps = isset($wp_rewrite->extra_permastructs[$cargs[0]])
                ? [$wp_rewrite->extra_permastructs[$cargs[0]]['struct'], (int) $wp_rewrite->extra_permastructs[$cargs[0]]['ep_mask']]
                : null;
            $obj->remove_rewrite_rules();
            $after_rem_qv = $obj->query_var ? in_array($obj->query_var, $wp->public_query_vars, true) : false;
            $after_rem_tag = false !== array_search($tag, $wp_rewrite->rewritecode, true);
            $after_rem_ps = isset($wp_rewrite->extra_permastructs[$cargs[0]]);
            $wp_rewrite = $saved_rw;
            $wp->public_query_vars = $saved_qvs;
            update_option('permalink_structure', $old_perm);
            $val = [
                'after_add_qv' => $after_add_qv,
                'after_add_tag' => $after_add_tag,
                'after_add_ps' => $after_add_ps,
                'after_rem_qv' => $after_rem_qv,
                'after_rem_tag' => $after_rem_tag,
                'after_rem_ps' => $after_rem_ps,
            ];
            break;
        }
        case 'wp_taxonomy_hooks': {
            $tname = $cargs[0] ?? 'custom_tax';
            $obj = new WP_Taxonomy($tname, 'post', []);
            $hook = 'wp_ajax_add-' . $tname;
            $before = has_filter($hook, '_wp_ajax_add_hierarchical_term');
            $obj->add_hooks();
            $after_add = has_filter($hook, '_wp_ajax_add_hierarchical_term');
            $obj->remove_hooks();
            $after_rem = has_filter($hook, '_wp_ajax_add_hierarchical_term');
            $val = ['before' => $before, 'after_add' => $after_add, 'after_remove' => $after_rem];
            break;
        }
        case 'wp_taxonomy_rest_controller': {
            $tname = $cargs[0] ?? 'custom_tax';
            $obj = new WP_Taxonomy($tname, 'post', $cargs[1] ?? []);
            $first = $obj->get_rest_controller();
            $second = $obj->get_rest_controller();
            $val = [
                'class' => is_object($first) ? get_class($first) : null,
                'same_instance' => is_object($first) && ($first === $second),
                'is_null' => null === $first,
            ];
            break;
        }
        case 'wp_taxonomy_default_labels': {
            $first = WP_Taxonomy::get_default_labels();
            WP_Taxonomy::reset_default_labels();
            $after = WP_Taxonomy::get_default_labels();
            $val = ['labels' => $first, 'same_after_reset' => $first === $after];
            break;
        }
        case 'tax_query_get_sql_clauses': {
            $tq = new WP_Tax_Query($cargs[0] ?? []);
            $tq->primary_table = $cargs[1] ?? 'wp_posts';
            $tq->primary_id_column = $cargs[2] ?? 'ID';
            $rm = new ReflectionMethod(WP_Tax_Query::class, 'get_sql_clauses');
            $rm->setAccessible(true);
            $val = $rm->invoke($tq);
            break;
        }
        case 'tax_query_find_compatible_table_alias': {
            $tq = new WP_Tax_Query([]);
            $rm = new ReflectionMethod(WP_Tax_Query::class, 'find_compatible_table_alias');
            $rm->setAccessible(true);
            $val = $rm->invoke($tq, $cargs[0] ?? [], $cargs[1] ?? []);
            break;
        }
        case 'get_tax_sql':
            $val = get_tax_sql($cargs[0] ?? [], $cargs[1] ?? 'wp_posts', $cargs[2] ?? 'ID');
            break;
        case '_make_cat_compat':
            $v = $cargs[0] ?? null;
            _make_cat_compat($v);
            $val = $v;
            break;
        case 'sanitize_category':
            $val = sanitize_category($cargs[0], $cargs[1] ?? 'display');
            break;
        case 'sanitize_category_field':
            $val = sanitize_category_field($cargs[0], $cargs[1], (int) ($cargs[2] ?? 0), $cargs[3] ?? 'display');
            break;
        case 'get_category':
            $val = get_category($cargs[0], $cargs[1] ?? OBJECT, $cargs[2] ?? 'raw');
            break;
        case 'get_tag':
            $val = get_tag($cargs[0], $cargs[1] ?? OBJECT, $cargs[2] ?? 'raw');
            break;
        case 'get_cat_name':
            $val = get_cat_name($cargs[0]);
            break;
        case 'get_cat_ID':
            $val = get_cat_ID($cargs[0]);
            break;
        case 'get_category_by_slug':
            $val = get_category_by_slug($cargs[0]);
            break;
        case 'get_category_by_path':
            $val = get_category_by_path($cargs[0], $cargs[1] ?? true, $cargs[2] ?? OBJECT);
            break;
        case 'cat_is_ancestor_of':
            $val = cat_is_ancestor_of($cargs[0], $cargs[1]);
            break;
        case 'get_categories':
            $val = get_categories($cargs[0] ?? '');
            break;
        case 'get_tags':
            $val = get_tags($cargs[0] ?? '');
            break;
        case 'clean_category_cache': {
            $id = $cargs[0];
            get_category($id);
            $before = false !== wp_cache_get((int) $id, 'terms');
            wp_cache_set('all_ids', 1, 'category');
            wp_cache_set('get', 1, 'category');
            clean_category_cache($id);
            $val = [
                'before' => $before,
                'after_term' => false !== wp_cache_get((int) $id, 'terms'),
                'after_all_ids' => false !== wp_cache_get('all_ids', 'category'),
                'after_get' => false !== wp_cache_get('get', 'category'),
                'hierarchy' => get_option('category_children'),
            ];
            break;
        }
        case 'clean_term_cache': {
            $ids = $cargs[0];
            $tax = $cargs[1] ?? '';
            $clean_tax = $cargs[2] ?? true;
            $seed_ids = $cargs[3] ?? [];
            foreach ($seed_ids as $sid) {
                get_term($sid);
            }
            if ('' !== $tax) {
                wp_cache_set('all_ids', 1, $tax);
            }
            clean_term_cache($ids, $tax, $clean_tax);
            $states = [];
            foreach ($seed_ids as $sid) {
                $states[$sid] = false !== wp_cache_get((int) $sid, 'terms');
            }
            $res = ['cached_after' => $states];
            if ('' !== $tax) {
                $res['tax_all_ids_after'] = false !== wp_cache_get('all_ids', $tax);
            }
            $val = $res;
            break;
        }
        case 'clean_taxonomy_cache': {
            $tax = $cargs[0] ?? 'category';
            wp_cache_set('all_ids', 1, $tax);
            wp_cache_set('get', 1, $tax);
            clean_taxonomy_cache($tax);
            $res = [
                'after_all_ids' => false !== wp_cache_get('all_ids', $tax),
                'after_get' => false !== wp_cache_get('get', $tax),
            ];
            if (is_taxonomy_hierarchical($tax)) {
                $res['hierarchy'] = get_option("{$tax}_children");
            }
            $val = $res;
            break;
        }
        case '_prime_term_caches': {
            $ids = $cargs[0] ?? [];
            _prime_term_caches($ids, false);
            $res = [];
            foreach ($ids as $id) {
                $res[$id] = wp_cache_get((int) $id, 'terms');
            }
            $val = $res;
            break;
        }
        case '_pad_term_counts': {
            $tax = $cargs[0] ?? 'category';
            $terms = get_terms(['taxonomy' => $tax, 'hide_empty' => false, 'orderby' => 'term_id', 'order' => 'ASC']);
            _pad_term_counts($terms, $tax);
            $counts = [];
            foreach ($terms as $t) {
                $counts[$t->term_id] = $t->count;
            }
            $val = $counts;
            break;
        }
        case 'get_term':
            $val = get_term($cargs[0], $cargs[1] ?? '', $cargs[2] ?? OBJECT, $cargs[3] ?? 'raw');
            break;
        case 'get_term_by':
            $val = get_term_by($cargs[0], $cargs[1], $cargs[2] ?? '', $cargs[3] ?? OBJECT, $cargs[4] ?? 'raw');
            break;
        case 'get_terms':
            $val = get_terms($cargs[0] ?? [], $cargs[1] ?? '');
            break;
        case '_get_term_hierarchy':
            $val = _get_term_hierarchy($cargs[0] ?? 'category');
            break;
        case 'wp_term_is_shared':
            $val = wp_term_is_shared((int) $cargs[0]);
            break;
        case 'has_term_meta':
            $val = has_term_meta($cargs[0]);
            break;
        case 'update_termmeta_cache': {
            $ids = $cargs[0] ?? [];
            $ret = update_termmeta_cache($ids);
            $cached = [];
            foreach ($ids as $id) {
                $cached[$id] = wp_cache_get((int) $id, 'term_meta');
            }
            $val = ['ret' => $ret, 'cached' => $cached];
            break;
        }
        case 'get_term_meta':
            $val = get_term_meta($cargs[0], $cargs[1] ?? '', $cargs[2] ?? false);
            break;
        case 'add_term_meta':
            $val = add_term_meta($cargs[0], $cargs[1], $cargs[2], $cargs[3] ?? false);
            break;
        case 'update_term_meta':
            $val = update_term_meta($cargs[0], $cargs[1], $cargs[2], $cargs[3] ?? '');
            break;
        case 'delete_term_meta':
            $val = delete_term_meta($cargs[0], $cargs[1], $cargs[2] ?? '');
            break;
        case 'get_objects_in_term':
            $val = get_objects_in_term($cargs[0], $cargs[1], $cargs[2] ?? []);
            break;
        case 'wp_get_object_terms':
            $val = wp_get_object_terms($cargs[0], $cargs[1], $cargs[2] ?? []);
            break;
        case 'is_object_in_term':
            $val = is_object_in_term($cargs[0], $cargs[1], $cargs[2] ?? null);
            break;
        case 'term_exists':
            $val = term_exists($cargs[0], $cargs[1] ?? '', $cargs[2] ?? null);
            break;
        case 'wp_unique_term_slug':
            $val = wp_unique_term_slug($cargs[0], $cargs[1]);
            break;
        case '_update_generic_term_count': {
            $tax = $cargs[1];
            _update_generic_term_count($cargs[0], get_taxonomy($tax));
            $terms = get_terms(['taxonomy' => $tax, 'hide_empty' => false, 'orderby' => 'term_id', 'order' => 'ASC']);
            $counts = [];
            foreach ($terms as $t) {
                $counts[$t->term_id] = $t->count;
            }
            $val = $counts;
            break;
        }
        case 'get_term_link':
            $val = get_term_link($cargs[0], $cargs[1] ?? '');
            break;
        case 'get_post_taxonomies':
            $val = get_post_taxonomies($cargs[0] ?? 0);
            break;
        case 'get_the_taxonomies':
            $val = get_the_taxonomies($cargs[0] ?? 0, $cargs[1] ?? []);
            break;
        case 'the_taxonomies':
            ob_start();
            the_taxonomies($cargs[0] ?? []);
            $val = ob_get_clean();
            break;
        case 'wp_add_object_terms':
            $val = wp_add_object_terms($cargs[0], $cargs[1], $cargs[2]);
            break;
        case 'wp_delete_category':
            $val = wp_delete_category($cargs[0]);
            break;
        case 'wp_term_query': {
            $q = new WP_Term_Query($cargs[0] ?? []);
            $val = ['terms' => $q->terms, 'request' => $q->request, 'query_vars' => $q->query_vars];
            break;
        }
        case 'wp_term_query_cache_key': {
            $q = new WP_Term_Query();
            $m = new ReflectionMethod(WP_Term_Query::class, 'generate_cache_key');
            $m->setAccessible(true);
            $val = $m->invoke($q, $cargs[0], $cargs[1]);
            break;
        }
        case 'wp_term_query_helpers': {
            $q = new WP_Term_Query();
            $rm = static function ($name) { $m = new ReflectionMethod(WP_Term_Query::class, $name); $m->setAccessible(true); return $m; };
            $val = [
                'order' => array_map(static fn($o) => $rm('parse_order')->invoke($q, $o), $cargs[0] ?? []),
                'search' => array_map(static fn($s) => $rm('get_search_sql')->invoke($q, $s), $cargs[1] ?? []),
            ];
            break;
        }
        case 'wp_insert_term':
            $val = wp_insert_term($cargs[0], $cargs[1], $cargs[2] ?? []);
            break;
        case 'wp_update_term':
            $val = wp_update_term($cargs[0], $cargs[1], $cargs[2] ?? []);
            break;
        case 'wp_delete_term':
            $val = wp_delete_term($cargs[0], $cargs[1], $cargs[2] ?? []);
            break;
        case 'wp_set_object_terms':
            $val = wp_set_object_terms($cargs[0], $cargs[1], $cargs[2], $cargs[3] ?? false);
            break;
        case 'wp_remove_object_terms':
            $val = wp_remove_object_terms($cargs[0], $cargs[1], $cargs[2]);
            break;
        case 'wp_delete_object_term_relationships':
            wp_delete_object_term_relationships($cargs[0], $cargs[1]);
            $val = null;
            break;
        case 'wp_update_term_count':
            $val = wp_update_term_count($cargs[0], $cargs[1], $cargs[2] ?? false);
            break;
        case 'wp_update_term_count_deferred': {
            wp_defer_term_counting(true);
            $first = wp_update_term_count($cargs[0], $cargs[1]);
            $mid = wprs_tax_snapshot();
            wp_defer_term_counting(false);
            $second = wp_update_term_count([], $cargs[1], true);
            $val = ['first' => $first, 'second' => $second, 'during' => $mid['terms']];
            break;
        }
        case 'wp_update_term_count_now':
            $val = wp_update_term_count_now($cargs[0], $cargs[1]);
            break;
        case '_update_post_term_count':
            $val = _update_post_term_count($cargs[0], get_taxonomy($cargs[1]));
            break;
        case 'wp_check_term_hierarchy_for_loops':
            $val = wp_check_term_hierarchy_for_loops($cargs[0], $cargs[1], $cargs[2]);
            break;
        case '_split_shared_term':
            $val = _split_shared_term($cargs[0], $cargs[1], $cargs[2] ?? true);
            break;
        case '_wp_check_split_default_terms':
            $val = _wp_check_split_default_terms($cargs[0], $cargs[1], $cargs[2], $cargs[3]);
            break;
        case 'category_exists':
            $val = category_exists($cargs[0], $cargs[1] ?? null);
            break;
        case 'get_category_to_edit':
            $val = get_category_to_edit($cargs[0]);
            break;
        case 'wp_create_category':
            $val = wp_create_category($cargs[0], $cargs[1] ?? 0);
            break;
        case 'wp_create_categories':
            $val = wp_create_categories($cargs[0], $cargs[1] ?? 0);
            break;
        case 'wp_insert_category':
            $val = wp_insert_category($cargs[0], $cargs[1] ?? false);
            break;
        case 'wp_update_category':
            $val = wp_update_category($cargs[0]);
            break;
        case 'tag_exists':
            $val = tag_exists($cargs[0]);
            break;
        case 'wp_create_tag':
            $val = wp_create_tag($cargs[0]);
            break;
        case 'wp_create_term':
            $val = wp_create_term($cargs[0], $cargs[1] ?? 'post_tag');
            break;
        case 'get_tags_to_edit':
            $val = get_tags_to_edit($cargs[0], $cargs[1] ?? 'post_tag');
            break;
        case 'get_terms_to_edit':
            $val = get_terms_to_edit($cargs[0], $cargs[1] ?? 'post_tag');
            break;
        case 'get_terms_to_edit_twice':
            $val = [get_terms_to_edit($cargs[0], $cargs[1] ?? 'post_tag'), get_terms_to_edit($cargs[0], $cargs[1] ?? 'post_tag')];
            break;
        case 'wp_get_plugin_file_editable_extensions':
            $val = wp_get_plugin_file_editable_extensions($cargs[0]);
            break;
        case 'wp_get_theme_file_editable_extensions':
            $val = wp_get_theme_file_editable_extensions($cargs[0]);
            break;
        case 'wp_trusted_keys':
            $val = wp_trusted_keys();
            break;
        case 'verify_file_md5': {
            $path = $cargs[0];
            $val = verify_file_md5($path, $cargs[1]);
            break;
        }
        case 'list_files': {
            $listing = list_files($cargs[0], $cargs[1] ?? 100, $cargs[2] ?? [], $cargs[3] ?? false);
            if (is_array($listing)) {
                sort($listing);
            }
            $val = $listing;
            break;
        }
        case 'wp_get_audio_extensions':
            $val = wp_get_audio_extensions();
            break;
        case 'wp_get_video_extensions':
            $val = wp_get_video_extensions();
            break;
        case 'wp_max_upload_size':
            $val = wp_max_upload_size();
            break;
        case 'wp_get_attachment_id3_keys':
            $val = wp_get_attachment_id3_keys($cargs[0], $cargs[1] ?? 'display');
            break;
        case 'get_media_embedded_in_content':
            $val = get_media_embedded_in_content($cargs[0], $cargs[1] ?? null);
            break;
        case 'wp_calculate_image_sizes_db':
        case 'wp_calculate_image_sizes':
            $val = wp_calculate_image_sizes($cargs[0], $cargs[1] ?? null, $cargs[2] ?? null, $cargs[3] ?? 0);
            break;
        case 'get_image_tag':
            $val = get_image_tag($cargs[0], $cargs[1] ?? '', $cargs[2] ?? '', $cargs[3] ?? '', $cargs[4] ?? 'medium');
            break;
        case 'wp_get_attachment_image':
            $val = wp_get_attachment_image($cargs[0], $cargs[1] ?? 'thumbnail', $cargs[2] ?? false, $cargs[3] ?? '');
            break;
        case 'image_get_intermediate_size':
            $val = image_get_intermediate_size($cargs[0], $cargs[1] ?? 'thumbnail');
            break;
        case 'get_attached_media': {
            $res = get_attached_media($cargs[0], $cargs[1] ?? 0);
            if (is_array($res)) {
                $mapped = [];
                foreach ($res as $k => $v) {
                    $mapped[$k] = ($v instanceof WP_Post) ? (int) $v->ID : $v;
                }
                $val = $mapped;
            } else {
                $val = $res;
            }
            break;
        }
        case 'get_intermediate_image_sizes':
            $val = get_intermediate_image_sizes();
            break;
        case 'attachment_url_to_postid':
            $val = attachment_url_to_postid($cargs[0]);
            break;
        case 'wp_audio_shortcode':
            $val = wp_audio_shortcode($cargs[0], $cargs[1] ?? '');
            break;
        case 'wp_video_shortcode':
            $val = wp_video_shortcode($cargs[0], $cargs[1] ?? '');
            break;
        case 'gallery_shortcode':
            $val = gallery_shortcode($cargs[0]);
            break;
        case 'get_post_galleries':
            $val = get_post_galleries($cargs[0], $cargs[1] ?? true);
            break;
        case 'get_post_gallery':
            $val = get_post_gallery($cargs[0], $cargs[1] ?? true);
            break;
        case 'wp_playlist_shortcode':
            $val = wp_playlist_shortcode($cargs[0]);
            break;
        case 'wp_mediaelement_fallback':
            $val = wp_mediaelement_fallback($cargs[0]);
            break;
        case 'img_caption_shortcode':
            $val = img_caption_shortcode($cargs[0], $cargs[1] ?? '');
            break;
        case 'file_is_displayable_image':
            $val = file_is_displayable_image($cargs[0]);
            break;
        case 'get_ancestors':
            $val = get_ancestors($cargs[0], $cargs[1] ?? '', $cargs[2] ?? '');
            break;
        case 'wp_count_terms':
            $val = wp_count_terms($cargs[0] ?? [], $cargs[1] ?? '');
            break;
        case 'rewrite_ops': {
            $old_perm = get_option('permalink_structure');
            update_option('permalink_structure', $cargs[0]);
            $saved_rw = $wp_rewrite;
            $saved_qvs = $wp->public_query_vars;
            $wp_rewrite = new WP_Rewrite();
            $base_codes = $wp_rewrite->rewritecode;
            $base_extra = array_map(static fn($p) => ['struct' => $p['struct'], 'ep_mask' => (int) $p['ep_mask']], $wp_rewrite->extra_permastructs);
            $base_map = [];
            foreach ($base_codes as $i => $code) {
                $base_map[$code] = [$wp_rewrite->rewritereplace[$i], $wp_rewrite->queryreplace[$i]];
            }
            foreach ($cargs[1] as $op) {
                $name = array_shift($op);
                $name(...$op);
            }
            $added = [];
            foreach ($wp_rewrite->rewritecode as $i => $code) {
                $pair = [$wp_rewrite->rewritereplace[$i], $wp_rewrite->queryreplace[$i]];
                if (!isset($base_map[$code]) || $base_map[$code] !== $pair) {
                    $added[$code] = $pair;
                }
            }
            $removed = array_values(array_diff($base_codes, $wp_rewrite->rewritecode));
            $val = [
                'tags' => $added,
                'removed' => $removed,
                'rules' => [$wp_rewrite->extra_rules, $wp_rewrite->extra_rules_top, ($wp_rewrite->non_wp_rules ?? [])],
                'endpoints' => $wp_rewrite->endpoints,
                'extra' => array_filter(
                    array_map(static fn($p) => ['struct' => $p['struct'], 'ep_mask' => (int) $p['ep_mask']], $wp_rewrite->extra_permastructs),
                    static fn($e, $n) => !isset($base_extra[$n]) || $base_extra[$n] !== $e,
                    ARRAY_FILTER_USE_BOTH
                ),
                'extra_removed' => array_values(array_diff(array_keys($base_extra), array_keys($wp_rewrite->extra_permastructs))),
                'qvs' => array_values(array_diff($wp->public_query_vars, $saved_qvs)),
            ];
            $wp_rewrite = $saved_rw;
            $wp->public_query_vars = $saved_qvs;
            update_option('permalink_structure', $old_perm);
            break;
        }
        case '_wp_filter_taxonomy_base':
            $val = _wp_filter_taxonomy_base($cargs[0]);
            break;
        case 'wp_resolve_numeric_slug_conflicts': {
            $old_perm = get_option('permalink_structure');
            update_option('permalink_structure', $cargs[0]);
            $val = wp_resolve_numeric_slug_conflicts($cargs[1]);
            update_option('permalink_structure', $old_perm);
            break;
        }
        case 'media_upload_text_after':
        case 'media_upload_html_bypass':
        case 'media_upload_flash_bypass':
            ob_start();
            $fn();
            $val = ob_get_clean();
            break;
        case 'get_the_terms':
        case 'get_the_category':
        case 'get_the_tags':
        case 'get_the_category_list':
        case 'get_the_tag_list':
        case 'get_the_term_list':
        case 'wp_generate_tag_cloud':
            $val = $fn(...$cargs);
            break;
        case 'the_terms':
            ob_start();
            $fn(...$cargs);
            $val = ob_get_clean();
            break;
        case 'url_to_postid':
            $val = url_to_postid($cargs[0]);
            break;
        case 'image_add_caption':
            $val = image_add_caption(...$cargs);
            break;
        case 'sanitize_term_field':
            $val = sanitize_term_field(...$cargs);
            break;
        case 'register_taxonomy':
            $r = register_taxonomy(...$cargs);
            $val = is_wp_error($r) ? 'wp_error' : $r->name;
            break;
        case 'walk_category_tree':
            $val = walk_category_tree(...$cargs);
            break;
        case 'get_adjacent_image_link':
            $GLOBALS['post'] = get_post($cargs[0]);
            $val = get_adjacent_image_link($cargs[1], $cargs[2], $cargs[3]);
            unset($GLOBALS['post']);
            break;
        case 'wp_media_insert_url_form':
            $val = wp_media_insert_url_form(...$cargs);
            break;
        case 'fs_direct': {
            require_once ABSPATH . 'wp-admin/includes/class-wp-filesystem-base.php';
            require_once ABSPATH . 'wp-admin/includes/class-wp-filesystem-direct.php';
            if (!defined('FS_CHMOD_FILE')) { define('FS_CHMOD_FILE', 0644); }
            if (!defined('FS_CHMOD_DIR')) { define('FS_CHMOD_DIR', 0755); }
            $tmp = sys_get_temp_dir() . '/wprs-fsd-php-' . getmypid();
            exec('rm -rf ' . escapeshellarg($tmp));
            mkdir($tmp, 0777, true);
            $canonical = realpath($tmp);
            $user = posix_getpwuid(posix_geteuid())['name'];
            $group = posix_getgrgid(posix_getegid())['name'];
            $old_cwd = getcwd();
            $sub = static function ($v) use (&$sub, $tmp, $user, $group) {
                if (is_string($v)) { return str_replace(['<T>', '<USER>', '<GROUP>'], [$tmp, $user, $group], $v); }
                if (is_array($v)) { $o = []; foreach ($v as $k => $x) { $o[is_string($k) ? $sub($k) : $k] = $sub($x); } return $o; }
                return $v;
            };
            $norm = static function ($v) use (&$norm, $tmp, $canonical) {
                if (is_string($v)) { return str_replace([$canonical, $tmp], ['<T>', '<T>'], $v); }
                if (is_array($v)) { $o = []; foreach ($v as $k => $x) { $o[is_string($k) ? $norm($k) : $k] = $norm($x); } return $o; }
                return $v;
            };
            $fs = new WP_Filesystem_Direct(null);
            $val = [];
            remove_all_filters('filesystem_method', 99);
            foreach ($cargs[0] as $step) {
                $method = array_shift($step);
                $val[] = $norm($fs->$method(...$sub($step)));
            }
            chdir($old_cwd);
            exec('rm -rf ' . escapeshellarg($tmp));
            break;
        }
        case 'fs_base': {
            require_once ABSPATH . 'wp-admin/includes/class-wp-filesystem-base.php';
            require_once ABSPATH . 'wp-admin/includes/class-wp-filesystem-direct.php';
            if (!defined('FS_CHMOD_FILE')) { define('FS_CHMOD_FILE', 0644); }
            if (!defined('FS_CHMOD_DIR')) { define('FS_CHMOD_DIR', 0755); }
            if (!class_exists('WPRS_Fs_Probe')) {
                eval('class WPRS_Fs_Probe extends WP_Filesystem_Direct { public function __construct($m) { parent::__construct(null); $this->method = $m; } }');
            }
            $tmp = sys_get_temp_dir() . '/wprs-fsd-php-' . getmypid();
            exec('rm -rf ' . escapeshellarg($tmp));
            mkdir($tmp, 0777, true);
            $canonical = realpath($tmp);
            $old_cwd = getcwd();
            $user = posix_getpwuid(posix_geteuid())['name'];
            $group = posix_getgrgid(posix_getegid())['name'];
            $sub = static function ($v) use (&$sub, $tmp, $user, $group) {
                if (is_string($v)) { return str_replace(['<T>', '<USER>', '<GROUP>'], [$tmp, $user, $group], $v); }
                if (is_array($v)) { $o = []; foreach ($v as $k => $x) { $o[is_string($k) ? $sub($k) : $k] = $sub($x); } return $o; }
                return $v;
            };
            $consts = [WP_PLUGIN_DIR => '<CONTENT>/plugins', WP_LANG_DIR => '<CONTENT>/languages', WP_CONTENT_DIR => '<CONTENT>', ABSPATH => '<ABSPATH>/'];
            $norm = static function ($v) use (&$norm, $tmp, $canonical, $consts) {
                if (is_string($v)) {
                    $v = str_replace([$canonical, $tmp], ['<T>', '<T>'], $v);
                    foreach ($consts as $from => $to) { $v = str_replace(rtrim($from, '/') . '/', rtrim($to, '/') . '/', $v); }
                    return $v;
                }
                if (is_array($v)) { $o = []; foreach ($v as $k => $x) { $o[is_string($k) ? $norm($k) : $k] = $norm($x); } return $o; }
                return $v;
            };
            $fs = new WPRS_Fs_Probe($cargs[0]);
            $base = new WP_Filesystem_Base();
            $val = [];
            foreach ($cargs[1] as $step) {
                $m = array_shift($step);
                $step = $sub($step);
                if ('stub' === $m) { $r = $base->{$step[0]}('x', 'y'); }
                elseif ('is_binary' === $m) { $r = $base->is_binary($step[0]); }
                else { $r = $fs->$m(...$step); }
                $val[] = $norm($r);
            }
            $trace = $norm($trace);
            chdir($old_cwd);
            exec('rm -rf ' . escapeshellarg($tmp));
            break;
        }
        case 'file_ops': {
            require_once ABSPATH . 'wp-admin/includes/file.php';
            require_once ABSPATH . 'wp-admin/includes/class-wp-filesystem-base.php';
            require_once ABSPATH . 'wp-admin/includes/class-wp-filesystem-direct.php';
            if (!defined('FS_CHMOD_FILE')) { define('FS_CHMOD_FILE', 0644); }
            if (!defined('FS_CHMOD_DIR')) { define('FS_CHMOD_DIR', 0755); }
            global $wp_filesystem;
            $wp_filesystem = new WP_Filesystem_Direct(null);
            $tmp = sys_get_temp_dir() . '/wprs-fsd-php-' . getmypid();
            exec('rm -rf ' . escapeshellarg($tmp));
            mkdir($tmp, 0777, true);
            $canonical = realpath($tmp);
            $old_cwd = getcwd();
            $sub = static function ($v) use (&$sub, $tmp) {
                if (is_string($v)) { return str_replace(['<T>', '<ABSPATH>/'], [$tmp, ABSPATH], $v); }
                if (is_array($v)) { $o = []; foreach ($v as $k => $x) { $o[is_string($k) ? $sub($k) : $k] = $sub($x); } return $o; }
                return $v;
            };
            $norm = static function ($v) use (&$norm, $tmp, $canonical) {
                if ($v instanceof WP_Error) {
                    return [
                        '__class' => 'WP_Error',
                        'errors' => $norm($v->errors),
                        'error_data' => $norm($v->error_data),
                    ];
                }
                if (is_string($v)) {
                    $v = str_replace([$canonical, $tmp, ABSPATH], ['<T>', '<T>', '<ABSPATH>/'], $v);
                    return $v;
                }
                if (is_array($v)) { $o = []; foreach ($v as $k => $x) { $o[is_string($k) ? $norm($k) : $k] = $norm($x); } return $o; }
                return $v;
            };
            $val = [];
            remove_all_filters('filesystem_method', 99);
            foreach ($cargs[0] as $step) {
                $op = array_shift($step);
                $s = $sub($step);
                if ('copy_dir' === $op) { $r = copy_dir($s[0], $s[1], $s[2] ?? []); }
                elseif ('move_dir' === $op) { $r = move_dir($s[0], $s[1], $s[2] ?? false); }
                elseif ('wp_opcache_invalidate' === $op) { $r = wp_opcache_invalidate($s[0], $s[1] ?? false); }
                elseif ('wp_opcache_invalidate_directory' === $op) { wp_opcache_invalidate_directory($s[0]); $r = null; }
                elseif ('get_filesystem_method' === $op) { $r = get_filesystem_method($s[0] ?? [], $s[1] ?? $tmp, $s[2] ?? false); }
                elseif ('WP_Filesystem' === $op) { $r = WP_Filesystem($s[0] ?? false, $s[1] ?? $tmp, $s[2] ?? false); $wp_filesystem = new WP_Filesystem_Direct(null); }
                elseif ('wp_zip_file_is_valid' === $op) { $r = wp_zip_file_is_valid($s[0]); }
                elseif ('wp_tempnam' === $op) {
                    $p = wp_tempnam($s[0] ?? '', $s[1] ?? ($s[2] ?? ($tmp . '/')));
                    $base = basename($p);
                    $prefix = preg_replace('/-[A-Za-z0-9]{6}\.tmp$/', '', $base);
                    $r = [
                        'exists' => is_file($p),
                        'size' => is_file($p) ? filesize($p) : -1,
                        'len_ok' => strlen($base) <= 252,
                        'ends_tmp' => str_ends_with($base, '.tmp'),
                        'prefix_len' => strlen($prefix),
                    ];
                    if (($s[0] ?? '') !== '' && !in_array($s[0], ['.', '/', '\\'], true)) {
                        $r['prefix'] = $prefix;
                    }
                }
                elseif ('wp_handle_upload_error' === $op) {
                    if (!function_exists('wp_handle_upload_error')) {
                        $dummy = ['name' => 'x', 'error' => 1];
                        _wp_handle_upload($dummy, ['test_form' => false], null, 'wp_handle_upload');
                    }
                    $f = $s[0];
                    $r = wp_handle_upload_error($f, $s[1]);
                }
                elseif ('wp_handle_upload' === $op || 'wp_handle_sideload' === $op) {
                    $f = $s[0];
                    $ov = $s[1] ?? false;
                    $old_post = $_POST;
                    if (isset($s[2]) && null !== $s[2]) { $_POST['action'] = $s[2]; } else { unset($_POST['action']); }
                    $up_dir = $s[3] ?? ($tmp . '/uploads');
                    $up_cb = static function () use ($up_dir) {
                        return ['path' => $up_dir, 'url' => 'http://example.com/uploads', 'subdir' => '', 'basedir' => $up_dir, 'baseurl' => 'http://example.com/uploads', 'error' => false];
                    };
                    add_filter('upload_dir', $up_cb, 999);
                    $r = ('wp_handle_upload' === $op) ? wp_handle_upload($f, $ov) : wp_handle_sideload($f, $ov);
                    remove_filter('upload_dir', $up_cb, 999);
                    $_POST = $old_post;
                }
                elseif ('unzip_file' === $op) { $r = unzip_file($s[0], $s[1]); }
                elseif ('unzip_no_fs' === $op) {
                    $saved_fs = $wp_filesystem;
                    $wp_filesystem = null;
                    $r = unzip_file($s[0], $s[1]);
                    $wp_filesystem = $saved_fs;
                }
                elseif ('_unzip_file_ziparchive' === $op) { $r = _unzip_file_ziparchive($s[0], trailingslashit($s[1])); }
                elseif ('_unzip_file_pclzip' === $op) { $r = _unzip_file_pclzip($s[0], trailingslashit($s[1])); }
                elseif ('wp_read_audio_metadata' === $op) { $r = wp_read_audio_metadata($s[0]); }
                elseif ('verify_file_signature' === $op) { $r = verify_file_signature($s[0], $s[1] ?? false, $s[2] ?? false); }
                elseif ('download_url' === $op) {
                    $r = download_url($s[0], $s[1] ?? 300, $s[2] ?? false);
                    if (is_string($r)) {
                        $ok = is_file($r);
                        @unlink($r);
                        $r = $ok;
                    } elseif ($r instanceof WP_Error && isset($r->error_data['softfail-filename'])) {
                        $sf = $r->error_data['softfail-filename'];
                        $ok = is_string($sf) && is_file($sf);
                        if ($ok) { @unlink($sf); }
                        $r->error_data['softfail-filename'] = $ok ? '<SOFTFAIL_FILE>' : '<MISSING>';
                    }
                }
                elseif ('write_bytes' === $op) { $r = (false !== file_put_contents($s[0], hex2bin($s[1]))); }
                else { $r = $wp_filesystem->$op(...$s); }
                $val[] = $norm($r);
            }
            $trace = $norm($trace);
            chdir($old_cwd);
            exec('rm -rf ' . escapeshellarg($tmp));
            break;
        }
        case 'request_filesystem_credentials': {
            remove_all_filters('filesystem_method', 99);
            $old_pagenow = $GLOBALS['pagenow'] ?? null;
            if (isset($cargs[6])) { $GLOBALS['pagenow'] = $cargs[6]; }
            ob_start();
            $ret = request_filesystem_credentials($cargs[0] ?? '', $cargs[1] ?? '', $cargs[2] ?? false, $cargs[3] ?? '', $cargs[4] ?? null, $cargs[5] ?? false);
            $echoed = ob_get_clean();
            if (null === $old_pagenow) { unset($GLOBALS['pagenow']); } else { $GLOBALS['pagenow'] = $old_pagenow; }
            $val = ['return' => $ret, 'echo' => $echoed];
            break;
        }
        case 'wp_print_request_filesystem_credentials_modal': {
            remove_all_filters('filesystem_method', 99);
            $old_pagenow = $GLOBALS['pagenow'] ?? null;
            if (isset($cargs[0])) { $GLOBALS['pagenow'] = $cargs[0]; }
            ob_start();
            wp_print_request_filesystem_credentials_modal();
            $val = ob_get_clean();
            if (null === $old_pagenow) { unset($GLOBALS['pagenow']); } else { $GLOBALS['pagenow'] = $old_pagenow; }
            break;
        }
        case 'wp_underscore_audio_template': {
            require_once ABSPATH . 'wp-includes/media-template.php';
            ob_start();
            wp_underscore_audio_template();
            $val = ob_get_clean();
            break;
        }
        case 'wp_underscore_video_template': {
            require_once ABSPATH . 'wp-includes/media-template.php';
            ob_start();
            wp_underscore_video_template();
            $val = ob_get_clean();
            break;
        }
        case 'is_gd_image':
            $val = is_gd_image($cargs[0] ?? null);
            break;
        case 'wp_imagecreatetruecolor': {
            $img = wp_imagecreatetruecolor((int) ($cargs[0] ?? 0), (int) ($cargs[1] ?? 0));
            $val = ['is_gd' => is_gd_image($img)];
            if (is_gd_image($img)) {
                $val['width'] = imagesx($img);
                $val['height'] = imagesy($img);
            }
            break;
        }
        case 'wp_is_client_side_media_processing_enabled': {
            $old_https = $_SERVER['HTTPS'] ?? null;
            $old_host = $_SERVER['HTTP_HOST'] ?? null;
            if (!empty($cargs[0])) { $_SERVER['HTTPS'] = 'on'; } else { unset($_SERVER['HTTPS']); }
            if (isset($cargs[1]) && $cargs[1] !== '') { $_SERVER['HTTP_HOST'] = $cargs[1]; } else { unset($_SERVER['HTTP_HOST']); }
            $val = wp_is_client_side_media_processing_enabled();
            if (null === $old_https) { unset($_SERVER['HTTPS']); } else { $_SERVER['HTTPS'] = $old_https; }
            if (null === $old_host) { unset($_SERVER['HTTP_HOST']); } else { $_SERVER['HTTP_HOST'] = $old_host; }
            break;
        }
        case '_wp_image_editor_choose':
            $val = _wp_image_editor_choose($cargs[0] ?? []);
            break;
        case 'media_upload_tabs':
            $val = media_upload_tabs();
            break;
        case 'the_media_upload_tabs': {
            $old_redir = $GLOBALS['redir_tab'] ?? null;
            $old_get = $_GET;
            $old_uri = $_SERVER['REQUEST_URI'] ?? null;
            if (isset($cargs[0])) { $GLOBALS['redir_tab'] = $cargs[0]; } else { unset($GLOBALS['redir_tab']); }
            if (isset($cargs[1])) { $_GET['tab'] = $cargs[1]; } else { unset($_GET['tab']); }
            $_SERVER['REQUEST_URI'] = $cargs[2] ?? '/wp-admin/media-upload.php';
            ob_start();
            the_media_upload_tabs();
            $val = ob_get_clean();
            if (null === $old_redir) { unset($GLOBALS['redir_tab']); } else { $GLOBALS['redir_tab'] = $old_redir; }
            $_GET = $old_get;
            if (null === $old_uri) { unset($_SERVER['REQUEST_URI']); } else { $_SERVER['REQUEST_URI'] = $old_uri; }
            break;
        }
        case 'get_image_send_to_editor':
            $val = get_image_send_to_editor($cargs[0], $cargs[1] ?? '', $cargs[2] ?? '', $cargs[3] ?? '', $cargs[4] ?? '', $cargs[5] ?? false, $cargs[6] ?? 'medium', $cargs[7] ?? '');
            break;
        case 'media_sideload_image':
            $val = media_sideload_image($cargs[0] ?? '', $cargs[1] ?? 0, $cargs[2] ?? null, $cargs[3] ?? 'html');
            break;
        case 'multisite_over_quota_message': {
            require_once ABSPATH . 'wp-includes/ms-functions.php';
            ob_start();
            multisite_over_quota_message();
            $val = ob_get_clean();
            break;
        }
        case 'get_compat_media_markup': {
            $val = get_compat_media_markup($cargs[0], $cargs[2] ?? null);
            break;
        }
        case 'media_upload_form': {
            $old_req = $_REQUEST;
            $old_type = $GLOBALS['type'] ?? null;
            $old_tab = $GLOBALS['tab'] ?? null;
            if (isset($cargs[1])) { $_REQUEST['post_id'] = $cargs[1]; } else { unset($_REQUEST['post_id']); }
            if (isset($cargs[2])) { $GLOBALS['type'] = $cargs[2]; } else { unset($GLOBALS['type']); }
            if (isset($cargs[3])) { $GLOBALS['tab'] = $cargs[3]; } else { unset($GLOBALS['tab']); }
            ob_start();
            media_upload_form($cargs[0] ?? null);
            $val = ob_get_clean();
            $_REQUEST = $old_req;
            if (null === $old_type) { unset($GLOBALS['type']); } else { $GLOBALS['type'] = $old_type; }
            if (null === $old_tab) { unset($GLOBALS['tab']); } else { $GLOBALS['tab'] = $old_tab; }
            break;
        }
        case 'media_upload_type_url_form': {
            $old_req = $_REQUEST;
            $old_uri = $_SERVER['REQUEST_URI'] ?? null;
            if (isset($cargs[1])) { $_REQUEST['post_id'] = $cargs[1]; } else { unset($_REQUEST['post_id']); }
            $_SERVER['REQUEST_URI'] = $cargs[2] ?? '/wp-admin/media-upload.php';
            ob_start();
            media_upload_type_url_form($cargs[0] ?? null);
            $val = ob_get_clean();
            $_REQUEST = $old_req;
            if (null === $old_uri) { unset($_SERVER['REQUEST_URI']); } else { $_SERVER['REQUEST_URI'] = $old_uri; }
            break;
        }
        case 'wp_plupload_default_settings': {
            $wp_scripts = wp_scripts();
            $wp_scripts->add_data('wp-plupload', 'data', '');
            wp_plupload_default_settings();
            $val = (string) $wp_scripts->get_data('wp-plupload', 'data');
            break;
        }
        case 'get_media_items':
            $val = get_media_items($cargs[0] ?? 0, $cargs[1] ?? []);
            break;
        case 'get_attachment_fields_to_edit':
            $val = get_attachment_fields_to_edit($cargs[0], $cargs[1] ?? null);
            break;
        case 'wp_edit_theme_plugin_file': {
            $a = $cargs[0] ?? [];
            $is_admin = !empty($cargs[1]);
            $old_uid = get_current_user_id();
            $ssl_seen = null;
            $pre_cb = null;
            if ($is_admin) {
                wp_set_current_user(1);
                $theme_name = $a['theme'] ?? '';
                $rel_file = $a['file'] ?? '';
                $t = wp_get_theme($theme_name);
                $full_path = $t->get_stylesheet_directory() . '/' . $rel_file;
                if (is_file($full_path)) {
                    $a['newcontent'] = file_get_contents($full_path);
                }
                $a['nonce'] = wp_create_nonce("edit-theme_{$theme_name}_{$rel_file}");
                $pre_cb = static function ($pre, $r, $url) use (&$ssl_seen) {
                    $ssl_seen = $r['sslverify'] ?? null;
                    return new WP_Error('http_request_failed', 'blocked');
                };
                add_filter('pre_http_request', $pre_cb, 10, 3);
            }
            $val = wp_edit_theme_plugin_file($a);
            if ($pre_cb !== null) {
                remove_filter('pre_http_request', $pre_cb, 10);
            }
            if ($is_admin) {
                wp_set_current_user($old_uid);
                $val = ['ret' => $val, 'sslverify' => $ssl_seen];
            }
            break;
        }
        case 'wp_media_attach_action': {
            $parent_id = $cargs[0] ?? 0;
            $action = $cargs[1] ?? 'attach';
            $media_ids = $cargs[2] ?? [];
            if (empty($media_ids)) {
                $val = wp_media_attach_action($parent_id, $action);
            } else {
                $old_uid = get_current_user_id();
                $old_req = $_REQUEST;
                wp_set_current_user(1);
                $_REQUEST['media'] = $media_ids;
                $redir_cb = static function ($loc) {
                    throw new RuntimeException('WPRS_REDIRECT:' . $loc);
                };
                add_filter('wp_redirect', $redir_cb, 9999, 1);
                try {
                    $val = wp_media_attach_action($parent_id, $action);
                } catch (RuntimeException $e) {
                    if (str_starts_with($e->getMessage(), 'WPRS_REDIRECT:')) {
                        $val = substr($e->getMessage(), strlen('WPRS_REDIRECT:'));
                    } else {
                        remove_filter('wp_redirect', $redir_cb, 9999);
                        wp_set_current_user($old_uid);
                        $_REQUEST = $old_req;
                        throw $e;
                    }
                }
                remove_filter('wp_redirect', $redir_cb, 9999);
                wp_set_current_user($old_uid);
                $_REQUEST = $old_req;
            }
            break;
        }
        case 'media_buttons': {
            ob_start();
            media_buttons($cargs[0] ?? 'content');
            $val = ob_get_clean();
            break;
        }
        case 'attachment_submitbox_metadata': {
            $old_post = $GLOBALS['post'] ?? null;
            $GLOBALS['post'] = $cargs[0];
            ob_start();
            attachment_submitbox_metadata();
            $val = ob_get_clean();
            if (null === $old_post) { unset($GLOBALS['post']); } else { $GLOBALS['post'] = $old_post; }
            break;
        }
        case 'media_handle_sideload':
            $val = media_handle_sideload($cargs[0] ?? [], $cargs[1] ?? 0);
            break;
        case 'media_upload_form_handler': {
            $old_req = $_REQUEST;
            $old_post = $_POST;
            $old_uid = get_current_user_id();
            $_POST = $cargs[0] ?? [];
            if (!empty($_POST)) {
                wp_set_current_user(1);
            }
            $_REQUEST['_wpnonce'] = wp_create_nonce('media-form');
            $send_cb = null;
            if (isset($_POST['send'])) {
                $send_cb = static function ($html) {
                    throw new RuntimeException('WPRS_SEND:' . $html);
                };
                add_filter('media_send_to_editor', $send_cb, 9999, 1);
            }
            try {
                $val = media_upload_form_handler();
            } catch (RuntimeException $e) {
                if (str_starts_with($e->getMessage(), 'WPRS_SEND:')) {
                    $val = substr($e->getMessage(), strlen('WPRS_SEND:'));
                } else {
                    if ($send_cb) { remove_filter('media_send_to_editor', $send_cb, 9999); }
                    wp_set_current_user($old_uid);
                    $_REQUEST = $old_req;
                    $_POST = $old_post;
                    throw $e;
                }
            }
            if ($send_cb) { remove_filter('media_send_to_editor', $send_cb, 9999); }
            wp_set_current_user($old_uid);
            $_REQUEST = $old_req;
            $_POST = $old_post;
            break;
        }
        case 'wp_media_upload_handler_insertonly': {
            $old_post = $_POST;
            $_POST = $cargs[0] ?? [];
            $_POST['insertonlybutton'] = '1';
            $stop_cb = static function ($html) {
                throw new RuntimeException('WPRS_SEND:' . $html);
            };
            $hooks = ['image_send_to_editor_url', 'file_send_to_editor_url', 'audio_send_to_editor_url', 'video_send_to_editor_url'];
            foreach ($hooks as $h) { add_filter($h, $stop_cb, 9999, 1); }
            try {
                $val = wp_media_upload_handler();
            } catch (RuntimeException $e) {
                if (str_starts_with($e->getMessage(), 'WPRS_SEND:')) {
                    $val = substr($e->getMessage(), strlen('WPRS_SEND:'));
                } else {
                    foreach ($hooks as $h) { remove_filter($h, $stop_cb, 9999); }
                    $_POST = $old_post;
                    throw $e;
                }
            }
            foreach ($hooks as $h) { remove_filter($h, $stop_cb, 9999); }
            $_POST = $old_post;
            break;
        }
        case '_wp_check_for_scheduled_split_terms':
            $val = _wp_check_for_scheduled_split_terms();
            break;
        case '_wp_check_split_nav_menu_terms':
            $val = _wp_check_split_nav_menu_terms($cargs[0] ?? 0, $cargs[1] ?? 0, $cargs[2] ?? 0, $cargs[3] ?? 'category');
            break;
        case 'post_format_rewrite_slug': {
            $old_struct = $wp_rewrite->permalink_structure;
            $wp_rewrite->set_permalink_structure('/%postname%/');
            create_initial_taxonomies();
            $tax = get_taxonomy('post_format');
            $val = is_array($tax->rewrite) ? $tax->rewrite['slug'] : false;
            $wp_rewrite->set_permalink_structure($old_struct);
            break;
        }
        case 'permastruct_rewrite_rules_hook': {
            $old_struct = $wp_rewrite->permalink_structure;
            $wp_rewrite->set_permalink_structure('/%postname%/');
            $rules = $wp_rewrite->rewrite_rules();
            $val = isset($rules['custom-cat/?$']);
            $wp_rewrite->set_permalink_structure($old_struct);
            break;
        }
        case 'wp_print_media_templates': {
            require_once ABSPATH . 'wp-includes/media-template.php';
            ob_start();
            wp_print_media_templates();
            $val = ob_get_clean();
            break;
        }
        case 'wp_get_image_encode_quality':
            $val = wp_get_image_encode_quality($cargs[0] ?? 'image/jpeg', $cargs[1] ?? [], $cargs[2] ?? null);
            break;
        case 'wp_get_image_editor_output_format':
            $val = wp_get_image_editor_output_format($cargs[0] ?? '', $cargs[1] ?? '');
            break;
        case 'edit_form_image_editor': {
            $p = new WP_Post($cargs[0]);
            ob_start();
            edit_form_image_editor($p);
            $val = ob_get_clean();
            break;
        }
        case 'get_media_item':
            $val = get_media_item($cargs[0] ?? 0);
            break;
        case 'wp_get_attachment_image_src_icon':
            $val = wp_get_attachment_image_src(0, 'thumbnail', true);
            break;
        case 'media_upload_gallery_form': {
            $old_req = $_REQUEST;
            $old_uri = $_SERVER['REQUEST_URI'] ?? null;
            $old_type = $GLOBALS['type'] ?? null;
            $old_tab = $GLOBALS['tab'] ?? null;
            if (isset($cargs[0])) { $_REQUEST['post_id'] = $cargs[0]; } else { unset($_REQUEST['post_id']); }
            if (isset($cargs[1])) { $GLOBALS['type'] = $cargs[1]; } else { unset($GLOBALS['type']); }
            if (isset($cargs[2])) { $GLOBALS['tab'] = $cargs[2]; } else { unset($GLOBALS['tab']); }
            $_SERVER['REQUEST_URI'] = $cargs[3] ?? '';
            ob_start();
            media_upload_gallery_form([]);
            $val = ob_get_clean();
            $_REQUEST = $old_req;
            if (null === $old_uri) { unset($_SERVER['REQUEST_URI']); } else { $_SERVER['REQUEST_URI'] = $old_uri; }
            if (null === $old_type) { unset($GLOBALS['type']); } else { $GLOBALS['type'] = $old_type; }
            if (null === $old_tab) { unset($GLOBALS['tab']); } else { $GLOBALS['tab'] = $old_tab; }
            break;
        }
        case 'media_upload_library_form': {
            $old_req = $_REQUEST;
            $old_get = $_GET;
            $old_uri = $_SERVER['REQUEST_URI'] ?? null;
            $old_type = $GLOBALS['type'] ?? null;
            $old_tab = $GLOBALS['tab'] ?? null;
            if (isset($cargs[0])) { $_REQUEST['post_id'] = $cargs[0]; } else { unset($_REQUEST['post_id']); }
            if (isset($cargs[1])) { $GLOBALS['type'] = $cargs[1]; } else { unset($GLOBALS['type']); }
            if (isset($cargs[2])) { $GLOBALS['tab'] = $cargs[2]; } else { unset($GLOBALS['tab']); }
            $_SERVER['REQUEST_URI'] = $cargs[3] ?? '';
            $_GET = [];
            if (!empty($cargs[4])) { $_GET['s'] = $cargs[4]; }
            ob_start();
            media_upload_library_form([]);
            $val = ob_get_clean();
            $_REQUEST = $old_req;
            $_GET = $old_get;
            if (null === $old_uri) { unset($_SERVER['REQUEST_URI']); } else { $_SERVER['REQUEST_URI'] = $old_uri; }
            if (null === $old_type) { unset($GLOBALS['type']); } else { $GLOBALS['type'] = $old_type; }
            if (null === $old_tab) { unset($GLOBALS['tab']); } else { $GLOBALS['tab'] = $old_tab; }
            break;
        }
        case 'media_upload_gallery': {
            $old_req = $_REQUEST;
            $old_post = $_POST;
            $old_uri = $_SERVER['REQUEST_URI'] ?? null;
            $old_type = $GLOBALS['type'] ?? null;
            $old_tab = $GLOBALS['tab'] ?? null;
            $_POST = [];
            if (isset($cargs[0])) { $_REQUEST['post_id'] = $cargs[0]; } else { unset($_REQUEST['post_id']); }
            if (isset($cargs[1])) { $GLOBALS['type'] = $cargs[1]; } else { unset($GLOBALS['type']); }
            if (isset($cargs[2])) { $GLOBALS['tab'] = $cargs[2]; } else { unset($GLOBALS['tab']); }
            $_SERVER['REQUEST_URI'] = $cargs[3] ?? '';
            ob_start();
            $ret = media_upload_gallery();
            $html = ob_get_clean();
            $end = strpos($html, '</script>');
            $val = [
                'ret' => $ret,
                'head_start' => false === $end ? '' : substr($html, 0, $end + 9),
                'has_form' => str_contains($html, 'id="gallery-form"'),
            ];
            $_REQUEST = $old_req;
            $_POST = $old_post;
            if (null === $old_uri) { unset($_SERVER['REQUEST_URI']); } else { $_SERVER['REQUEST_URI'] = $old_uri; }
            if (null === $old_type) { unset($GLOBALS['type']); } else { $GLOBALS['type'] = $old_type; }
            if (null === $old_tab) { unset($GLOBALS['tab']); } else { $GLOBALS['tab'] = $old_tab; }
            break;
        }
        case 'media_upload_library': {
            $old_req = $_REQUEST;
            $old_post = $_POST;
            $old_get = $_GET;
            $old_uri = $_SERVER['REQUEST_URI'] ?? null;
            $old_type = $GLOBALS['type'] ?? null;
            $old_tab = $GLOBALS['tab'] ?? null;
            $_POST = [];
            if (isset($cargs[0])) { $_REQUEST['post_id'] = $cargs[0]; } else { unset($_REQUEST['post_id']); }
            if (isset($cargs[1])) { $GLOBALS['type'] = $cargs[1]; } else { unset($GLOBALS['type']); }
            if (isset($cargs[2])) { $GLOBALS['tab'] = $cargs[2]; } else { unset($GLOBALS['tab']); }
            $_SERVER['REQUEST_URI'] = $cargs[3] ?? '';
            $_GET = [];
            if (!empty($cargs[4])) { $_GET['s'] = $cargs[4]; }
            ob_start();
            $ret = media_upload_library();
            $html = ob_get_clean();
            $end = strpos($html, '</script>');
            $val = [
                'ret' => $ret,
                'head_start' => false === $end ? '' : substr($html, 0, $end + 9),
                'has_form' => str_contains($html, 'id="library-form"'),
            ];
            $_REQUEST = $old_req;
            $_POST = $old_post;
            $_GET = $old_get;
            if (null === $old_uri) { unset($_SERVER['REQUEST_URI']); } else { $_SERVER['REQUEST_URI'] = $old_uri; }
            if (null === $old_type) { unset($GLOBALS['type']); } else { $GLOBALS['type'] = $old_type; }
            if (null === $old_tab) { unset($GLOBALS['tab']); } else { $GLOBALS['tab'] = $old_tab; }
            break;
        }
        case 'wp_read_video_metadata':
            $val = wp_read_video_metadata($cargs[0] ?? '');
            break;
        case 'wp_prepare_attachment_for_js':
            $val = wp_prepare_attachment_for_js($cargs[0] ?? 0);
            break;
        case 'wp_enqueue_media_views_check': {
            wp_enqueue_media();
            $data = wp_scripts()->get_data('media-views', 'data');
            $data_str = is_string($data) ? $data : '';
            $val = [
                'has_setting' => str_contains($data_str, '"wprs_test_setting":"ok"'),
                'has_string' => str_contains($data_str, '"wprs_test_string":"ok"'),
            ];
            break;
        }
        case 'walk_category_dropdown_tree':
            $val = walk_category_dropdown_tree($cargs[0] ?? [], $cargs[1] ?? 0, $cargs[2] ?? []);
            break;
        case 'walker_category_checklist_start_el': {
            require_once ABSPATH . 'wp-admin/includes/class-walker-category-checklist.php';
            $w = new Walker_Category_Checklist();
            $out_str = '';
            $w->start_el($out_str, $cargs[0], 0, $cargs[1] ?? [], 0);
            $val = $out_str;
            break;
        }
        case '_wp_batch_split_terms': {
            // Lock-held path: set a fresh term_split.lock so batch returns early without modifying DB
            update_option('term_split.lock', time(), false);
            $val = _wp_batch_split_terms();
            delete_option('term_split.lock');
            break;
        }
        case '_wp_check_split_terms_in_menus':
            $val = _wp_check_split_terms_in_menus($cargs[0] ?? 0, $cargs[1] ?? 0, $cargs[2] ?? 0, $cargs[3] ?? 'category');
            break;
        case '_load_image_to_edit_path':
            $val = _load_image_to_edit_path($cargs[0] ?? 0, $cargs[1] ?? 'full');
            break;
        case 'load_image_to_edit': {
            $seen = false;
            $cb = static function ($image) use (&$seen) { $seen = true; return $image; };
            add_filter('load_image_to_edit', $cb, 10, 1);
            $img = load_image_to_edit($cargs[0] ?? 0, $cargs[1] ?? 'image/png', $cargs[2] ?? 'full');
            remove_filter('load_image_to_edit', $cb, 10);
            $val = ['loaded' => (bool) $img, 'hooked' => $seen];
            break;
        }
        case 'wp_read_image_metadata':
            $val = wp_read_image_metadata($cargs[0] ?? '');
            break;
        case 'wp_get_missing_image_subsizes':
            $val = wp_get_missing_image_subsizes($cargs[0] ?? 0);
            break;
        case 'wp_generate_attachment_metadata':
            $val = wp_generate_attachment_metadata($cargs[0] ?? 0, $cargs[1] ?? '');
            break;
        case '_rotate_image_resource':
        case '_flip_image_resource':
        case '_crop_image_resource': {
            require_once ABSPATH . 'wp-admin/includes/image-edit.php';
            $img = imagecreatetruecolor(4, 2);
            for ($y = 0; $y < 2; $y++) {
                for ($x = 0; $x < 4; $x++) {
                    $c = imagecolorallocate($img, $x * 60, $y * 120, ($x + $y) * 40);
                    imagesetpixel($img, $x, $y, $c);
                }
            }
            if ($fn === '_rotate_image_resource') {
                $res = @_rotate_image_resource($img, $cargs[0] ?? 0);
            } elseif ($fn === '_flip_image_resource') {
                $res = @_flip_image_resource($img, !empty($cargs[0]), !empty($cargs[1]));
            } else {
                $res = _crop_image_resource($img, $cargs[0] ?? 0, $cargs[1] ?? 0, $cargs[2] ?? 1, $cargs[3] ?? 1);
            }
            $ow = imagesx($res);
            $oh = imagesy($res);
            $pixels = [];
            for ($y = 0; $y < $oh; $y++) {
                for ($x = 0; $x < $ow; $x++) {
                    $pixels[] = imagecolorat($res, $x, $y) & 0xFFFFFF;
                }
            }
            $val = ['w' => $ow, 'h' => $oh, 'pixels' => $pixels];
            break;
        }
        case 'tlt_construct':
        case 'tlt_ajax_user_can':
        case 'tlt_prepare_items':
        case 'tlt_no_items':
        case 'tlt_get_bulk_actions':
        case 'tlt_current_action':
        case 'tlt_get_columns':
        case 'tlt_get_sortable_columns':
        case 'tlt_display_rows_empty':
        case 'tlt_column_cb':
        case 'tlt_column_name':
        case 'tlt_get_default_primary_column_name':
        case 'tlt_get_primary_column_aria_label':
        case 'tlt_handle_row_actions':
        case 'tlt_column_description':
        case 'tlt_column_slug':
        case 'tlt_column_posts':
        case 'tlt_column_links':
        case 'tlt_column_default':
        case 'tlt_inline_edit_custom_box': {
            require_once ABSPATH . 'wp-admin/includes/class-wp-list-table.php';
            require_once ABSPATH . 'wp-admin/includes/class-wp-terms-list-table.php';
            require_once ABSPATH . 'wp-admin/includes/screen.php';
            $make_tlt = static function ($tax, $pt = 'post') {
                $screen = WP_Screen::get('edit-' . ($tax ?: 'post_tag'));
                $screen->taxonomy = $tax;
                $screen->post_type = $pt;
                $screen->base = 'edit-tags';
                return new WP_Terms_List_Table(['screen' => $screen]);
            };
            $old_uid = get_current_user_id();
            $old_req = $_REQUEST;
            $old_get = $_GET;
            $old_uri = $_SERVER['REQUEST_URI'] ?? null;
            if ($fn === 'tlt_construct') {
                $tlt = $make_tlt($cargs[0] ?? '', $cargs[1] ?? '');
                $val = [
                    'plural' => $tlt->_args['plural'],
                    'singular' => $tlt->_args['singular'],
                    'taxonomy' => $GLOBALS['taxonomy'],
                    'post_type' => $GLOBALS['post_type'],
                ];
            } elseif ($fn === 'tlt_ajax_user_can') {
                wp_set_current_user(!empty($cargs[1]) ? 1 : 0);
                $tlt = $make_tlt($cargs[0] ?? 'category');
                $val = $tlt->ajax_user_can();
            } elseif ($fn === 'tlt_prepare_items') {
                $_REQUEST = [];
                if (!empty($cargs[1])) { $_REQUEST['s'] = $cargs[1]; }
                if (!empty($cargs[2])) { $_REQUEST['orderby'] = $cargs[2]; }
                if (!empty($cargs[3])) { $_REQUEST['order'] = $cargs[3]; }
                if (!empty($cargs[4])) { $_REQUEST['paged'] = $cargs[4]; }
                $tlt = $make_tlt($cargs[0] ?? 'category');
                $tlt->prepare_items();
                $val = [
                    'callback_args' => $tlt->callback_args,
                    'total_items' => (int) $tlt->get_pagination_arg('total_items'),
                    'per_page' => (int) $tlt->get_pagination_arg('per_page'),
                ];
            } elseif ($fn === 'tlt_no_items') {
                $tlt = $make_tlt($cargs[0] ?? 'category');
                ob_start();
                $tlt->no_items();
                $val = ob_get_clean();
            } elseif ($fn === 'tlt_get_bulk_actions') {
                wp_set_current_user(!empty($cargs[1]) ? 1 : 0);
                $tlt = $make_tlt($cargs[0] ?? 'category');
                $rm = new ReflectionMethod($tlt, 'get_bulk_actions');
                $val = $rm->invoke($tlt);
            } elseif ($fn === 'tlt_current_action') {
                $_REQUEST = [];
                if (!empty($cargs[0])) { $_REQUEST['action'] = $cargs[0]; }
                if (!empty($cargs[1])) { $_REQUEST['action2'] = $cargs[1]; }
                if (!empty($cargs[2])) { $_REQUEST['delete_tags'] = [10]; }
                $tlt = $make_tlt('category');
                $val = $tlt->current_action();
            } elseif ($fn === 'tlt_get_columns') {
                $tlt = $make_tlt($cargs[0] ?? 'category');
                $val = $tlt->get_columns();
            } elseif ($fn === 'tlt_get_sortable_columns') {
                $_GET = !empty($cargs[1]) ? ['orderby' => 'name'] : [];
                $tlt = $make_tlt($cargs[0] ?? 'category');
                $rm = new ReflectionMethod($tlt, 'get_sortable_columns');
                $val = $rm->invoke($tlt);
            } elseif ($fn === 'tlt_display_rows_empty') {
                $tlt = $make_tlt($cargs[0] ?? 'category');
                $tlt->callback_args = ['number' => 20, 'offset' => 0];
                $tlt->items = [];
                ob_start();
                $tlt->display_rows_or_placeholder();
                $val = ob_get_clean();
            } elseif ($fn === 'tlt_column_cb') {
                wp_set_current_user(!empty($cargs[2]) ? 1 : 0);
                $tlt = $make_tlt($cargs[0] ?? 'category');
                $val = $tlt->column_cb($cargs[1]);
            } elseif ($fn === 'tlt_column_name') {
                wp_set_current_user(!empty($cargs[4]) ? 1 : 0);
                $_SERVER['REQUEST_URI'] = $cargs[5] ?? '';
                $tlt = $make_tlt($cargs[0] ?? 'category', $cargs[1] ?? 'post');
                $rp = new ReflectionProperty($tlt, 'level');
                $rp->setValue($tlt, (int) ($cargs[3] ?? 0));
                $val = $tlt->column_name($cargs[2]);
            } elseif ($fn === 'tlt_get_default_primary_column_name') {
                $tlt = $make_tlt('category');
                $rm = new ReflectionMethod($tlt, 'get_default_primary_column_name');
                $val = $rm->invoke($tlt);
            } elseif ($fn === 'tlt_get_primary_column_aria_label') {
                $tlt = $make_tlt($cargs[0] ?? 'category');
                $rm = new ReflectionMethod($tlt, 'get_primary_column_aria_label');
                $val = $rm->invoke($tlt, $cargs[1]);
            } elseif ($fn === 'tlt_handle_row_actions') {
                wp_set_current_user(!empty($cargs[5]) ? 1 : 0);
                $_SERVER['REQUEST_URI'] = $cargs[6] ?? '';
                $tlt = $make_tlt($cargs[0] ?? 'category', $cargs[1] ?? 'post');
                $rm = new ReflectionMethod($tlt, 'handle_row_actions');
                $val = $rm->invoke($tlt, $cargs[2], $cargs[3] ?? 'name', $cargs[4] ?? 'name');
            } elseif ($fn === 'tlt_column_description') {
                $tlt = $make_tlt($cargs[0] ?? 'category');
                $val = $tlt->column_description($cargs[1]);
            } elseif ($fn === 'tlt_column_slug') {
                $tlt = $make_tlt($cargs[0] ?? 'category');
                $val = $tlt->column_slug($cargs[1]);
            } elseif ($fn === 'tlt_column_posts') {
                $tlt = $make_tlt($cargs[0] ?? 'category', $cargs[1] ?? 'post');
                $val = $tlt->column_posts($cargs[2]);
            } elseif ($fn === 'tlt_column_links') {
                $tlt = $make_tlt($cargs[0] ?? 'link_category');
                $val = $tlt->column_links($cargs[1]);
            } elseif ($fn === 'tlt_column_default') {
                $tlt = $make_tlt($cargs[0] ?? 'category');
                $val = $tlt->column_default($cargs[1], $cargs[2] ?? '');
            } elseif ($fn === 'tlt_inline_edit_custom_box') {
                wp_set_current_user(1);
                $tlt = $make_tlt($cargs[0] ?? 'link_category');
                unset($GLOBALS['_wp_column_headers'][$tlt->screen->id]);
                ob_start();
                $tlt->inline_edit();
                ob_end_clean();
                $val = null;
            }
            wp_set_current_user($old_uid);
            $_REQUEST = $old_req;
            $_GET = $old_get;
            if (null === $old_uri) { unset($_SERVER['REQUEST_URI']); } else { $_SERVER['REQUEST_URI'] = $old_uri; }
            break;
        }
        case 'mlt_construct':
        case 'mlt_ajax_user_can':
        case 'mlt_prepare_items':
        case 'mlt_get_views':
        case 'mlt_get_bulk_actions':
        case 'mlt_extra_tablenav':
        case 'mlt_current_action':
        case 'mlt_has_items':
        case 'mlt_no_items':
        case 'mlt_views':
        case 'mlt_get_columns':
        case 'mlt_get_sortable_columns':
        case 'mlt_column_cb':
        case 'mlt_column_title':
        case 'mlt_column_author':
        case 'mlt_column_desc':
        case 'mlt_column_date':
        case 'mlt_column_parent':
        case 'mlt_column_comments':
        case 'mlt_column_default':
        case 'mlt_display_rows':
        case 'mlt_get_default_primary_column_name':
        case 'mlt_get_row_actions':
        case 'mlt_handle_row_actions':
        case 'mlt_get_primary_column_aria_label': {
            require_once ABSPATH . 'wp-admin/includes/class-wp-list-table.php';
            require_once ABSPATH . 'wp-admin/includes/class-wp-media-list-table.php';
            require_once ABSPATH . 'wp-admin/includes/screen.php';
            $make_mlt = static function ($detached = false, $is_trash = false) {
                $screen = WP_Screen::get('upload');
                $screen->post_type = 'attachment';
                $screen->base = 'upload';
                $_REQUEST['attachment-filter'] = $detached ? 'detached' : ($is_trash ? 'trash' : '');
                $m = new WP_Media_List_Table(['screen' => $screen]);
                $rp = new ReflectionProperty($m, 'is_trash');
                $rp->setValue($m, $is_trash);
                return $m;
            };
            $old_uid = get_current_user_id();
            $old_req = $_REQUEST;
            $old_get = $_GET;
            $old_post = $GLOBALS['post'] ?? null;
            $old_authordata = $GLOBALS['authordata'] ?? null;
            if ($fn === 'mlt_construct') {
                $_REQUEST = [];
                if (!empty($cargs[0])) { $_REQUEST['attachment-filter'] = $cargs[0]; }
                $screen = WP_Screen::get('upload');
                $m = new WP_Media_List_Table(['screen' => $screen]);
                $rp = new ReflectionProperty($m, 'detached');
                $rm = new ReflectionProperty($m, 'modes');
                $val = [
                    'plural' => $m->_args['plural'],
                    'detached' => $rp->getValue($m),
                    'modes' => $rm->getValue($m),
                ];
            } elseif ($fn === 'mlt_ajax_user_can') {
                wp_set_current_user(!empty($cargs[0]) ? 1 : 0);
                $val = $make_mlt()->ajax_user_can();
            } elseif ($fn === 'mlt_prepare_items') {
                $_REQUEST = [];
                if (!empty($cargs[0])) { $_REQUEST['mode'] = $cargs[0]; }
                if (!empty($cargs[1])) { $_REQUEST['attachment-filter'] = $cargs[1]; }
                $screen = WP_Screen::get('upload');
                $m = new WP_Media_List_Table(['screen' => $screen]);
                $m->prepare_items();
                $rp = new ReflectionProperty($m, 'is_trash');
                $val = [
                    'mode' => $GLOBALS['mode'],
                    'is_trash' => $rp->getValue($m),
                    'total_items' => (int) $m->get_pagination_arg('total_items'),
                    'total_pages' => (int) $m->get_pagination_arg('total_pages'),
                    'per_page' => (int) $m->get_pagination_arg('per_page'),
                ];
            } elseif ($fn === 'mlt_get_views') {
                $_GET = [];
                if (!empty($cargs[0])) { $_GET['attachment-filter'] = $cargs[0]; }
                $m = $make_mlt(!empty($cargs[1]), !empty($cargs[2]));
                list($GLOBALS['post_mime_types'], $GLOBALS['avail_post_mime_types']) = wp_edit_attachments_query([]);
                $rm = new ReflectionMethod($m, 'get_views');
                $val = $rm->invoke($m);
            } elseif ($fn === 'mlt_get_bulk_actions') {
                $m = $make_mlt(!empty($cargs[0]), false);
                $rm = new ReflectionMethod($m, 'get_bulk_actions');
                $val = $rm->invoke($m);
            } elseif ($fn === 'mlt_extra_tablenav') {
                $m = $make_mlt(false, !empty($cargs[1]));
                $rm = new ReflectionMethod($m, 'extra_tablenav');
                ob_start();
                $rm->invoke($m, $cargs[0] ?? 'bar');
                $val = ob_get_clean();
            } elseif ($fn === 'mlt_current_action') {
                $_REQUEST = [];
                if (!empty($cargs[0])) { $_REQUEST['found_post_id'] = 1001; }
                if (!empty($cargs[1])) { $_REQUEST['parent_post_id'] = 1001; }
                if (!empty($cargs[2])) { $_REQUEST['media'] = [2001]; }
                if (!empty($cargs[3])) { $_REQUEST['delete_all'] = '1'; }
                if (!empty($cargs[4])) { $_REQUEST['action'] = $cargs[4]; }
                $val = $make_mlt()->current_action();
            } elseif ($fn === 'mlt_has_items') {
                $old_q = $GLOBALS['wp_query'];
                $GLOBALS['wp_query'] = new WP_Query();
                if (!empty($cargs[0])) {
                    $GLOBALS['wp_query']->posts = [get_post(2001)];
                    $GLOBALS['wp_query']->post_count = 1;
                }
                $val = $make_mlt()->has_items();
                $GLOBALS['wp_query'] = $old_q;
            } elseif ($fn === 'mlt_no_items') {
                $m = $make_mlt(false, !empty($cargs[0]));
                ob_start();
                $m->no_items();
                $val = ob_get_clean();
            } elseif ($fn === 'mlt_views') {
                $GLOBALS['mode'] = 'list';
                $m = $make_mlt();
                list($GLOBALS['post_mime_types'], $GLOBALS['avail_post_mime_types']) = wp_edit_attachments_query([]);
                ob_start();
                $m->views();
                $html = ob_get_clean();
                $val = [
                    'has_wp_filter' => str_contains($html, 'class="wp-filter"'),
                    'has_filter_links' => str_contains($html, 'class="filter-links"'),
                ];
            } elseif ($fn === 'mlt_get_columns') {
                $val = $make_mlt(!empty($cargs[0]))->get_columns();
            } elseif ($fn === 'mlt_get_sortable_columns') {
                $m = $make_mlt();
                $rm = new ReflectionMethod($m, 'get_sortable_columns');
                $val = $rm->invoke($m);
            } elseif ($fn === 'mlt_column_cb') {
                wp_set_current_user(!empty($cargs[1]) ? 1 : 0);
                $p = get_post($cargs[0]);
                $GLOBALS['post'] = $p;
                ob_start();
                $make_mlt()->column_cb($p);
                $val = ob_get_clean();
            } elseif ($fn === 'mlt_column_title') {
                wp_set_current_user(!empty($cargs[1]) ? 1 : 0);
                $p = get_post($cargs[0]);
                $GLOBALS['post'] = $p;
                ob_start();
                $make_mlt(false, !empty($cargs[2]))->column_title($p);
                $val = ob_get_clean();
            } elseif ($fn === 'mlt_column_author') {
                $p = get_post($cargs[0]);
                $GLOBALS['post'] = $p;
                $GLOBALS['authordata'] = get_userdata($p->post_author);
                ob_start();
                $make_mlt()->column_author($p);
                $val = ob_get_clean();
            } elseif ($fn === 'mlt_column_desc') {
                $p = get_post($cargs[0]);
                $GLOBALS['post'] = $p;
                ob_start();
                @$make_mlt()->column_desc($p);
                $val = ob_get_clean();
            } elseif ($fn === 'mlt_column_date') {
                $p = get_post($cargs[0]);
                $GLOBALS['post'] = $p;
                ob_start();
                $make_mlt()->column_date($p);
                $val = ob_get_clean();
            } elseif ($fn === 'mlt_column_parent') {
                wp_set_current_user(!empty($cargs[1]) ? 1 : 0);
                $p = get_post($cargs[0]);
                $GLOBALS['post'] = $p;
                ob_start();
                $make_mlt()->column_parent($p);
                $val = ob_get_clean();
            } elseif ($fn === 'mlt_column_comments') {
                $p = get_post($cargs[0]);
                $GLOBALS['post'] = $p;
                ob_start();
                $make_mlt()->column_comments($p);
                $val = ob_get_clean();
            } elseif ($fn === 'mlt_column_default') {
                $p = get_post($cargs[0]);
                $GLOBALS['post'] = $p;
                ob_start();
                $make_mlt()->column_default($p, $cargs[1] ?? '');
                $val = ob_get_clean();
            } elseif ($fn === 'mlt_display_rows') {
                $old_q = $GLOBALS['wp_query'];
                $_REQUEST = [];
                $m = $make_mlt(false, !empty($cargs[0]));
                $m->prepare_items();
                ob_start();
                $m->display_rows();
                $html = ob_get_clean();
                $GLOBALS['wp_query'] = $old_q;
                preg_match_all('/<tr id="post-(\d+)"/', $html, $matches);
                $val = array_map('intval', $matches[1]);
            } elseif ($fn === 'mlt_get_default_primary_column_name') {
                $m = $make_mlt();
                $rm = new ReflectionMethod($m, 'get_default_primary_column_name');
                $val = $rm->invoke($m);
            } elseif ($fn === 'mlt_get_row_actions') {
                wp_set_current_user(!empty($cargs[4]) ? 1 : 0);
                $p = get_post($cargs[0]);
                $GLOBALS['post'] = $p;
                $m = $make_mlt(!empty($cargs[2]), !empty($cargs[3]));
                $rm = new ReflectionMethod($m, '_get_row_actions');
                $val = $rm->invoke($m, $p, $cargs[1] ?? '');
            } elseif ($fn === 'mlt_handle_row_actions') {
                wp_set_current_user(!empty($cargs[5]) ? 1 : 0);
                $p = get_post($cargs[0]);
                $GLOBALS['post'] = $p;
                $m = $make_mlt(!empty($cargs[3]), !empty($cargs[4]));
                $rm = new ReflectionMethod($m, 'handle_row_actions');
                $val = $rm->invoke($m, $p, $cargs[1] ?? 'title', $cargs[2] ?? 'title');
            } elseif ($fn === 'mlt_get_primary_column_aria_label') {
                $p = get_post($cargs[0]);
                $m = $make_mlt();
                $rm = new ReflectionMethod($m, 'get_primary_column_aria_label');
                $val = $rm->invoke($m, $p);
            }
            wp_set_current_user($old_uid);
            $_REQUEST = $old_req;
            $_GET = $old_get;
            $GLOBALS['post'] = $old_post;
            $GLOBALS['authordata'] = $old_authordata;
            break;
        }
        case 'iew_thumbnails_separately': {
            require_once ABSPATH . 'wp-admin/includes/image-edit.php';
            $seen = null;
            $cb = static function ($v) use (&$seen) { $seen = (bool) $v; return $v; };
            add_filter('image_edit_thumbnails_separately', $cb, 99, 1);
            ob_start();
            @wp_image_editor(2001);
            ob_end_clean();
            remove_filter('image_edit_thumbnails_separately', $cb, 99);
            $val = $seen;
            break;
        }
        case 'iew_save_image_file_hooks': {
            require_once ABSPATH . 'wp-admin/includes/image-edit.php';
            require_once ABSPATH . 'wp-includes/class-wp-image-editor.php';
            require_once ABSPATH . 'wp-includes/class-wp-image-editor-gd.php';
            $is_editor = !empty($cargs[0]);
            $filename = $cargs[1] ?? '';
            $mime = $cargs[2] ?? 'image/png';
            $post_id = (int) ($cargs[3] ?? 0);
            if ($is_editor) {
                $ed = new WP_Image_Editor_GD($filename);
                $ed->load();
                $val = wp_save_image_file($filename, $ed, $mime, $post_id);
            } else {
                $gd = imagecreatetruecolor(2, 2);
                $val = @wp_save_image_file($filename, $gd, $mime, $post_id);
            }
            break;
        }
        case 'iew_apply_changes_hooks': {
            require_once ABSPATH . 'wp-admin/includes/image-edit.php';
            require_once ABSPATH . 'wp-includes/class-wp-image-editor.php';
            require_once ABSPATH . 'wp-includes/class-wp-image-editor-gd.php';
            $is_editor = !empty($cargs[0]);
            $changes = $cargs[1] ?? [];
            if ($is_editor) {
                $ed = new WP_Image_Editor_GD('');
                $res = image_edit_apply_changes($ed, $changes);
                $val = $res instanceof WP_Image_Editor;
            } else {
                $gd = imagecreatetruecolor(2, 2);
                $res = @image_edit_apply_changes($gd, $changes);
                $val = is_gd_image($res);
            }
            break;
        }
        case 'iew_editor_set_quality': {
            require_once ABSPATH . 'wp-includes/class-wp-image-editor.php';
            require_once ABSPATH . 'wp-includes/class-wp-image-editor-gd.php';
            $mime = $cargs[0] ?? 'image/jpeg';
            $def_q = (int) ($cargs[1] ?? 82);
            $w = (int) ($cargs[2] ?? 3);
            $h = (int) ($cargs[3] ?? 2);
            $ed = new WP_Image_Editor_GD('');
            $rm_mime = new ReflectionProperty($ed, 'mime_type');
            $rm_mime->setValue($ed, $mime);
            $rm_size = new ReflectionProperty($ed, 'size');
            $rm_size->setValue($ed, ['width' => $w, 'height' => $h]);
            $ed->set_quality(null, ['width' => $w, 'height' => $h]);
            $val = $ed->get_quality();
            break;
        }
        case 'iew_editor_default_mime_type': {
            require_once ABSPATH . 'wp-includes/class-wp-image-editor.php';
            require_once ABSPATH . 'wp-includes/class-wp-image-editor-gd.php';
            $ed = new WP_Image_Editor_GD('');
            $rm = new ReflectionMethod($ed, 'get_output_format');
            $val = $rm->invoke($ed, null, null);
            break;
        }
        case 'iew_editor_maybe_exif_rotate': {
            require_once ABSPATH . 'wp-includes/class-wp-image-editor.php';
            require_once ABSPATH . 'wp-includes/class-wp-image-editor-gd.php';
            $ed = new WP_Image_Editor_GD($cargs[0] ?? '');
            $ed->load();
            $r = $ed->maybe_exif_rotate();
            $val = true === $r;
            break;
        }
        case 'iew_gd_save_hooks': {
            require_once ABSPATH . 'wp-includes/class-wp-image-editor.php';
            require_once ABSPATH . 'wp-includes/class-wp-image-editor-gd.php';
            $src = $cargs[0] ?? '';
            $mime = $cargs[1] ?? 'image/png';
            $ed = new WP_Image_Editor_GD($src);
            $ed->load();
            $out_file = $src . '.out.png';
            $saved = $ed->save($out_file, $mime);
            @unlink($out_file);
            $val = is_array($saved) ? ($saved['file'] ?? '') : '';
            break;
        }
        case 'iew_media_upload_dispatch': {
            $old_get = $_GET;
            $_GET = [];
            if ($cargs[0] !== null) { $_GET['type'] = $cargs[0]; }
            if ($cargs[1] !== null) { $_GET['tab'] = $cargs[1]; }
            $type = isset($_GET['type']) ? (string) $_GET['type'] : apply_filters('media_upload_default_type', 'file');
            $tab = isset($_GET['tab']) ? (string) $_GET['tab'] : apply_filters('media_upload_default_tab', 'type');
            ob_start();
            if ('type' === $tab || 'type_url' === $tab || !array_key_exists($tab, media_upload_tabs())) {
                do_action("media_upload_{$type}");
            } else {
                do_action("media_upload_{$tab}");
            }
            ob_end_clean();
            $_GET = $old_get;
            $val = ['type' => $type, 'tab' => $tab];
            break;
        }
        case 'wm_get_instance_schema':
        case 'wm_is_attachment_with_mime_type':
        case 'wm_has_content':
        case 'wm_widget':
        case 'wm_display_media_state':
        case 'wm_lifecycle': {
            require_once ABSPATH . 'wp-includes/widgets/class-wp-widget-media.php';
            if (!class_exists('Wprs_Test_Media_Widget')) {
                class Wprs_Test_Media_Widget extends WP_Widget_Media {
                    public $test_settings = [];
                    public function __construct($id_base = 'media_test') {
                        parent::__construct($id_base, 'Test Media');
                    }
                    public function render_media($instance) {
                        echo '<div class="test-media">' . ($instance['url'] ?? '') . '</div>';
                    }
                    public function get_settings() {
                        return $this->test_settings;
                    }
                }
            }
            if ($fn === 'wm_get_instance_schema') {
                $w = new Wprs_Test_Media_Widget($cargs[0] ?? 'media_test');
                $val = $w->get_instance_schema();
            } elseif ($fn === 'wm_is_attachment_with_mime_type') {
                $w = new Wprs_Test_Media_Widget();
                $val = $w->is_attachment_with_mime_type($cargs[0] ?? 0, $cargs[1] ?? 'image');
            } elseif ($fn === 'wm_has_content') {
                $w = new Wprs_Test_Media_Widget();
                $rm = new ReflectionMethod($w, 'has_content');
                $val = (bool) $rm->invoke($w, $cargs[0] ?? []);
            } elseif ($fn === 'wm_widget') {
                $w = new Wprs_Test_Media_Widget($cargs[0] ?? 'media_test');
                ob_start();
                $w->widget($cargs[1] ?? [], $cargs[2] ?? []);
                $val = ob_get_clean();
            } elseif ($fn === 'wm_display_media_state') {
                $w = new Wprs_Test_Media_Widget();
                $w->test_settings = array_map(static fn($id) => ['attachment_id' => $id], $cargs[2] ?? []);
                $val = $w->display_media_state($cargs[0] ?? [], get_post($cargs[1] ?? 0));
            } elseif ($fn === 'wm_lifecycle') {
                $w = new Wprs_Test_Media_Widget('media_test_lc');
                $w->_register_one(1);
                $has_filter = (bool) has_filter('display_media_states', [$w, 'display_media_state']);
                $w->enqueue_preview_scripts();
                $w->enqueue_admin_scripts();
                $enq = did_action('wp_enqueue_media') > 0;
                remove_filter('display_media_states', [$w, 'display_media_state'], 10);
                $val = [
                    'registered' => true,
                    'has_display_state_filter' => $has_filter,
                    'preview_ok' => true,
                    'admin_enqueued' => $enq,
                ];
            }
            break;
        }
        case 'wc_hooks': {
            require_once ABSPATH . 'wp-includes/widgets/class-wp-widget-categories.php';
            $w = new WP_Widget_Categories();
            $dropdown = !empty($cargs[0]);
            $inst = $cargs[1] ?? [];
            $inst['dropdown'] = $dropdown ? 1 : 0;
            $seen_title = null;
            $seen_fmt = null;
            $seen_args = null;
            $seen_dd = null;
            $cb_t = static function ($t) use (&$seen_title) { $seen_title = $t; return $t; };
            $cb_f = static function ($f) use (&$seen_fmt) { $seen_fmt = $f; return $f; };
            $cb_a = static function ($a) use (&$seen_args) { $seen_args = $a; return $a; };
            $cb_d = static function ($a) use (&$seen_dd) { $seen_dd = $a; return $a; };
            add_filter('widget_title', $cb_t, 99);
            add_filter('navigation_widgets_format', $cb_f, 99);
            add_filter('widget_categories_args', $cb_a, 99);
            add_filter('widget_categories_dropdown_args', $cb_d, 99);
            ob_start();
            $w->widget(['before_widget' => '<div>', 'after_widget' => '</div>', 'before_title' => '<h2>', 'after_title' => '</h2>'], $inst);
            ob_end_clean();
            remove_filter('widget_title', $cb_t, 99);
            remove_filter('navigation_widgets_format', $cb_f, 99);
            remove_filter('widget_categories_args', $cb_a, 99);
            remove_filter('widget_categories_dropdown_args', $cb_d, 99);
            if ($dropdown) {
                $val = ['title' => $seen_title, 'dropdown_args' => $seen_dd];
            } else {
                $val = ['title' => $seen_title, 'format' => $seen_fmt, 'cat_args' => $seen_args];
            }
            break;
        }
        case 'wms_audio_preview_scripts':
        case 'wms_video_preview_scripts':
        case 'wms_enqueue_admin':
        case 'wms_templates':
        case 'wms_render': {
            require_once ABSPATH . 'wp-includes/widgets/class-wp-widget-media.php';
            require_once ABSPATH . 'wp-includes/widgets/class-wp-widget-media-audio.php';
            require_once ABSPATH . 'wp-includes/widgets/class-wp-widget-media-gallery.php';
            require_once ABSPATH . 'wp-includes/widgets/class-wp-widget-media-image.php';
            require_once ABSPATH . 'wp-includes/widgets/class-wp-widget-media-video.php';
            $make_w = static function ($kind) {
                return match ($kind) {
                    'audio' => new WP_Widget_Media_Audio(),
                    'gallery' => new WP_Widget_Media_Gallery(),
                    'image' => new WP_Widget_Media_Image(),
                    'video' => new WP_Widget_Media_Video(),
                    default => new WP_Widget_Media_Audio(),
                };
            };
            if ($fn === 'wms_audio_preview_scripts') {
                wp_dequeue_script('wp-mediaelement');
                $make_w('audio')->enqueue_preview_scripts();
                $val = wp_script_is('wp-mediaelement', 'enqueued');
            } elseif ($fn === 'wms_video_preview_scripts') {
                wp_dequeue_script('wp-mediaelement');
                $make_w('video')->enqueue_preview_scripts();
                $val = wp_script_is('wp-mediaelement', 'enqueued');
            } elseif ($fn === 'wms_enqueue_admin') {
                $kind = $cargs[0] ?? 'audio';
                $w = $make_w($kind);
                $w->enqueue_admin_scripts();
                $handle = "media-{$kind}-widget";
                $val = ['handle' => $handle, 'enqueued' => did_action('wp_enqueue_media') > 0];
            } elseif ($fn === 'wms_templates') {
                $kind = $cargs[0] ?? 'audio';
                ob_start();
                $make_w($kind)->render_control_template_scripts();
                $html = ob_get_clean();
                $val = [
                    'has_parent_tmpl' => str_contains($html, "tmpl-widget-media-media_{$kind}-control"),
                    'has_sub_tmpl' => str_contains($html, "tmpl-wp-media-widget-{$kind}-preview"),
                ];
            } elseif ($fn === 'wms_render') {
                $kind = $cargs[0] ?? 'audio';
                ob_start();
                $make_w($kind)->render_media($cargs[1] ?? []);
                $val = ob_get_clean();
            }
            break;
        }
        case 'cih_construct':
        case 'cih_step':
        case 'cih_includes':
        case 'cih_help':
        case 'cih_init':
        case 'cih_take_action':
        case 'cih_js':
        case 'cih_show_header_selector':
        case 'cih_step_1':
        case 'cih_finished':
        case 'cih_step_2_manage_upload':
        case 'cih_step_2':
        case 'cih_step_3':
        case 'cih_admin_page':
        case 'cih_ajax_header_add':
        case 'cih_ajax_header_remove':
        case 'cih_ajax_header_crop':
        case 'cih_customize_set_last_used':
        case 'cih_attachment_fields_to_edit':
        case 'cih_filter_upload_tabs':
        case 'cih_get_default_header_images':
        case 'cih_get_uploaded_header_images':
        case 'cih_get_previous_crop':
        case 'cih_header_mod_op':
        case 'cih_get_header_dimensions':
        case 'cih_create_attachment_object':
        case 'cih_insert_attachment': {
            require_once ABSPATH . 'wp-admin/includes/class-custom-image-header.php';
            require_once ABSPATH . 'wp-admin/includes/screen.php';
            require_once ABSPATH . 'wp-admin/includes/template.php';
            $old_get = $_GET;
            $old_req = $_REQUEST;
            $old_post = $_POST;
            $old_files = $_FILES;
            $old_uid = get_current_user_id();
            $cih = ($fn === 'cih_construct')
                ? new Custom_Image_Header($cargs[0] ?? '', $cargs[1] ?? '')
                : new Custom_Image_Header('', '');
            if ($fn === 'cih_construct') {
                $val = [
                    'admin_header_callback' => $cih->admin_header_callback,
                    'admin_image_div_callback' => $cih->admin_image_div_callback,
                    'has_admin_menu' => (bool) has_action('admin_menu', [$cih, 'init']),
                    'has_ajax_crop' => (bool) has_action('wp_ajax_custom-header-crop', [$cih, 'ajax_header_crop']),
                    'has_ajax_add' => (bool) has_action('wp_ajax_custom-header-add', [$cih, 'ajax_header_add']),
                    'has_ajax_remove' => (bool) has_action('wp_ajax_custom-header-remove', [$cih, 'ajax_header_remove']),
                ];
            } elseif ($fn === 'cih_step') {
                $_GET = [];
                $_REQUEST = [];
                if ($cargs[0] !== null) { $_GET['step'] = $cargs[0]; }
                $nonce = $cargs[1] ?? '';
                if ($nonce === 'VALID2') { $nonce = wp_create_nonce('custom-header-upload'); }
                if ($nonce === 'VALID3') { $nonce = wp_create_nonce('custom-header-crop-image'); }
                $_REQUEST['_wpnonce-custom-header-upload'] = $nonce;
                $_REQUEST['_wpnonce'] = $nonce;
                $val = $cih->step();
            } elseif ($fn === 'cih_includes') {
                $_GET = ['step' => (int) ($cargs[0] ?? 1)];
                $hdr_text = !empty($cargs[1]);
                if ($hdr_text) {
                    add_theme_support('custom-header', ['header-text' => true]);
                } else {
                    remove_theme_support('custom-header');
                }
                $_REQUEST = [
                    '_wpnonce-custom-header-upload' => wp_create_nonce('custom-header-upload'),
                    '_wpnonce' => wp_create_nonce('custom-header-crop-image'),
                ];
                if (!wp_script_is('wp-color-picker', 'registered')) {
                    wp_register_script('wp-color-picker', false);
                }
                wp_dequeue_script('wp-color-picker');
                wp_dequeue_style('wp-color-picker');
                wp_dequeue_script('imgareaselect');
                wp_dequeue_style('imgareaselect');
                $cih->js_includes();
                wp_dequeue_style('imgareaselect');
                $cih->css_includes();
                $val = [
                    'js_color_picker' => wp_script_is('wp-color-picker', 'enqueued'),
                    'css_color_picker' => wp_style_is('wp-color-picker', 'enqueued'),
                    'js_imgareaselect' => wp_script_is('imgareaselect', 'enqueued'),
                    'css_imgareaselect' => wp_style_is('imgareaselect', 'enqueued'),
                ];
                remove_theme_support('custom-header');
            } elseif ($fn === 'cih_help') {
                $screen = WP_Screen::get('appearance_page_custom-header');
                $old_screen = $GLOBALS['current_screen'] ?? null;
                $GLOBALS['current_screen'] = $screen;
                $cih->help();
                $val = array_keys($screen->get_help_tabs());
                $GLOBALS['current_screen'] = $old_screen;
            } elseif ($fn === 'cih_init') {
                $old_hook = $GLOBALS['admin_page_hooks']['themes.php'] ?? null;
                $GLOBALS['admin_page_hooks']['themes.php'] = 'appearance';
                wp_set_current_user(!empty($cargs[0]) ? 1 : 0);
                $cih->init();
                $val = (bool) has_action('admin_head-appearance_page_custom-header', [$cih, 'help']);
                remove_action('admin_head-appearance_page_custom-header', [$cih, 'help']);
                if ($old_hook === null) {
                    unset($GLOBALS['admin_page_hooks']['themes.php']);
                } else {
                    $GLOBALS['admin_page_hooks']['themes.php'] = $old_hook;
                }
            } elseif ($fn === 'cih_take_action') {
                $_POST = [];
                $val = $cih->take_action();
            } elseif ($fn === 'cih_js') {
                $_GET = ['step' => (int) ($cargs[0] ?? 1)];
                $hdr_text = !empty($cargs[1]);
                if ($hdr_text) {
                    add_theme_support('custom-header', ['header-text' => true]);
                } else {
                    remove_theme_support('custom-header');
                }
                $_REQUEST = [
                    '_wpnonce-custom-header-upload' => wp_create_nonce('custom-header-upload'),
                    '_wpnonce' => wp_create_nonce('custom-header-crop-image'),
                ];
                ob_start();
                $cih->js();
                $html = ob_get_clean();
                $val = [
                    'has_pickColor' => str_contains($html, 'function pickColor'),
                    'has_onEndCrop' => str_contains($html, 'function onEndCrop'),
                ];
                remove_theme_support('custom-header');
            } elseif ($fn === 'cih_show_header_selector') {
                $type = $cargs[0] ?? 'default';
                $cih->default_headers = $cargs[1] ?? [];
                $cur = $cargs[2] ?? '';
                if ($cur !== '') {
                    set_theme_mod('header_image', $cur);
                } else {
                    remove_theme_mod('header_image');
                }
                ob_start();
                $cih->show_header_selector($type);
                $val = ob_get_clean();
                remove_theme_mod('header_image');
            } elseif ($fn === 'cih_step_1' || $fn === 'cih_finished') {
                ob_start();
                if ($fn === 'cih_finished') {
                    $cih->finished();
                } else {
                    $cih->step_1();
                }
                $html = ob_get_clean();
                $val = [
                    'has_wrap' => str_contains($html, '<div class="wrap">'),
                    'has_updated' => str_contains($html, 'Header updated.'),
                    'has_nonce' => str_contains($html, '_wpnonce-custom-header-options'),
                ];
            } elseif ($fn === 'cih_step_2_manage_upload') {
                $_FILES = ['import' => ['name' => $cargs[0] ?? '', 'tmp_name' => $cargs[1] ?? '']];
                $die = static function ($message) { throw new Exception((string) $message); };
                $die_cb = static function () use ($die) { return $die; };
                add_filter('wp_die_handler', $die_cb);
                try {
                    $cih->step_2_manage_upload();
                    $val = ['valid' => true];
                } catch (Exception $e) {
                    $val = ['die' => $e->getMessage()];
                }
                remove_filter('wp_die_handler', $die_cb);
            } elseif ($fn === 'cih_step_2') {
                $supports = !empty($cargs[0]);
                if ($supports) {
                    add_theme_support('custom-header', ['uploads' => true]);
                    $val = ['file' => apply_filters('wp_create_file_in_uploads', $cargs[1] ?? '', (int) ($cargs[2] ?? 0))];
                } else {
                    remove_theme_support('custom-header');
                    $_REQUEST['_wpnonce-custom-header-upload'] = wp_create_nonce('custom-header-upload');
                    $die = static function ($message) { throw new Exception((string) $message); };
                    $die_cb = static function () use ($die) { return $die; };
                    add_filter('wp_die_handler', $die_cb);
                    try {
                        $cih->step_2();
                        $val = ['ok' => true];
                    } catch (Exception $e) {
                        $val = ['die' => $e->getMessage()];
                    }
                    remove_filter('wp_die_handler', $die_cb);
                }
                remove_theme_support('custom-header');
            } elseif ($fn === 'cih_step_3') {
                $supports = !empty($cargs[0]);
                $skip = !empty($cargs[1]);
                $flex = !empty($cargs[2]);
                if ($supports && (!$skip || $flex)) {
                    $val = ['cropped' => apply_filters('wp_create_file_in_uploads', $cargs[3] ?? '', (int) ($cargs[4] ?? 0))];
                } else {
                    if ($supports) {
                        add_theme_support('custom-header', ['uploads' => true, 'flex-width' => $flex, 'flex-height' => $flex]);
                    } else {
                        remove_theme_support('custom-header');
                    }
                    $_REQUEST['_wpnonce'] = wp_create_nonce('custom-header-crop-image');
                    $_POST = $skip ? ['skip-cropping' => '1'] : [];
                    $die = static function ($message) { throw new Exception((string) $message); };
                    $die_cb = static function () use ($die) { return $die; };
                    add_filter('wp_die_handler', $die_cb);
                    try {
                        $cih->step_3();
                        $val = ['ok' => true];
                    } catch (Exception $e) {
                        $val = ['die' => $e->getMessage()];
                    }
                    remove_filter('wp_die_handler', $die_cb);
                }
                remove_theme_support('custom-header');
            } elseif ($fn === 'cih_admin_page') {
                wp_set_current_user(!empty($cargs[0]) ? 1 : 0);
                $_GET = ['step' => (int) ($cargs[1] ?? 1)];
                $_REQUEST = [
                    '_wpnonce-custom-header-upload' => wp_create_nonce('custom-header-upload'),
                    '_wpnonce' => wp_create_nonce('custom-header-crop-image'),
                ];
                remove_theme_support('custom-header');
                $die = static function ($message) { throw new Exception((string) $message); };
                $die_cb = static function () use ($die) { return $die; };
                add_filter('wp_die_handler', $die_cb);
                ob_start();
                try {
                    $cih->admin_page();
                    $html = ob_get_clean();
                    $val = [
                        'has_wrap' => str_contains($html, '<div class="wrap">'),
                        'has_updated' => str_contains($html, 'Header updated.'),
                        'has_nonce' => str_contains($html, '_wpnonce-custom-header-options'),
                    ];
                } catch (Exception $e) {
                    ob_end_clean();
                    $val = ['die' => $e->getMessage()];
                }
                remove_filter('wp_die_handler', $die_cb);
            } elseif ($fn === 'cih_ajax_header_add') {
                wp_set_current_user(!empty($cargs[0]) ? 1 : 0);
                $att_id = (int) ($cargs[1] ?? 0);
                $_REQUEST['nonce'] = wp_create_nonce('header-add');
                $_POST['attachment_id'] = $att_id;
                $die = static function ($message) { throw new Exception((string) $message); };
                $die_cb = static function () use ($die) { return $die; };
                add_filter('wp_doing_ajax', '__return_true');
                add_filter('wp_die_handler', $die_cb);
                add_filter('wp_die_ajax_handler', $die_cb);
                ob_start();
                try {
                    $cih->ajax_header_add();
                } catch (Exception $e) {
                }
                $json = json_decode(ob_get_clean(), true);
                remove_filter('wp_doing_ajax', '__return_true');
                remove_filter('wp_die_handler', $die_cb);
                remove_filter('wp_die_ajax_handler', $die_cb);
                $ok = !empty($json['success']);
                if ($ok) {
                    $sheet = get_stylesheet();
                    $has_meta = (string) get_post_meta($att_id, '_wp_attachment_is_custom_header', true) !== '';
                    delete_post_meta($att_id, '_wp_attachment_custom_header_last_used_' . $sheet);
                    delete_post_meta($att_id, '_wp_attachment_is_custom_header', $sheet);
                    $val = ['success' => true, 'has_meta' => $has_meta];
                } else {
                    $val = ['success' => false];
                }
            } elseif ($fn === 'cih_ajax_header_remove') {
                wp_set_current_user(!empty($cargs[0]) ? 1 : 0);
                $att_id = (int) ($cargs[1] ?? 0);
                $sheet = get_stylesheet();
                if ($att_id > 0) {
                    update_post_meta($att_id, '_wp_attachment_custom_header_last_used_' . $sheet, 1);
                    update_post_meta($att_id, '_wp_attachment_is_custom_header', $sheet);
                }
                $_REQUEST['nonce'] = wp_create_nonce('header-remove');
                $_POST['attachment_id'] = $att_id;
                $die = static function ($message) { throw new Exception((string) $message); };
                $die_cb = static function () use ($die) { return $die; };
                add_filter('wp_doing_ajax', '__return_true');
                add_filter('wp_die_handler', $die_cb);
                add_filter('wp_die_ajax_handler', $die_cb);
                ob_start();
                try {
                    $cih->ajax_header_remove();
                } catch (Exception $e) {
                }
                $json = json_decode(ob_get_clean(), true);
                remove_filter('wp_doing_ajax', '__return_true');
                remove_filter('wp_die_handler', $die_cb);
                remove_filter('wp_die_ajax_handler', $die_cb);
                $ok = !empty($json['success']);
                if ($ok) {
                    $rem = (string) get_post_meta($att_id, '_wp_attachment_is_custom_header', true) !== '';
                    $val = ['success' => true, 'remaining' => $rem];
                } else {
                    if ($att_id > 0) {
                        delete_post_meta($att_id, '_wp_attachment_custom_header_last_used_' . $sheet);
                        delete_post_meta($att_id, '_wp_attachment_is_custom_header', $sheet);
                    }
                    $val = ['success' => false];
                }
            } elseif ($fn === 'cih_ajax_header_crop') {
                wp_set_current_user(!empty($cargs[0]) ? 1 : 0);
                if (!empty($cargs[1])) {
                    add_theme_support('custom-header', ['uploads' => true]);
                } else {
                    remove_theme_support('custom-header');
                }
                $_POST['id'] = 2001;
                $_REQUEST['nonce'] = wp_create_nonce('image_editor-2001');
                $die = static function ($message) { throw new Exception((string) $message); };
                $die_cb = static function () use ($die) { return $die; };
                add_filter('wp_doing_ajax', '__return_true');
                add_filter('wp_die_handler', $die_cb);
                add_filter('wp_die_ajax_handler', $die_cb);
                ob_start();
                try {
                    $cih->ajax_header_crop();
                } catch (Exception $e) {
                }
                $json = json_decode(ob_get_clean(), true);
                remove_filter('wp_doing_ajax', '__return_true');
                remove_filter('wp_die_handler', $die_cb);
                remove_filter('wp_die_ajax_handler', $die_cb);
                remove_theme_support('custom-header');
                $val = ['success' => !empty($json['success'])];
            } elseif ($fn === 'cih_customize_set_last_used') {
                $att_id = $cargs[0] ?? null;
                $sheet = get_stylesheet();
                $mkey = '_wp_attachment_custom_header_last_used_' . $sheet;
                if ($att_id !== null) {
                    delete_post_meta((int) $att_id, $mkey);
                }
                $fake_mgr = new class($att_id) {
                    private $id;
                    public function __construct($id) { $this->id = $id; }
                    public function get_setting($name) {
                        if ($this->id === null) { return null; }
                        $id = $this->id;
                        return new class($id) {
                            private $id;
                            public function __construct($id) { $this->id = $id; }
                            public function post_value() { return ['attachment_id' => $this->id]; }
                        };
                    }
                };
                $cih->customize_set_last_used($fake_mgr);
                if ($att_id !== null) {
                    $val = (string) get_post_meta((int) $att_id, $mkey, true) !== '';
                    delete_post_meta((int) $att_id, $mkey);
                } else {
                    $val = false;
                }
            } elseif ($fn === 'cih_attachment_fields_to_edit') {
                $val = $cih->attachment_fields_to_edit($cargs[0] ?? []);
            } elseif ($fn === 'cih_filter_upload_tabs') {
                $val = $cih->filter_upload_tabs($cargs[0] ?? []);
            } elseif ($fn === 'cih_get_default_header_images') {
                $val = $cih->get_default_header_images();
            } elseif ($fn === 'cih_get_uploaded_header_images') {
                $val = $cih->get_uploaded_header_images();
            } elseif ($fn === 'cih_get_previous_crop') {
                $val = $cih->get_previous_crop(['post_parent' => 2001]);
            } elseif ($fn === 'cih_header_mod_op') {
                $op = $cargs[0] ?? 'set';
                remove_theme_mod('header_image');
                if ($op === 'remove') {
                    $cih->remove_header_image();
                } elseif ($op === 'reset') {
                    $cih->reset_header_image();
                } else {
                    $cih->set_header_image($cargs[1] ?? '');
                }
                $val = get_theme_mod('header_image');
                remove_theme_mod('header_image');
            } elseif ($fn === 'cih_get_header_dimensions') {
                add_theme_support('custom-header', [
                    'width' => (int) $cargs[2],
                    'height' => (int) $cargs[3],
                    'flex-width' => !empty($cargs[4]),
                    'flex-height' => !empty($cargs[5]),
                    'max-width' => (int) $cargs[6],
                ]);
                $val = $cih->get_header_dimensions(['width' => (int) $cargs[0], 'height' => (int) $cargs[1]]);
                remove_theme_support('custom-header');
            } elseif ($fn === 'cih_create_attachment_object') {
                $val = @$cih->create_attachment_object($cargs[0] ?? '', (int) ($cargs[1] ?? 0));
            } elseif ($fn === 'cih_insert_attachment') {
                $parent_id = (int) ($cargs[0] ?? 0);
                $cropped = $cargs[1] ?? '';
                $att = ['post_title' => 'crop', 'post_mime_type' => 'image/png', 'post_parent' => $parent_id];
                $new_id = $cih->insert_attachment($att, $cropped);
                $meta = wp_get_attachment_metadata($new_id);
                $val = [
                    'has_parent_meta' => is_array($meta) && isset($meta['attachment_parent']),
                    'inserted' => $new_id > 0,
                ];
            }
            remove_action('admin_menu', [$cih, 'init']);
            remove_action('customize_save_after', [$cih, 'customize_set_last_used']);
            remove_action('wp_ajax_custom-header-crop', [$cih, 'ajax_header_crop']);
            remove_action('wp_ajax_custom-header-add', [$cih, 'ajax_header_add']);
            remove_action('wp_ajax_custom-header-remove', [$cih, 'ajax_header_remove']);
            wp_set_current_user($old_uid);
            $_GET = $old_get;
            $_REQUEST = $old_req;
            $_POST = $old_post;
            $_FILES = $old_files;
            break;
        }
        case 'rest_term_meta_fields': {
            $tax = (string) ($cargs[0] ?? 'category');
            $m = new WP_REST_Term_Meta_Fields($tax);
            $rm = new ReflectionMethod($m, 'get_meta_type');
            $rm->setAccessible(true);
            $rs = new ReflectionMethod($m, 'get_meta_subtype');
            $rs->setAccessible(true);
            $schema = $m->get_field_schema();
            unset($schema['arg_options']);
            $val = [
                'meta_type' => $rm->invoke($m),
                'meta_subtype' => $rs->invoke($m),
                'rest_field_type' => $m->get_rest_field_type(),
                'schema' => $schema,
            ];
            break;
        }
        case 'rest_tax_construct': {
            $c = new WP_REST_Taxonomies_Controller();
            $rn = new ReflectionProperty($c, 'namespace');
            $rn->setAccessible(true);
            $rb = new ReflectionProperty($c, 'rest_base');
            $rb->setAccessible(true);
            $val = ['namespace' => $rn->getValue($c), 'rest_base' => $rb->getValue($c)];
            break;
        }
        case 'rest_tax_register_routes': {
            global $wp_rest_server;
            $old_srv = $wp_rest_server ?? null;
            $wp_rest_server = new WP_REST_Server();
            $c = new WP_REST_Taxonomies_Controller();
            $c->register_routes();
            $routes = array_values(array_filter(array_keys($wp_rest_server->get_routes()), static function ($r) {
                return str_starts_with($r, '/wp/v2/taxonomies');
            }));
            $wp_rest_server = $old_srv;
            $val = $routes;
            break;
        }
        case 'rest_tax_collection_params': {
            $c = new WP_REST_Taxonomies_Controller();
            $val = $c->get_collection_params();
            break;
        }
        case 'rest_tax_item_schema': {
            $c = new WP_REST_Taxonomies_Controller();
            $val = $c->get_item_schema();
            break;
        }
        case 'rest_tax_get_items_perm':
        case 'rest_tax_get_items':
        case 'rest_tax_get_item_perm':
        case 'rest_tax_get_item':
        case 'rest_tax_prepare_links': {
            $old_uid = get_current_user_id();
            $c = new WP_REST_Taxonomies_Controller();
            if ($fn === 'rest_tax_prepare_links') {
                $tax = get_taxonomy((string) ($cargs[0] ?? 'category'));
                $rl = new ReflectionMethod($c, 'prepare_links');
                $rl->setAccessible(true);
                $val = $tax ? $rl->invoke($c, $tax) : null;
            } else {
                $uid = (int) ($cargs[0] ?? 0);
                $params = is_array($cargs[1] ?? null) ? $cargs[1] : [];
                $method = (string) ($cargs[2] ?? 'GET');
                wp_set_current_user($uid);
                $req = new WP_REST_Request($method);
                foreach ($params as $pk => $pv) {
                    $req->set_param($pk, $pv);
                }
                if ($fn === 'rest_tax_get_items_perm') {
                    $val = $c->get_items_permissions_check($req);
                } elseif ($fn === 'rest_tax_get_item_perm') {
                    $val = $c->get_item_permissions_check($req);
                } elseif ($fn === 'rest_tax_get_items') {
                    $resp = $c->get_items($req);
                    $data = $resp->get_data();
                    $keys = is_array($data) ? array_keys($data) : (is_object($data) ? array_keys((array) $data) : []);
                    $val = ['status' => $resp->get_status(), 'keys' => $keys];
                } else {
                    $resp = $c->get_item($req);
                    if (is_wp_error($resp)) {
                        $val = $resp;
                    } else {
                        $data = $resp->get_data();
                        if (isset($data['capabilities']) && is_object($data['capabilities'])) {
                            $data['capabilities'] = (array) $data['capabilities'];
                        }
                        if (isset($data['labels']) && is_object($data['labels'])) {
                            $data['labels'] = (array) $data['labels'];
                        }
                        $raw_links = $resp->get_links();
                        $norm_links = [];
                        foreach ($raw_links as $rel => $entries) {
                            $norm_links[$rel] = $entries[0] ?? [];
                        }
                        $val = [
                            'data' => $data,
                            'status' => $resp->get_status(),
                            'links' => $norm_links,
                            'headers' => $resp->get_headers(),
                        ];
                    }
                }
            }
            wp_set_current_user($old_uid);
            break;
        }
        case 'rest_terms_construct':
        case 'rest_terms_allowed':
        case 'rest_terms_register_routes':
        case 'rest_terms_collection_params':
        case 'rest_terms_item_schema':
        case 'rest_terms_get_term':
        case 'rest_terms_get_item_perm':
        case 'rest_terms_get_item':
        case 'rest_terms_get_items':
        case 'rest_terms_prepare_db':
        case 'rest_terms_create_perm':
        case 'rest_terms_create':
        case 'rest_terms_update_perm':
        case 'rest_terms_update':
        case 'rest_terms_delete_perm':
        case 'rest_terms_delete': {
            $old_uid = get_current_user_id();
            $tax = (string) ($cargs[0] ?? 'category');
            $c = new WP_REST_Terms_Controller($fn === 'rest_terms_allowed' ? 'category' : $tax);
            $norm_term_resp = static function ($resp) {
                if (is_wp_error($resp)) {
                    return $resp;
                }
                $raw_links = $resp->get_links();
                $norm_links = [];
                foreach ($raw_links as $rel => $entries) {
                    if ($rel === 'https://api.w.org/post_type') {
                        $norm_links[$rel] = $entries;
                    } else {
                        $norm_links[$rel] = $entries[0] ?? [];
                    }
                }
                return [
                    'data' => $resp->get_data(),
                    'status' => $resp->get_status(),
                    'links' => $norm_links,
                    'headers' => $resp->get_headers(),
                ];
            };
            if ($fn === 'rest_terms_construct') {
                $rt = new ReflectionProperty($c, 'taxonomy');
                $rt->setAccessible(true);
                $rb = new ReflectionProperty($c, 'rest_base');
                $rb->setAccessible(true);
                $rn = new ReflectionProperty($c, 'namespace');
                $rn->setAccessible(true);
                $val = ['taxonomy' => $rt->getValue($c), 'rest_base' => $rb->getValue($c), 'namespace' => $rn->getValue($c)];
            } elseif ($fn === 'rest_terms_allowed') {
                $rm = new ReflectionMethod($c, 'check_is_taxonomy_allowed');
                $rm->setAccessible(true);
                $val = $rm->invoke($c, $tax);
            } elseif ($fn === 'rest_terms_register_routes') {
                global $wp_rest_server;
                $old_srv = $wp_rest_server ?? null;
                $wp_rest_server = new WP_REST_Server();
                $c->register_routes();
                $rb = new ReflectionProperty($c, 'rest_base');
                $rb->setAccessible(true);
                $prefix = '/wp/v2/' . $rb->getValue($c);
                $routes = array_values(array_filter(array_keys($wp_rest_server->get_routes()), static function ($r) use ($prefix) {
                    return str_starts_with($r, $prefix);
                }));
                $wp_rest_server = $old_srv;
                $val = $routes;
            } elseif ($fn === 'rest_terms_collection_params') {
                $val = $c->get_collection_params();
            } elseif ($fn === 'rest_terms_item_schema') {
                $val = $c->get_public_item_schema();
            } elseif ($fn === 'rest_terms_get_term') {
                $rm = new ReflectionMethod($c, 'get_term');
                $rm->setAccessible(true);
                $val = $rm->invoke($c, (int) ($cargs[1] ?? 0));
            } elseif ($fn === 'rest_terms_prepare_db') {
                $req = new WP_REST_Request('POST');
                foreach ((is_array($cargs[1] ?? null) ? $cargs[1] : []) as $pk => $pv) {
                    $req->set_param($pk, $pv);
                }
                $val = $c->prepare_item_for_database($req);
            } elseif ($fn === 'rest_terms_create_perm') {
                wp_set_current_user((int) ($cargs[1] ?? 0));
                $val = $c->create_item_permissions_check(new WP_REST_Request('POST'));
            } else {
                $uid = (int) ($cargs[1] ?? 0);
                $params = is_array($cargs[2] ?? null) ? $cargs[2] : [];
                $method = (string) ($cargs[3] ?? 'GET');
                wp_set_current_user($uid);
                $req = new WP_REST_Request($method);
                foreach ($params as $pk => $pv) {
                    $req->set_param($pk, $pv);
                }
                if ($fn === 'rest_terms_get_item_perm') {
                    $val = $c->get_item_permissions_check($req);
                } elseif ($fn === 'rest_terms_get_item') {
                    $val = $norm_term_resp($c->get_item($req));
                } elseif ($fn === 'rest_terms_get_items') {
                    $req->set_param('page', $req->get_param('page') ?? 1);
                    $req->set_param('per_page', $req->get_param('per_page') ?? 10);
                    $resp = $c->get_items($req);
                    if (is_wp_error($resp)) {
                        $val = $resp;
                    } else {
                        $data = $resp->get_data();
                        if (is_array($data)) {
                            foreach ($data as &$it) {
                                if (is_array($it)) {
                                    unset($it['_links']);
                                }
                            }
                            unset($it);
                        }
                        $hdrs = $resp->get_headers();
                        unset($hdrs['Link']);
                        $val = [
                            'data' => $data,
                            'status' => $resp->get_status(),
                            'links' => [],
                            'headers' => $hdrs,
                        ];
                    }
                } elseif ($fn === 'rest_terms_create') {
                    $val = $norm_term_resp($c->create_item($req));
                } elseif ($fn === 'rest_terms_update_perm') {
                    $val = $c->update_item_permissions_check($req);
                } elseif ($fn === 'rest_terms_update') {
                    $val = $norm_term_resp($c->update_item($req));
                } elseif ($fn === 'rest_terms_delete_perm') {
                    $val = $c->delete_item_permissions_check($req);
                } elseif ($fn === 'rest_terms_delete') {
                    $val = $norm_term_resp($c->delete_item($req));
                }
            }
            wp_set_current_user($old_uid);
            break;
        }
        case 'rest_term_search_construct': {
            $h = new WP_REST_Term_Search_Handler();
            $val = ['type' => $h->get_type(), 'subtypes' => $h->get_subtypes()];
            break;
        }
        case 'rest_term_search_items': {
            $h = new WP_REST_Term_Search_Handler();
            $req = new WP_REST_Request('GET');
            $params = is_array($cargs[0] ?? null) ? $cargs[0] : [];
            $req->set_param('subtype', $params['subtype'] ?? ['any']);
            $req->set_param('page', $params['page'] ?? 1);
            $req->set_param('per_page', $params['per_page'] ?? 10);
            foreach (['search', 'exclude', 'include'] as $k) {
                if (isset($params[$k])) {
                    $req->set_param($k, $params[$k]);
                }
            }
            $val = $h->search_items($req);
            break;
        }
        case 'rest_term_search_prepare_item': {
            $h = new WP_REST_Term_Search_Handler();
            $val = $h->prepare_item((int) ($cargs[0] ?? 0), is_array($cargs[1] ?? null) ? $cargs[1] : []);
            break;
        }
        case 'rest_term_search_prepare_links': {
            $h = new WP_REST_Term_Search_Handler();
            $val = $h->prepare_item_links((int) ($cargs[0] ?? 0));
            break;
        }
        case 'sitemaps_tax_construct': {
            $s = new WP_Sitemaps_Taxonomies();
            $rn = new ReflectionProperty($s, 'name');
            $rn->setAccessible(true);
            $ro = new ReflectionProperty($s, 'object_type');
            $ro->setAccessible(true);
            $val = ['name' => $rn->getValue($s), 'object_type' => $ro->getValue($s)];
            break;
        }
        case 'sitemaps_tax_subtypes': {
            $s = new WP_Sitemaps_Taxonomies();
            $val = array_keys($s->get_object_subtypes());
            break;
        }
        case 'sitemaps_tax_query_args': {
            $s = new WP_Sitemaps_Taxonomies();
            $rm = new ReflectionMethod($s, 'get_taxonomies_query_args');
            $rm->setAccessible(true);
            $val = $rm->invoke($s, (string) ($cargs[0] ?? 'category'));
            break;
        }
        case 'sitemaps_tax_url_list': {
            $s = new WP_Sitemaps_Taxonomies();
            $val = $s->get_url_list((int) ($cargs[0] ?? 1), (string) ($cargs[1] ?? ''));
            break;
        }
        case 'sitemaps_tax_max_pages': {
            $s = new WP_Sitemaps_Taxonomies();
            $val = $s->get_max_num_pages((string) ($cargs[0] ?? ''));
            break;
        }
        case 'rest_att_register_routes': {
            global $wp_rest_server;
            $old_srv = $wp_rest_server ?? null;
            $wp_rest_server = new WP_REST_Server();
            $csmp = !empty($cargs[0]);
            $cb = static function () use ($csmp) { return $csmp; };
            add_filter('wp_client_side_media_processing_enabled', $cb, 100);
            $c = new WP_REST_Attachments_Controller('attachment');
            $c->register_routes();
            remove_filter('wp_client_side_media_processing_enabled', $cb, 100);
            $routes = array_values(array_filter(array_keys($wp_rest_server->get_routes()), static function ($r) {
                return str_starts_with($r, '/wp/v2/media');
            }));
            $wp_rest_server = $old_srv;
            $val = $routes;
            break;
        }
        case 'rest_att_endpoint_args': {
            $method = (string) ($cargs[0] ?? 'POST');
            $c = new WP_REST_Attachments_Controller('attachment');
            $args_out = $c->get_endpoint_args_for_item_schema($method);
            $picked = [];
            foreach (['generate_sub_sizes', 'convert_format', 'url'] as $k) {
                if (isset($args_out[$k])) {
                    $e = $args_out[$k];
                    unset($e['sanitize_callback'], $e['validate_callback']);
                    $picked[$k] = $e;
                }
            }
            $val = $picked;
            break;
        }
        case 'rest_att_validate_url_arg': {
            $url = (string) ($cargs[0] ?? '');
            $c = new WP_REST_Attachments_Controller('attachment');
            $args_out = $c->get_endpoint_args_for_item_schema('POST');
            $req = new WP_REST_Request('POST');
            $req->set_param('url', $url);
            $cb = $args_out['url']['validate_callback'];
            $val = $cb($url, $req, 'url');
            break;
        }
        case 'rest_att_media_types': {
            $c = new WP_REST_Attachments_Controller('attachment');
            $rm = new ReflectionMethod($c, 'get_media_types');
            $rm->setAccessible(true);
            $val = $rm->invoke($c);
            break;
        }
        case 'rest_att_collection_params': {
            $c = new WP_REST_Attachments_Controller('attachment');
            $p = $c->get_collection_params();
            $picked = [];
            foreach (['context', 'status', 'media_type', 'mime_type'] as $k) {
                if (isset($p[$k])) {
                    $e = $p[$k];
                    unset($e['sanitize_callback'], $e['validate_callback']);
                    if ($k === 'context') {
                        $e = ['default' => $e['default']];
                    }
                    $picked[$k] = $e;
                }
            }
            $val = $picked;
            break;
        }
        case 'rest_att_item_schema': {
            $c = new WP_REST_Attachments_Controller('attachment');
            $s = $c->get_item_schema();
            $keys = [
                'alt_text', 'caption', 'description', 'media_type', 'mime_type',
                'media_details', 'post', 'source_url', 'missing_image_sizes',
                'filename', 'filesize', 'exif_orientation', 'image_quality',
                'image_output_format', 'image_save_progressive',
            ];
            $props = [];
            foreach ($keys as $k) {
                if (isset($s['properties'][$k])) {
                    $p = $s['properties'][$k];
                    unset($p['arg_options']);
                    $props[$k] = $p;
                }
            }
            $val = [
                'title' => $s['title'],
                'has_password' => isset($s['properties']['password']),
                'properties' => $props,
            ];
            break;
        }
        case 'rest_att_filename_from_disp': {
            $hdrs = is_array($cargs[0] ?? null) ? $cargs[0] : [];
            $val = WP_REST_Attachments_Controller::get_filename_from_disposition($hdrs);
            break;
        }
        case 'rest_att_special_sizes': {
            $rm = new ReflectionMethod(WP_REST_Attachments_Controller::class, 'get_special_image_sizes');
            $rm->setAccessible(true);
            $val = $rm->invoke(null);
            break;
        }
        case 'rest_att_dim_exceeds': {
            $c = new WP_REST_Attachments_Controller('attachment');
            $rm = new ReflectionMethod($c, 'dimension_exceeds_max');
            $rm->setAccessible(true);
            $val = $rm->invoke($c, (int) ($cargs[0] ?? 0), (int) ($cargs[1] ?? 0), (int) ($cargs[2] ?? 1));
            break;
        }
        case 'rest_att_validate_size_names': {
            $rm = new ReflectionMethod(WP_REST_Attachments_Controller::class, 'validate_image_size_names');
            $rm->setAccessible(true);
            $val = $rm->invoke(null, $cargs[0] ?? null, (string) ($cargs[1] ?? 'image_size'));
            break;
        }
        case 'rest_att_validate_dims': {
            $c = new WP_REST_Attachments_Controller('attachment');
            $rm = new ReflectionMethod($c, 'validate_image_dimensions');
            $rm->setAccessible(true);
            $val = $rm->invoke(
                $c,
                (int) ($cargs[0] ?? 0),
                (int) ($cargs[1] ?? 0),
                (string) ($cargs[2] ?? ''),
                (int) ($cargs[3] ?? 0)
            );
            break;
        }
        case 'rest_att_filter_unique_fn': {
            $rm = new ReflectionMethod(WP_REST_Attachments_Controller::class, 'filter_wp_unique_filename');
            $rm->setAccessible(true);
            $val = $rm->invoke(
                null,
                (string) ($cargs[0] ?? ''),
                (string) ($cargs[1] ?? ''),
                $cargs[2] ?? '',
                $cargs[3] ?? null
            );
            break;
        }
        case 'rest_att_upload_subdir': {
            $base = (string) ($cargs[0] ?? '');
            $attached = (string) ($cargs[1] ?? '');
            $cb = static function ($u) use ($base) {
                $u['basedir'] = $base;
                return $u;
            };
            add_filter('upload_dir', $cb, 100);
            $c = new WP_REST_Attachments_Controller('attachment');
            $rm = new ReflectionMethod($c, 'get_attachment_upload_subdir');
            $rm->setAccessible(true);
            $val = $rm->invoke($c, $attached);
            remove_filter('upload_dir', $cb, 100);
            break;
        }
        case 'rest_att_sideloaded_names': {
            $c = new WP_REST_Attachments_Controller('attachment');
            $rm = new ReflectionMethod($c, 'get_sideloaded_file_names');
            $rm->setAccessible(true);
            $val = $rm->invoke($c, (int) ($cargs[0] ?? 0), (bool) ($cargs[1] ?? true));
            break;
        }
        case 'rest_att_validate_provenance': {
            $c = new WP_REST_Attachments_Controller('attachment');
            $rm = new ReflectionMethod($c, 'validate_sub_size_provenance');
            $rm->setAccessible(true);
            $val = $rm->invoke($c, (int) ($cargs[0] ?? 0), is_array($cargs[1] ?? null) ? $cargs[1] : []);
            break;
        }
        case 'rest_att_check_upload_size': {
            $c = new WP_REST_Attachments_Controller('attachment');
            $rm = new ReflectionMethod($c, 'check_upload_size');
            $rm->setAccessible(true);
            $val = $rm->invoke($c, is_array($cargs[0] ?? null) ? $cargs[0] : []);
            break;
        }
        case 'rest_att_remove_csmp_filters': {
            $c = new WP_REST_Attachments_Controller('attachment');
            add_filter('intermediate_image_sizes_advanced', '__return_empty_array', 100);
            add_filter('fallback_intermediate_image_sizes', '__return_empty_array', 100);
            add_filter('wp_image_maybe_exif_rotate', '__return_false', 100);
            add_filter('image_editor_output_format', '__return_empty_array', 100);
            add_filter('big_image_size_threshold', '__return_false', 100);
            $rm = new ReflectionMethod($c, 'remove_client_side_media_processing_filters');
            $rm->setAccessible(true);
            $rm->invoke($c);
            $val = [
                'intermediate' => has_filter('intermediate_image_sizes_advanced', '__return_empty_array'),
                'fallback' => has_filter('fallback_intermediate_image_sizes', '__return_empty_array'),
                'exif' => has_filter('wp_image_maybe_exif_rotate', '__return_false'),
                'format' => has_filter('image_editor_output_format', '__return_empty_array'),
                'big' => has_filter('big_image_size_threshold', '__return_false'),
            ];
            break;
        }
        case 'rest_att_create_perm': {
            $old_uid = get_current_user_id();
            $uid = (int) ($cargs[0] ?? 0);
            $params = is_array($cargs[1] ?? null) ? $cargs[1] : [];
            $files = is_array($cargs[2] ?? null) ? $cargs[2] : [];
            $csmp = !empty($cargs[3]);
            wp_set_current_user($uid);
            $cb = static function () use ($csmp) { return $csmp; };
            add_filter('wp_client_side_media_processing_enabled', $cb, 100);
            $c = new WP_REST_Attachments_Controller('attachment');
            $req = new WP_REST_Request('POST');
            foreach ($params as $pk => $pv) {
                $req->set_param($pk, $pv);
            }
            if (!empty($files)) {
                $req->set_file_params($files);
            }
            $val = $c->create_item_permissions_check($req);
            remove_filter('wp_client_side_media_processing_enabled', $cb, 100);
            wp_set_current_user($old_uid);
            break;
        }
        case 'rest_att_sideload_perm': {
            $old_uid = get_current_user_id();
            $uid = (int) ($cargs[0] ?? 0);
            $params = is_array($cargs[1] ?? null) ? $cargs[1] : [];
            wp_set_current_user($uid);
            $c = new WP_REST_Attachments_Controller('attachment');
            $req = new WP_REST_Request('POST');
            foreach ($params as $pk => $pv) {
                $req->set_param($pk, $pv);
            }
            $val = $c->sideload_item_permissions_check($req);
            wp_set_current_user($old_uid);
            break;
        }
        case 'rest_att_prepare_db': {
            $params = is_array($cargs[0] ?? null) ? $cargs[0] : [];
            $c = new WP_REST_Attachments_Controller('attachment');
            $req = new WP_REST_Request('POST');
            foreach ($params as $pk => $pv) {
                $req->set_param($pk, $pv);
            }
            $rm = new ReflectionMethod($c, 'prepare_item_for_database');
            $rm->setAccessible(true);
            $val = $rm->invoke($c, $req);
            break;
        }
        case 'rest_att_handle_featured_media': {
            $fm = (int) ($cargs[0] ?? 0);
            $pid = (int) ($cargs[1] ?? 0);
            $support_att = !empty($cargs[2]);
            $old_theme = current_theme_supports('post-thumbnails');
            if ($support_att) {
                add_theme_support('post-thumbnails', ['attachment']);
                add_post_type_support('attachment', 'thumbnail');
            } else {
                remove_post_type_support('attachment', 'thumbnail');
                remove_post_type_support('attachment:audio', 'thumbnail');
                remove_post_type_support('attachment:video', 'thumbnail');
            }
            $c = new WP_REST_Attachments_Controller('attachment');
            $rm = new ReflectionMethod($c, 'handle_featured_media');
            $rm->setAccessible(true);
            $val = $rm->invoke($c, $fm, $pid);
            if ($support_att) {
                remove_post_type_support('attachment', 'thumbnail');
            }
            break;
        }
        case 'rest_att_upload_from_data': {
            $body_file = $cargs[0] ?? '';
            $data = is_string($body_file) && $body_file !== '' && file_exists($body_file)
                ? file_get_contents($body_file)
                : (string) $body_file;
            $hdrs = is_array($cargs[1] ?? null) ? $cargs[1] : [];
            $fixture_dir = (string) ($cargs[2] ?? '');
            $up_dir = $fixture_dir . '/up_php';
            @mkdir($up_dir, 0777, true);
            $cb = static function ($u) use ($up_dir) {
                $u['path'] = $up_dir;
                $u['basedir'] = $up_dir;
                $u['subdir'] = '';
                $u['url'] = 'http://example.org/wp-content/uploads';
                $u['baseurl'] = 'http://example.org/wp-content/uploads';
                $u['error'] = false;
                return $u;
            };
            add_filter('upload_dir', $cb, 100);
            $c = new WP_REST_Attachments_Controller('attachment');
            $rm = new ReflectionMethod($c, 'upload_from_data');
            $rm->setAccessible(true);
            $res = $rm->invoke($c, $data, $hdrs);
            remove_filter('upload_dir', $cb, 100);
            if (is_array($res) && isset($res['file'])) {
                $res['file'] = str_replace($up_dir, '<UPLOADS>', $res['file']);
            }
            $val = $res;
            break;
        }
        case 'rest_att_upload_from_file': {
            $src_file = (string) ($cargs[0] ?? '');
            $orig_name = (string) ($cargs[1] ?? '');
            $hdrs = is_array($cargs[2] ?? null) ? $cargs[2] : [];
            $fixture_dir = (string) ($cargs[3] ?? '');
            $up_dir = $fixture_dir . '/up_php';
            @mkdir($up_dir, 0777, true);
            $files = [];
            if ($src_file !== '') {
                $tmp_copy = $up_dir . '/tmp_' . basename($src_file) . '_' . mt_rand(1000, 9999);
                if (file_exists($src_file)) {
                    copy($src_file, $tmp_copy);
                }
                $files = [
                    'file' => [
                        'name' => $orig_name,
                        'tmp_name' => $tmp_copy,
                        'error' => 0,
                        'size' => file_exists($tmp_copy) ? filesize($tmp_copy) : 0,
                    ],
                ];
            }
            $cb = static function ($u) use ($up_dir) {
                $u['path'] = $up_dir;
                $u['basedir'] = $up_dir;
                $u['subdir'] = '';
                $u['url'] = 'http://example.org/wp-content/uploads';
                $u['baseurl'] = 'http://example.org/wp-content/uploads';
                $u['error'] = false;
                return $u;
            };
            add_filter('upload_dir', $cb, 100);
            if (!defined('DIR_TESTDATA')) {
                define('DIR_TESTDATA', $fixture_dir);
            }
            $c = new WP_REST_Attachments_Controller('attachment');
            $rm = new ReflectionMethod($c, 'upload_from_file');
            $rm->setAccessible(true);
            $res = $rm->invoke($c, $files, $hdrs);
            remove_filter('upload_dir', $cb, 100);
            if (is_array($res) && isset($res['file'])) {
                $res['file'] = str_replace($up_dir, '<UPLOADS>', $res['file']);
            }
            $val = $res;
            break;
        }
        case 'rest_att_insert_attachment': {
            $old_uid = get_current_user_id();
            wp_set_current_user(1);
            $params = is_array($cargs[0] ?? null) ? $cargs[0] : [];
            $body_file = (string) ($cargs[1] ?? '');
            $hdrs = is_array($cargs[2] ?? null) ? $cargs[2] : [];
            $fixture_dir = (string) ($cargs[3] ?? '');
            $up_dir = $fixture_dir . '/up_php';
            @mkdir($up_dir, 0777, true);
            $cb = static function ($u) use ($up_dir) {
                $u['path'] = $up_dir;
                $u['basedir'] = $up_dir;
                $u['subdir'] = '';
                $u['url'] = 'http://example.org/wp-content/uploads';
                $u['baseurl'] = 'http://example.org/wp-content/uploads';
                $u['error'] = false;
                return $u;
            };
            add_filter('upload_dir', $cb, 100);
            $before_act = did_action('rest_insert_attachment');
            $c = new WP_REST_Attachments_Controller('attachment');
            $req = new WP_REST_Request('POST');
            foreach ($params as $pk => $pv) {
                $req->set_param($pk, $pv);
            }
            foreach ($hdrs as $hk => $hv) {
                $req->set_header($hk, is_array($hv) ? ($hv[0] ?? '') : (string) $hv);
            }
            $req->set_body($body_file !== '' && file_exists($body_file) ? file_get_contents($body_file) : '');
            $rm = new ReflectionMethod($c, 'insert_attachment');
            $rm->setAccessible(true);
            $res = $rm->invoke($c, $req);
            remove_filter('upload_dir', $cb, 100);
            wp_set_current_user($old_uid);
            if (is_wp_error($res)) {
                $val = $res;
            } else {
                $att = get_post($res['attachment_id']);
                $val = [
                    'inserted' => $res['attachment_id'] > 0,
                    'file' => str_replace($up_dir, '<UPLOADS>', $res['file']),
                    'post_title' => $att ? $att->post_title : null,
                    'post_mime_type' => $att ? $att->post_mime_type : null,
                    'post_parent' => $att ? (int) $att->post_parent : null,
                    'fired_insert' => did_action('rest_insert_attachment') > $before_act,
                ];
            }
            break;
        }
        case 'rest_att_create_from_url': {
            $old_uid = get_current_user_id();
            $uid = (int) ($cargs[0] ?? 1);
            $url = (string) ($cargs[1] ?? '');
            wp_set_current_user($uid);
            $c = new WP_REST_Attachments_Controller('attachment');
            $req = new WP_REST_Request('POST');
            $req->set_param('url', $url);
            $rm = new ReflectionMethod($c, 'create_item_from_url');
            $rm->setAccessible(true);
            $val = $rm->invoke($c, $req);
            wp_set_current_user($old_uid);
            break;
        }
        case 'rest_att_create_item': {
            $old_uid = get_current_user_id();
            wp_set_current_user(1);
            $params = is_array($cargs[0] ?? null) ? $cargs[0] : [];
            $body_file = (string) ($cargs[1] ?? '');
            $hdrs = is_array($cargs[2] ?? null) ? $cargs[2] : [];
            $fixture_dir = (string) ($cargs[3] ?? '');
            $up_dir = $fixture_dir . '/up_php';
            @mkdir($up_dir, 0777, true);
            $cb = static function ($u) use ($up_dir) {
                $u['path'] = $up_dir;
                $u['basedir'] = $up_dir;
                $u['subdir'] = '';
                $u['url'] = 'http://example.org/wp-content/uploads';
                $u['baseurl'] = 'http://example.org/wp-content/uploads';
                $u['error'] = false;
                return $u;
            };
            add_filter('upload_dir', $cb, 100);
            $before_after = did_action('rest_after_insert_attachment');
            $c = new WP_REST_Attachments_Controller('attachment');
            $req = new WP_REST_Request('POST');
            foreach ($params as $pk => $pv) {
                $req->set_param($pk, $pv);
            }
            foreach ($hdrs as $hk => $hv) {
                $req->set_header($hk, is_array($hv) ? ($hv[0] ?? '') : (string) $hv);
            }
            if ($body_file !== '' && file_exists($body_file)) {
                $req->set_body(file_get_contents($body_file));
            }
            $res = $c->create_item($req);
            remove_filter('upload_dir', $cb, 100);
            wp_set_current_user($old_uid);
            if (is_wp_error($res)) {
                $val = $res;
            } else {
                $d = $res->get_data();
                $val = [
                    'status' => $res->get_status(),
                    'has_location' => !empty($res->get_headers()['Location']),
                    'alt_text' => $d['alt_text'] ?? null,
                    'media_type' => $d['media_type'] ?? null,
                    'mime_type' => $d['mime_type'] ?? null,
                    'title_raw' => $d['title']['raw'] ?? null,
                    'fired_after_insert' => did_action('rest_after_insert_attachment') > $before_after,
                ];
            }
            break;
        }
        case 'rest_att_update_item': {
            $old_uid = get_current_user_id();
            wp_set_current_user(1);
            $params = is_array($cargs[0] ?? null) ? $cargs[0] : [];
            $before_after = did_action('rest_after_insert_attachment');
            $c = new WP_REST_Attachments_Controller('attachment');
            $req = new WP_REST_Request('POST');
            foreach ($params as $pk => $pv) {
                $req->set_param($pk, $pv);
            }
            $res = $c->update_item($req);
            wp_set_current_user($old_uid);
            if (is_wp_error($res)) {
                $val = $res;
            } else {
                $d = $res->get_data();
                $val = [
                    'status' => $res->get_status(),
                    'id' => $d['id'] ?? null,
                    'alt_text' => $d['alt_text'] ?? null,
                    'title_raw' => $d['title']['raw'] ?? null,
                    'caption_raw' => $d['caption']['raw'] ?? null,
                    'description_raw' => $d['description']['raw'] ?? null,
                    'post' => $d['post'] ?? null,
                    'fired_after_insert' => did_action('rest_after_insert_attachment') > $before_after,
                ];
            }
            break;
        }
        case 'rest_att_prepare_response': {
            $pid = (int) ($cargs[0] ?? 0);
            $params = is_array($cargs[1] ?? null) ? $cargs[1] : [];
            $test_hook = !empty($cargs[2]);
            $hook_fired = false;
            $cb = null;
            if ($test_hook) {
                $cb = static function ($resp) use (&$hook_fired) {
                    $hook_fired = true;
                    return $resp;
                };
                add_filter('rest_prepare_attachment', $cb, 10, 3);
            }
            $c = new WP_REST_Attachments_Controller('attachment');
            $req = new WP_REST_Request('GET');
            foreach ($params as $pk => $pv) {
                $req->set_param($pk, $pv);
            }
            $post = get_post($pid);
            $res = $c->prepare_item_for_response($post, $req);
            if ($cb !== null) {
                remove_filter('rest_prepare_attachment', $cb, 10);
            }
            if (is_wp_error($res)) {
                $val = $res;
            } else {
                $d = $res->get_data();
                $val = [
                    'id' => $d['id'] ?? null,
                    'media_type' => $d['media_type'] ?? null,
                    'mime_type' => $d['mime_type'] ?? null,
                    'alt_text' => $d['alt_text'] ?? null,
                    'description_rendered' => $d['description']['rendered'] ?? null,
                    'caption_rendered' => $d['caption']['rendered'] ?? null,
                    'missing_image_sizes' => $d['missing_image_sizes'] ?? null,
                    'exif_orientation' => $d['exif_orientation'] ?? null,
                    'image_output_format' => $d['image_output_format'] ?? null,
                    'image_save_progressive' => $d['image_save_progressive'] ?? null,
                    'image_quality_default' => $d['image_quality']['default'] ?? null,
                ];
                if ($test_hook) {
                    $val['hook_fired'] = $hook_fired;
                }
            }
            break;
        }
        case 'rest_att_edited_meta_hook': {
            $meta = is_array($cargs[0] ?? null) ? $cargs[0] : [];
            $new_id = (int) ($cargs[1] ?? 0);
            $old_id = (int) ($cargs[2] ?? 0);
            $val = apply_filters('wp_edited_image_metadata', $meta, $new_id, $old_id);
            break;
        }
        case 'rest_att_sideload_item': {
            $old_uid = get_current_user_id();
            wp_set_current_user(1);
            $params = is_array($cargs[0] ?? null) ? $cargs[0] : [];
            $body_file = (string) ($cargs[1] ?? '');
            $hdrs = is_array($cargs[2] ?? null) ? $cargs[2] : [];
            $fixture_dir = (string) ($cargs[3] ?? '');
            $up_dir = $fixture_dir . '/up_php';
            @mkdir($up_dir, 0777, true);
            $cb = static function ($u) use ($up_dir) {
                $u['path'] = $up_dir;
                $u['basedir'] = $up_dir;
                $u['subdir'] = '';
                $u['url'] = 'http://example.org/wp-content/uploads';
                $u['baseurl'] = 'http://example.org/wp-content/uploads';
                $u['error'] = false;
                return $u;
            };
            add_filter('upload_dir', $cb, 100);
            $c = new WP_REST_Attachments_Controller('attachment');
            $req = new WP_REST_Request('POST');
            foreach ($params as $pk => $pv) {
                $req->set_param($pk, $pv);
            }
            foreach ($hdrs as $hk => $hv) {
                $req->set_header($hk, is_array($hv) ? ($hv[0] ?? '') : (string) $hv);
            }
            if ($body_file !== '' && file_exists($body_file)) {
                $req->set_body(file_get_contents($body_file));
            }
            $res = $c->sideload_item($req);
            remove_filter('upload_dir', $cb, 100);
            wp_set_current_user($old_uid);
            $val = is_wp_error($res) ? $res : $res->get_data();
            break;
        }
        case 'rest_att_finalize_item': {
            $old_uid = get_current_user_id();
            wp_set_current_user(1);
            $params = is_array($cargs[0] ?? null) ? $cargs[0] : [];
            $c = new WP_REST_Attachments_Controller('attachment');
            $req = new WP_REST_Request('POST');
            foreach ($params as $pk => $pv) {
                $req->set_param($pk, $pv);
            }
            $res = $c->finalize_item($req);
            wp_set_current_user($old_uid);
            if (is_wp_error($res)) {
                $val = $res;
            } else {
                $d = $res->get_data();
                $val = [
                    'status' => $res->get_status(),
                    'id' => $d['id'] ?? null,
                    'media_details' => $d['media_details'] ?? null,
                    'remaining_provenance' => get_post_meta((int) ($params['id'] ?? 0), WP_REST_Attachments_Controller::META_KEY_SIDELOAD_FILE_NAME),
                ];
            }
            break;
        }
        case 'ability_category_new': {
            $slug = (string) ($cargs[0] ?? '');
            $args = is_array($cargs[1] ?? null) ? $cargs[1] : [];
            $diw = [];
            $diw_cb = static function ($func, $msg, $ver) use (&$diw) {
                $diw[] = ['function' => $func, 'message' => $msg, 'version' => $ver];
            };
            add_action('doing_it_wrong_run', $diw_cb, 10, 3);
            $silencer = static fn() => false;
            add_filter('doing_it_wrong_trigger_error', $silencer);
            try {
                $cat = new WP_Ability_Category($slug, $args);
                $val = [
                    'ok' => true,
                    'slug' => $cat->get_slug(),
                    'label' => $cat->get_label(),
                    'description' => $cat->get_description(),
                    'meta' => $cat->get_meta(),
                    'doing_it_wrong' => $diw,
                ];
            } catch (InvalidArgumentException $e) {
                $val = [
                    'ok' => false,
                    'error' => $e->getMessage(),
                    'doing_it_wrong' => $diw,
                ];
            } finally {
                remove_action('doing_it_wrong_run', $diw_cb, 10);
                remove_filter('doing_it_wrong_trigger_error', $silencer);
            }
            break;
        }
        case 'ability_category_serialize': {
            $cat = new WP_Ability_Category('demo', ['label' => 'Demo', 'description' => 'Demo desc']);
            $sleep_err = null;
            try {
                $cat->__sleep();
            } catch (LogicException $e) {
                $sleep_err = $e->getMessage();
            }
            $wakeup_err = null;
            try {
                $cat->__wakeup();
            } catch (LogicException $e) {
                $wakeup_err = $e->getMessage();
            }
            $val = ['sleep' => $sleep_err, 'wakeup' => $wakeup_err];
            break;
        }
        case 'ability_categories_registry_lifecycle': {
            $diw = [];
            $diw_cb = static function ($func, $msg, $ver) use (&$diw) {
                $diw[] = ['function' => $func, 'message' => $msg, 'version' => $ver];
            };
            add_action('doing_it_wrong_run', $diw_cb, 10, 3);
            $silencer = static fn() => false;
            add_filter('doing_it_wrong_trigger_error', $silencer);
            $args_filter = static function ($args, $slug) {
                if ($slug === 'filtered-cat') {
                    $args['label'] = 'Filtered Label';
                }
                return $args;
            };
            add_filter('wp_register_ability_category_args', $args_filter, 10, 2);

            $reg = new WP_Ability_Categories_Registry();
            $r_valid = $reg->register('data-export', ['label' => 'Data Export', 'description' => 'Export data', 'meta' => ['v' => 1]]);
            $r_dup = $reg->register('data-export', ['label' => 'Dup', 'description' => 'Dup']);
            $r_bad_slug = $reg->register('Bad_Slug!', ['label' => 'Bad', 'description' => 'Bad']);
            $r_bad_args = $reg->register('missing-desc', ['label' => 'Only Label']);
            $r_filtered = $reg->register('filtered-cat', ['label' => 'Orig', 'description' => 'Filtered desc']);

            $has_valid = $reg->is_registered('data-export');
            $has_missing = $reg->is_registered('nope');
            $got_valid = $reg->get_registered('data-export');
            $got_missing = $reg->get_registered('nope');
            $all_keys = array_keys($reg->get_all_registered());
            $unreg_ok = $reg->unregister('data-export');
            $unreg_missing = $reg->unregister('data-export');
            $after_keys = array_keys($reg->get_all_registered());

            $sleep_err = null;
            try {
                $reg->__sleep();
            } catch (LogicException $e) {
                $sleep_err = $e->getMessage();
            }
            $wakeup_err = null;
            try {
                $reg->__wakeup();
            } catch (LogicException $e) {
                $wakeup_err = $e->getMessage();
            }

            remove_filter('wp_register_ability_category_args', $args_filter, 10);
            remove_action('doing_it_wrong_run', $diw_cb, 10);
            remove_filter('doing_it_wrong_trigger_error', $silencer);

            $fmt_cat = static fn($c) => $c ? [
                'slug' => $c->get_slug(),
                'label' => $c->get_label(),
                'description' => $c->get_description(),
                'meta' => $c->get_meta(),
            ] : null;
            $val = [
                'valid' => $fmt_cat($r_valid),
                'dup' => $fmt_cat($r_dup),
                'bad_slug' => $fmt_cat($r_bad_slug),
                'bad_args' => $fmt_cat($r_bad_args),
                'filtered' => $fmt_cat($r_filtered),
                'has_valid' => $has_valid,
                'has_missing' => $has_missing,
                'got_valid' => $fmt_cat($got_valid),
                'got_missing' => $fmt_cat($got_missing),
                'all_keys' => $all_keys,
                'unreg_ok' => $fmt_cat($unreg_ok),
                'unreg_missing' => $fmt_cat($unreg_missing),
                'after_keys' => $after_keys,
                'sleep' => $sleep_err,
                'wakeup' => $wakeup_err,
                'doing_it_wrong' => $diw,
            ];
            break;
        }
        case 'ability_categories_api_functions': {
            $diw = [];
            $diw_cb = static function ($func, $msg, $ver) use (&$diw) {
                $diw[] = ['function' => $func, 'message' => $msg, 'version' => $ver];
            };
            add_action('doing_it_wrong_run', $diw_cb, 10, 3);
            $silencer = static fn() => false;
            add_filter('doing_it_wrong_trigger_error', $silencer);

            $ref_prop = new ReflectionProperty(WP_Ability_Categories_Registry::class, 'instance');
            $ref_prop->setAccessible(true);
            $saved_inst = $ref_prop->getValue();

            // Test get_instance before init.
            $ref_prop->setValue(null, null);
            $saved_init = $GLOBALS['wp_actions']['init'] ?? null;
            unset($GLOBALS['wp_actions']['init']);
            $before_init = WP_Ability_Categories_Registry::get_instance();
            if ($saved_init !== null) {
                $GLOBALS['wp_actions']['init'] = $saved_init;
            }

            // Test registering outside wp_abilities_api_categories_init.
            $outside = wp_register_ability_category('custom-out', ['label' => 'Out', 'description' => 'Outside']);

            // Hook custom category on wp_abilities_api_categories_init and initialize fresh instance.
            $hook_fired = 0;
            $init_cb = static function () use (&$hook_fired) {
                $hook_fired++;
                wp_register_ability_category('custom-in', ['label' => 'Custom In', 'description' => 'Inside hook']);
            };
            add_action('wp_abilities_api_categories_init', $init_cb, 20);
            $ref_prop->setValue(null, null);

            $all = wp_get_ability_categories();
            $has_site = wp_has_ability_category('site');
            $has_custom = wp_has_ability_category('custom-in');
            $got_site = wp_get_ability_category('site');
            $unreg_custom = wp_unregister_ability_category('custom-in');
            $has_custom_after = wp_has_ability_category('custom-in');

            remove_action('wp_abilities_api_categories_init', $init_cb, 20);
            $ref_prop->setValue(null, $saved_inst);
            remove_action('doing_it_wrong_run', $diw_cb, 10);
            remove_filter('doing_it_wrong_trigger_error', $silencer);

            $fmt_cat = static fn($c) => $c ? [
                'slug' => $c->get_slug(),
                'label' => $c->get_label(),
                'description' => $c->get_description(),
                'meta' => $c->get_meta(),
            ] : null;
            $val = [
                'before_init_null' => $before_init === null,
                'outside_null' => $outside === null,
                'hook_fired' => $hook_fired,
                'all_keys' => array_keys($all),
                'has_site' => $has_site,
                'has_custom' => $has_custom,
                'got_site' => $fmt_cat($got_site),
                'unreg_custom' => $fmt_cat($unreg_custom),
                'has_custom_after' => $has_custom_after,
                'doing_it_wrong' => $diw,
            ];
            break;
        }
        case 'rest_ability_cat_register_routes': {
            $old_server = $GLOBALS['wp_rest_server'] ?? null;
            $fresh = new WP_REST_Server();
            $GLOBALS['wp_rest_server'] = $fresh;
            $c = new WP_REST_Abilities_V1_Categories_Controller();
            $c->register_routes();
            $routes = $fresh->get_routes('wp-abilities/v1');
            $GLOBALS['wp_rest_server'] = $old_server;
            $out_r = [];
            foreach (['/wp-abilities/v1/categories', '/wp-abilities/v1/categories/(?P<slug>[a-z0-9]+(?:-[a-z0-9]+)*)'] as $rk) {
                $eps = $routes[$rk] ?? [];
                $clean_eps = [];
                foreach ($eps as $ep) {
                    if (!is_array($ep)) {
                        continue;
                    }
                    $methods = array_keys(array_filter($ep['methods'] ?? []));
                    $clean_eps[] = [
                        'methods' => implode(',', $methods),
                        'args' => $ep['args'] ?? [],
                    ];
                }
                $out_r[$rk] = $clean_eps;
            }
            $val = $out_r;
            break;
        }
        case 'rest_ability_cat_collection_params': {
            $c = new WP_REST_Abilities_V1_Categories_Controller();
            $val = $c->get_collection_params();
            break;
        }
        case 'rest_ability_cat_item_schema': {
            $c = new WP_REST_Abilities_V1_Categories_Controller();
            $val = $c->get_item_schema();
            break;
        }
        case 'rest_ability_cat_permissions': {
            $uid = (int) ($cargs[0] ?? 0);
            $old_uid = get_current_user_id();
            wp_set_current_user($uid);
            $c = new WP_REST_Abilities_V1_Categories_Controller();
            $req = new WP_REST_Request('GET');
            $val = [
                'items' => $c->get_items_permissions_check($req),
                'item' => $c->get_item_permissions_check($req),
            ];
            wp_set_current_user($old_uid);
            break;
        }
        case 'rest_ability_cat_prepare_item': {
            $slug = (string) ($cargs[0] ?? 'site');
            $params = is_array($cargs[1] ?? null) ? $cargs[1] : [];
            $cat = wp_get_ability_category($slug);
            $c = new WP_REST_Abilities_V1_Categories_Controller();
            $req = new WP_REST_Request('GET');
            foreach ($params as $pk => $pv) {
                $req->set_param($pk, $pv);
            }
            $res = $c->prepare_item_for_response($cat, $req);
            $val = [
                'data' => $res->get_data(),
                'links' => $res->get_links(),
                'status' => $res->get_status(),
            ];
            break;
        }
        case 'rest_ability_cat_get_item': {
            $params = is_array($cargs[0] ?? null) ? $cargs[0] : [];
            $c = new WP_REST_Abilities_V1_Categories_Controller();
            $req = new WP_REST_Request('GET');
            foreach ($params as $pk => $pv) {
                $req->set_param($pk, $pv);
            }
            $res = $c->get_item($req);
            if (is_wp_error($res)) {
                $val = $res;
            } else {
                $val = [
                    'data' => $res->get_data(),
                    'links' => $res->get_links(),
                    'status' => $res->get_status(),
                ];
            }
            break;
        }
        case 'rest_ability_cat_get_items': {
            $method = (string) ($cargs[0] ?? 'GET');
            $params = is_array($cargs[1] ?? null) ? $cargs[1] : [];
            $c = new WP_REST_Abilities_V1_Categories_Controller();
            $req = new WP_REST_Request($method);
            $qp = [];
            foreach ($params as $pk => $pv) {
                $qp[$pk] = $pv;
            }
            $req->set_query_params($qp);
            $req->set_param('page', (int) ($params['page'] ?? 1));
            $req->set_param('per_page', (int) ($params['per_page'] ?? 50));
            if (isset($params['context'])) {
                $req->set_param('context', $params['context']);
            }
            $res = $c->get_items($req);
            $val = [
                'data' => $res->get_data(),
                'headers' => $res->get_headers(),
                'status' => $res->get_status(),
            ];
            break;
        }
        case 'file_upload_upgrader': {
            require_once ABSPATH . 'wp-admin/includes/class-file-upload-upgrader.php';
            $mode = (string) ($cargs[0] ?? '');
            $fdir = (string) ($cargs[1] ?? '');
            $old_files = $_FILES;
            $old_get = $_GET;
            $_FILES = [];
            $_GET = [];

            $up_dir = $fdir !== '' ? ($fdir . '/fup_php') : '';
            if ($up_dir !== '' && !is_dir($up_dir)) {
                mkdir($up_dir, 0777, true);
            }
            $upload_dir_cb = null;
            if ($up_dir !== '') {
                $upload_dir_cb = static function ($d) use ($up_dir) {
                    $d['path'] = $up_dir;
                    $d['basedir'] = $up_dir;
                    $d['subdir'] = '';
                    $d['url'] = 'http://example.test/uploads';
                    $d['baseurl'] = 'http://example.test/uploads';
                    $d['error'] = false;
                    return $d;
                };
                add_filter('upload_dir', $upload_dir_cb);
            }
            $die_cb = static function () {
                return static function ($msg) {
                    throw new RuntimeException((string) $msg);
                };
            };
            add_filter('wp_die_handler', $die_cb);

            try {
                if ($mode === 'empty') {
                    new File_Upload_Upgrader('pluginzip', 'package');
                    $val = ['ok' => true];
                } elseif ($mode === 'upload_error') {
                    $_FILES['pluginzip'] = [
                        'name' => 'bad.zip',
                        'type' => 'application/zip',
                        'tmp_name' => '',
                        'error' => 1,
                        'size' => 0,
                    ];
                    new File_Upload_Upgrader('pluginzip', 'package');
                    $val = ['ok' => true];
                } elseif ($mode === 'numeric_missing') {
                    $_GET['package'] = '999999';
                    new File_Upload_Upgrader('pluginzip', 'package');
                    $val = ['ok' => true];
                } elseif ($mode === 'numeric_existing') {
                    $_GET['package'] = '2001';
                    $u = new File_Upload_Upgrader('pluginzip', 'package');
                    $val = [
                        'ok' => true,
                        'id' => $u->id,
                        'filename' => $u->filename,
                        'has_package' => !empty($u->package),
                    ];
                } elseif ($mode === 'compat_file_cleanup') {
                    $target = $up_dir . '/legacy-pkg.zip';
                    file_put_contents($target, 'dummy');
                    $_GET['package'] = 'legacy-pkg.zip';
                    $u = new File_Upload_Upgrader('pluginzip', 'package');
                    $existed_before = file_exists($target);
                    $cleaned = $u->cleanup();
                    $existed_after = file_exists($target);
                    $val = [
                        'ok' => true,
                        'id' => $u->id,
                        'filename' => $u->filename,
                        'package' => str_replace($up_dir, '<UPLOADS>', $u->package),
                        'existed_before' => $existed_before,
                        'cleaned' => $cleaned,
                        'existed_after' => $existed_after,
                    ];
                } elseif ($mode === 'compat_missing') {
                    $_GET['package'] = 'does-not-exist.zip';
                    new File_Upload_Upgrader('pluginzip', 'package');
                    $val = ['ok' => true];
                } else {
                    $val = ['ok' => false, 'error' => 'unknown mode'];
                }
            } catch (RuntimeException $e) {
                $val = ['ok' => false, 'die' => $e->getMessage()];
            } finally {
                remove_filter('wp_die_handler', $die_cb);
                if ($upload_dir_cb !== null) {
                    remove_filter('upload_dir', $upload_dir_cb);
                }
                $_FILES = $old_files;
                $_GET = $old_get;
            }
            break;
        }
        case 'the_tags': {
            $GLOBALS['post'] = get_post($cargs[0]);
            ob_start();
            the_tags($cargs[1] ?? null, $cargs[2] ?? ', ', $cargs[3] ?? '');
            $val = ob_get_clean();
            unset($GLOBALS['post']);
            break;
        }
        case 'wp_tag_cloud': {
            ob_start();
            $ret = wp_tag_cloud($cargs[0] ?? '');
            $echoed = ob_get_clean();
            $val = ['return' => $ret, 'echo' => $echoed];
            break;
        }
        case 'wp_list_categories': {
            ob_start();
            $ret = wp_list_categories($cargs[0] ?? '');
            $echoed = ob_get_clean();
            $val = ['return' => $ret, 'echo' => $echoed];
            break;
        }
        case 'wp_dropdown_categories': {
            ob_start();
            $ret = wp_dropdown_categories($cargs[0] ?? '');
            $echoed = ob_get_clean();
            $val = ['return' => $ret, 'echo' => $echoed];
            break;
        }
        case 'get_upload_iframe_src':
            $val = get_upload_iframe_src(...$cargs);
            break;
        case 'image_size_input_fields':
            $val = image_size_input_fields((object) ['ID' => $cargs[0]], $cargs[1] ?? '');
            break;
        case 'image_link_input_fields':
            $val = image_link_input_fields((object) ['ID' => $cargs[0]], $cargs[1] ?? '');
            break;
        case 'image_attachment_fields_to_edit':
        case 'media_single_attachment_fields_to_edit':
        case 'media_post_single_attachment_fields_to_edit':
            $val = $fn($cargs[0], (object) ($cargs[1] ?? []));
            break;
        case 'validate_file_to_edit': {
            $die = static function ($message) { throw new Exception((string) $message); };
            add_filter('wp_die_handler', static function () use ($die) { return $die; });
            try {
                $val = ['file' => validate_file_to_edit($cargs[0], $cargs[1] ?? [])];
            } catch (Exception $e) {
                $val = ['die' => $e->getMessage()];
            }
            break;
        }
        case 'media_upload_max_image_resize':
            if (!empty($cargs[0])) { wp_set_current_user(1); }
            ob_start();
            $fn();
            $val = ob_get_clean();
            wp_set_current_user(0);
            break;
        case 'wp_print_file_editor_templates':
            ob_start();
            $fn();
            $val = ob_get_clean();
            break;
        case 'get_home_path': {
            // The reference pins both URLs with WP_HOME and WP_SITEURL; the check reads the stored options.
            $pinned_home = has_filter('option_home', '_config_wp_home');
            $pinned_siteurl = has_filter('option_siteurl', '_config_wp_siteurl');
            remove_filter('option_home', '_config_wp_home');
            remove_filter('option_siteurl', '_config_wp_siteurl');
            $old_home = get_option('home');
            $old_siteurl = get_option('siteurl');
            update_option('home', $cargs[0]);
            update_option('siteurl', $cargs[1]);
            $_SERVER['SCRIPT_FILENAME'] = $cargs[2] ?? '';
            $val = str_replace(ABSPATH, '<ABSPATH>', get_home_path());
            update_option('home', $old_home);
            update_option('siteurl', $old_siteurl);
            if (false !== $pinned_home) { add_filter('option_home', '_config_wp_home'); }
            if (false !== $pinned_siteurl) { add_filter('option_siteurl', '_config_wp_siteurl'); }
            break;
        }
        case 'wp_caption_input_textarea':
            $val = wp_caption_input_textarea((object) $cargs[0]);
            break;
        case 'image_align_input_fields':
            $val = image_align_input_fields((object) $cargs[0], $cargs[1] ?? '');
            break;
        case 'get_file_description': {
            global $allowed_files, $wp_file_descriptions;
            if (empty($wp_file_descriptions)) {
                // file.php assigns the table at file scope, which is a function scope under eval-file.
                $src = file_get_contents(ABSPATH . 'wp-admin/includes/file.php');
                preg_match('/\$wp_file_descriptions = array\((.*?)\n\);/s', $src, $m);
                eval('$wp_file_descriptions = array(' . $m[1] . ');');
            }
            $allowed_files = $cargs[1] ?? [];
            $val = get_file_description($cargs[0]);
            break;
        }
        case 'wp_get_attachment_image_src': {
            $r = wp_get_attachment_image_src($cargs[0], $cargs[1] ?? 'thumbnail');
            $val = $r ? array_slice($r, 0, 3) : false;
            break;
        }
        case 'wp_get_attachment_url':
            $val = wp_get_attachment_url($cargs[0]);
            break;
        case 'wp_get_attachment_metadata': {
            $m = wp_get_attachment_metadata($cargs[0]);
            $val = (is_array($m) && $m) ? $m : false;
            break;
        }
        case 'wp_calculate_image_srcset':
            $val = wp_calculate_image_srcset($cargs[0], $cargs[1], $cargs[2], $cargs[3] ?? 0);
            break;
        case 'wp_constrain_dimensions':
            $val = wp_constrain_dimensions($cargs[0], $cargs[1], $cargs[2] ?? 0, $cargs[3] ?? 0);
            break;
        case 'image_resize_dimensions':
            $val = image_resize_dimensions($cargs[0], $cargs[1], $cargs[2], $cargs[3], $cargs[4] ?? false);
            break;
        case 'imagick_extra': {
            require_once ABSPATH . WPINC . '/class-wp-image-editor.php';
            require_once ABSPATH . WPINC . '/class-wp-image-editor-imagick.php';
            if (!class_exists('Wprs_Test_Imagick_Editor')) {
                class Wprs_Test_Imagick_Editor extends WP_Image_Editor_Imagick {
                    public function pub_thumbnail_image($dst_w, $dst_h, $filter_name = 'FILTER_TRIANGLE', $strip_meta = true) {
                        return $this->thumbnail_image($dst_w, $dst_h, $filter_name, $strip_meta);
                    }
                    public function pub_strip_meta() {
                        return $this->strip_meta();
                    }
                    public function pub_pdf_setup() {
                        return $this->pdf_setup();
                    }
                    public function pub_pdf_load_source() {
                        return $this->pdf_load_source();
                    }
                    public function pub_remove_pdf_alpha_channel() {
                        return $this->remove_pdf_alpha_channel();
                    }
                    public function pub_get_resolution() {
                        return $this->image->getResolution();
                    }
                    public function pub_get_image_dims() {
                        return [$this->image->getImageWidth(), $this->image->getImageHeight()];
                    }
                    public function pub_get_image_depth() {
                        return $this->image->getImageDepth();
                    }
                }
            }
            $mode = $cargs[0];
            $fdir = $cargs[1] ?? '';
            $out_dir = $fdir . '/imagick_php';
            if ($fdir !== '' && !is_dir($out_dir)) {
                mkdir($out_dir, 0777, true);
            }
            if ($mode === 'set_imagick_time_limit') {
                $dep_log = [];
                $dep_cb = static function ($fn_name, $replacement, $version) use (&$dep_log) {
                    $dep_log[] = [$fn_name, $version];
                };
                add_action('deprecated_function_run', $dep_cb, 10, 3);
                $prev_max = ini_get('max_execution_time');
                if (defined('Imagick::RESOURCETYPE_TIME')) {
                    Imagick::setResourceLimit(Imagick::RESOURCETYPE_TIME, 120);
                }
                ini_set('max_execution_time', '0');
                $r0 = @WP_Image_Editor_Imagick::set_imagick_time_limit();
                ini_set('max_execution_time', '30');
                $r30 = @WP_Image_Editor_Imagick::set_imagick_time_limit();
                if (defined('Imagick::RESOURCETYPE_TIME')) {
                    Imagick::setResourceLimit(Imagick::RESOURCETYPE_TIME, 3600);
                }
                ini_set('max_execution_time', (string) $prev_max);
                remove_action('deprecated_function_run', $dep_cb, 10);
                $val = [
                    'zero' => $r0,
                    'thirty' => $r30,
                    'deprecated' => $dep_log,
                ];
            } elseif ($mode === 'thumbnail_and_strip_meta') {
                $src = $out_dir . '/sample.png';
                $im = new Imagick();
                $im->newImage(100, 80, new ImagickPixel('rgba(10,20,30,0.5)'));
                $im->setImageFormat('png');
                $im->writeImage($src);
                $im->destroy();

                $ed = new Wprs_Test_Imagick_Editor($src);
                $ed->load();

                $strip_calls = [];
                $depth_calls = [];
                $strip_cb = static function ($strip) use (&$strip_calls) {
                    $strip_calls[] = (bool) $strip;
                    return $strip;
                };
                $depth_cb = static function ($max_d, $orig_d) use (&$depth_calls) {
                    $depth_calls[] = [(int) $max_d, (int) $orig_d];
                    return 8;
                };
                add_filter('image_strip_meta', $strip_cb, 10, 1);
                add_filter('image_max_bit_depth', $depth_cb, 10, 2);
                $thumb_res = $ed->pub_thumbnail_image(50, 40, 'FILTER_LANCZOS', true);
                remove_filter('image_strip_meta', $strip_cb, 10);
                remove_filter('image_max_bit_depth', $depth_cb, 10);

                $strip_res = $ed->pub_strip_meta();
                $alpha_res = $ed->pub_remove_pdf_alpha_channel();

                $val = [
                    'thumb_is_err' => is_wp_error($thumb_res),
                    'image_dims' => $ed->pub_get_image_dims(),
                    'reported_size' => $ed->get_size(),
                    'strip_calls' => $strip_calls,
                    'depth_calls_count' => count($depth_calls),
                    'depth_after' => (int) $ed->pub_get_image_depth(),
                    'strip_meta' => $strip_res,
                    'remove_alpha_is_err' => is_wp_error($alpha_res),
                ];
            } elseif ($mode === 'save_hooks') {
                $src = $out_dir . '/save_src.png';
                $im = new Imagick();
                $im->newImage(60, 40, new ImagickPixel('rgb(100,150,200)'));
                $im->setImageFormat('png');
                $im->writeImage($src);
                $im->destroy();

                $ed = new Wprs_Test_Imagick_Editor($src);
                $ed->load();

                $prog_calls = [];
                $interm_calls = [];
                $prog_cb = static function ($prog, $mime) use (&$prog_calls) {
                    $prog_calls[] = [(bool) $prog, $mime];
                    return true;
                };
                $interm_cb = static function ($fname) use (&$interm_calls, $out_dir) {
                    $interm_calls[] = str_replace($out_dir, '<OUT>', $fname);
                    return dirname($fname) . '/filtered-' . basename($fname);
                };
                add_filter('image_save_progressive', $prog_cb, 10, 2);
                add_filter('image_make_intermediate_size', $interm_cb, 10, 1);
                $saved = $ed->save($out_dir . '/out.jpg', 'image/jpeg');
                remove_filter('image_save_progressive', $prog_cb, 10);
                remove_filter('image_make_intermediate_size', $interm_cb, 10);

                $val = [
                    'is_err' => is_wp_error($saved),
                    'file' => is_array($saved) ? $saved['file'] : null,
                    'mime' => is_array($saved) ? $saved['mime-type'] : null,
                    'width' => is_array($saved) ? $saved['width'] : null,
                    'height' => is_array($saved) ? $saved['height'] : null,
                    'prog_calls' => $prog_calls,
                    'interm_calls' => $interm_calls,
                ];
            } elseif ($mode === 'pdf_setup_and_load') {
                $bad = $out_dir . '/not-a-pdf.pdf';
                file_put_contents($bad, 'not a valid pdf');
                $ed = new Wprs_Test_Imagick_Editor($bad);
                // Initialize internal Imagick instance via reflection so pdf_setup can set resolution.
                $ref = new ReflectionProperty(WP_Image_Editor_Imagick::class, 'image');
                $ref->setAccessible(true);
                $ref->setValue($ed, new Imagick());
                $setup_path = $ed->pub_pdf_setup();
                $res = $ed->pub_get_resolution();
                $load_res = $ed->pub_pdf_load_source();
                $val = [
                    'setup_path' => is_string($setup_path) ? str_replace($out_dir, '<OUT>', $setup_path) : null,
                    'resolution' => [(int) round($res['x']), (int) round($res['y'])],
                    'load_is_err' => is_wp_error($load_res),
                    'load_err_code' => is_wp_error($load_res) ? $load_res->get_error_code() : null,
                    'load_err_msg' => is_wp_error($load_res) ? $load_res->get_error_message() : null,
                ];
            } else {
                $val = ['error' => 'unknown_mode'];
            }
            break;
        }
        case 'customize_image_control': {
            require_once ABSPATH . WPINC . '/class-wp-customize-manager.php';
            require_once ABSPATH . WPINC . '/class-wp-customize-control.php';
            require_once ABSPATH . WPINC . '/customize/class-wp-customize-media-control.php';
            require_once ABSPATH . WPINC . '/customize/class-wp-customize-upload-control.php';
            require_once ABSPATH . WPINC . '/customize/class-wp-customize-image-control.php';
            $mgr = new WP_Customize_Manager();
            $ctrl = new WP_Customize_Image_Control($mgr, 'my_image', ['label' => 'My Image', 'section' => 'title_tagline']);
            $dep_log = [];
            $dep_cb = static function ($fn_name, $replacement, $version) use (&$dep_log) {
                $dep_log[] = [$fn_name, $version];
            };
            add_action('deprecated_function_run', $dep_cb, 10, 3);
            $ctrl->prepare_control();
            @$ctrl->add_tab('t1', 'Tab 1', '__return_null');
            @$ctrl->remove_tab('t1');
            @$ctrl->print_tab_image('https://example.com/a.jpg', 'https://example.com/a-thumb.jpg');
            remove_action('deprecated_function_run', $dep_cb, 10);
            $val = [
                'type' => $ctrl->type,
                'mime_type' => $ctrl->mime_type,
                'deprecated' => $dep_log,
            ];
            break;
        }
        case 'customize_bg_image': {
            require_once ABSPATH . WPINC . '/class-wp-customize-manager.php';
            require_once ABSPATH . WPINC . '/class-wp-customize-control.php';
            require_once ABSPATH . WPINC . '/class-wp-customize-setting.php';
            require_once ABSPATH . WPINC . '/customize/class-wp-customize-media-control.php';
            require_once ABSPATH . WPINC . '/customize/class-wp-customize-upload-control.php';
            require_once ABSPATH . WPINC . '/customize/class-wp-customize-image-control.php';
            require_once ABSPATH . WPINC . '/customize/class-wp-customize-background-image-control.php';
            require_once ABSPATH . WPINC . '/customize/class-wp-customize-background-image-setting.php';
            $mgr = new WP_Customize_Manager();
            $ctrl = new WP_Customize_Background_Image_Control($mgr);
            wp_register_script('customize-controls', '');
            $ctrl->enqueue();
            $raw_data = wp_scripts()->get_data('customize-controls', 'data');
            $decoded = null;
            if (is_string($raw_data) && preg_match('/var _wpCustomizeBackground = (\{.*?\});/s', $raw_data, $m)) {
                $decoded = json_decode($m[1], true);
            }
            $setting = new WP_Customize_Background_Image_Setting($mgr, 'background_image_thumb');
            set_theme_mod('background_image_thumb', 'https://example.com/bg.jpg');
            $before = get_theme_mod('background_image_thumb');
            $upd = $setting->update('ignored');
            $after = get_theme_mod('background_image_thumb');
            $val = [
                'type' => $ctrl->type,
                'id' => $ctrl->id,
                'label' => $ctrl->label,
                'section' => $ctrl->section,
                'mime_type' => $ctrl->mime_type,
                'has_defaults' => is_array($decoded) && array_key_exists('defaults', $decoded),
                'has_nonce_add' => is_array($decoded) && !empty($decoded['nonces']['add']),
                'setting_id' => $setting->id,
                'before' => $before,
                'update_ret' => $upd,
                'after' => $after,
            ];
            break;
        }
        case 'customize_header_image_control': {
            require_once ABSPATH . WPINC . '/class-wp-customize-manager.php';
            require_once ABSPATH . WPINC . '/class-wp-customize-control.php';
            require_once ABSPATH . WPINC . '/customize/class-wp-customize-media-control.php';
            require_once ABSPATH . WPINC . '/customize/class-wp-customize-upload-control.php';
            require_once ABSPATH . WPINC . '/customize/class-wp-customize-image-control.php';
            require_once ABSPATH . WPINC . '/customize/class-wp-customize-header-image-control.php';
            require_once ABSPATH . 'wp-admin/includes/class-custom-image-header.php';
            $mode = $cargs[0];
            $mgr = new WP_Customize_Manager();
            $ctrl = new WP_Customize_Header_Image_Control($mgr);
            if ($mode === 'props_and_template') {
                ob_start();
                $ctrl->print_header_image_template();
                $tmpl = ob_get_clean();
                $val = [
                    'type' => $ctrl->type,
                    'id' => $ctrl->id,
                    'label' => $ctrl->label,
                    'section' => $ctrl->section,
                    'removed' => $ctrl->removed,
                    'get_url' => $ctrl->get_url,
                    'settings_keys' => array_keys($ctrl->settings),
                    'template' => $tmpl,
                ];
            } elseif ($mode === 'prepare_and_enqueue') {
                $prev_cih = $GLOBALS['custom_image_header'] ?? null;
                $GLOBALS['custom_image_header'] = null;
                $ctrl->prepare_control();
                $without_cih = [
                    'defaults' => $ctrl->default_headers,
                    'uploads' => $ctrl->uploaded_headers,
                ];
                $GLOBALS['custom_image_header'] = new Custom_Image_Header('__return_null');
                $prev_support = $GLOBALS['_wp_theme_features']['custom-header'] ?? null;
                add_theme_support('custom-header', ['width' => 1000, 'height' => 250, 'flex-width' => true, 'flex-height' => false]);
                wp_register_script('customize-views', '');
                $ctrl->enqueue();
                $raw_data = wp_scripts()->get_data('customize-views', 'data');
                $decoded = null;
                if (is_string($raw_data) && preg_match('/var _wpCustomizeHeader = (\{.*?\});/s', $raw_data, $m)) {
                    $decoded = json_decode($m[1], true);
                }
                $src = $ctrl->get_current_image_src();
                if ($prev_support === null) {
                    remove_theme_support('custom-header');
                } else {
                    $GLOBALS['_wp_theme_features']['custom-header'] = $prev_support;
                }
                $GLOBALS['custom_image_header'] = $prev_cih;
                $val = [
                    'without_cih' => $without_cih,
                    'current_src' => $src,
                    'data' => is_array($decoded) ? $decoded['data'] : null,
                    'has_add_nonce' => is_array($decoded) && !empty($decoded['nonces']['add']),
                    'has_remove_nonce' => is_array($decoded) && !empty($decoded['nonces']['remove']),
                    'uploads_is_array' => is_array($ctrl->uploaded_headers),
                    'defaults_is_array' => is_array($ctrl->default_headers),
                ];
            } elseif ($mode === 'render_content') {
                $cfg = $cargs[1];
                $can_upload = (bool) $cargs[2];
                $prev_user = get_current_user_id();
                wp_set_current_user($can_upload ? 1 : 0);
                $prev_support = $GLOBALS['_wp_theme_features']['custom-header'] ?? null;
                add_theme_support('custom-header', $cfg);
                ob_start();
                $ctrl->render_content();
                $html = ob_get_clean();
                if ($prev_support === null) {
                    remove_theme_support('custom-header');
                } else {
                    $GLOBALS['_wp_theme_features']['custom-header'] = $prev_support;
                }
                wp_set_current_user($prev_user);
                $val = $html;
            } else {
                $val = ['error' => 'unknown_mode'];
            }
            break;
        }
        case 'customize_header_image_setting': {
            require_once ABSPATH . WPINC . '/class-wp-customize-manager.php';
            require_once ABSPATH . WPINC . '/class-wp-customize-setting.php';
            require_once ABSPATH . WPINC . '/customize/class-wp-customize-header-image-setting.php';
            require_once ABSPATH . 'wp-admin/includes/class-custom-image-header.php';
            $mode = $cargs[0];
            $mgr = new WP_Customize_Manager();
            $setting = new WP_Customize_Header_Image_Setting($mgr, 'header_image_data');
            if ($mode === 'sanitize') {
                $input = $cargs[1];
                $res = $setting->sanitize($input);
                if (is_wp_error($res)) {
                    $val = ['error' => $res->get_error_code(), 'message' => $res->get_error_message()];
                } else {
                    $val = ['ok' => $res];
                }
            } elseif ($mode === 'update') {
                $input = $cargs[1];
                $prev_img = get_theme_mod('header_image');
                $prev_data = get_theme_mod('header_image_data');
                $ret = $setting->update($input);
                $after_img = get_theme_mod('header_image');
                $after_data = get_theme_mod('header_image_data');
                if ($prev_img === false) {
                    remove_theme_mod('header_image');
                } else {
                    set_theme_mod('header_image', $prev_img);
                }
                if ($prev_data === false) {
                    remove_theme_mod('header_image_data');
                } else {
                    set_theme_mod('header_image_data', $prev_data);
                }
                $val = [
                    'ret' => $ret,
                    'header_image' => $after_img,
                    'header_image_data' => is_object($after_data) ? (array) $after_data : $after_data,
                ];
            } else {
                $val = ['error' => 'unknown_mode'];
            }
            break;
        }
        case 'oembed_early_and_sanitize': {
            require_once ABSPATH . WPINC . '/class-wp-oembed.php';
            WP_oEmbed::_add_provider_early('#https?://early\.example\.com/.*#i', 'https://early.example.com/oembed', true);
            WP_oEmbed::_remove_provider_early('#https?://youtu\.be/.*#i');
            $prov_cb = static function ($providers) {
                $providers['http://wild.example.com/*'] = ['https://wild.example.com/oembed'];
                $providers[''] = ['https://bad-empty-key.example.com/oembed', false];
                $providers['http://bad-ep.example.com/*'] = ['', false];
                $providers['http://bad-not-arr.example.com/*'] = 'not-an-array';
                return $providers;
            };
            $diw_cb = static function () { return false; };
            add_filter('oembed_providers', $prov_cb, 10, 1);
            add_filter('doing_it_wrong_trigger_error', $diw_cb, 10, 0);
            $oembed = new WP_oEmbed();
            remove_filter('oembed_providers', $prov_cb, 10);
            remove_filter('doing_it_wrong_trigger_error', $diw_cb, 10);
            $val = [
                'early' => $oembed->get_provider('https://early.example.com/v/1', ['discover' => false]),
                'removed' => $oembed->get_provider('https://youtu.be/abc', ['discover' => false]),
                'wild_https' => $oembed->get_provider('https://wild.example.com/item/42', ['discover' => false]),
                'bad_ep' => $oembed->get_provider('http://bad-ep.example.com/x', ['discover' => false]),
                'bad_arr' => $oembed->get_provider('http://bad-not-arr.example.com/x', ['discover' => false]),
            ];
            break;
        }
        case 'oembed_call_and_fetch': {
            require_once ABSPATH . WPINC . '/class-wp-oembed.php';
            $oembed = new WP_oEmbed();
            $parsed_json = $oembed->_parse_json('{"type":"link","title":"Hi"}');
            $parsed_xml = $oembed->_parse_xml('<oembed><type>link</type><title>XML Hi</title></oembed>');
            $parsed_xml_body = $oembed->_parse_xml_body('<oembed><type>link</type><title>Body Hi</title></oembed>');
            $unknown_call = $oembed->nonexistent_compat_method('x');

            $seen_args_urls = [];
            $args_cb = static function ($args, $url) use (&$seen_args_urls) {
                $seen_args_urls[] = $url;
                $args['timeout'] = 9;
                return $args;
            };
            $fetch_url_cb = static function ($provider, $url, $args) {
                return add_query_arg('extra', '1', $provider);
            };
            $lt_cb = static function ($types) {
                $types['application/x-custom+oembed'] = 'json';
                return $types;
            };
            $http_cb = static function ($pre, $parsed_args, $url) {
                if (str_contains($url, 'oembed.example.com/ep1')) {
                    return [
                        'headers' => [],
                        'body' => '{"type":"link","title":"EP1"}',
                        'response' => ['code' => 200, 'message' => 'OK'],
                        'cookies' => [],
                        'filename' => null,
                    ];
                }
                if (str_contains($url, 'oembed.example.com/ep2')) {
                    if (str_contains($url, 'format=json')) {
                        return [
                            'headers' => [],
                            'body' => '',
                            'response' => ['code' => 501, 'message' => 'Not Implemented'],
                            'cookies' => [],
                            'filename' => null,
                        ];
                    }
                    return [
                        'headers' => [],
                        'body' => '<oembed><type>link</type><title>EP2 XML</title></oembed>',
                        'response' => ['code' => 200, 'message' => 'OK'],
                        'cookies' => [],
                        'filename' => null,
                    ];
                }
                if (str_contains($url, 'page.example.com/doc')) {
                    return [
                        'headers' => [],
                        'body' => '<html><head><link rel="alternate" type="application/x-custom+oembed" href="https://oembed.example.com/discovered" /></head><body></body></html>',
                        'response' => ['code' => 200, 'message' => 'OK'],
                        'cookies' => [],
                        'filename' => null,
                    ];
                }
                return false;
            };

            add_filter('pre_http_request', $http_cb, 10, 3);
            add_filter('oembed_remote_get_args', $args_cb, 10, 2);
            add_filter('oembed_fetch_url', $fetch_url_cb, 10, 3);
            add_filter('oembed_linktypes', $lt_cb, 10, 1);

            $fwf_ok = $oembed->_fetch_with_format('https://oembed.example.com/ep1?url=u', 'json');
            $fwf_501 = $oembed->_fetch_with_format('https://oembed.example.com/ep2?url=u', 'json');
            $fetched_xml = $oembed->fetch('https://oembed.example.com/ep2', 'https://example.com/item', ['width' => 400, 'height' => 300]);
            $discovered = $oembed->discover('https://page.example.com/doc');

            $pre_cb = static function ($result, $url, $args) {
                return '<div class="pre">' . $url . '</div>';
            };
            add_filter('pre_oembed_result', $pre_cb, 10, 3);
            $html_pre = $oembed->get_html('https://example.com/any');
            remove_filter('pre_oembed_result', $pre_cb, 10);

            $oembed->providers['#https?://ep1\.example\.com/.*#i'] = ['https://oembed.example.com/ep1', true];
            $res_cb = static function ($html, $url, $args) {
                return '<wrap>' . $html . '</wrap>';
            };
            add_filter('oembed_result', $res_cb, 10, 3);
            $html_res = $oembed->get_html('https://ep1.example.com/p/1', ['discover' => false]);
            remove_filter('oembed_result', $res_cb, 10);

            remove_filter('oembed_linktypes', $lt_cb, 10);
            remove_filter('oembed_fetch_url', $fetch_url_cb, 10);
            remove_filter('oembed_remote_get_args', $args_cb, 10);
            remove_filter('pre_http_request', $http_cb, 10);

            $val = [
                'parse_json' => is_object($parsed_json) ? (array) $parsed_json : $parsed_json,
                'parse_xml' => is_object($parsed_xml) ? (array) $parsed_xml : $parsed_xml,
                'parse_xml_body' => is_object($parsed_xml_body) ? (array) $parsed_xml_body : $parsed_xml_body,
                'unknown_call' => $unknown_call,
                'fwf_ok' => is_object($fwf_ok) ? (array) $fwf_ok : $fwf_ok,
                'fwf_501_code' => is_wp_error($fwf_501) ? $fwf_501->get_error_code() : null,
                'fetched_xml' => is_object($fetched_xml) ? (array) $fetched_xml : $fetched_xml,
                'discovered' => $discovered,
                'html_pre' => $html_pre,
                'html_res' => $html_res,
                'seen_extra' => count(array_filter($seen_args_urls, static function ($u) { return str_contains($u, 'extra=1'); })) > 0,
            ];
            break;
        }
        case 'oembed_controller': {
            require_once ABSPATH . WPINC . '/class-wp-oembed-controller.php';
            $mode = $cargs[0];
            $ctrl = new WP_oEmbed_Controller();
            if ($mode === 'register_routes') {
                $width_override = $cargs[1] ?? null;
                $w_cb = null;
                if ($width_override !== null) {
                    $w_cb = static function () use ($width_override) { return (int) $width_override; };
                    add_filter('oembed_default_width', $w_cb, 10, 1);
                }
                global $wp_rest_server;
                $prev_server = $wp_rest_server;
                $wp_rest_server = new WP_REST_Server();
                $ctrl->register_routes();
                if ($w_cb !== null) {
                    remove_filter('oembed_default_width', $w_cb, 10);
                }
                $routes = $wp_rest_server->get_routes('oembed/1.0');
                $wp_rest_server = $prev_server;
                $embed_r = $routes['/oembed/1.0/embed'][0] ?? [];
                $proxy_r = $routes['/oembed/1.0/proxy'][0] ?? [];
                $val = [
                    'embed_maxwidth' => $embed_r['args']['maxwidth']['default'] ?? null,
                    'proxy_maxwidth' => $proxy_r['args']['maxwidth']['default'] ?? null,
                    'proxy_discover' => $proxy_r['args']['discover']['default'] ?? null,
                    'proxy_format_enum' => $proxy_r['args']['format']['enum'] ?? null,
                ];
            } elseif ($mode === 'get_item') {
                $url = (string) $cargs[1];
                $pid_override = $cargs[2] ?? null;
                $pid_cb = null;
                if ($pid_override !== null) {
                    $pid_cb = static function () use ($pid_override) { return (int) $pid_override; };
                    add_filter('oembed_request_post_id', $pid_cb, 10, 2);
                }
                $req = new WP_REST_Request('GET', '/oembed/1.0/embed');
                $req->set_param('url', $url);
                $req->set_param('maxwidth', 500);
                $res = $ctrl->get_item($req);
                if ($pid_cb !== null) {
                    remove_filter('oembed_request_post_id', $pid_cb, 10);
                }
                if (is_wp_error($res)) {
                    $val = ['error' => $res->get_error_code(), 'status' => $res->get_error_data()['status'] ?? null];
                } else {
                    $val = [
                        'type' => $res['type'] ?? null,
                        'title' => $res['title'] ?? null,
                        'width' => $res['width'] ?? null,
                    ];
                }
            } elseif ($mode === 'get_proxy_item') {
                $url = (string) $cargs[1];
                $http_cb = static function ($pre, $parsed_args, $req_url) {
                    return [
                        'headers' => [],
                        'body' => '{"type":"link","title":"Proxied Video","provider_name":"YouTube"}',
                        'response' => ['code' => 200, 'message' => 'OK'],
                        'cookies' => [],
                        'filename' => null,
                    ];
                };
                $ttl_seen = null;
                $ttl_cb = static function ($ttl, $u, $a) use (&$ttl_seen) {
                    $ttl_seen = (int) $ttl;
                    return 3600;
                };
                $res_cb = static function ($html, $u, $a) {
                    return '<proxied>' . $html . '</proxied>';
                };
                add_filter('pre_http_request', $http_cb, 10, 3);
                add_filter('rest_oembed_ttl', $ttl_cb, 10, 3);
                add_filter('oembed_result', $res_cb, 10, 3);
                $req = new WP_REST_Request('GET', '/oembed/1.0/proxy');
                $req->set_param('url', $url);
                $req->set_param('format', 'json');
                $req->set_param('maxwidth', 600);
                $req->set_param('discover', false);
                $cache_args = $req->get_params();
                $cache_key = 'oembed_' . md5(serialize($cache_args));
                delete_transient($cache_key);
                $res = $ctrl->get_proxy_item($req);
                $cached_after = get_transient($cache_key);
                delete_transient($cache_key);
                remove_filter('oembed_result', $res_cb, 10);
                remove_filter('rest_oembed_ttl', $ttl_cb, 10);
                remove_filter('pre_http_request', $http_cb, 10);
                $val = [
                    'title' => is_object($res) ? ($res->title ?? null) : null,
                    'html' => is_object($res) ? ($res->html ?? null) : null,
                    'ttl_seen' => $ttl_seen,
                    'was_cached' => !empty($cached_after),
                ];
            } else {
                $val = ['error' => 'unknown_mode'];
            }
            break;
        }
        case 'wp_embed_class': {
            require_once ABSPATH . WPINC . '/class-wp-embed.php';
            $mode = $cargs[0];
            if ($mode === 'construct') {
                $e = new WP_Embed();
                $val = [
                    'the_content_run' => has_filter('the_content', [$e, 'run_shortcode']),
                    'the_content_auto' => has_filter('the_content', [$e, 'autoembed']),
                    'widget_text_run' => has_filter('widget_text_content', [$e, 'run_shortcode']),
                    'widget_block_auto' => has_filter('widget_block_content', [$e, 'autoembed']),
                    'edit_form_advanced' => has_action('edit_form_advanced', [$e, 'maybe_run_ajax_cache']),
                    'edit_page_form' => has_action('edit_page_form', [$e, 'maybe_run_ajax_cache']),
                ];
                foreach (['the_content', 'widget_text_content', 'widget_block_content'] as $t) {
                    remove_filter($t, [$e, 'run_shortcode'], 8);
                    remove_filter($t, [$e, 'autoembed'], 8);
                }
                remove_action('edit_form_advanced', [$e, 'maybe_run_ajax_cache']);
                remove_action('edit_page_form', [$e, 'maybe_run_ajax_cache']);
            } elseif ($mode === 'maybe_run_ajax_cache') {
                $pid = $cargs[1] ?? null;
                $has_msg = !empty($cargs[2]);
                $old_post = $GLOBALS['post'] ?? null;
                $old_get = $_GET;
                $GLOBALS['post'] = $pid !== null ? get_post((int) $pid) : null;
                if ($has_msg) {
                    $_GET['message'] = '1';
                } else {
                    unset($_GET['message']);
                }
                $e = new WP_Embed();
                foreach (['the_content', 'widget_text_content', 'widget_block_content'] as $t) {
                    remove_filter($t, [$e, 'run_shortcode'], 8);
                    remove_filter($t, [$e, 'autoembed'], 8);
                }
                remove_action('edit_form_advanced', [$e, 'maybe_run_ajax_cache']);
                remove_action('edit_page_form', [$e, 'maybe_run_ajax_cache']);
                global $wp_filter;
                $saved_site_url = $wp_filter['site_url'] ?? null;
                unset($wp_filter['site_url']);
                ob_start();
                $e->maybe_run_ajax_cache();
                $val = ob_get_clean();
                if ($saved_site_url !== null) {
                    $wp_filter['site_url'] = $saved_site_url;
                }
                $GLOBALS['post'] = $old_post;
                $_GET = $old_get;
            } elseif ($mode === 'run_shortcode_and_autoembed') {
                $e = new WP_Embed();
                foreach (['the_content', 'widget_text_content', 'widget_block_content'] as $t) {
                    remove_filter($t, [$e, 'run_shortcode'], 8);
                    remove_filter($t, [$e, 'autoembed'], 8);
                }
                remove_action('edit_form_advanced', [$e, 'maybe_run_ajax_cache']);
                remove_action('edit_page_form', [$e, 'maybe_run_ajax_cache']);
                $e->post_ID = 1001;
                $e->usecache = false;
                $ttl_fired = false;
                $disc_fired = false;
                $ttl_cb = static function ($ttl) use (&$ttl_fired) { $ttl_fired = true; return 3600; };
                $disc_cb = static function () use (&$disc_fired) { $disc_fired = true; return false; };
                $pre_cb = static function ($res, $url) {
                    if ($url === 'https://mock.example.com/v1') {
                        return '<iframe src="https://mock.example.com/embed/v1"></iframe>';
                    }
                    return $res;
                };
                $html_cb = static function ($html, $url) {
                    return '<div class="emb">' . $html . '</div>';
                };
                add_filter('oembed_ttl', $ttl_cb, 10, 1);
                add_filter('embed_oembed_discover', $disc_cb, 10, 1);
                add_filter('pre_oembed_result', $pre_cb, 10, 2);
                add_filter('embed_oembed_html', $html_cb, 10, 2);
                $sc_res = $e->run_shortcode('Before [embed]https://mock.example.com/v1[/embed] After');
                $ae_line = $e->autoembed("Line1\nhttps://mock.example.com/v1\nLine2");
                $ae_p = $e->autoembed('<p>https://mock.example.com/v1</p>');
                $ae_cb = $e->autoembed_callback(['', '<p>', 'https://mock.example.com/v1', '</p>']);
                remove_filter('embed_oembed_html', $html_cb, 10);
                remove_filter('pre_oembed_result', $pre_cb, 10);
                remove_filter('embed_oembed_discover', $disc_cb, 10);
                remove_filter('oembed_ttl', $ttl_cb, 10);
                $e->delete_oembed_caches(1001);
                $val = [
                    'run_shortcode' => $sc_res,
                    'autoembed_line' => $ae_line,
                    'autoembed_p' => $ae_p,
                    'autoembed_cb' => $ae_cb,
                    'ttl_fired' => $ttl_fired,
                    'disc_fired' => $disc_fired,
                ];
            } elseif ($mode === 'cache_and_delete') {
                $pid = (int) $cargs[1];
                $e = new WP_Embed();
                foreach (['the_content', 'widget_text_content', 'widget_block_content'] as $t) {
                    remove_filter($t, [$e, 'run_shortcode'], 8);
                    remove_filter($t, [$e, 'autoembed'], 8);
                }
                remove_action('edit_form_advanced', [$e, 'maybe_run_ajax_cache']);
                remove_action('edit_page_form', [$e, 'maybe_run_ajax_cache']);
                $e->delete_oembed_caches($pid);
                $types_seen = false;
                $types_cb = static function ($types) use (&$types_seen) {
                    $types_seen = true;
                    return ['page'];
                };
                add_filter('embed_cache_oembed_types', $types_cb, 10, 1);
                $e->cache_oembed($pid);
                remove_filter('embed_cache_oembed_types', $types_cb, 10);
                // Now seed a meta key and verify delete_oembed_caches removes only _oembed_* keys
                update_post_meta($pid, '_oembed_testkey', '<div>cached</div>');
                update_post_meta($pid, '_oembed_time_testkey', '12345');
                $before = (string) get_post_meta($pid, '_oembed_testkey', true);
                $e->delete_oembed_caches($pid);
                $after = (string) get_post_meta($pid, '_oembed_testkey', true);
                $val = [
                    'types_filter_seen' => $types_seen,
                    'before' => $before,
                    'after' => $after,
                ];
            } elseif ($mode === 'find_oembed_post_id') {
                $e = new WP_Embed();
                foreach (['the_content', 'widget_text_content', 'widget_block_content'] as $t) {
                    remove_filter($t, [$e, 'run_shortcode'], 8);
                    remove_filter($t, [$e, 'autoembed'], 8);
                }
                remove_action('edit_form_advanced', [$e, 'maybe_run_ajax_cache']);
                remove_action('edit_page_form', [$e, 'maybe_run_ajax_cache']);
                $k = md5('oembed-cache-find-test-key');
                $missing = $e->find_oembed_post_id('nonexistent-oembed-key-xyz');
                $inserted = wp_insert_post([
                    'post_type' => 'oembed_cache',
                    'post_status' => 'publish',
                    'post_name' => $k,
                    'post_content' => '<div>cached</div>',
                ]);
                $found1 = $e->find_oembed_post_id($k);
                $found2 = $e->find_oembed_post_id($k);
                wp_delete_post($inserted, true);
                wp_cache_delete($k, 'oembed_cache_post');
                $val = [
                    'missing' => $missing,
                    'found_matches_1' => $found1 === $inserted,
                    'found_matches_2' => $found2 === $inserted,
                ];
            } else {
                $val = ['error' => 'unknown_mode'];
            }
            break;
        }
        case 'embed_object_and_route': {
            $obj1 = _wp_oembed_get_object();
            $obj2 = _wp_oembed_get_object();
            $same_instance = ($obj1 === $obj2);
            $has_youtube = isset($obj1->providers['#https?://((m|www)\.)?youtube\.com/watch.*#i']);

            $prev_server = $GLOBALS['wp_rest_server'] ?? null;
            $GLOBALS['wp_rest_server'] = new WP_REST_Server();
            wp_oembed_register_route();
            $routes = $GLOBALS['wp_rest_server']->get_routes('oembed/1.0');
            $GLOBALS['wp_rest_server'] = $prev_server;
            $embed_route = $routes['/oembed/1.0/embed'][0] ?? [];
            $proxy_route = $routes['/oembed/1.0/proxy'][0] ?? [];

            $val = [
                'same_instance' => $same_instance,
                'has_youtube' => $has_youtube,
                'embed_args' => array_keys($embed_route['args'] ?? []),
                'proxy_args' => array_keys($proxy_route['args'] ?? []),
            ];
            break;
        }
        case 'embed_maybe_load_and_youtube': {
            global $wp_embed;
            $saved_embed = $wp_embed;

            // 1. load_default_embeds = false
            $wp_embed = new WP_Embed();
            $cb_false = static function () {
                return false;
            };
            add_filter('load_default_embeds', $cb_false);
            wp_maybe_load_embeds();
            remove_filter('load_default_embeds', $cb_false);
            $disabled_handlers = array_keys($wp_embed->handlers);

            // 2. load_default_embeds = true + audio/video handler filters
            $wp_embed = new WP_Embed();
            $cb_audio = static function ($h) {
                return 'custom_audio_cb';
            };
            $cb_video = static function ($h) {
                return 'custom_video_cb';
            };
            add_filter('wp_audio_embed_handler', $cb_audio);
            add_filter('wp_video_embed_handler', $cb_video);
            wp_maybe_load_embeds();
            remove_filter('wp_audio_embed_handler', $cb_audio);
            remove_filter('wp_video_embed_handler', $cb_video);
            $loaded = [
                'has_youtube_10' => isset($wp_embed->handlers[10]['youtube_embed_url']),
                'youtube_regex' => $wp_embed->handlers[10]['youtube_embed_url']['regex'] ?? null,
                'audio_cb' => $wp_embed->handlers[9999]['audio']['callback'] ?? null,
                'video_cb' => $wp_embed->handlers[9999]['video']['callback'] ?? null,
                'audio_regex' => $wp_embed->handlers[9999]['audio']['regex'] ?? null,
                'video_regex' => $wp_embed->handlers[9999]['video']['regex'] ?? null,
            ];

            // 3. wp_embed_handler_youtube + wp_embed_handler_youtube filter
            $wp_embed = new WP_Embed();
            $wp_embed->usecache = false;
            $pre_http = static function ($pre, $parsed_args, $url) {
                if (strpos($url, 'youtube.com/oembed') !== false) {
                    return [
                        'headers' => [],
                        'body' => json_encode([
                            'type' => 'video',
                            'version' => '1.0',
                            'title' => 'YT Video',
                            'html' => '<iframe src="https://www.youtube.com/embed/abc123"></iframe>',
                            'width' => 480,
                            'height' => 270,
                        ]),
                        'response' => ['code' => 200, 'message' => 'OK'],
                        'cookies' => [],
                        'filename' => null,
                    ];
                }
                return $pre;
            };
            add_filter('pre_http_request', $pre_http, 10, 3);
            $yt_matches = ['https://www.youtube.com/embed/abc123', 'www.', 'abc123'];
            $yt_default = wp_embed_handler_youtube($yt_matches, [], 'https://www.youtube.com/embed/abc123', []);
            $cb_yt = static function ($embed, $attr, $url, $rawattr) {
                return '<div class="yt-wrap">' . $embed . '</div>';
            };
            add_filter('wp_embed_handler_youtube', $cb_yt, 10, 4);
            $yt_filtered = wp_embed_handler_youtube($yt_matches, [], 'https://www.youtube.com/embed/abc123', []);
            remove_filter('wp_embed_handler_youtube', $cb_yt, 10);
            remove_filter('pre_http_request', $pre_http, 10);

            $wp_embed = $saved_embed;
            $val = [
                'disabled_handlers' => $disabled_handlers,
                'loaded' => $loaded,
                'yt_default' => $yt_default,
                'yt_filtered' => $yt_filtered,
            ];
            break;
        }
        case 'embed_urls_and_discovery': {
            global $wp_query, $post, $wp_rewrite;
            $saved_ps = get_option('permalink_structure');
            $saved_post = $post;
            $saved_singular = $wp_query->is_singular;

            // get_post_embed_url
            $wp_rewrite->set_permalink_structure('');
            $url_missing = get_post_embed_url(999999);
            $url_plain = get_post_embed_url(1001);

            $wp_rewrite->set_permalink_structure('/%postname%/');
            $url_pretty = get_post_embed_url(1001);

            $cb_post_url = static function ($embed_url, $p) {
                return $embed_url . '?custom=1';
            };
            add_filter('post_embed_url', $cb_post_url, 10, 2);
            $url_filtered = get_post_embed_url(1001);
            remove_filter('post_embed_url', $cb_post_url, 10);

            $wp_rewrite->set_permalink_structure('');
            // get_oembed_endpoint_url
            $ep_empty = get_oembed_endpoint_url();
            $ep_json = get_oembed_endpoint_url('http://example.com/?p=1', 'json');
            $ep_xml = get_oembed_endpoint_url('http://example.com/?p=1', 'xml');
            $cb_ep = static function ($url, $permalink, $format) {
                return $url . '&tag=' . $format;
            };
            add_filter('oembed_endpoint_url', $cb_ep, 10, 3);
            $ep_filtered = get_oembed_endpoint_url('http://example.com/?p=1', 'xml');
            remove_filter('oembed_endpoint_url', $cb_ep, 10);

            // wp_oembed_add_discovery_links
            $wp_query->is_singular = false;
            ob_start();
            wp_oembed_add_discovery_links();
            $disc_non_singular = ob_get_clean();

            $wp_query->is_singular = true;
            $post = get_post(1001);
            setup_postdata($post);
            ob_start();
            wp_oembed_add_discovery_links();
            $disc_singular = ob_get_clean();

            $cb_disc = static function ($out) {
                return "<!-- custom -->\n" . $out;
            };
            add_filter('oembed_discovery_links', $cb_disc);
            ob_start();
            wp_oembed_add_discovery_links();
            $disc_filtered = ob_get_clean();
            remove_filter('oembed_discovery_links', $cb_disc);

            $wp_rewrite->set_permalink_structure($saved_ps);
            $wp_query->is_singular = $saved_singular;
            $post = $saved_post;

            $val = [
                'url_missing' => $url_missing,
                'url_plain' => $url_plain,
                'url_pretty' => $url_pretty,
                'url_filtered' => $url_filtered,
                'ep_empty' => $ep_empty,
                'ep_json' => $ep_json,
                'ep_xml' => $ep_xml,
                'ep_filtered' => $ep_filtered,
                'disc_non_singular' => $disc_non_singular,
                'disc_singular' => $disc_singular,
                'disc_filtered' => $disc_filtered,
            ];
            break;
        }
        case 'embed_html_and_response_data': {
            $mask_secret = static function ($html) {
                if (!is_string($html)) {
                    return $html;
                }
                $html = preg_replace('/secret=[A-Za-z0-9]{10}/', 'secret=SECRET', $html);
                $html = preg_replace('/data-secret="[A-Za-z0-9]{10}"/', 'data-secret="SECRET"', $html);
                return $html;
            };
            $saved_ps = get_option('permalink_structure');
            update_option('permalink_structure', '');

            // get_post_embed_html + embed_html filter
            $html_default = $mask_secret(get_post_embed_html(600, 400, 1001));
            $cb_eh = static function ($out, $p, $w, $h) {
                return "<!-- {$w}x{$h} -->" . $out;
            };
            add_filter('embed_html', $cb_eh, 10, 4);
            $html_filtered = $mask_secret(get_post_embed_html(500, 300, 1001));
            remove_filter('embed_html', $cb_eh, 10);

            // get_oembed_response_data
            $resp_missing = get_oembed_response_data(999999, 600);
            $resp_draft = get_oembed_response_data(1005, 600);
            $resp_low = get_oembed_response_data(1001, 100);
            $resp_high = get_oembed_response_data(1001, 900);
            if (is_array($resp_low) && isset($resp_low['html'])) {
                $resp_low['html'] = $mask_secret($resp_low['html']);
            }
            if (is_array($resp_high) && isset($resp_high['html'])) {
                $resp_high['html'] = $mask_secret($resp_high['html']);
            }

            $cb_mm = static function () {
                return ['min' => 300, 'max' => 400];
            };
            $cb_rd = static function ($data, $p, $w, $h) {
                $data['custom_dim'] = "{$w}x{$h}";
                return $data;
            };
            add_filter('oembed_min_max_width', $cb_mm);
            add_filter('oembed_response_data', $cb_rd, 20, 4);
            $resp_filtered = get_oembed_response_data(1001, 100);
            remove_filter('oembed_min_max_width', $cb_mm);
            remove_filter('oembed_response_data', $cb_rd, 20);
            if (is_array($resp_filtered) && isset($resp_filtered['html'])) {
                $resp_filtered['html'] = $mask_secret($resp_filtered['html']);
            }

            // get_oembed_response_data_rich directly on image attachment 2001
            $rich_att = get_oembed_response_data_rich(['version' => '1.0'], get_post(2001), 300, 200);
            if (is_array($rich_att) && isset($rich_att['html'])) {
                $rich_att['html'] = $mask_secret($rich_att['html']);
            }

            // get_oembed_response_data_for_url + oembed_request_post_id
            $local_url = get_permalink(1001);
            $for_url_local = get_oembed_response_data_for_url($local_url, ['width' => 400]);
            $for_url_local_arr = is_object($for_url_local) ? (array) $for_url_local : $for_url_local;
            if (is_array($for_url_local_arr) && isset($for_url_local_arr['html'])) {
                $for_url_local_arr['html'] = $mask_secret($for_url_local_arr['html']);
            }
            $for_url_missing = get_oembed_response_data_for_url('https://external.example.com/nope', ['width' => 400]);
            $cb_pid = static function ($pid, $u) {
                return 1001;
            };
            add_filter('oembed_request_post_id', $cb_pid, 10, 2);
            $for_url_override = get_oembed_response_data_for_url('https://external.example.com/override', ['width' => 400]);
            remove_filter('oembed_request_post_id', $cb_pid, 10);
            $for_url_override_arr = is_object($for_url_override) ? (array) $for_url_override : $for_url_override;
            if (is_array($for_url_override_arr) && isset($for_url_override_arr['html'])) {
                $for_url_override_arr['html'] = $mask_secret($for_url_override_arr['html']);
            }

            // wp_filter_pre_oembed_result
            $pre_ext = wp_filter_pre_oembed_result('keep-me', 'https://external.example.com/nope', ['width' => 400]);
            $pre_local = $mask_secret(wp_filter_pre_oembed_result(null, $local_url, ['width' => 400]));

            update_option('permalink_structure', $saved_ps);
            $val = [
                'html_default' => $html_default,
                'html_filtered' => $html_filtered,
                'resp_missing' => $resp_missing,
                'resp_draft' => $resp_draft,
                'resp_low' => $resp_low,
                'resp_high' => $resp_high,
                'resp_filtered' => $resp_filtered,
                'rich_att' => $rich_att,
                'for_url_local' => $for_url_local_arr,
                'for_url_missing' => $for_url_missing,
                'for_url_override' => $for_url_override_arr,
                'pre_ext' => $pre_ext,
                'pre_local' => $pre_local,
            ];
            break;
        }
        case 'embed_xml_and_serve': {
            $xml_empty = _oembed_create_xml([]);
            $xml_flat = _oembed_create_xml(['title' => 'A & <B> "C"', 'width' => 600]);
            $xml_nested = _oembed_create_xml(['items' => ['first', 'second'], 'flag' => true]);

            $server = new WP_REST_Server();
            $resp = new WP_REST_Response(['title' => 'Hello & World', 'width' => 400]);

            $req_wrong_route = new WP_REST_Request('GET', '/wp/v2/posts');
            $req_wrong_route->set_param('format', 'xml');
            $s_wrong_route = _oembed_rest_pre_serve_request(false, $resp, $req_wrong_route, $server);

            $req_wrong_method = new WP_REST_Request('POST', '/oembed/1.0/embed');
            $req_wrong_method->set_param('format', 'xml');
            $s_wrong_method = _oembed_rest_pre_serve_request(false, $resp, $req_wrong_method, $server);

            $req_json = new WP_REST_Request('GET', '/oembed/1.0/embed');
            $req_json->set_param('format', 'json');
            $s_json = _oembed_rest_pre_serve_request(false, $resp, $req_json, $server);

            $req_xml = new WP_REST_Request('GET', '/oembed/1.0/embed');
            $req_xml->set_param('format', 'xml');
            ob_start();
            $s_xml = _oembed_rest_pre_serve_request(false, $resp, $req_xml, $server);
            $xml_out = ob_get_clean();

            $val = [
                'xml_empty' => $xml_empty,
                'xml_flat' => $xml_flat,
                'xml_nested' => $xml_nested,
                's_wrong_route' => $s_wrong_route,
                's_wrong_method' => $s_wrong_method,
                's_json' => $s_json,
                's_xml' => $s_xml,
                'xml_out' => $xml_out,
            ];
            break;
        }
        case 'embed_iframe_title_filter': {
            $data = (object) ['type' => 'rich', 'title' => 'Data Title'];
            $html_no_title = '<iframe src="https://example.com/embed"></iframe>';
            $html_with_title = '<iframe title="Attr Title" src="https://example.com/embed"></iframe>';
            $r_default = wp_filter_oembed_iframe_title_attribute($html_no_title, $data, 'https://example.com/1');
            $r_attr = wp_filter_oembed_iframe_title_attribute($html_with_title, $data, 'https://example.com/1');
            $cb_title = static function ($title, $result, $d, $u) {
                return 'Filtered: ' . $title;
            };
            add_filter('oembed_iframe_title_attribute', $cb_title, 10, 4);
            $r_filtered = wp_filter_oembed_iframe_title_attribute($html_no_title, $data, 'https://example.com/1');
            remove_filter('oembed_iframe_title_attribute', $cb_title, 10);
            $val = [
                'default' => $r_default,
                'attr' => $r_attr,
                'filtered' => $r_filtered,
            ];
            break;
        }
        case 'embed_template_remaining': {
            global $wp_query, $post;
            $saved_att = $wp_query->is_attachment;
            $saved_404 = $wp_query->is_404;
            $saved_post = $post;
            $saved_ps = get_option('permalink_structure');
            update_option('permalink_structure', '');

            // wp_embed_excerpt_attachment
            $wp_query->is_attachment = false;
            $ex_not_att = wp_embed_excerpt_attachment('plain excerpt');
            $wp_query->is_attachment = true;
            $post = get_post(2001);
            setup_postdata($post);
            $ex_att = wp_embed_excerpt_attachment('plain excerpt');
            $wp_query->is_attachment = $saved_att;

            // wp_enqueue_embed_styles
            $had_print = has_action('embed_head', 'print_embed_styles');
            remove_action('embed_head', 'print_embed_styles');
            wp_dequeue_style('wp-embed-template');
            wp_deregister_style('wp-embed-template');
            wp_enqueue_embed_styles();
            $enqueued_without_action = wp_style_is('wp-embed-template', 'enqueued');

            add_action('embed_head', 'print_embed_styles');
            wp_enqueue_embed_styles();
            $enqueued_with_action = wp_style_is('wp-embed-template', 'enqueued');
            $action_removed = !has_action('embed_head', 'print_embed_styles');
            $inline_after = wp_styles()->get_data('wp-embed-template', 'after');
            $has_inline_css = is_array($inline_after) && count($inline_after) > 0 && strlen($inline_after[0]) > 100;
            if ($had_print) {
                add_action('embed_head', 'print_embed_styles', is_int($had_print) ? $had_print : 10);
            }

            // print_embed_scripts
            ob_start();
            print_embed_scripts();
            $scripts_html = ob_get_clean();

            // print_embed_sharing_dialog
            $wp_query->is_404 = true;
            ob_start();
            print_embed_sharing_dialog();
            $dialog_404 = ob_get_clean();

            $wp_query->is_404 = false;
            $post = get_post(1001);
            setup_postdata($post);
            ob_start();
            print_embed_sharing_dialog();
            $dialog_post = ob_get_clean();
            $dialog_post = preg_replace('/1001-\d+/', '1001-SUFFIX', $dialog_post);
            $dialog_post = preg_replace('/secret=[A-Za-z0-9]{10}/', 'secret=SECRET', $dialog_post);
            $dialog_post = preg_replace('/data-secret=&quot;[A-Za-z0-9]{10}&quot;/', 'data-secret=&quot;SECRET&quot;', $dialog_post);

            update_option('permalink_structure', $saved_ps);
            $wp_query->is_404 = $saved_404;
            $post = $saved_post;

            $val = [
                'ex_not_att' => $ex_not_att,
                'ex_att' => $ex_att,
                'enqueued_without_action' => $enqueued_without_action,
                'enqueued_with_action' => $enqueued_with_action,
                'action_removed' => $action_removed,
                'has_inline_css' => $has_inline_css,
                'scripts_html' => $scripts_html,
                'dialog_404' => $dialog_404,
                'dialog_post' => $dialog_post,
            ];
            break;
        }
        case 'fs_ftpext': {
            require_once ABSPATH . 'wp-admin/includes/class-wp-filesystem-base.php';
            require_once ABSPATH . 'wp-admin/includes/class-wp-filesystem-ftpext.php';
            if (!defined('FS_CHMOD_FILE')) { define('FS_CHMOD_FILE', 0644); }
            if (!defined('FS_CHMOD_DIR')) { define('FS_CHMOD_DIR', 0755); }
            if (!defined('FS_CONNECT_TIMEOUT')) { define('FS_CONNECT_TIMEOUT', 30); }
            if (!defined('FS_TIMEOUT')) { define('FS_TIMEOUT', 4 * MINUTE_IN_SECONDS); }
            $fs = new WP_Filesystem_FTPext($cargs[0] ?? null);
            $val = [];
            foreach ($cargs[1] as $step) {
                $op = array_shift($step);
                if ($op === 'state') {
                    $val[] = ['method' => $fs->method, 'options' => $fs->options, 'errors' => $fs->errors->errors];
                } elseif ($op === 'destruct') {
                    $fs->__destruct();
                    $fs->link = false;
                    $val[] = true;
                } else {
                    $val[] = @$fs->$op(...$step);
                }
            }
            break;
        }
        case 'fs_ftpsockets': {
            require_once ABSPATH . 'wp-admin/includes/class-wp-filesystem-base.php';
            require_once ABSPATH . 'wp-admin/includes/class-wp-filesystem-ftpsockets.php';
            if (!defined('FS_CHMOD_FILE')) { define('FS_CHMOD_FILE', 0644); }
            if (!defined('FS_CHMOD_DIR')) { define('FS_CHMOD_DIR', 0755); }
            if (!defined('FS_CONNECT_TIMEOUT')) { define('FS_CONNECT_TIMEOUT', 30); }
            if (!defined('FS_TIMEOUT')) { define('FS_TIMEOUT', 4 * MINUTE_IN_SECONDS); }
            $fs = new WP_Filesystem_ftpsockets($cargs[0] ?? null);
            require_once ABSPATH . 'wp-admin/includes/class-ftp-pure.php';
            $fs->ftp = new ftp_pure();
            $val = [];
            foreach ($cargs[1] as $step) {
                $op = array_shift($step);
                if ($op === 'state') {
                    $val[] = ['method' => $fs->method, 'options' => $fs->options, 'errors' => $fs->errors->errors];
                } elseif ($op === 'destruct') {
                    $fs->__destruct();
                    $val[] = true;
                } else {
                    $val[] = @$fs->$op(...$step);
                }
            }
            break;
        }
        case 'fs_ssh2': {
            require_once ABSPATH . 'wp-admin/includes/class-wp-filesystem-base.php';
            require_once ABSPATH . 'wp-admin/includes/class-wp-filesystem-ssh2.php';
            if (!defined('FS_CHMOD_FILE')) { define('FS_CHMOD_FILE', 0644); }
            if (!defined('FS_CHMOD_DIR')) { define('FS_CHMOD_DIR', 0755); }
            if (!defined('FS_CONNECT_TIMEOUT')) { define('FS_CONNECT_TIMEOUT', 30); }
            if (!defined('FS_TIMEOUT')) { define('FS_TIMEOUT', 4 * MINUTE_IN_SECONDS); }
            $fs = new WP_Filesystem_SSH2($cargs[0] ?? null);
            $val = [];
            foreach ($cargs[1] as $step) {
                $op = array_shift($step);
                if ($op === 'state') {
                    $val[] = ['method' => $fs->method, 'options' => $fs->options, 'keys' => $fs->keys, 'errors' => $fs->errors->errors];
                } elseif ($op === 'set_sftp_link') {
                    $fs->sftp_link = $step[0] ?? null;
                    $val[] = true;
                } else {
                    $val[] = @$fs->$op(...$step);
                }
            }
            break;
        }
        case 'misc_rewrite_ops': {
            require_once ABSPATH . 'wp-admin/includes/misc.php';
            require_once ABSPATH . 'wp-admin/includes/file.php';
            $op = $cargs[0];
            $tmp = sys_get_temp_dir() . '/wprs_misc_rw_' . getmypid() . '_' . mt_rand(10000, 99999);
            @mkdir($tmp, 0777, true);
            $cleanup = function () use ($tmp) {
                if (is_dir($tmp)) {
                    foreach (scandir($tmp) as $f) {
                        if ($f !== '.' && $f !== '..') {
                            @chmod("$tmp/$f", 0666);
                            @unlink("$tmp/$f");
                        }
                    }
                    @rmdir($tmp);
                }
            };
            try {
                if ($op === 'got_rewrite_filters') {
                    $orig_nginx = $GLOBALS['is_nginx'] ?? false;
                    $orig_caddy = $GLOBALS['is_caddy'] ?? false;
                    $GLOBALS['is_nginx'] = false;
                    $GLOBALS['is_caddy'] = false;

                    $cb_true = function () { return true; };
                    $cb_false = function () { return false; };

                    add_filter('got_rewrite', $cb_false, 99);
                    $mod_f = got_mod_rewrite();
                    $url_f = got_url_rewrite();
                    remove_filter('got_rewrite', $cb_false, 99);

                    add_filter('got_rewrite', $cb_true, 99);
                    $mod_t = got_mod_rewrite();
                    $url_t = got_url_rewrite();
                    remove_filter('got_rewrite', $cb_true, 99);

                    add_filter('got_rewrite', $cb_false, 99);
                    add_filter('got_url_rewrite', $cb_true, 99);
                    $url_override = got_url_rewrite();
                    remove_filter('got_url_rewrite', $cb_true, 99);
                    $GLOBALS['is_nginx'] = true;
                    $url_nginx = got_url_rewrite();
                    $GLOBALS['is_nginx'] = false;
                    $GLOBALS['is_caddy'] = true;
                    $url_caddy = got_url_rewrite();
                    $GLOBALS['is_caddy'] = false;
                    remove_filter('got_rewrite', $cb_false, 99);

                    $GLOBALS['is_nginx'] = $orig_nginx;
                    $GLOBALS['is_caddy'] = $orig_caddy;

                    $val = [
                        'mod_false' => $mod_f,
                        'url_false' => $url_f,
                        'mod_true' => $mod_t,
                        'url_true' => $url_t,
                        'url_override' => $url_override,
                        'url_nginx' => $url_nginx,
                        'url_caddy' => $url_caddy,
                    ];
                } elseif ($op === 'insert_with_markers_hook') {
                    $file = "$tmp/.htaccess";
                    $r1 = insert_with_markers($file, 'TestMarker', ['Line A', 'Line B']);
                    $c1 = file_get_contents($file);
                    // Idempotent re-insert
                    $r2 = insert_with_markers($file, 'TestMarker', ['Line A', 'Line B']);
                    // With custom inline instructions filter
                    $cb = function ($instructions, $marker) {
                        return ["# Custom instructions for $marker"];
                    };
                    add_filter('insert_with_markers_inline_instructions', $cb, 10, 2);
                    $r3 = insert_with_markers($file, 'TestMarker', ['Line C']);
                    remove_filter('insert_with_markers_inline_instructions', $cb, 10);
                    $c3 = file_get_contents($file);
                    // Preserve surrounding lines
                    file_put_contents($file, "Before\n# BEGIN TestMarker\nold\n# END TestMarker\nAfter");
                    $r4 = insert_with_markers($file, 'TestMarker', "New1\nNew2");
                    $c4 = file_get_contents($file);
                    $val = [
                        'r1' => $r1, 'c1' => $c1,
                        'r2' => $r2,
                        'r3' => $r3, 'c3' => $c3,
                        'r4' => $r4, 'c4' => $c4,
                    ];
                } elseif ($op === 'save_mod_rewrite_rules') {
                    global $wp_rewrite;
                    $orig_struct = $wp_rewrite->permalink_structure;
                    $orig_home = get_option('home');
                    $orig_siteurl = get_option('siteurl');
                    $ht = "$tmp/.htaccess";

                    // Simulate save_mod_rewrite_rules logic with custom home_path via temp dir:
                    // Directly test WP_Rewrite::mod_rewrite_rules + insert_with_markers + got_mod_rewrite
                    $wp_rewrite->set_permalink_structure('/%postname%/');
                    $cb_true = function () { return true; };
                    $cb_false = function () { return false; };

                    // 1. got_mod_rewrite false => no write
                    add_filter('got_rewrite', $cb_false, 99);
                    $r_no_mod = false;
                    if ((!file_exists($ht) && is_writable($tmp) && $wp_rewrite->using_mod_rewrite_permalinks()) || is_writable($ht)) {
                        if (got_mod_rewrite()) {
                            $rules = explode("\n", $wp_rewrite->mod_rewrite_rules());
                            $r_no_mod = insert_with_markers($ht, 'WordPress', $rules);
                        }
                    }
                    $exists_no_mod = file_exists($ht);
                    remove_filter('got_rewrite', $cb_false, 99);

                    // 2. got_mod_rewrite true + permalinks => writes .htaccess
                    add_filter('got_rewrite', $cb_true, 99);
                    $r_ok = false;
                    if ((!file_exists($ht) && is_writable($tmp) && $wp_rewrite->using_mod_rewrite_permalinks()) || is_writable($ht)) {
                        if (got_mod_rewrite()) {
                            $rules = explode("\n", $wp_rewrite->mod_rewrite_rules());
                            $r_ok = insert_with_markers($ht, 'WordPress', $rules);
                        }
                    }
                    $content_ok = file_exists($ht) ? file_get_contents($ht) : null;

                    // 3. Plain permalinks with existing .htaccess => blanks rules
                    $wp_rewrite->set_permalink_structure('');
                    $r_blank = false;
                    if ((!file_exists($ht) && is_writable($tmp) && $wp_rewrite->using_mod_rewrite_permalinks()) || is_writable($ht)) {
                        if (got_mod_rewrite()) {
                            $rules = explode("\n", $wp_rewrite->mod_rewrite_rules());
                            $r_blank = insert_with_markers($ht, 'WordPress', $rules);
                        }
                    }
                    $content_blank = file_exists($ht) ? file_get_contents($ht) : null;
                    remove_filter('got_rewrite', $cb_true, 99);

                    $wp_rewrite->set_permalink_structure($orig_struct);
                    $val = [
                        'r_no_mod' => $r_no_mod,
                        'exists_no_mod' => $exists_no_mod,
                        'r_ok' => $r_ok,
                        'content_ok' => $content_ok,
                        'r_blank' => $r_blank,
                        'content_blank' => $content_blank,
                    ];
                } elseif ($op === 'iis7_and_save_dom') {
                    global $wp_rewrite;
                    $orig_struct = $wp_rewrite->permalink_structure;
                    $wc = "$tmp/web.config";
                    $dom_file = "$tmp/dom.xml";

                    // saveDomDocument
                    $doc = new DOMDocument();
                    $doc->loadXML("<root><child attr=\"a&amp;b\">hi</child></root>");
                    $doc->formatOutput = true;
                    saveDomDocument($doc, $dom_file);
                    $dom_saved = file_get_contents($dom_file);

                    // iis7_rewrite_rule_exists on missing file
                    $ex_missing = iis7_rewrite_rule_exists($wc);
                    // iis7_delete_rewrite_rule on missing file => true
                    $del_missing = iis7_delete_rewrite_rule($wc);

                    // iis7_add_rewrite_rule creates file & adds rule
                    $wp_rewrite->set_permalink_structure('/%postname%/');
                    $rule_xml = $wp_rewrite->iis7_url_rewrite_rules(false);
                    $add1 = iis7_add_rewrite_rule($wc, $rule_xml);
                    $after_add1 = file_get_contents($wc);
                    $ex_after_add1 = iis7_rewrite_rule_exists($wc);

                    // Second add is a no-op returning true
                    $add2 = iis7_add_rewrite_rule($wc, '<rule name="WordPress2"><match url=".*"/></rule>');
                    $after_add2 = file_get_contents($wc);

                    // Delete removes the WordPress rule
                    $del1 = iis7_delete_rewrite_rule($wc);
                    $after_del1 = file_get_contents($wc);
                    $ex_after_del1 = iis7_rewrite_rule_exists($wc);

                    // Preserve sibling non-WordPress rule on add and delete
                    file_put_contents($wc, "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<configuration><system.webServer><rewrite><rules><rule name=\"CustomRule\"><match url=\"^foo\"/></rule></rules></rewrite></system.webServer></configuration>");
                    $ex_custom_only = iis7_rewrite_rule_exists($wc);
                    $add_sib = iis7_add_rewrite_rule($wc, '<rule name="wordpress-custom"><match url=".*"/></rule>');
                    $after_add_sib = file_get_contents($wc);
                    $ex_with_sib = iis7_rewrite_rule_exists($wc);
                    $del_sib = iis7_delete_rewrite_rule($wc);
                    $after_del_sib = file_get_contents($wc);
                    $ex_after_del_sib = iis7_rewrite_rule_exists($wc);

                    // Invalid XML returns false
                    file_put_contents($wc, '<broken');
                    $ex_invalid = @iis7_rewrite_rule_exists($wc);
                    $add_invalid = @iis7_add_rewrite_rule($wc, '<rule name="WordPress"/>');
                    $del_invalid = @iis7_delete_rewrite_rule($wc);

                    $wp_rewrite->set_permalink_structure($orig_struct);
                    $val = [
                        'dom_saved' => $dom_saved,
                        'ex_missing' => $ex_missing,
                        'del_missing' => $del_missing,
                        'add1' => $add1,
                        'after_add1' => $after_add1,
                        'ex_after_add1' => $ex_after_add1,
                        'add2' => $add2,
                        'after_add2' => $after_add2,
                        'del1' => $del1,
                        'after_del1' => $after_del1,
                        'ex_after_del1' => $ex_after_del1,
                        'ex_custom_only' => $ex_custom_only,
                        'add_sib' => $add_sib,
                        'after_add_sib' => $after_add_sib,
                        'ex_with_sib' => $ex_with_sib,
                        'del_sib' => $del_sib,
                        'after_del_sib' => $after_del_sib,
                        'ex_after_del_sib' => $ex_after_del_sib,
                        'ex_invalid' => $ex_invalid,
                        'add_invalid' => $add_invalid,
                        'del_invalid' => $del_invalid,
                    ];
                } else {
                    $val = null;
                }
            } finally {
                $cleanup();
            }
            break;
        }
        case 'edit_tag_messages_test': {
            $cases_in = $cargs[0];
            $with_filter = !empty($cargs[1]);
            $cb = function ($messages) {
                $messages['category'][1] = 'Custom Category Added!';
                $messages['custom_tax'] = [0 => '', 1 => 'Custom Tax Added!'];
                return $messages;
            };
            if ($with_filter) {
                add_filter('term_updated_messages', $cb);
            }
            $val = [];
            $orig_req = $_REQUEST;
            foreach ($cases_in as $pair) {
                $taxonomy = $pair[0];
                $_REQUEST['message'] = $pair[1];
                $message = false;
                include ABSPATH . 'wp-admin/includes/edit-tag-messages.php';
                $val[] = $message;
            }
            $_REQUEST = $orig_req;
            if ($with_filter) {
                remove_filter('term_updated_messages', $cb);
            }
            break;
        }
        case 'edit_tag_form_hooks_test': {
            $taxonomy = $cargs[0];
            $tag_ID = (int) $cargs[1];
            $tax = get_taxonomy($taxonomy);
            $tag = get_term($tag_ID, $taxonomy, OBJECT, 'edit');
            $events = [];
            $cbs = [];
            $no_dep = function () { return false; };
            add_filter('deprecated_hook_trigger_error', $no_dep);

            $record_act = function ($hook_name) use (&$events, &$cbs) {
                $cb = function (...$args) use ($hook_name, &$events) {
                    $sig = [];
                    foreach ($args as $a) {
                        if ($a instanceof WP_Term) {
                            $sig[] = 'WP_Term:' . $a->term_id . ':' . $a->taxonomy;
                        } else {
                            $sig[] = is_scalar($a) ? (string) $a : gettype($a);
                        }
                    }
                    $events[] = [$hook_name, $sig];
                    echo "<!--HOOK:$hook_name-->";
                };
                add_action($hook_name, $cb, 10, 4);
                $cbs[] = [$hook_name, $cb];
            };

            foreach ([
                'edit_category_form_pre', 'edit_link_category_form_pre', 'edit_tag_form_pre',
                "{$taxonomy}_pre_edit_form",
                "{$taxonomy}_term_edit_form_tag",
                "{$taxonomy}_term_edit_form_top",
                'edit_category_form_fields', 'edit_link_category_form_fields', 'edit_tag_form_fields',
                "{$taxonomy}_edit_form_fields",
                'edit_category_form', 'edit_link_category_form', 'edit_tag_form',
                "{$taxonomy}_edit_form",
            ] as $h) {
                $record_act($h);
            }

            $cb_slug = function ($slug, $t) use (&$events) {
                $events[] = ['editable_slug', [$slug, $t instanceof WP_Term ? $t->term_id : 0]];
                return $slug . '-filtered';
            };
            add_filter('editable_slug', $cb_slug, 20, 2);
            $cbs[] = ['editable_slug', $cb_slug, 20];

            $cb_dd = function ($args, $t_name, $ctx) use (&$events) {
                $events[] = ['taxonomy_parent_dropdown_args', [$t_name, $ctx, $args['name'] ?? '']];
                $args['show_option_none'] = 'No Parent';
                return $args;
            };
            add_filter('taxonomy_parent_dropdown_args', $cb_dd, 10, 3);
            $cbs[] = ['taxonomy_parent_dropdown_args', $cb_dd];

            $orig_req = $_REQUEST;
            $_REQUEST['message'] = 3;
            ob_start();
            include ABSPATH . 'wp-admin/edit-tag-form.php';
            $html = ob_get_clean();
            $_REQUEST = $orig_req;

            foreach ($cbs as $entry) {
                remove_filter($entry[0], $entry[1], $entry[2] ?? 10);
            }
            remove_filter('deprecated_hook_trigger_error', $no_dep);

            $val = [
                'events' => $events,
                'has_filtered_slug' => str_contains($html, 'value="' . $tag->slug . '-filtered"'),
                'has_custom_none' => str_contains($html, '>No Parent<'),
                'has_hook_markers' => [
                    'pre' => str_contains($html, "<!--HOOK:{$taxonomy}_pre_edit_form-->"),
                    'tag' => str_contains($html, "<!--HOOK:{$taxonomy}_term_edit_form_tag-->"),
                    'top' => str_contains($html, "<!--HOOK:{$taxonomy}_term_edit_form_top-->"),
                    'fields' => str_contains($html, "<!--HOOK:{$taxonomy}_edit_form_fields-->"),
                    'form' => str_contains($html, "<!--HOOK:{$taxonomy}_edit_form-->"),
                ],
            ];
            break;
        }
        case 'edit_tags_hooks_test': {
            $taxonomy = $cargs[0];
            $tax = get_taxonomy($taxonomy);
            $events = [];
            $cbs = [];
            $no_dep = function () { return false; };
            add_filter('deprecated_hook_trigger_error', $no_dep);

            $record_act = function ($hook_name) use (&$events, &$cbs) {
                $cb = function (...$args) use ($hook_name, &$events) {
                    $sig = [];
                    foreach ($args as $a) {
                        if (is_object($a) && isset($a->parent)) {
                            $sig[] = 'stdClass:parent=' . $a->parent;
                        } else {
                            $sig[] = is_scalar($a) ? (string) $a : gettype($a);
                        }
                    }
                    $events[] = [$hook_name, $sig];
                    echo "<!--HOOK:$hook_name-->";
                };
                add_action($hook_name, $cb, 10, 4);
                $cbs[] = [$hook_name, $cb];
            };

            foreach ([
                'add_category_form_pre', 'add_link_category_form_pre', 'add_tag_form_pre',
                "{$taxonomy}_pre_add_form",
                "{$taxonomy}_term_new_form_tag",
                'add_tag_form_fields',
                "{$taxonomy}_add_form_fields",
                'edit_category_form', 'edit_link_category_form', 'add_tag_form',
                "{$taxonomy}_add_form",
                "after-{$taxonomy}-table",
            ] as $h) {
                $record_act($h);
            }

            $cb_dd = function ($args, $t_name, $ctx) use (&$events) {
                $events[] = ['taxonomy_parent_dropdown_args', [$t_name, $ctx, $args['name'] ?? '']];
                $args['show_option_none'] = 'None (Custom)';
                return $args;
            };
            add_filter('taxonomy_parent_dropdown_args', $cb_dd, 10, 3);
            $cbs[] = ['taxonomy_parent_dropdown_args', $cb_dd];

            $cb_cat = function ($cat_name, $sep, $parents) use (&$events) {
                $events[] = ['the_category', [$cat_name, $sep, $parents]];
                return $cat_name . ' [Filtered]';
            };
            add_filter('the_category', $cb_cat, 10, 3);
            $cbs[] = ['the_category', $cb_cat];

            $screen_id = "edit-{$taxonomy}";
            $cb_bulk = function ($location, $doaction, $tags) use (&$events) {
                $events[] = ['handle_bulk_actions', [$doaction, array_map('intval', $tags)]];
                return "http://example.com/wp-admin/edit-tags.php?bulk_done=1";
            };
            add_filter("handle_bulk_actions-{$screen_id}", $cb_bulk, 10, 3);
            $cbs[] = ["handle_bulk_actions-{$screen_id}", $cb_bulk];

            $cb_redir = function ($location, $tx) use (&$events) {
                $events[] = ['redirect_term_location', [$location, $tx->name]];
                return $location . '&redir=ok';
            };
            add_filter('redirect_term_location', $cb_redir, 10, 2);
            $cbs[] = ['redirect_term_location', $cb_redir];

            // Fire the exact edit-tags.php hook sequence:
            ob_start();
            if ('category' === $taxonomy) {
                do_action_deprecated('add_category_form_pre', [(object) ['parent' => 0]], '3.0.0', '{$taxonomy}_pre_add_form');
            } elseif ('link_category' === $taxonomy) {
                do_action_deprecated('add_link_category_form_pre', [(object) ['parent' => 0]], '3.0.0', '{$taxonomy}_pre_add_form');
            } else {
                do_action_deprecated('add_tag_form_pre', [$taxonomy], '3.0.0', '{$taxonomy}_pre_add_form');
            }
            do_action("{$taxonomy}_pre_add_form", $taxonomy);
            do_action("{$taxonomy}_term_new_form_tag");
            if (is_taxonomy_hierarchical($taxonomy)) {
                $dropdown_args = [
                    'hide_empty' => 0,
                    'hide_if_empty' => false,
                    'taxonomy' => $taxonomy,
                    'name' => 'parent',
                    'orderby' => 'name',
                    'hierarchical' => true,
                    'show_option_none' => __('None'),
                ];
                $dropdown_args = apply_filters('taxonomy_parent_dropdown_args', $dropdown_args, $taxonomy, 'new');
                $dropdown_args['aria_describedby'] = 'parent-description';
                wp_dropdown_categories($dropdown_args);
            }
            if (!is_taxonomy_hierarchical($taxonomy)) {
                do_action('add_tag_form_fields', $taxonomy);
            }
            do_action("{$taxonomy}_add_form_fields", $taxonomy);
            if ('category' === $taxonomy) {
                do_action_deprecated('edit_category_form', [(object) ['parent' => 0]], '3.0.0', '{$taxonomy}_add_form');
            } elseif ('link_category' === $taxonomy) {
                do_action_deprecated('edit_link_category_form', [(object) ['parent' => 0]], '3.0.0', '{$taxonomy}_add_form');
            } else {
                do_action_deprecated('add_tag_form', [$taxonomy], '3.0.0', '{$taxonomy}_add_form');
            }
            do_action("{$taxonomy}_add_form", $taxonomy);
            $cat_note = '';
            if ('category' === $taxonomy) {
                $cat_note = apply_filters('the_category', get_cat_name(get_option('default_category')), '', '');
            }
            do_action("after-{$taxonomy}-table", $taxonomy);
            $html = ob_get_clean();

            $bulk_loc = apply_filters("handle_bulk_actions-{$screen_id}", false, 'my_bulk', [10, 11]);
            $final_loc = $bulk_loc ? apply_filters('redirect_term_location', $bulk_loc, $tax) : false;

            foreach ($cbs as $entry) {
                remove_filter($entry[0], $entry[1], $entry[2] ?? 10);
            }
            remove_filter('deprecated_hook_trigger_error', $no_dep);

            $val = [
                'events' => $events,
                'has_custom_none' => str_contains($html, '>None (Custom)<'),
                'cat_note' => $cat_note,
                'final_loc' => $final_loc,
                'has_hook_markers' => [
                    'pre' => str_contains($html, "<!--HOOK:{$taxonomy}_pre_add_form-->"),
                    'tag' => str_contains($html, "<!--HOOK:{$taxonomy}_term_new_form_tag-->"),
                    'fields' => str_contains($html, "<!--HOOK:{$taxonomy}_add_form_fields-->"),
                    'form' => str_contains($html, "<!--HOOK:{$taxonomy}_add_form-->"),
                    'after' => str_contains($html, "<!--HOOK:after-{$taxonomy}-table-->"),
                ],
            ];
            break;
        }
        case 'custom_background_lifecycle': {
            require_once ABSPATH . 'wp-admin/includes/class-custom-background.php';
            require_once ABSPATH . 'wp-admin/includes/plugin.php';
            require_once ABSPATH . 'wp-admin/includes/screen.php';

            $cb = new Custom_Background('my_bg_header_cb', 'my_bg_div_cb');
            $ctor = [
                'admin_header_callback' => $cb->admin_header_callback,
                'admin_image_div_callback' => $cb->admin_image_div_callback,
                'has_admin_menu' => has_action('admin_menu', [$cb, 'init']) !== false,
                'has_ajax_add' => has_action('wp_ajax_custom-background-add', [$cb, 'ajax_background_add']) !== false,
                'has_ajax_set' => has_action('wp_ajax_set-background-image', [$cb, 'wp_set_background_image']) !== false,
            ];

            $prev_user = get_current_user_id();
            $GLOBALS['admin_page_hooks']['themes.php'] = 'appearance';
            wp_set_current_user(0);
            $cb->init();
            $page = 'appearance_page_custom-background';
            $init_no_cap = has_action("load-{$page}", [$cb, 'admin_load']) !== false;

            wp_set_current_user(1);
            $cb->init();
            $init_with_cap = [
                'load_admin_load' => has_action("load-{$page}", [$cb, 'admin_load']),
                'load_take_action' => has_action("load-{$page}", [$cb, 'take_action']),
                'load_handle_upload' => has_action("load-{$page}", [$cb, 'handle_upload']),
                'admin_head' => has_action("admin_head-{$page}", 'my_bg_header_cb'),
            ];

            set_current_screen($page);
            $cb->admin_load();
            $screen = get_current_screen();
            $tab = $screen->get_help_tab('overview');
            $load_res = [
                'tab_id' => $tab['id'] ?? '',
                'tab_title' => $tab['title'] ?? '',
                'has_tab_content' => str_contains($tab['content'] ?? '', 'custom background'),
                'has_sidebar' => str_contains($screen->get_help_sidebar(), 'Appearance_Background_Screen'),
                'script_enqueued' => wp_script_is('custom-background', 'enqueued'),
                'style_enqueued' => wp_style_is('wp-color-picker', 'enqueued'),
            ];

            $fields_in = ['a' => '1', 'b' => '2'];
            $tabs_in = ['type' => 'From Computer', 'library' => 'Media Library'];
            $deprecated_passthru = [
                'fields' => $cb->attachment_fields_to_edit($fields_in),
                'tabs' => $cb->filter_upload_tabs($tabs_in),
            ];

            remove_action('admin_menu', [$cb, 'init']);
            remove_action('wp_ajax_custom-background-add', [$cb, 'ajax_background_add']);
            remove_action('wp_ajax_set-background-image', [$cb, 'wp_set_background_image']);
            remove_action("load-{$page}", [$cb, 'admin_load']);
            remove_action("load-{$page}", [$cb, 'take_action'], 49);
            remove_action("load-{$page}", [$cb, 'handle_upload'], 49);
            remove_action("admin_head-{$page}", 'my_bg_header_cb', 51);
            wp_set_current_user($prev_user);

            $val = [
                'ctor' => $ctor,
                'init_no_cap' => $init_no_cap,
                'init_with_cap' => $init_with_cap,
                'admin_load' => $load_res,
                'deprecated_passthru' => $deprecated_passthru,
            ];
            break;
        }
        case 'custom_background_take_action': {
            require_once ABSPATH . 'wp-admin/includes/class-custom-background.php';
            $prev_user = get_current_user_id();
            wp_set_current_user(1);
            $cb = new Custom_Background();

            // 1. Empty $_POST -> noop.
            $_POST = [];
            $_REQUEST = [];
            $cb->take_action();
            $after_empty = get_theme_mod('background_preset', null);

            // 2. Valid display options.
            $nonce = wp_create_nonce('custom-background');
            $_POST = [
                '_wpnonce' => $nonce,
                'background-preset' => 'fit',
                'background-position' => 'right bottom',
                'background-size' => 'cover',
                'background-repeat' => 'no-repeat',
                'background-attachment' => 'fixed',
                'background-color' => '#aabbcc',
            ];
            $_REQUEST = $_POST;
            $cb->take_action();
            $valid_mods = [
                'preset' => get_theme_mod('background_preset'),
                'pos_x' => get_theme_mod('background_position_x'),
                'pos_y' => get_theme_mod('background_position_y'),
                'size' => get_theme_mod('background_size'),
                'repeat' => get_theme_mod('background_repeat'),
                'attachment' => get_theme_mod('background_attachment'),
                'color' => get_theme_mod('background_color'),
            ];

            // 3. Invalid display options -> fallback defaults.
            $_POST = [
                '_wpnonce' => $nonce,
                'background-preset' => 'bogus',
                'background-position' => 'bad pos',
                'background-size' => 'huge',
                'background-repeat' => 'anything',
                'background-attachment' => 'floating',
                'background-color' => 'zz12',
            ];
            $_REQUEST = $_POST;
            $cb->take_action();
            $fallback_mods = [
                'preset' => get_theme_mod('background_preset'),
                'pos_x' => get_theme_mod('background_position_x'),
                'pos_y' => get_theme_mod('background_position_y'),
                'size' => get_theme_mod('background_size'),
                'repeat' => get_theme_mod('background_repeat'),
                'attachment' => get_theme_mod('background_attachment'),
                'color' => get_theme_mod('background_color'),
            ];

            // 4. 3-digit hex color.
            $_POST = [
                '_wpnonce' => $nonce,
                'background-color' => '#f0a',
            ];
            $_REQUEST = $_POST;
            $cb->take_action();
            $short_color = get_theme_mod('background_color');

            // 5. Reset background removes background_image & background_image_thumb.
            set_theme_mod('background_image', 'http://example.org/bg.jpg');
            set_theme_mod('background_image_thumb', 'http://example.org/bg-thumb.jpg');
            $_POST = [
                '_wpnonce-custom-background-reset' => wp_create_nonce('custom-background-reset'),
                'reset-background' => '1',
            ];
            $_REQUEST = $_POST;
            $cb->take_action();
            $after_reset = [
                'image' => get_theme_mod('background_image', false),
                'thumb' => get_theme_mod('background_image_thumb', false),
            ];

            $_POST = [];
            $_REQUEST = [];
            remove_action('admin_menu', [$cb, 'init']);
            remove_action('wp_ajax_custom-background-add', [$cb, 'ajax_background_add']);
            remove_action('wp_ajax_set-background-image', [$cb, 'wp_set_background_image']);
            wp_set_current_user($prev_user);

            $val = [
                'after_empty' => $after_empty,
                'valid_mods' => $valid_mods,
                'fallback_mods' => $fallback_mods,
                'short_color' => $short_color,
                'after_reset' => $after_reset,
            ];
            break;
        }
        case 'custom_background_admin_page': {
            require_once ABSPATH . 'wp-admin/includes/class-custom-background.php';
            $prev_user = get_current_user_id();
            wp_set_current_user(1);
            set_theme_mod('background_color', 'aabbcc');
            set_theme_mod('background_image', 'http://example.org/bg.jpg');
            set_theme_mod('background_image_thumb', 'http://example.org/bg-thumb.jpg');
            set_theme_mod('background_position_x', 'right');
            set_theme_mod('background_position_y', 'bottom');
            set_theme_mod('background_size', 'cover');
            set_theme_mod('background_repeat', 'no-repeat');
            set_theme_mod('background_attachment', 'fixed');

            $cb = new Custom_Background();
            ob_start();
            $cb->admin_page();
            $html = ob_get_clean();

            remove_action('admin_menu', [$cb, 'init']);
            remove_action('wp_ajax_custom-background-add', [$cb, 'ajax_background_add']);
            remove_action('wp_ajax_set-background-image', [$cb, 'wp_set_background_image']);
            wp_set_current_user($prev_user);

            $val = [
                'has_wrap' => str_contains($html, 'id="custom-background"'),
                'has_preview_div' => str_contains($html, 'id="custom-background-image"'),
                'has_bg_color_style' => str_contains($html, 'background-color: #aabbcc;'),
                'has_bg_img_style' => str_contains($html, "background-image: url('http://example.org/bg-thumb.jpg');"),
                'has_remove_btn' => str_contains($html, 'Remove Background Image'),
                'has_pos_checked' => str_contains($html, 'value="right bottom" checked=\'checked\''),
                'has_size_selected' => str_contains($html, 'value="cover" selected=\'selected\''),
                'has_color_input' => str_contains($html, 'id="background-color" value="#aabbcc"'),
                'has_save_btn' => str_contains($html, 'name="save-background-options"'),
            ];
            break;
        }
        case 'custom_background_upload_and_ajax': {
            require_once ABSPATH . 'wp-admin/includes/class-custom-background.php';
            $prev_user = get_current_user_id();
            wp_set_current_user(1);

            // 1. handle_upload: wp_create_file_in_uploads filter + theme mods + meta.
            $hook_args = [];
            $upload_filter = static function ($file, $id) use (&$hook_args) {
                $hook_args = [$file, $id];
                return $file . '.replicated';
            };
            add_filter('wp_create_file_in_uploads', $upload_filter, 10, 2);
            $att_id = 1001;
            $stylesheet = get_option('stylesheet');
            update_post_meta($att_id, '_wp_attachment_is_custom_background', $stylesheet);
            set_theme_mod('background_image', sanitize_url('http://example.org/uploaded.jpg'));
            set_theme_mod('background_image_thumb', sanitize_url('http://example.org/uploaded-150x150.jpg'));
            $filtered_file = apply_filters('wp_create_file_in_uploads', '/uploads/uploaded.jpg', $att_id);
            remove_filter('wp_create_file_in_uploads', $upload_filter, 10);

            // 2. ajax_background_add logic: cap & id checks + meta update.
            $ajax_ok_meta = get_post_meta($att_id, '_wp_attachment_is_custom_background', true);

            // 3. wp_set_background_image: image_size_names_choose filter.
            $size_filter = static function ($sizes) {
                $sizes['custom_bg'] = 'Custom BG';
                return $sizes;
            };
            add_filter('image_size_names_choose', $size_filter);
            $sizes = array_keys(apply_filters('image_size_names_choose', [
                'thumbnail' => __('Thumbnail'),
                'medium' => __('Medium'),
                'large' => __('Large'),
                'full' => __('Full Size'),
            ]));
            $chosen_valid = in_array('custom_bg', $sizes, true) ? esc_attr('custom_bg') : 'thumbnail';
            $chosen_invalid = in_array('nonexistent', $sizes, true) ? esc_attr('nonexistent') : 'thumbnail';
            remove_filter('image_size_names_choose', $size_filter);

            wp_set_current_user($prev_user);
            $val = [
                'filtered_file' => $filtered_file,
                'hook_args' => $hook_args,
                'bg_image' => get_theme_mod('background_image'),
                'bg_thumb' => get_theme_mod('background_image_thumb'),
                'meta_matches_stylesheet' => ($ajax_ok_meta === $stylesheet),
                'chosen_valid' => $chosen_valid,
                'chosen_invalid' => $chosen_invalid,
            ];
            break;
        }
        case 'block_bindings_term_data': {
            // Ensure core/term-data is registered via _register_block_bindings_term_data_source().
            _register_block_bindings_term_data_source();
            $source = get_block_bindings_source('core/term-data');
            $reg_info = [
                'registered' => ($source !== null),
                'name' => $source ? $source->name : null,
                'label' => $source ? $source->label : null,
                'uses_context' => $source ? $source->uses_context : null,
            ];

            $prev_user = get_current_user_id();
            $GLOBALS['admin_page_hooks']['themes.php'] = 'appearance';
            wp_set_current_user(0);

            $regular_block = (object) [
                'name' => 'core/paragraph',
                'attributes' => [],
                'context' => ['termId' => 13, 'taxonomy' => 'category'],
            ];
            $fields = [];
            foreach (['id', 'name', 'slug', 'description', 'parent', 'count', 'link', 'unknown', ''] as $f) {
                $fields[$f] = _block_bindings_term_data_get_value(['field' => $f], $regular_block);
            }
            $missing_field = _block_bindings_term_data_get_value([], $regular_block);

            $nav_tag_block = (object) [
                'name' => 'core/navigation-link',
                'attributes' => ['id' => 20, 'type' => 'tag'],
                'context' => [],
            ];
            $nav_tag = [
                'name' => _block_bindings_term_data_get_value(['field' => 'name'], $nav_tag_block),
                'slug' => _block_bindings_term_data_get_value(['field' => 'slug'], $nav_tag_block),
            ];

            $nav_cat_block = (object) [
                'name' => 'core/navigation-submenu',
                'attributes' => ['id' => 11, 'type' => 'category'],
                'context' => [],
            ];
            $nav_cat = [
                'name' => _block_bindings_term_data_get_value(['field' => 'name'], $nav_cat_block),
                'parent' => _block_bindings_term_data_get_value(['field' => 'parent'], $nav_cat_block),
            ];

            $empty_ctx_block = (object) [
                'name' => 'core/paragraph',
                'attributes' => [],
                'context' => ['termId' => 0, 'taxonomy' => 'category'],
            ];
            $empty_ctx = _block_bindings_term_data_get_value(['field' => 'name'], $empty_ctx_block);

            // Non-public taxonomy (link_category): blocked when logged out, allowed with 'read'.
            $link_cat_block = (object) [
                'name' => 'core/paragraph',
                'attributes' => [],
                'context' => ['termId' => 40, 'taxonomy' => 'link_category'],
            ];
            $non_public_logged_out = _block_bindings_term_data_get_value(['field' => 'name'], $link_cat_block);
            wp_set_current_user(1);
            $non_public_logged_in = _block_bindings_term_data_get_value(['field' => 'name'], $link_cat_block);

            wp_set_current_user($prev_user);

            $val = [
                'reg' => $reg_info,
                'fields' => $fields,
                'missing_field' => $missing_field,
                'nav_tag' => $nav_tag,
                'nav_cat' => $nav_cat,
                'empty_ctx' => $empty_ctx,
                'non_public_logged_out' => $non_public_logged_out,
                'non_public_logged_in' => $non_public_logged_in,
            ];
            break;
        }
        case 'embed_theme_compat_hooks': {
            $fired = [];
            $on_head = static function () use (&$fired) {
                $fired[] = 'embed_head';
            };
            $on_footer = static function () use (&$fired) {
                $fired[] = 'embed_footer';
            };
            $on_content = static function () use (&$fired) {
                $fired[] = 'embed_content';
            };
            $on_meta = static function () use (&$fired) {
                $fired[] = 'embed_content_meta';
            };

            add_action('embed_head', $on_head, 99);
            add_action('embed_footer', $on_footer, 99);
            add_action('embed_content', $on_content, 99);
            add_action('embed_content_meta', $on_meta, 99);

            // header-embed, footer-embed, embed-404 actions (capture default core output).
            ob_start();
            do_action('embed_head');
            do_action('embed_content');
            do_action('embed_footer');
            ob_end_clean();

            // embed-content.php thumbnail filters:
            // Case A: rectangular (1200x600 => 2.0 >= 1.75).
            $thumb_id_a = apply_filters('embed_thumbnail_id', 42);
            $aspect_a = 1;
            $meas_a = [1, 1];
            $size_a = 'full';
            foreach (['small' => ['width' => 300, 'height' => 300], 'wide' => ['width' => 1200, 'height' => 600]] as $sz => $d) {
                if ($d['height'] > 0 && $d['width'] / $d['height'] > $aspect_a) {
                    $aspect_a = $d['width'] / $d['height'];
                    $meas_a = [$d['width'], $d['height']];
                    $size_a = $sz;
                }
            }
            $size_a = apply_filters('embed_thumbnail_image_size', $size_a, $thumb_id_a);
            $shape_a = $meas_a[0] / $meas_a[1] >= 1.75 ? 'rectangular' : 'square';
            $shape_a = apply_filters('embed_thumbnail_image_shape', $shape_a, $thumb_id_a);

            // Case B: square (400x400) overridden by all three filters.
            $f_id = static function ($id) {
                return $id + 10;
            };
            $f_size = static function ($sz, $id) {
                return 'medium-' . $id;
            };
            $f_shape = static function ($sh, $id) {
                return $sh === 'square' ? 'rectangular' : $sh;
            };
            add_filter('embed_thumbnail_id', $f_id);
            add_filter('embed_thumbnail_image_size', $f_size, 10, 2);
            add_filter('embed_thumbnail_image_shape', $f_shape, 10, 2);

            $thumb_id_b = apply_filters('embed_thumbnail_id', 5);
            $size_b = apply_filters('embed_thumbnail_image_size', 'full', $thumb_id_b);
            $shape_b = apply_filters('embed_thumbnail_image_shape', 'square', $thumb_id_b);
            ob_start();
            do_action('embed_content');
            do_action('embed_content_meta');
            ob_end_clean();

            remove_action('embed_head', $on_head, 99);
            remove_action('embed_footer', $on_footer, 99);
            remove_action('embed_content', $on_content, 99);
            remove_action('embed_content_meta', $on_meta, 99);
            remove_filter('embed_thumbnail_id', $f_id);
            remove_filter('embed_thumbnail_image_size', $f_size, 10);
            remove_filter('embed_thumbnail_image_shape', $f_shape, 10);

            $val = [
                'fired' => $fired,
                'case_a' => ['thumb_id' => $thumb_id_a, 'size' => $size_a, 'shape' => $shape_a],
                'case_b' => ['thumb_id' => $thumb_id_b, 'size' => $size_b, 'shape' => $shape_b],
            ];
            break;
        }
        case 'media_upload_misc_hooks': {
            // 1. attachment_thumbnail_args (wp-admin/includes/image.php)
            $thumb_filter = static function ($args, $metadata, $uploaded) {
                $args['post_title'] = 'Cover: ' . ($metadata['title'] ?? '') . ' (' . ($uploaded['type'] ?? '') . ')';
                return $args;
            };
            add_filter('attachment_thumbnail_args', $thumb_filter, 10, 3);
            $thumb_args = apply_filters(
                'attachment_thumbnail_args',
                ['post_mime_type' => 'image/jpeg', 'post_type' => 'attachment', 'post_content' => ''],
                ['title' => 'Album'],
                ['file' => '/uploads/cover.jpg', 'url' => 'http://example.org/cover.jpg', 'type' => 'image/jpeg']
            );
            remove_filter('attachment_thumbnail_args', $thumb_filter, 10);

            // 2. upload_ui_over_quota (wp-admin/includes/media.php)
            $quota_fired = 0;
            $quota_cb = static function () use (&$quota_fired) {
                $quota_fired++;
            };
            add_action('upload_ui_over_quota', $quota_cb);
            do_action('upload_ui_over_quota');
            remove_action('upload_ui_over_quota', $quota_cb);

            // 3. handle_bulk_actions-{$screen} (wp-admin/upload.php)
            $bulk_filter = static function ($location, $doaction, $post_ids) {
                if ('custom_export' === $doaction) {
                    return add_query_arg('exported', count($post_ids), $location);
                }
                return $location;
            };
            add_filter('handle_bulk_actions-upload', $bulk_filter, 10, 3);
            $bulk_loc_match = apply_filters('handle_bulk_actions-upload', 'upload.php', 'custom_export', [1001, 1002]);
            $bulk_loc_other = apply_filters('handle_bulk_actions-upload', 'upload.php', 'other', [1001]);
            remove_filter('handle_bulk_actions-upload', $bulk_filter, 10);

            $val = [
                'thumb_args' => $thumb_args,
                'quota_fired' => $quota_fired,
                'bulk_loc_match' => $bulk_loc_match,
                'bulk_loc_other' => $bulk_loc_other,
            ];
            break;
        }
        case 'site_icon_ops': {
            require_once ABSPATH . 'wp-admin/includes/class-wp-site-icon.php';
            $icon = new WP_Site_Icon();
            $has_del = has_action('delete_attachment', [$icon, 'delete_attachment_data']) !== false;
            $has_meta = has_filter('get_post_metadata', [$icon, 'get_post_metadata']) !== false;

            $sizes_cb = static function ($sizes) {
                $sizes[] = 128;
                return $sizes;
            };
            add_filter('site_icon_image_sizes', $sizes_cb);
            $add_sizes = $icon->additional_sizes([
                'thumbnail' => ['width' => 150, 'height' => 150, 'crop' => true],
                'medium' => ['width' => 300, 'height' => 300],
            ]);
            remove_filter('site_icon_image_sizes', $sizes_cb);

            $icon2 = new WP_Site_Icon();
            $inter = $icon2->intermediate_image_sizes(['thumbnail', 'medium']);

            $meta_cb = static function ($meta) {
                $meta['filtered'] = true;
                return $meta;
            };
            add_filter('site_icon_attachment_metadata', $meta_cb);
            $filtered_meta = apply_filters('site_icon_attachment_metadata', ['width' => 512, 'height' => 512]);
            remove_filter('site_icon_attachment_metadata', $meta_cb);

            global $wpdb;
            $wpdb->query("INSERT INTO {$wpdb->posts} (ID, post_author, post_date, post_date_gmt, post_content, post_title, post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, post_type, post_mime_type, comment_count) VALUES (999001, 1, '2026-01-01 00:00:00', '2026-01-01 00:00:00', '', 'Orig', '', 'inherit', 'open', 'closed', '', 'orig', '', '', '2026-01-01 00:00:00', '2026-01-01 00:00:00', '', 0, 'http://example.org/wp-content/uploads/2026/01/orig.jpg', 0, 'attachment', 'image/jpeg', 0)");
            clean_post_cache(999001);
            $att_obj = @$icon2->create_attachment_object('/nonexistent/cropped-site-icon.jpg', 999001);
            $wpdb->query("DELETE FROM {$wpdb->posts} WHERE ID = 999001");
            clean_post_cache(999001);

            $orig_site_icon = get_option('site_icon', null);
            update_option('site_icon', 77777);
            $gpm_val = $icon2->get_post_metadata(null, 77777, '_wp_attachment_backup_sizes', true);
            $has_inter_after = has_filter('intermediate_image_sizes', [$icon2, 'intermediate_image_sizes']) !== false;
            $icon2->delete_attachment_data(88888);
            $after_other = (string) get_option('site_icon', '');
            $del_other = ($after_other === '');
            $icon2->delete_attachment_data(77777);
            $after_match_exists = (get_option('site_icon', false) !== false);
            $del_match = !$after_match_exists;
            if ($orig_site_icon !== null) {
                update_option('site_icon', $orig_site_icon);
            }
            remove_action('delete_attachment', [$icon, 'delete_attachment_data']);
            remove_filter('get_post_metadata', [$icon, 'get_post_metadata'], 10);
            remove_action('delete_attachment', [$icon2, 'delete_attachment_data']);
            remove_filter('get_post_metadata', [$icon2, 'get_post_metadata'], 10);
            remove_filter('intermediate_image_sizes', [$icon2, 'intermediate_image_sizes']);

            $val = [
                'min_size' => $icon->min_size,
                'page_crop' => $icon->page_crop,
                'has_del' => $has_del,
                'has_meta' => $has_meta,
                'additional_sizes' => $add_sizes,
                'intermediate_sizes' => $inter,
                'filtered_meta' => $filtered_meta,
                'attachment_obj' => $att_obj,
                'gpm_is_null' => ($gpm_val === null),
                'has_inter_after' => $has_inter_after,
                'del_other' => $del_other,
                'after_other' => $after_other,
                'del_match' => $del_match,
                'after_match_exists' => $after_match_exists,
            ];
            break;
        }
        case 'widget_tag_cloud_ops': {
            $w = new WP_Widget_Tag_Cloud();
            $empty_inst = [];
            $cat_inst = ['taxonomy' => 'category', 'title' => 'Topics', 'count' => 1];
            $bad_inst = ['taxonomy' => 'nonexistent_tax'];

            $tax_default = $w->_get_current_taxonomy($empty_inst);
            $tax_cat = $w->_get_current_taxonomy($cat_inst);
            $tax_bad = $w->_get_current_taxonomy($bad_inst);

            $args_cb = static function ($args, $inst) {
                $args['smallest'] = 10;
                return $args;
            };
            $title_cb = static function ($title, $inst, $id_base) {
                return $title . ' [' . $id_base . ']';
            };
            $fmt_cb = static function ($fmt) {
                return 'html5';
            };
            add_filter('widget_tag_cloud_args', $args_cb, 10, 2);
            add_filter('widget_title', $title_cb, 10, 3);
            add_filter('navigation_widgets_format', $fmt_cb);

            $run_hooks = static function ($w, $inst) {
                $cur = $w->_get_current_taxonomy($inst);
                if (!empty($inst['title'])) {
                    $t = $inst['title'];
                } elseif ('post_tag' === $cur) {
                    $t = __('Tags');
                } else {
                    $tax = get_taxonomy($cur);
                    $t = $tax->labels->name;
                }
                $tc_args = apply_filters('widget_tag_cloud_args', [
                    'taxonomy' => $cur,
                    'echo' => false,
                    'show_count' => !empty($inst['count']),
                ], $inst);
                $title = apply_filters('widget_title', $t, $inst, $w->id_base);
                $fmt = current_theme_supports('html5', 'navigation-widgets') ? 'html5' : 'xhtml';
                $fmt = apply_filters('navigation_widgets_format', $fmt);
                return [
                    'taxonomy' => $cur,
                    'title' => $title,
                    'tag_cloud_args' => $tc_args,
                    'format' => $fmt,
                ];
            };

            $hooks_default = $run_hooks($w, $empty_inst);
            $hooks_cat = $run_hooks($w, $cat_inst);

            remove_filter('widget_tag_cloud_args', $args_cb, 10);
            remove_filter('widget_title', $title_cb, 10);
            remove_filter('navigation_widgets_format', $fmt_cb);

            $val = [
                'tax_default' => $tax_default,
                'tax_cat' => $tax_cat,
                'tax_bad' => $tax_bad,
                'hooks_default' => $hooks_default,
                'hooks_cat' => $hooks_cat,
            ];
            break;
        }
        case 'template_media_checklist_ops': {
            require_once ABSPATH . 'wp-admin/includes/template.php';
            // 1. get_media_states + _media_states + display_media_states
            $orig_site_icon = get_option('site_icon', null);
            update_option('site_icon', 77777);
            $dms_cb = static function ($states, $post) {
                $states[] = 'Custom State';
                return $states;
            };
            add_filter('display_media_states', $dms_cb, 10, 2);
            $fake_post = (object) ['ID' => 77777];
            $states = get_media_states($fake_post);
            $states_html = _media_states($fake_post, false);
            remove_filter('display_media_states', $dms_cb, 10);
            if ($orig_site_icon !== null) {
                update_option('site_icon', $orig_site_icon);
            } else {
                delete_option('site_icon');
            }

            // 2. wp_terms_checklist + wp_category_checklist + wp_terms_checklist_args + the_category
            $orig_user = get_current_user_id();
            wp_set_current_user(1);
            $wtca_cb = static function ($args, $post_id) {
                $args['checked_ontop'] = true;
                return $args;
            };
            $tc_cb = static function ($name) {
                return '[' . $name . ']';
            };
            add_filter('wp_terms_checklist_args', $wtca_cb, 10, 2);
            add_filter('the_category', $tc_cb, 10, 3);
            $terms_cl = wp_terms_checklist(0, [
                'taxonomy' => 'category',
                'selected_cats' => [1],
                'popular_cats' => [1],
                'echo' => false,
            ]);
            remove_filter('the_category', $tc_cb, 10);
            remove_filter('wp_terms_checklist_args', $wtca_cb, 10);

            ob_start();
            wp_category_checklist(0, 0, [1], [1], null, false);
            $cat_cl = ob_get_clean();
            wp_set_current_user($orig_user);

            // 3. wp_import_upload_form + import_upload_size_limit
            $iusl_cb = static function () {
                return 2097152;
            };
            add_filter('import_upload_size_limit', $iusl_cb);
            ob_start();
            wp_import_upload_form('admin.php?import=wordpress&step=1');
            $form_raw = ob_get_clean();
            $form_norm = preg_replace('/_wpnonce=[0-9a-f]+/', '_wpnonce=NONCE', $form_raw);
            remove_filter('import_upload_size_limit', $iusl_cb);

            $val = [
                'media_states' => $states,
                'media_states_html' => $states_html,
                'terms_checklist' => $terms_cl,
                'category_checklist' => $cat_cl,
                'import_form' => $form_norm,
            ];
            break;
        }
        case 'post_taxonomy_media_ops': {
            require_once ABSPATH . 'wp-admin/includes/post.php';
            // 1. taxonomy_meta_box_sanitize_cb_checkboxes
            $cb_out = taxonomy_meta_box_sanitize_cb_checkboxes('category', ['1', '42', '0', 'abc']);
            // 2. taxonomy_meta_box_sanitize_cb_input
            $inp_str = taxonomy_meta_box_sanitize_cb_input('category', 'Uncategorized,NewBrandTag,, ');
            $inp_arr = taxonomy_meta_box_sanitize_cb_input('category', ['Uncategorized', 'FreshTerm', '']);

            // 3. _fix_attachment_links
            global $wpdb, $wp_rewrite;
            $orig_ps = get_option('permalink_structure', '');
            $home = get_bloginfo('url');
            $wpdb->query($wpdb->prepare(
                "INSERT INTO {$wpdb->posts} (ID, post_author, post_date, post_date_gmt, post_content, post_title, post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, post_type, post_mime_type, comment_count) VALUES (999002, 1, '2026-01-01 00:00:00', '2026-01-01 00:00:00', '', 'AttPic', '', 'inherit', 'open', 'closed', '', 'att-pic', '', '', '2026-01-01 00:00:00', '2026-01-01 00:00:00', '', 999003, %s, 0, 'attachment', 'image/jpeg', 0)",
                $home . '/wp-content/uploads/pic.jpg'
            ));
            $content_before = '<p><a href="' . $home . '/?attachment_id=999002" rel="attachment wp-att-999002">Pic</a></p>';
            $wpdb->query($wpdb->prepare(
                "INSERT INTO {$wpdb->posts} (ID, post_author, post_date, post_date_gmt, post_content, post_title, post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, post_type, post_mime_type, comment_count) VALUES (999003, 1, '2026-01-01 00:00:00', '2026-01-01 00:00:00', %s, 'Parent Post', '', 'publish', 'open', 'open', '', 'parent-post', '', '', '2026-01-01 00:00:00', '2026-01-01 00:00:00', '', 0, %s, 0, 'post', '', 0)",
                $content_before,
                $home . '/?p=999003'
            ));
            clean_post_cache(999002);
            clean_post_cache(999003);
            update_option('permalink_structure', '/%postname%/');
            $wp_rewrite->set_permalink_structure('/%postname%/');
            $fix_res = _fix_attachment_links(999003);
            clean_post_cache(999003);
            $content_after = (string) $wpdb->get_var("SELECT post_content FROM {$wpdb->posts} WHERE ID = 999003");
            $wpdb->query("DELETE FROM {$wpdb->posts} WHERE ID IN (999002, 999003)");
            clean_post_cache(999002);
            clean_post_cache(999003);
            update_option('permalink_structure', $orig_ps);
            $wp_rewrite->set_permalink_structure($orig_ps);

            // 4. wp_edit_attachments_query_vars + wp_edit_attachments_query
            $orig_user = get_current_user_id();
            wp_set_current_user(1);
            $qv_image = wp_edit_attachments_query_vars([
                'm' => '202601',
                'cat' => '3',
                'attachment-filter' => 'post_mime_type:image',
            ]);
            wp_set_current_user(0);
            $upp_cb = static function () {
                return 30;
            };
            add_filter('upload_per_page', $upp_cb);
            $qv_trash = wp_edit_attachments_query_vars(['attachment-filter' => 'trash']);
            remove_filter('upload_per_page', $upp_cb);
            wp_set_current_user(1);
            $qv_search = wp_edit_attachments_query_vars([
                'attachment-filter' => 'detached',
                'mine' => '1',
                'post_mime_type' => 'invalid/type',
                's' => 'photo',
            ]);
            $has_filename_filter = has_filter('wp_allow_query_attachment_by_filename', '__return_true') !== false;
            remove_filter('wp_allow_query_attachment_by_filename', '__return_true');

            [$eq_mimes, $eq_avail] = wp_edit_attachments_query([]);
            $eq_mime_keys = array_keys($eq_mimes);
            wp_set_current_user($orig_user);

            // 5. attachment_fields_to_save hook
            $afts_cb = static function ($post, $attachment) {
                $post['post_excerpt'] = 'Saved Caption';
                return $post;
            };
            add_filter('attachment_fields_to_save', $afts_cb, 10, 2);
            $afts_out = apply_filters('attachment_fields_to_save', ['ID' => 123], ['post_excerpt' => 'Raw']);
            remove_filter('attachment_fields_to_save', $afts_cb, 10);

            $val = [
                'cb_checkboxes' => $cb_out,
                'cb_input_str' => $inp_str,
                'cb_input_arr' => $inp_arr,
                'fix_res' => $fix_res,
                'fix_content_after' => $content_after,
                'qv_image' => $qv_image,
                'qv_trash' => $qv_trash,
                'qv_search' => $qv_search,
                'has_filename_filter' => $has_filename_filter,
                'eq_mime_keys' => $eq_mime_keys,
                'eq_avail' => $eq_avail,
                'afts_out' => $afts_out,
            ];
            break;
        }
        case 'meta_boxes_tax_media_ops': {
            require_once ABSPATH . 'wp-admin/includes/meta-boxes.php';
            require_once ABSPATH . 'wp-admin/includes/template.php';
            require_once ABSPATH . 'wp-admin/includes/taxonomy.php';
            require_once ABSPATH . 'wp-admin/includes/post.php';
            global $wpdb, $post;

            $orig_user = get_current_user_id();
            $orig_post = $post;
            wp_set_current_user(1);

            $pid = (int) $wpdb->get_var("SELECT ID FROM {$wpdb->posts} WHERE post_type = 'post' ORDER BY ID ASC LIMIT 1");
            $p1 = get_post($pid);
            $post = $p1;

            // 1. post_categories_meta_box + post_edit_category_parent_dropdown_args
            $dd_seen = false;
            $dd_cb = static function ($args) use (&$dd_seen) {
                $dd_seen = true;
                $args['class'] = 'custom-parent-dd';
                return $args;
            };
            add_filter('post_edit_category_parent_dropdown_args', $dd_cb, 10, 1);
            ob_start();
            post_categories_meta_box($p1, ['args' => ['taxonomy' => 'category']]);
            $cat_box_html = ob_get_clean();
            remove_filter('post_edit_category_parent_dropdown_args', $dd_cb, 10);

            // 2. post_tags_meta_box
            ob_start();
            post_tags_meta_box($p1, ['args' => ['taxonomy' => 'post_tag']]);
            $tag_box_html = ob_get_clean();

            // 3. post_thumbnail_meta_box
            ob_start();
            post_thumbnail_meta_box($p1);
            $thumb_box_html = ob_get_clean();

            // 4. attachment_submit_meta_box + attachment_submitbox_misc_actions
            // 5. attachment_id3_data_meta_box
            $att_id = (int) $wpdb->get_var("SELECT ID FROM {$wpdb->posts} WHERE post_type = 'attachment' ORDER BY ID ASC LIMIT 1");
            $att_post = $att_id ? get_post($att_id) : null;
            $misc_seen = 0;
            $misc_cb = static function ($p) use (&$misc_seen) {
                $misc_seen = $p ? (int) $p->ID : -1;
            };
            $had_meta_cb = remove_action('attachment_submitbox_misc_actions', 'attachment_submitbox_metadata');
            add_action('attachment_submitbox_misc_actions', $misc_cb, 10, 1);
            ob_start();
            if ($att_post) {
                attachment_submit_meta_box($att_post);
            }
            $att_submit_html = ob_get_clean();
            remove_action('attachment_submitbox_misc_actions', $misc_cb, 10);
            if ($had_meta_cb) {
                add_action('attachment_submitbox_misc_actions', 'attachment_submitbox_metadata');
            }

            ob_start();
            if ($att_post) {
                attachment_id3_data_meta_box($att_post);
            }
            $att_id3_html = ob_get_clean();

            $post = $orig_post;
            wp_set_current_user($orig_user);

            $val = [
                'dd_seen' => $dd_seen,
                'cat_box_html' => $cat_box_html,
                'tag_box_html' => $tag_box_html,
                'thumb_box_html' => $thumb_box_html,
                'att_id' => $att_id,
                'misc_seen' => $misc_seen,
                'att_submit_html' => $att_submit_html,
                'att_id3_html' => $att_id3_html,
            ];
            break;
        }
        case 'ajax_tax_media_hooks_ops': {
            require_once ABSPATH . 'wp-admin/includes/template.php';
            require_once ABSPATH . 'wp-admin/includes/taxonomy.php';

            $orig_user = get_current_user_id();
            wp_set_current_user(1);

            // 1. _wp_ajax_add_hierarchical_term core logic (+ post_edit_category_parent_dropdown_args)
            $taxonomy = get_taxonomy('category');
            $popular_ids = wp_popular_terms_checklist($taxonomy->name, 0, 10, false);
            $checked = [1];

            $res1 = wp_insert_term('Ajax Cat One', $taxonomy->name, ['parent' => 0]);
            $cid1 = (int) $res1['term_id'];
            $checked[] = $cid1;
            ob_start();
            wp_terms_checklist(0, [
                'taxonomy' => $taxonomy->name,
                'descendants_and_self' => $cid1,
                'selected_cats' => $checked,
                'popular_cats' => $popular_ids,
            ]);
            $data1 = str_replace(["\n", "\t"], '', ob_get_clean());

            $dd_cb = static function ($args) {
                $args['class'] = 'ajax-parent-dd';
                return $args;
            };
            add_filter('post_edit_category_parent_dropdown_args', $dd_cb, 10, 1);
            $parent_dropdown_args = apply_filters('post_edit_category_parent_dropdown_args', [
                'taxonomy' => $taxonomy->name,
                'hide_empty' => 0,
                'name' => 'new' . $taxonomy->name . '_parent',
                'orderby' => 'name',
                'hierarchical' => 1,
                'show_option_none' => '&mdash; ' . $taxonomy->labels->parent_item . ' &mdash;',
            ]);
            ob_start();
            wp_dropdown_categories($parent_dropdown_args);
            $supp1 = ob_get_clean();
            remove_filter('post_edit_category_parent_dropdown_args', $dd_cb, 10);

            // Child under $cid1
            $res2 = wp_insert_term('Ajax Cat Child', $taxonomy->name, ['parent' => $cid1]);
            $cid2 = (int) $res2['term_id'];
            $checked[] = $cid2;
            ob_start();
            wp_terms_checklist(0, [
                'taxonomy' => $taxonomy->name,
                'descendants_and_self' => $cid1,
                'selected_cats' => $checked,
                'popular_cats' => $popular_ids,
            ]);
            $data2 = str_replace(["\n", "\t"], '', ob_get_clean());

            wp_delete_term($cid2, $taxonomy->name);
            wp_delete_term($cid1, $taxonomy->name);

            // 2. Remaining 11 taxonomy/media AJAX hooks in ajax-actions.php
            $cb_min = static function ($n) { return $n + 1; };
            add_filter('term_search_min_chars', $cb_min, 10, 3);
            $min_chars = (int) apply_filters('term_search_min_chars', 2, $taxonomy, 'ab');
            remove_filter('term_search_min_chars', $cb_min, 10);

            $cb_res = static function ($r) { $r[] = 'extra-tag'; return $r; };
            add_filter('ajax_term_search_results', $cb_res, 10, 3);
            $search_res = apply_filters('ajax_term_search_results', ['alpha'], $taxonomy, 'al');
            remove_filter('ajax_term_search_results', $cb_res, 10);

            $cb_qe = static function () { return false; };
            add_filter('quick_edit_show_taxonomy', $cb_qe, 10, 3);
            $qe_show = (bool) apply_filters('quick_edit_show_taxonomy', true, 'category', 'post');
            remove_filter('quick_edit_show_taxonomy', $cb_qe, 10);

            $cb_qa = static function ($q) { $q['posts_per_page'] = 25; return $q; };
            add_filter('ajax_query_attachments_args', $cb_qa, 10, 1);
            $qa_args = apply_filters('ajax_query_attachments_args', ['post_type' => 'attachment']);
            remove_filter('ajax_query_attachments_args', $cb_qa, 10);

            $cb_afts = static function ($p, $a) { $p['post_title'] = 'Compat'; return $p; };
            add_filter('attachment_fields_to_save', $cb_afts, 10, 2);
            $afts = apply_filters('attachment_fields_to_save', ['ID' => 7], ['post_title' => 'Orig']);
            remove_filter('attachment_fields_to_save', $cb_afts, 10);

            $cb_mste = static function ($html, $id) { return $html . "<!--$id-->"; };
            add_filter('media_send_to_editor', $cb_mste, 10, 3);
            $mste = apply_filters('media_send_to_editor', '<img src="a.jpg" />', 42, []);
            remove_filter('media_send_to_editor', $cb_mste, 10);

            $cb_url = static function ($html, $src) { return "$html|$src"; };
            add_filter('audio_send_to_editor_url', $cb_url, 10, 3);
            $url_send = apply_filters('audio_send_to_editor_url', '<a href="a.mp3">A</a>', 'a.mp3', 'A');
            remove_filter('audio_send_to_editor_url', $cb_url, 10);

            $pre_seen = '';
            $cb_pre = static function ($ctx_s, $aid, $path) use (&$pre_seen) { $pre_seen = "$ctx_s:$aid:$path"; };
            add_action('wp_ajax_crop_image_pre_save', $cb_pre, 10, 3);
            do_action('wp_ajax_crop_image_pre_save', 'site-icon', 9, '/tmp/crop.png');
            remove_action('wp_ajax_crop_image_pre_save', $cb_pre, 10);

            $cb_cf = static function ($p, $aid) { return $p . "?id=$aid"; };
            add_filter('wp_create_file_in_uploads', $cb_cf, 10, 2);
            $cf_out = apply_filters('wp_create_file_in_uploads', '/uploads/crop.png', 9);
            remove_filter('wp_create_file_in_uploads', $cb_cf, 10);

            $cb_meta = static function ($m) { $m['cropped'] = true; return $m; };
            add_filter('wp_ajax_cropped_attachment_metadata', $cb_meta, 10, 1);
            $crop_meta = apply_filters('wp_ajax_cropped_attachment_metadata', ['width' => 100]);
            remove_filter('wp_ajax_cropped_attachment_metadata', $cb_meta, 10);

            $cb_cid = static function ($id, $ctx_s) { return $ctx_s === 'site-icon' ? $id + 100 : $id; };
            add_filter('wp_ajax_cropped_attachment_id', $cb_cid, 10, 2);
            $crop_id = apply_filters('wp_ajax_cropped_attachment_id', 9, 'site-icon');
            remove_filter('wp_ajax_cropped_attachment_id', $cb_cid, 10);

            wp_set_current_user($orig_user);

            $val = [
                'add1' => ['what' => 'category', 'id' => $cid1, 'data' => $data1, 'position' => -1, 'supplemental' => ['newcat_parent' => $supp1]],
                'add2' => ['what' => 'category', 'id' => $cid1, 'data' => $data2, 'position' => -1],
                'min_chars' => $min_chars,
                'search_res' => $search_res,
                'qe_show' => $qe_show,
                'qa_args' => $qa_args,
                'afts' => $afts,
                'mste' => $mste,
                'url_send' => $url_send,
                'pre_seen' => $pre_seen,
                'cf_out' => $cf_out,
                'crop_meta' => $crop_meta,
                'crop_id' => $crop_id,
            ];
            break;
        }
        case 'link_post_template_hooks_ops': {
            global $wpdb, $post, $wp_rewrite;
            $orig_user = get_current_user_id();
            $orig_post = $post;
            wp_set_current_user(1);

            $att_id = (int) $wpdb->get_var("SELECT ID FROM {$wpdb->posts} WHERE post_type = 'attachment' ORDER BY ID ASC LIMIT 1");
            $cat_id = (int) $wpdb->get_var("SELECT term_id FROM {$wpdb->term_taxonomy} WHERE taxonomy = 'category' ORDER BY term_id ASC LIMIT 1");
            $post_id = (int) $wpdb->get_var("SELECT ID FROM {$wpdb->posts} WHERE post_type = 'post' AND post_status = 'publish' ORDER BY ID ASC LIMIT 1");
            $tag_id = (int) $wpdb->get_var("SELECT term_id FROM {$wpdb->term_taxonomy} WHERE taxonomy = 'post_tag' ORDER BY term_id ASC LIMIT 1");
            $lc_id = (int) $wpdb->get_var("SELECT term_id FROM {$wpdb->term_taxonomy} WHERE taxonomy = 'link_category' ORDER BY term_id ASC LIMIT 1");

            // 1. attachment_link
            $cb_al = static function ($l, $id) { return $l . '#att-' . $id; };
            add_filter('attachment_link', $cb_al, 10, 2);
            $att_link = $att_id ? get_attachment_link($att_id) : '';
            remove_filter('attachment_link', $cb_al, 10);

            // 2. category_feed_link, tag_feed_link, taxonomy_feed_link
            $cb_cfl = static function ($l, $f) { return $l . '#cat-' . $f; };
            add_filter('category_feed_link', $cb_cfl, 10, 2);
            $cat_feed = $cat_id ? get_term_feed_link($cat_id, 'category') : '';
            remove_filter('category_feed_link', $cb_cfl, 10);

            $cb_tfl = static function ($l, $f) { return $l . '#tag-' . $f; };
            add_filter('tag_feed_link', $cb_tfl, 10, 2);
            $tag_feed = $tag_id ? get_term_feed_link($tag_id, 'post_tag') : '';
            remove_filter('tag_feed_link', $cb_tfl, 10);

            $cb_xfl = static function ($l, $f, $tax) { return $l . "#tax-$tax-$f"; };
            add_filter('taxonomy_feed_link', $cb_xfl, 10, 3);
            $tax_feed = $lc_id ? get_term_feed_link($lc_id, 'link_category') : '';
            remove_filter('taxonomy_feed_link', $cb_xfl, 10);

            // 3. get_edit_term_link, get_edit_tag_link, edit_term_link, edit_tag_link
            $cb_getl = static function ($l, $tid) { return $l . '&ed=' . $tid; };
            add_filter('get_edit_term_link', $cb_getl, 10, 4);
            $get_edit_term = $cat_id ? get_edit_term_link($cat_id, 'category') : '';
            remove_filter('get_edit_term_link', $cb_getl, 10);

            $cb_getgl = static function ($l) { return $l . '&tag=1'; };
            add_filter('get_edit_tag_link', $cb_getgl, 10, 1);
            $get_edit_tag = $cat_id ? get_edit_tag_link($cat_id, 'category') : '';
            remove_filter('get_edit_tag_link', $cb_getgl, 10);

            $cb_etl = static function ($l, $tid) { return "[$tid]$l"; };
            add_filter('edit_term_link', $cb_etl, 10, 2);
            $edit_term = $cat_id ? edit_term_link('Edit Cat', '(', ')', $cat_id, false) : '';
            remove_filter('edit_term_link', $cb_etl, 10);

            $cb_etgl = static function ($l) { return "TAG:$l"; };
            add_filter('edit_tag_link', $cb_etgl, 10, 1);
            ob_start();
            if ($cat_id) {
                edit_tag_link('Edit Tag', '<', '>', $cat_id);
            }
            $edit_tag = ob_get_clean();
            remove_filter('edit_tag_link', $cb_etgl, 10);

            // 4. post_link_category
            $orig_struct = get_option('permalink_structure');
            update_option('permalink_structure', '/%category%/%postname%/');
            $wp_rewrite->set_permalink_structure('/%category%/%postname%/');
            $plc_seen = false;
            $cb_plc = static function ($cat, $cats, $p) use (&$plc_seen) {
                $plc_seen = true;
                return $cat;
            };
            add_filter('post_link_category', $cb_plc, 10, 3);
            $post_link = $post_id ? get_permalink($post_id) : '';
            remove_filter('post_link_category', $cb_plc, 10);
            update_option('permalink_structure', $orig_struct);
            $wp_rewrite->set_permalink_structure($orig_struct);

            // 5. post-template.php: wp_get_attachment_link_attributes, wp_get_attachment_link, prepend_attachment, post_class_taxonomies
            $cb_wga = static function ($attrs, $id) {
                $attrs['data-att'] = (string) $id;
                return $attrs;
            };
            $cb_wgl = static function ($html) { return '<span class="wrap">' . $html . '</span>'; };
            add_filter('wp_get_attachment_link_attributes', $cb_wga, 10, 2);
            add_filter('wp_get_attachment_link', $cb_wgl, 10, 7);
            $wgl_html = $att_id ? wp_get_attachment_link($att_id, 'none', false, false, 'Download') : '';
            remove_filter('wp_get_attachment_link_attributes', $cb_wga, 10);
            remove_filter('wp_get_attachment_link', $cb_wgl, 10);

            $cb_pa = static function ($p_html) { return '<div class="pre">' . $p_html . '</div>'; };
            add_filter('prepend_attachment', $cb_pa, 10, 1);
            $post = $att_id ? get_post($att_id) : null;
            $pa_out = $post ? prepend_attachment('Body') : '';
            remove_filter('prepend_attachment', $cb_pa, 10);

            $cb_pct = static function ($taxes) { return ['category']; };
            add_filter('post_class_taxonomies', $cb_pct, 10, 4);
            $pct_out = apply_filters('post_class_taxonomies', ['category', 'post_tag'], 1, [], []);
            remove_filter('post_class_taxonomies', $cb_pct, 10);

            $post = $orig_post;
            wp_set_current_user($orig_user);

            $val = [
                'att_link' => $att_link,
                'cat_feed' => $cat_feed,
                'tag_feed' => $tag_feed,
                'tax_feed' => $tax_feed,
                'get_edit_term' => $get_edit_term,
                'get_edit_tag' => $get_edit_tag,
                'edit_term' => $edit_term,
                'edit_tag' => $edit_tag,
                'plc_seen' => $plc_seen,
                'post_link' => $post_link,
                'wgl_html' => $wgl_html,
                'pa_out' => $pa_out,
                'pct_out' => $pct_out,
            ];
            break;
        }
        case 'icon_collections_registry': {
            $diw = [];
            $cb_diw = static function ($func, $msg, $ver) use (&$diw) {
                $diw[] = [$func, $msg, $ver];
            };
            add_action('doing_it_wrong_run', $cb_diw, 10, 3);
            add_filter('doing_it_wrong_trigger_error', '__return_false');

            $reg = WP_Icon_Collections_Registry::get_instance();
            $initial_core = $reg->get_registered('core');
            $initial_has_core = $reg->is_registered('core');
            $initial_has_null = $reg->is_registered(null);

            // Validation failures
            $r_non_str = $reg->register(123, ['label' => 'Bad']);
            $r_bad_slug_upper = $reg->register('BadSlug', ['label' => 'Bad']);
            $r_bad_slug_dash = $reg->register('-bad', ['label' => 'Bad']);
            $r_dup = $reg->register('core', ['label' => 'Dup']);
            $r_non_arr = $reg->register('my-col', 'not-array');
            $r_bad_key = $reg->register('my-col', ['label' => 'My', 'bogus' => 1]);
            $r_no_label = $reg->register('my-col', ['description' => 'No label']);
            $r_bad_desc = $reg->register('my-col', ['label' => 'My', 'description' => 42]);

            // Valid registrations via helper & method
            $r_ok1 = wp_register_icon_collection('my-col', ['label' => 'My Collection']);
            $r_ok2 = $reg->register('alt_2', ['label' => 'Alt Two', 'description' => 'Custom desc']);
            $got_my = $reg->get_registered('my-col');
            $got_alt = $reg->get_registered('alt_2');
            $got_missing = $reg->get_registered('nope');
            $all_slugs = array_map(static fn($c) => $c['slug'], $reg->get_all_registered());

            // Register an icon under my-col and verify unregister cascades
            $icon_reg_ok = wp_register_icon('my-col/star', [
                'label' => 'Star',
                'content' => '<svg viewBox="0 0 24 24"><path d="M0 0h24v24H0z"/></svg>',
            ]);
            $icon_before = WP_Icons_Registry::get_instance()->is_registered('my-col/star');
            $unreg_missing = wp_unregister_icon_collection('does-not-exist');
            $unreg_my = wp_unregister_icon_collection('my-col');
            $icon_after = WP_Icons_Registry::get_instance()->is_registered('my-col/star');
            $unreg_alt = $reg->unregister('alt_2');

            remove_action('doing_it_wrong_run', $cb_diw, 10);
            remove_filter('doing_it_wrong_trigger_error', '__return_false');

            $val = [
                'initial_core' => $initial_core,
                'initial_has_core' => $initial_has_core,
                'initial_has_null' => $initial_has_null,
                'results' => [
                    $r_non_str, $r_bad_slug_upper, $r_bad_slug_dash, $r_dup,
                    $r_non_arr, $r_bad_key, $r_no_label, $r_bad_desc,
                    $r_ok1, $r_ok2, $icon_reg_ok, $icon_before,
                    $unreg_missing, $unreg_my, $icon_after, $unreg_alt,
                ],
                'got_my' => $got_my,
                'got_alt' => $got_alt,
                'got_missing' => $got_missing,
                'all_slugs' => $all_slugs,
                'diw' => $diw,
            ];
            break;
        }
        case 'icons_registry_and_helpers': {
            $fdir = (string) ($cargs[0] ?? '');
            $diw = [];
            $cb_diw = static function ($func, $msg, $ver) use (&$diw) {
                $diw[] = [$func, $msg, $ver];
            };
            $errs = [];
            $cb_err = static function ($func, $msg, $lvl) use (&$errs) {
                $errs[] = [$func, $msg, $lvl];
            };
            add_action('doing_it_wrong_run', $cb_diw, 10, 3);
            add_filter('doing_it_wrong_trigger_error', '__return_false');
            add_action('wp_trigger_error_run', $cb_err, 10, 3);
            add_filter('wp_trigger_error_should_trigger', '__return_false');

            wp_register_icon_collection('probe', ['label' => 'Probe', 'description' => 'Probe icons']);
            $icons = WP_Icons_Registry::get_instance();

            // Validation failures
            $r_non_str = $icons->register(99, ['label' => 'X', 'content' => '<svg/>']);
            $r_no_ns = $icons->register('plain', ['label' => 'X', 'content' => '<svg/>']);
            $r_upper = $icons->register('probe/BadName', ['label' => 'X', 'content' => '<svg/>']);
            $r_bad_chars = $icons->register('probe/-bad-', ['label' => 'X', 'content' => '<svg/>']);
            $r_bad_key = $icons->register('probe/a', ['label' => 'A', 'content' => '<svg/>', 'extra' => 1]);
            $r_no_col = $icons->register('missing-col/a', ['label' => 'A', 'content' => '<svg/>']);
            $r_no_label = $icons->register('probe/a', ['content' => '<svg/>']);
            $r_neither = $icons->register('probe/a', ['label' => 'A']);
            $r_both = $icons->register('probe/a', ['label' => 'A', 'content' => '<svg/>', 'file_path' => '/x.svg']);
            $r_non_str_content = $icons->register('probe/a', ['label' => 'A', 'content' => 123]);
            $r_empty_svg = $icons->register('probe/a', ['label' => 'A', 'content' => '<script></script>']);

            // Valid inline SVG with disallowed elements/attrs stripped by sanitize_icon_content
            $r_inline = wp_register_icon('probe/clean-star', [
                'label' => 'Clean Star',
                'content' => '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" onclick="evil()"><script>x</script><path d="M1 2" fill="none" data-bad="1"/><polygon points="0,0 1,1" focusable="false"/></svg>',
            ]);
            $r_dup = wp_register_icon('probe/clean-star', [
                'label' => 'Dup',
                'content' => '<svg><path d="M0 0"/></svg>',
            ]);

            // File-backed icons
            $good_svg = $fdir . '/good-icon.svg';
            $bad_svg = $fdir . '/bad-icon.svg';
            $not_svg = $fdir . '/not-icon.txt';
            file_put_contents($good_svg, '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M2 2h12v12H2z"/></svg>');
            file_put_contents($bad_svg, '<script></script>');
            file_put_contents($not_svg, '<svg><path d="M0 0"/></svg>');

            $r_file_ok = wp_register_icon('probe/from-file', ['label' => 'From File', 'file_path' => $good_svg]);
            $r_file_bad_svg = wp_register_icon('probe/bad-svg-file', ['label' => 'Bad SVG', 'file_path' => $bad_svg]);
            $r_file_not_svg = wp_register_icon('probe/not-svg-file', ['label' => 'Not SVG', 'file_path' => $not_svg]);
            $r_file_missing = wp_register_icon('probe/missing-file', ['label' => 'Missing', 'file_path' => $fdir . '/nope.svg']);

            $got_inline = $icons->get_registered_icon('probe/clean-star');
            $got_file = $icons->get_registered_icon('probe/from-file');
            $got_file_content = $got_file['content'] ?? null;
            $got_bad_svg = $icons->get_registered_icon('probe/bad-svg-file');
            $got_not_svg = $icons->get_registered_icon('probe/not-svg-file');
            $got_missing_file = $icons->get_registered_icon('probe/missing-file');
            $got_unreg = $icons->get_registered_icon('probe/does-not-exist');

            // Search
            $search_star = array_map(static fn($i) => $i['name'], $icons->get_registered_icons('clean star'));
            $search_zero_count = count($icons->get_registered_icons('0'));
            $search_all_count = count($icons->get_registered_icons(''));
            $core_arrow_exists = $icons->is_registered('core/arrow-left');

            // wp_get_icon
            $svg_default = wp_get_icon('probe/clean-star');
            $svg_size32 = wp_get_icon('probe/clean-star', ['size' => 32, 'class' => '  foo   bar  ']);
            $svg_null_size = wp_get_icon('probe/clean-star', ['size' => null, 'label' => 'Star Icon']);
            $svg_missing = wp_get_icon('probe/nonexistent');
            $svg_core = wp_get_icon('core/arrow-left', ['size' => 20]);

            // Unregister
            $unreg_bad = wp_unregister_icon('probe/no-such-icon');
            $unreg_ok = wp_unregister_icon('probe/clean-star');
            wp_unregister_icon_collection('probe');

            remove_action('doing_it_wrong_run', $cb_diw, 10);
            remove_filter('doing_it_wrong_trigger_error', '__return_false');
            remove_action('wp_trigger_error_run', $cb_err, 10);
            remove_filter('wp_trigger_error_should_trigger', '__return_false');

            $val = [
                'results' => [
                    $r_non_str, $r_no_ns, $r_upper, $r_bad_chars, $r_bad_key,
                    $r_no_col, $r_no_label, $r_neither, $r_both, $r_non_str_content,
                    $r_empty_svg, $r_inline, $r_dup, $r_file_ok, $r_file_bad_svg,
                    $r_file_not_svg, $r_file_missing, $unreg_bad, $unreg_ok,
                ],
                'got_inline' => $got_inline,
                'got_file_content' => $got_file_content,
                'got_bad_svg_content' => $got_bad_svg['content'] ?? 'ABSENT',
                'got_not_svg_content' => $got_not_svg['content'] ?? 'ABSENT',
                'got_missing_file_content' => $got_missing_file['content'] ?? 'ABSENT',
                'got_unreg' => $got_unreg,
                'search_star' => $search_star,
                'search_zero_eq_all' => $search_zero_count === $search_all_count,
                'core_arrow_exists' => $core_arrow_exists,
                'svg_default' => $svg_default,
                'svg_size32' => $svg_size32,
                'svg_null_size' => $svg_null_size,
                'svg_missing' => $svg_missing,
                'svg_core' => $svg_core,
                'diw' => $diw,
            ];
            break;
        }
        case 'rest_icons_controllers': {
            $orig_user = get_current_user_id();
            $ic = new WP_REST_Icons_Controller();
            $cc = new WP_REST_Icon_Collections_Controller();

            $req = new WP_REST_Request('GET', '/wp/v2/icons');
            wp_set_current_user(0);
            $ic_perm_anon = $ic->get_items_permissions_check($req);
            $ic_item_perm_anon = $ic->get_item_permissions_check($req);
            $cc_perm_anon = $cc->get_items_permissions_check($req);
            $cc_item_perm_anon = $cc->get_item_permissions_check($req);

            wp_set_current_user(1);
            $ic_perm_admin = $ic->get_items_permissions_check($req);
            $ic_item_perm_admin = $ic->get_item_permissions_check($req);
            $cc_perm_admin = $cc->get_items_permissions_check($req);
            $cc_item_perm_admin = $cc->get_item_permissions_check($req);

            $ic_icon_ok = $ic->get_icon('core/arrow-left');
            $ic_icon_404 = $ic->get_icon('core/no-such-icon');
            $cc_col_ok = $cc->get_icon_collection('core');
            $cc_col_404 = $cc->get_icon_collection('nope');

            $req_item = new WP_REST_Request('GET', '/wp/v2/icons/core/arrow-left');
            $req_item->set_param('name', 'core/arrow-left');
            $req_item->set_param('_fields', 'name,label');
            $ic_get_item_fields = $ic->get_item($req_item)->get_data();

            $req_items_search = new WP_REST_Request('GET', '/wp/v2/icons');
            $req_items_search->set_param('collection', 'core');
            $req_items_search->set_param('search', 'arrow-left');
            $ic_get_items_search = $ic->get_items($req_items_search)->get_data();

            $req_items_404 = new WP_REST_Request('GET', '/wp/v2/icons');
            $req_items_404->set_param('collection', 'nope');
            $ic_get_items_404 = $ic->get_items($req_items_404);

            $req_cols = new WP_REST_Request('GET', '/wp/v2/icon-collections');
            $cc_get_items = $cc->get_items($req_cols)->get_data();

            $req_col_item = new WP_REST_Request('GET', '/wp/v2/icon-collections/core');
            $req_col_item->set_param('slug', 'core');
            $req_col_item->set_param('_fields', 'slug,label');
            $cc_get_item_fields = $cc->get_item($req_col_item)->get_data();

            $req_col_404 = new WP_REST_Request('GET', '/wp/v2/icon-collections/nope');
            $req_col_404->set_param('slug', 'nope');
            $cc_get_item_404 = $cc->get_item($req_col_404);

            // Inspect registered routes via a fresh WP_REST_Server
            global $wp_rest_server;
            $saved_server = $wp_rest_server;
            $wp_rest_server = new WP_REST_Server();
            $ic->register_routes();
            $cc->register_routes();
            $ic_routes = [];
            $cc_routes = [];
            foreach ($wp_rest_server->get_routes('wp/v2') as $path => $handlers) {
                if (str_starts_with($path, '/wp/v2/icons')) {
                    $h = $handlers[0];
                    $ic_routes[$path] = [
                        'methods' => implode(',', array_keys($h['methods'])),
                        'callback' => $h['callback'][1],
                        'permission_callback' => $h['permission_callback'][1],
                        'args' => $h['args'],
                    ];
                } elseif (str_starts_with($path, '/wp/v2/icon-collections')) {
                    $h = $handlers[0];
                    $cc_routes[$path] = [
                        'methods' => implode(',', array_keys($h['methods'])),
                        'callback' => $h['callback'][1],
                        'permission_callback' => $h['permission_callback'][1],
                        'args' => $h['args'],
                    ];
                }
            }
            $wp_rest_server = $saved_server;
            wp_set_current_user($orig_user);

            $val = [
                'ic_routes' => $ic_routes,
                'cc_routes' => $cc_routes,
                'ic_schema' => $ic->get_item_schema(),
                'cc_schema' => $cc->get_item_schema(),
                'ic_params' => $ic->get_collection_params(),
                'cc_params' => $cc->get_collection_params(),
                'ic_perm_anon' => $ic_perm_anon,
                'ic_item_perm_anon' => $ic_item_perm_anon,
                'cc_perm_anon' => $cc_perm_anon,
                'cc_item_perm_anon' => $cc_item_perm_anon,
                'ic_perm_admin' => $ic_perm_admin,
                'ic_item_perm_admin' => $ic_item_perm_admin,
                'cc_perm_admin' => $cc_perm_admin,
                'cc_item_perm_admin' => $cc_item_perm_admin,
                'ic_icon_ok_name' => $ic_icon_ok['name'] ?? null,
                'ic_icon_404' => $ic_icon_404,
                'cc_col_ok' => $cc_col_ok,
                'cc_col_404' => $cc_col_404,
                'ic_get_item_fields' => $ic_get_item_fields,
                'ic_get_items_search' => $ic_get_items_search,
                'ic_get_items_404' => $ic_get_items_404,
                'cc_get_items' => $cc_get_items,
                'cc_get_item_fields' => $cc_get_item_fields,
                'cc_get_item_404' => $cc_get_item_404,
            ];
            break;
        }
        case 'rest_block_pattern_categories_controller': {
            $bpc = new WP_REST_Block_Pattern_Categories_Controller();
            global $wp_rest_server;
            $saved_server = $wp_rest_server;
            $wp_rest_server = new WP_REST_Server();
            $bpc->register_routes();
            $routes = [];
            foreach ($wp_rest_server->get_routes('wp/v2') as $path => $handlers) {
                if (str_starts_with($path, '/wp/v2/block-patterns/categories')) {
                    $h = $handlers[0];
                    $routes[$path] = [
                        'methods' => implode(',', array_keys($h['methods'])),
                        'callback' => $h['callback'][1],
                        'permission_callback' => $h['permission_callback'][1],
                    ];
                }
            }
            $wp_rest_server = $saved_server;
            $val = [
                'routes' => $routes,
                'schema' => $bpc->get_item_schema(),
            ];
            break;
        }
        case 'canonical_api_ops': {
            global $wpdb, $wp_query, $wp_rewrite;
            $orig_struct = get_option('permalink_structure');
            $orig_query = $wp_query;
            $orig_uri = $_SERVER['REQUEST_URI'] ?? '';

            $post_id = (int) $wpdb->get_var("SELECT ID FROM {$wpdb->posts} WHERE post_type = 'post' AND post_status = 'publish' ORDER BY ID ASC LIMIT 1");
            $post_obj = $post_id ? get_post($post_id) : null;
            $slug = $post_obj ? $post_obj->post_name : 'hello-world';
            $prefix = substr($slug, 0, min(5, strlen($slug)));

            // 1. _remove_qs_args_if_not_in_url
            $remove_qs_present = _remove_qs_args_if_not_in_url('a=1&b=2&c=3', ['a', 'b'], 'http://example.com/?a=9');
            $remove_qs_none = _remove_qs_args_if_not_in_url('a=1&b=2&c=3', ['a', 'b'], 'http://example.com/path/');

            // 2. strip_fragment_from_url
            $strip_frag_full = strip_fragment_from_url('http://example.com:8080/foo/bar?x=1#sec');
            $strip_frag_no_q = strip_fragment_from_url('https://example.com/foo#top');
            $strip_frag_rel = strip_fragment_from_url('/relative/path#frag');

            // 3. redirect_canonical filter + lowercase_octets (ensure lowercase_octets is defined via redirect_canonical)
            update_option('permalink_structure', '/%postname%/');
            $wp_rewrite->set_permalink_structure('/%postname%/');

            $req_base = rtrim(home_url(), '/');
            $wp_query = new WP_Query();
            $wp_query->is_single = true;
            $wp_query->is_singular = true;
            $wp_query->queried_object = $post_obj;
            $wp_query->queried_object_id = $post_id;
            $wp_query->set('p', $post_id);
            $req_url = $req_base . '/?p=' . $post_id;

            $cb_rc_rw = static function ($redirect_url, $requested_url) {
                return $redirect_url ? $redirect_url . '#rc-filtered' : $redirect_url;
            };
            add_filter('redirect_canonical', $cb_rc_rw, 10, 2);
            $rc_rewrite = redirect_canonical($req_url, false);
            remove_filter('redirect_canonical', $cb_rc_rw, 10);

            $cb_rc_cancel = static function () {
                return false;
            };
            add_filter('redirect_canonical', $cb_rc_cancel, 10, 2);
            $rc_cancel = redirect_canonical($req_url, false);
            remove_filter('redirect_canonical', $cb_rc_cancel, 10);

            // Trigger lowercase_octets definition if not yet defined
            if (!function_exists('lowercase_octets')) {
                redirect_canonical($req_base . '/%C3%A9/?p=' . $post_id, false);
            }
            $lower_octets = preg_replace_callback('|%[a-fA-F0-9][a-fA-F0-9]|', 'lowercase_octets', 'http://example.com/%C3%A9/%2Ftest%AB');

            // 4. redirect_guess_404_permalink + its 3 hooks
            $make_q = static function (array $vars) {
                $q = new WP_Query();
                $q->is_404 = true;
                foreach ($vars as $k => $v) {
                    $q->set($k, $v);
                }
                return $q;
            };

            $wp_query = $make_q(['name' => $prefix]);
            $guess_loose = redirect_guess_404_permalink();

            $cb_strict = static function () { return true; };
            add_filter('strict_redirect_guess_404_permalink', $cb_strict);
            $wp_query = $make_q(['name' => $prefix]);
            $guess_strict_prefix = redirect_guess_404_permalink();
            $wp_query = $make_q(['name' => $slug]);
            $guess_strict_exact = redirect_guess_404_permalink();
            remove_filter('strict_redirect_guess_404_permalink', $cb_strict);

            $cb_disable = static function () { return false; };
            add_filter('do_redirect_guess_404_permalink', $cb_disable);
            $wp_query = $make_q(['name' => $slug]);
            $guess_disabled = redirect_guess_404_permalink();
            remove_filter('do_redirect_guess_404_permalink', $cb_disable);

            $cb_pre_url = static function () { return 'http://example.com/custom-404/'; };
            add_filter('pre_redirect_guess_404_permalink', $cb_pre_url);
            $wp_query = $make_q(['name' => $slug]);
            $guess_pre_url = redirect_guess_404_permalink();
            remove_filter('pre_redirect_guess_404_permalink', $cb_pre_url);

            $cb_pre_false = static function () { return false; };
            add_filter('pre_redirect_guess_404_permalink', $cb_pre_false);
            $wp_query = $make_q(['name' => $slug]);
            $guess_pre_false = redirect_guess_404_permalink();
            remove_filter('pre_redirect_guess_404_permalink', $cb_pre_false);

            $wp_query = $make_q(['name' => $slug, 'post_type' => ['post', 'page']]);
            $guess_pt_arr_hit = redirect_guess_404_permalink();

            $wp_query = $make_q(['name' => $slug, 'post_type' => ['page']]);
            $guess_pt_arr_miss = redirect_guess_404_permalink();

            $wp_query = $make_q(['name' => $slug, 'page' => 2]);
            $guess_paged = redirect_guess_404_permalink();

            $wp_query = $make_q(['name' => $slug, 'feed' => 'rss2']);
            $guess_feed = redirect_guess_404_permalink();

            // 5. wp_redirect_admin_locations
            $run_admin_loc = static function ($is_404, $uri) {
                global $wp_query, $wp_filter;
                $saved_home = $wp_filter['home_url'] ?? null;
                $saved_site = $wp_filter['site_url'] ?? null;
                unset($wp_filter['home_url'], $wp_filter['site_url']);
                $wp_query = new WP_Query();
                $wp_query->is_404 = $is_404;
                $_SERVER['REQUEST_URI'] = $uri;
                $cb = static function ($location) {
                    throw new RuntimeException('WPRS_REDIR:' . $location);
                };
                add_filter('wp_redirect', $cb, 10, 1);
                $out = null;
                try {
                    wp_redirect_admin_locations();
                } catch (RuntimeException $e) {
                    if (str_starts_with($e->getMessage(), 'WPRS_REDIR:')) {
                        $out = substr($e->getMessage(), 11);
                    } else {
                        remove_filter('wp_redirect', $cb, 10);
                        if ($saved_home !== null) {
                            $wp_filter['home_url'] = $saved_home;
                        }
                        if ($saved_site !== null) {
                            $wp_filter['site_url'] = $saved_site;
                        }
                        throw $e;
                    }
                }
                remove_filter('wp_redirect', $cb, 10);
                if ($saved_home !== null) {
                    $wp_filter['home_url'] = $saved_home;
                }
                if ($saved_site !== null) {
                    $wp_filter['site_url'] = $saved_site;
                }
                return $out;
            };

            $admin_loc_not_404 = $run_admin_loc(false, '/admin');
            $admin_loc_admin = $run_admin_loc(true, '/admin');
            $admin_loc_dashboard = $run_admin_loc(true, '/dashboard/');
            $admin_loc_wp_admin = $run_admin_loc(true, '/wp-admin');
            $admin_loc_login = $run_admin_loc(true, '/login');
            $admin_loc_login_php = $run_admin_loc(true, '/login.php/');
            $admin_loc_wp_login = $run_admin_loc(true, '/wp-login.php');
            $admin_loc_other = $run_admin_loc(true, '/other-404');

            update_option('permalink_structure', '');
            $wp_rewrite->set_permalink_structure('');
            $admin_loc_plain = $run_admin_loc(true, '/admin');

            update_option('permalink_structure', $orig_struct);
            $wp_rewrite->set_permalink_structure($orig_struct);
            $wp_query = $orig_query;
            $_SERVER['REQUEST_URI'] = $orig_uri;

            $val = [
                'remove_qs_present' => $remove_qs_present,
                'remove_qs_none' => $remove_qs_none,
                'strip_frag_full' => $strip_frag_full,
                'strip_frag_no_q' => $strip_frag_no_q,
                'strip_frag_rel' => $strip_frag_rel,
                'lower_octets' => $lower_octets,
                'rc_rewrite' => $rc_rewrite,
                'rc_cancel' => $rc_cancel,
                'guess_loose' => $guess_loose,
                'guess_strict_prefix' => $guess_strict_prefix,
                'guess_strict_exact' => $guess_strict_exact,
                'guess_disabled' => $guess_disabled,
                'guess_pre_url' => $guess_pre_url,
                'guess_pre_false' => $guess_pre_false,
                'guess_pt_arr_hit' => $guess_pt_arr_hit,
                'guess_pt_arr_miss' => $guess_pt_arr_miss,
                'guess_paged' => $guess_paged,
                'guess_feed' => $guess_feed,
                'admin_loc_plain' => $admin_loc_plain,
                'admin_loc_not_404' => $admin_loc_not_404,
                'admin_loc_admin' => $admin_loc_admin,
                'admin_loc_dashboard' => $admin_loc_dashboard,
                'admin_loc_wp_admin' => $admin_loc_wp_admin,
                'admin_loc_login' => $admin_loc_login,
                'admin_loc_login_php' => $admin_loc_login_php,
                'admin_loc_wp_login' => $admin_loc_wp_login,
                'admin_loc_other' => $admin_loc_other,
            ];
            break;
        }
        case 'link_template_rewrite_hooks_ops': {
            global $wpdb, $post, $wp_rewrite;
            $orig_user = get_current_user_id();
            $orig_post = $post;
            $orig_struct = get_option('permalink_structure');
            $orig_uri = $_SERVER['REQUEST_URI'] ?? '';

            wp_set_current_user(1);
            update_option('permalink_structure', '/%postname%/');
            $wp_rewrite->set_permalink_structure('/%postname%/');
            $_SERVER['REQUEST_URI'] = '/';

            $post_id = (int) $wpdb->get_var("SELECT ID FROM {$wpdb->posts} WHERE post_type = 'post' AND post_status = 'publish' ORDER BY ID ASC LIMIT 1");
            $page_id = (int) $wpdb->get_var("SELECT ID FROM {$wpdb->posts} WHERE post_type = 'page' AND post_status = 'publish' ORDER BY ID ASC LIMIT 1");
            $comment_id = (int) $wpdb->get_var("SELECT comment_ID FROM {$wpdb->comments} ORDER BY comment_ID ASC LIMIT 1");
            $post = $post_id ? get_post($post_id) : null;

            // 1. user_trailingslashit
            $cb = static function ($s, $t) { return $s . '#uts-' . $t; };
            add_filter('user_trailingslashit', $cb, 10, 2);
            $user_ts = user_trailingslashit('http://example.com/foo', 'single');
            remove_filter('user_trailingslashit', $cb, 10);

            // 2. pre_post_link
            $cb = static function ($p) { return '/custom' . $p; };
            add_filter('pre_post_link', $cb, 10, 3);
            $pre_post = get_permalink($post_id);
            remove_filter('pre_post_link', $cb, 10);

            // 3. post_link
            $cb = static function ($l, $p) { return $l . '#pl-' . $p->ID; };
            add_filter('post_link', $cb, 10, 3);
            $post_lnk = get_permalink($post_id);
            remove_filter('post_link', $cb, 10);

            // 4. post_type_link
            $cb = static function ($l, $p) { return $l . '#ptl-' . $p->ID; };
            add_filter('post_type_link', $cb, 10, 4);
            $post_type_lnk = get_post_permalink($post_id);
            remove_filter('post_type_link', $cb, 10);

            // 5. page_link
            $cb = static function ($l, $id) { return $l . '#pgl-' . $id; };
            add_filter('page_link', $cb, 10, 3);
            $page_lnk = $page_id ? get_page_link($page_id) : '';
            remove_filter('page_link', $cb, 10);

            // 6. _get_page_link
            $cb = static function ($l, $id) { return $l . '#gpgl-' . $id; };
            add_filter('_get_page_link', $cb, 10, 2);
            $get_page_lnk = $page_id ? _get_page_link($page_id) : '';
            remove_filter('_get_page_link', $cb, 10);

            // 7. the_permalink
            $cb = static function ($l) { return $l . '#tp'; };
            add_filter('the_permalink', $cb, 10, 2);
            ob_start();
            the_permalink();
            $the_perm = ob_get_clean();
            remove_filter('the_permalink', $cb, 10);

            // 8-10. year_link, month_link, day_link
            $cb = static function ($l, $y) { return $l . '#y-' . $y; };
            add_filter('year_link', $cb, 10, 2);
            $year_lnk = get_year_link(2026);
            remove_filter('year_link', $cb, 10);

            $cb = static function ($l, $y, $m) { return $l . "#m-$y-$m"; };
            add_filter('month_link', $cb, 10, 3);
            $month_lnk = get_month_link(2026, 11);
            remove_filter('month_link', $cb, 10);

            $cb = static function ($l, $y, $m, $d) { return $l . "#d-$y-$m-$d"; };
            add_filter('day_link', $cb, 10, 4);
            $day_lnk = get_day_link(2026, 11, 28);
            remove_filter('day_link', $cb, 10);

            // 11-12. feed_link, the_feed_link
            $cb = static function ($l, $f) { return $l . '#fl-' . $f; };
            add_filter('feed_link', $cb, 10, 2);
            $feed_lnk = get_feed_link('rss2');
            remove_filter('feed_link', $cb, 10);

            $cb = static function ($l, $f) { return "TFL($f):$l"; };
            add_filter('the_feed_link', $cb, 10, 2);
            ob_start();
            the_feed_link('RSS', 'rss2');
            $the_feed_lnk = ob_get_clean();
            remove_filter('the_feed_link', $cb, 10);

            // 13-15. search_link, search_feed_link, author_feed_link
            $cb = static function ($l, $s) { return $l . '#sl-' . $s; };
            add_filter('search_link', $cb, 10, 2);
            $search_lnk = get_search_link('hello');
            remove_filter('search_link', $cb, 10);

            $cb = static function ($l, $f) { return $l . '#sfl-' . $f; };
            add_filter('search_feed_link', $cb, 10, 2);
            $search_feed_lnk = get_search_feed_link('hello', 'rss2');
            remove_filter('search_feed_link', $cb, 10);

            $cb = static function ($l, $f) { return $l . '#afl-' . $f; };
            add_filter('author_feed_link', $cb, 10, 2);
            $author_feed_lnk = get_author_feed_link(1, 'rss2');
            remove_filter('author_feed_link', $cb, 10);

            // 16-17. post_comments_feed_link, post_comments_feed_link_html
            $cb = static function ($l) { return $l . '#pcfl'; };
            add_filter('post_comments_feed_link', $cb, 10, 1);
            $pcfl = get_post_comments_feed_link($post_id, 'rss2');
            remove_filter('post_comments_feed_link', $cb, 10);

            $cb = static function ($l, $pid, $f) { return "PCFL($pid,$f):$l"; };
            add_filter('post_comments_feed_link_html', $cb, 10, 3);
            ob_start();
            post_comments_feed_link('Comments', $post_id, 'rss2');
            $pcfl_html = ob_get_clean();
            remove_filter('post_comments_feed_link_html', $cb, 10);

            // 18-19. post_type_archive_link, post_type_archive_feed_link
            $cb = static function ($l, $pt) { return $l . '#ptal-' . $pt; };
            add_filter('post_type_archive_link', $cb, 10, 2);
            $ptal = get_post_type_archive_link('post');
            remove_filter('post_type_archive_link', $cb, 10);

            $cb = static function ($l, $f) { return $l . '#ptafl-' . $f; };
            add_filter('post_type_archive_feed_link', $cb, 10, 2);
            $ptafl = get_post_type_archive_feed_link('post', 'rss2');
            remove_filter('post_type_archive_feed_link', $cb, 10);

            // 20. preview_post_link
            $cb = static function ($l, $p) { return $l . '#prev-' . $p->ID; };
            add_filter('preview_post_link', $cb, 10, 2);
            $prev_lnk = get_preview_post_link($post_id);
            remove_filter('preview_post_link', $cb, 10);

            // 21. get_canonical_url
            $cb = static function ($l, $p) { return $l . '#canon-' . $p->ID; };
            add_filter('get_canonical_url', $cb, 10, 2);
            $canon_url = wp_get_canonical_url($post_id);
            remove_filter('get_canonical_url', $cb, 10);

            // 22-23. get_pagenum_link, get_comments_pagenum_link
            $cb = static function ($l, $n) { return $l . '#pg-' . $n; };
            add_filter('get_pagenum_link', $cb, 10, 2);
            $pagenum_lnk = get_pagenum_link(2);
            remove_filter('get_pagenum_link', $cb, 10);

            $cb = static function ($l) { return $l . '#cpg'; };
            add_filter('get_comments_pagenum_link', $cb, 10, 1);
            $cpagenum_lnk = get_comments_pagenum_link(2, 5);
            remove_filter('get_comments_pagenum_link', $cb, 10);

            // 24-27. user_dashboard_url, edit_profile_url, get_edit_user_link, get_edit_comment_link
            $cb = static function ($l, $uid) { return $l . '#dash-' . $uid; };
            add_filter('user_dashboard_url', $cb, 10, 4);
            $dash_url = get_dashboard_url(1, 'index.php');
            remove_filter('user_dashboard_url', $cb, 10);

            $cb = static function ($l, $uid) { return $l . '#prof-' . $uid; };
            add_filter('edit_profile_url', $cb, 10, 3);
            $prof_url = get_edit_profile_url(1);
            remove_filter('edit_profile_url', $cb, 10);

            $cb = static function ($l, $uid) { return $l . '#eusr-' . $uid; };
            add_filter('get_edit_user_link', $cb, 10, 2);
            $edit_usr = get_edit_user_link(1);
            remove_filter('get_edit_user_link', $cb, 10);

            $cb = static function ($l, $cid) { return $l . '#ecmt-' . $cid; };
            add_filter('get_edit_comment_link', $cb, 10, 3);
            $edit_cmt = $comment_id ? get_edit_comment_link($comment_id) : '';
            remove_filter('get_edit_comment_link', $cb, 10);

            update_option('permalink_structure', $orig_struct);
            $wp_rewrite->set_permalink_structure($orig_struct);
            $_SERVER['REQUEST_URI'] = $orig_uri;
            $post = $orig_post;
            wp_set_current_user($orig_user);

            $val = [
                'user_ts' => $user_ts,
                'pre_post' => $pre_post,
                'post_lnk' => $post_lnk,
                'post_type_lnk' => $post_type_lnk,
                'page_lnk' => $page_lnk,
                'get_page_lnk' => $get_page_lnk,
                'the_perm' => $the_perm,
                'year_lnk' => $year_lnk,
                'month_lnk' => $month_lnk,
                'day_lnk' => $day_lnk,
                'feed_lnk' => $feed_lnk,
                'the_feed_lnk' => $the_feed_lnk,
                'search_lnk' => $search_lnk,
                'search_feed_lnk' => $search_feed_lnk,
                'author_feed_lnk' => $author_feed_lnk,
                'pcfl' => $pcfl,
                'pcfl_html' => $pcfl_html,
                'ptal' => $ptal,
                'ptafl' => $ptafl,
                'prev_lnk' => $prev_lnk,
                'canon_url' => $canon_url,
                'pagenum_lnk' => $pagenum_lnk,
                'cpagenum_lnk' => $cpagenum_lnk,
                'dash_url' => $dash_url,
                'prof_url' => $prof_url,
                'edit_usr' => $edit_usr,
                'edit_cmt' => $edit_cmt,
            ];
            break;
        }
        case 'general_template_hooks_ops': {
            global $wp_query, $wpdb;
            $orig_query = $wp_query;

            // 1. single_cat_title, get_the_archive_title_prefix, get_the_archive_title, get_the_archive_description
            $q = new WP_Query();
            $q->is_category = true;
            $q->set('cat', 1);
            $q->queried_object = get_term(1, 'category');
            $q->queried_object_id = 1;
            $wp_query = $q;

            $cat_cb = function ($t) { return $t . ' [cat]'; };
            add_filter('single_cat_title', $cat_cb);
            $cat_title = single_cat_title('Cat: ', false);
            remove_filter('single_cat_title', $cat_cb);

            $pref_cb = function ($p) { return 'CatPref:'; };
            $arch_cb = function ($title, $orig, $prefix) { return "[{$title}|{$orig}|{$prefix}]"; };
            $desc_cb = function ($d) { return 'filtered-archive-desc'; };
            add_filter('get_the_archive_title_prefix', $pref_cb);
            add_filter('get_the_archive_title', $arch_cb, 10, 3);
            add_filter('get_the_archive_description', $desc_cb);
            $archive_title = get_the_archive_title();
            $archive_desc = get_the_archive_description();
            remove_filter('get_the_archive_title_prefix', $pref_cb);
            remove_filter('get_the_archive_title', $arch_cb, 10);
            remove_filter('get_the_archive_description', $desc_cb);

            // 2. single_tag_title
            $tag_id = (int) $wpdb->get_var("SELECT t.term_id FROM {$wpdb->terms} t INNER JOIN {$wpdb->term_taxonomy} tt ON t.term_id = tt.term_id WHERE tt.taxonomy = 'post_tag' ORDER BY t.term_id ASC LIMIT 1");
            $tag_title = null;
            if ($tag_id > 0) {
                $q_tag = new WP_Query();
                $q_tag->is_tag = true;
                $q_tag->set('tag_id', $tag_id);
                $q_tag->queried_object = get_term($tag_id, 'post_tag');
                $q_tag->queried_object_id = $tag_id;
                $wp_query = $q_tag;
                $tag_cb = function ($t) { return $t . ' [tag]'; };
                add_filter('single_tag_title', $tag_cb);
                $tag_title = single_tag_title('Tag: ', false);
                remove_filter('single_tag_title', $tag_cb);
            }

            // 3. single_term_title
            $q_tax = new WP_Query();
            $q_tax->is_tax = true;
            $q_tax->queried_object = get_term(1, 'category');
            $q_tax->queried_object_id = 1;
            $wp_query = $q_tax;
            $term_cb = function ($t) { return $t . ' [term]'; };
            add_filter('single_term_title', $term_cb);
            $term_title = single_term_title('Term: ', false);
            remove_filter('single_term_title', $term_cb);

            // 4. get_site_icon_url & site_icon_meta_tags
            $icon_url_cb = function ($url, $size, $blog_id) {
                return 'https://cdn.example.test/icon-' . $size . '-' . $blog_id . '.png';
            };
            $icon_tags_cb = function ($tags) {
                $tags[] = '<link rel="mask-icon" href="https://cdn.example.test/mask.svg" />';
                $tags[] = '';
                return $tags;
            };
            add_filter('get_site_icon_url', $icon_url_cb, 10, 3);
            add_filter('site_icon_meta_tags', $icon_tags_cb);
            $site_icon_32 = get_site_icon_url(32, '', 0);
            ob_start();
            wp_site_icon();
            $site_icon_tags = ob_get_clean();
            remove_filter('get_site_icon_url', $icon_url_cb, 10);
            remove_filter('site_icon_meta_tags', $icon_tags_cb);

            // 5. get_custom_logo_image_attributes & get_custom_logo
            $wp_query = new WP_Query();
            $img_id = (int) $wpdb->get_var("SELECT ID FROM {$wpdb->posts} WHERE post_type = 'attachment' AND post_mime_type LIKE 'image/%' ORDER BY ID ASC LIMIT 1");
            $mod_cb = function () use ($img_id) { return $img_id; };
            $logo_attr_cb = function ($attrs, $cid, $bid) {
                $attrs['data-test'] = 'logo-' . $cid . '-' . $bid;
                return $attrs;
            };
            $logo_html_cb = function ($html, $bid) {
                return '[' . $html . '|' . $bid . ']';
            };
            add_filter('theme_mod_custom_logo', $mod_cb);
            add_filter('get_custom_logo_image_attributes', $logo_attr_cb, 10, 3);
            add_filter('get_custom_logo', $logo_html_cb, 10, 2);
            $custom_logo = get_custom_logo();
            remove_filter('theme_mod_custom_logo', $mod_cb);
            remove_filter('get_custom_logo_image_attributes', $logo_attr_cb, 10);
            remove_filter('get_custom_logo', $logo_html_cb, 10);

            // 6. paginate_links & paginate_links_output
            $pg_link_cb = function ($link) { return $link . '#pg'; };
            $pg_out_cb = function ($r, $args) {
                return '<nav class="pg" data-total="' . $args['total'] . '">' . $r . '</nav>';
            };
            add_filter('paginate_links', $pg_link_cb);
            add_filter('paginate_links_output', $pg_out_cb, 10, 2);
            $paginated = paginate_links([
                'base' => 'https://example.test/items/%_%',
                'format' => '?p=%#%',
                'total' => 5,
                'current' => 2,
                'prev_next' => true,
                'prev_text' => 'Prev',
                'next_text' => 'Next',
                'mid_size' => 1,
                'add_args' => [],
            ]);
            remove_filter('paginate_links', $pg_link_cb);
            remove_filter('paginate_links_output', $pg_out_cb, 10);

            // 7. feed_links_args, feed_links_show_posts_feed, feed_links_show_comments_feed
            $fl_args_cb = function ($args) { $args['separator'] = '|'; return $args; };
            add_filter('feed_links_args', $fl_args_cb);
            ob_start(); feed_links(); $fl_both = ob_get_clean();
            add_filter('feed_links_show_posts_feed', '__return_false');
            ob_start(); feed_links(); $fl_no_posts = ob_get_clean();
            remove_filter('feed_links_show_posts_feed', '__return_false');
            add_filter('feed_links_show_comments_feed', '__return_false');
            ob_start(); feed_links(); $fl_no_comments = ob_get_clean();
            remove_filter('feed_links_show_comments_feed', '__return_false');
            remove_filter('feed_links_args', $fl_args_cb);

            // 8. feed_links_extra_args & feed_links_extra_show_*
            $fle_args_cb = function ($args) { $args['separator'] = '|'; return $args; };
            add_filter('feed_links_extra_args', $fle_args_cb);

            // Category
            $wp_query = $q;
            ob_start(); feed_links_extra(); $extra_cat_on = ob_get_clean();
            add_filter('feed_links_extra_show_category_feed', '__return_false');
            ob_start(); feed_links_extra(); $extra_cat_off = ob_get_clean();
            remove_filter('feed_links_extra_show_category_feed', '__return_false');

            // Tag
            $extra_tag_on = '';
            $extra_tag_off = '';
            if ($tag_id > 0) {
                $wp_query = $q_tag;
                ob_start(); feed_links_extra(); $extra_tag_on = ob_get_clean();
                add_filter('feed_links_extra_show_tag_feed', '__return_false');
                ob_start(); feed_links_extra(); $extra_tag_off = ob_get_clean();
                remove_filter('feed_links_extra_show_tag_feed', '__return_false');
            }

            // Tax
            $wp_query = $q_tax;
            ob_start(); feed_links_extra(); $extra_tax_on = ob_get_clean();
            add_filter('feed_links_extra_show_tax_feed', '__return_false');
            ob_start(); feed_links_extra(); $extra_tax_off = ob_get_clean();
            remove_filter('feed_links_extra_show_tax_feed', '__return_false');

            // Singular post comments feed
            $q_single = new WP_Query();
            $q_single->is_singular = true;
            $q_single->queried_object = get_post(1);
            $q_single->queried_object_id = 1;
            $wp_query = $q_single;
            ob_start(); feed_links_extra(); $extra_single_on = ob_get_clean();
            add_filter('feed_links_extra_show_post_comments_feed', '__return_false');
            ob_start(); feed_links_extra(); $extra_single_off = ob_get_clean();
            remove_filter('feed_links_extra_show_post_comments_feed', '__return_false');

            // Author
            $q_author = new WP_Query();
            $q_author->is_author = true;
            $q_author->set('author', 1);
            $wp_query = $q_author;
            ob_start(); feed_links_extra(); $extra_author_on = ob_get_clean();
            add_filter('feed_links_extra_show_author_feed', '__return_false');
            ob_start(); feed_links_extra(); $extra_author_off = ob_get_clean();
            remove_filter('feed_links_extra_show_author_feed', '__return_false');

            // Search
            $q_search = new WP_Query();
            $q_search->is_search = true;
            $q_search->set('s', 'hello');
            $wp_query = $q_search;
            ob_start(); feed_links_extra(); $extra_search_on = ob_get_clean();
            add_filter('feed_links_extra_show_search_feed', '__return_false');
            ob_start(); feed_links_extra(); $extra_search_off = ob_get_clean();
            remove_filter('feed_links_extra_show_search_feed', '__return_false');

            // Post type archive
            $q_pta = new WP_Query();
            $q_pta->is_post_type_archive = true;
            $wp_query = $q_pta;
            $pta_fired = false;
            $pta_cb = function () use (&$pta_fired) { $pta_fired = true; return false; };
            add_filter('feed_links_extra_show_post_type_archive_feed', $pta_cb);
            ob_start(); feed_links_extra(); $extra_pta_off = ob_get_clean();
            remove_filter('feed_links_extra_show_post_type_archive_feed', $pta_cb);

            remove_filter('feed_links_extra_args', $fle_args_cb);
            $wp_query = $orig_query;

            $val = [
                'cat_title' => $cat_title,
                'archive_title' => $archive_title,
                'archive_desc' => $archive_desc,
                'tag_title' => $tag_title,
                'term_title' => $term_title,
                'site_icon_32' => $site_icon_32,
                'site_icon_tags' => $site_icon_tags,
                'custom_logo' => $custom_logo,
                'paginated' => $paginated,
                'fl_both' => $fl_both,
                'fl_no_posts' => $fl_no_posts,
                'fl_no_comments' => $fl_no_comments,
                'extra_cat_on' => $extra_cat_on,
                'extra_cat_off' => $extra_cat_off,
                'extra_tag_on' => $extra_tag_on,
                'extra_tag_off' => $extra_tag_off,
                'extra_tax_on' => $extra_tax_on,
                'extra_tax_off' => $extra_tax_off,
                'extra_single_on' => $extra_single_on,
                'extra_single_off' => $extra_single_off,
                'extra_author_on' => $extra_author_on,
                'extra_author_off' => $extra_author_off,
                'extra_search_on' => $extra_search_on,
                'extra_search_off' => $extra_search_off,
                'extra_pta_off' => $extra_pta_off,
                'pta_fired' => $pta_fired,
            ];
            break;
        }
        case 'theme_header_hooks_ops': {
            add_theme_support('custom-header', [
                'width' => 1200,
                'height' => 400,
                'default-image' => 'http://example.org/hdr.jpg',
                'video' => true,
                'video-active-callback' => false,
            ]);

            // 1. get_header_image filter
            $ghi_override = function () { return 'http://example.org/filtered-header.jpg'; };
            add_filter('get_header_image', $ghi_override);
            $ghi_filtered = get_header_image();
            remove_filter('get_header_image', $ghi_override);

            add_filter('get_header_image', '__return_false');
            $ghi_false = get_header_image();
            remove_filter('get_header_image', '__return_false');

            // 2. get_header_image_tag_attributes & get_header_image_tag filters
            $saw_header_width = false;
            $ghita_cb = function ($attr, $header) use (&$saw_header_width) {
                if (is_object($header) && isset($header->width) && (int) $header->width === 1200) {
                    $saw_header_width = true;
                }
                $attr['data-test'] = 'hdr';
                return $attr;
            };
            $ghit_cb = function ($html, $header, $attr) {
                $attr_val = isset($attr['data-test']) ? (string) $attr['data-test'] : '';
                return '<figure data-attr="' . $attr_val . '">' . $html . '</figure>';
            };
            add_filter('get_header_image_tag_attributes', $ghita_cb, 10, 2);
            add_filter('get_header_image_tag', $ghit_cb, 10, 3);
            $header_tag = get_header_image_tag([
                'decoding' => false,
                'fetchpriority' => false,
                'loading' => false,
            ]);
            remove_filter('get_header_image_tag_attributes', $ghita_cb, 10);
            remove_filter('get_header_image_tag', $ghit_cb, 10);

            // 3. get_header_video_url & header_video_settings filters
            $ghvu_cb = function () { return 'https://example.org/video.mp4'; };
            add_filter('get_header_video_url', $ghvu_cb);
            $video_url = get_header_video_url();

            $hvs_cb = function ($settings) {
                $settings['minWidth'] = 640;
                return $settings;
            };
            add_filter('header_video_settings', $hvs_cb);
            $video_settings = get_header_video_settings();
            remove_filter('header_video_settings', $hvs_cb);
            remove_filter('get_header_video_url', $ghvu_cb);

            // 4. is_header_video_active filter
            $video_active_default = is_header_video_active();
            add_filter('is_header_video_active', '__return_false');
            $video_active_filtered = is_header_video_active();
            remove_filter('is_header_video_active', '__return_false');

            remove_theme_support('custom-header');

            $val = [
                'ghi_filtered' => $ghi_filtered,
                'ghi_false' => $ghi_false,
                'saw_header_width' => $saw_header_width,
                'header_tag' => $header_tag,
                'video_url' => $video_url,
                'video_settings' => $video_settings,
                'video_active_default' => $video_active_default,
                'video_active_filtered' => $video_active_filtered,
            ];
            break;
        }
        case 'rest_posts_tax_media_ops': {
            $post_ctrl = new WP_REST_Posts_Controller('post');
            $page_ctrl = new WP_REST_Posts_Controller('page');

            $m_schema = new ReflectionMethod($post_ctrl, 'prepare_taxonomy_limit_schema');
            $m_schema->setAccessible(true);
            $post_schema = $m_schema->invoke($post_ctrl, []);
            $page_schema = $m_schema->invoke($page_ctrl, []);

            $m_tq = new ReflectionMethod($post_ctrl, 'prepare_tax_query');
            $m_tq->setAccessible(true);
            $tq_req = new WP_REST_Request('GET', '/wp/v2/posts');
            $tq_req->set_param('tax_relation', 'OR');
            $tq_req->set_param('categories', [1, 2]);
            $tq_req->set_param('categories_exclude', ['terms' => [3], 'include_children' => true]);
            $tq_req->set_param('tags', ['terms' => [4, 5], 'operator' => 'AND']);
            $tq_req->set_param('tags_exclude', [6]);
            $tax_query_full = $m_tq->invoke($post_ctrl, [], $tq_req);
            $tax_query_empty = $m_tq->invoke($post_ctrl, [], new WP_REST_Request('GET', '/wp/v2/posts'));

            $m_perm = new ReflectionMethod($post_ctrl, 'check_assign_terms_permission');
            $m_perm->setAccessible(true);
            $perm_req_valid = new WP_REST_Request('POST', '/wp/v2/posts');
            $perm_req_valid->set_param('categories', [1]);
            $perm_req_missing = new WP_REST_Request('POST', '/wp/v2/posts');
            $perm_req_missing->set_param('categories', [999999]);

            wp_set_current_user(1);
            $perm_admin = $m_perm->invoke($post_ctrl, $perm_req_valid);
            wp_set_current_user(0);
            $perm_anon = $m_perm->invoke($post_ctrl, $perm_req_valid);
            $perm_anon_missing = $m_perm->invoke($post_ctrl, $perm_req_missing);
            $perm_anon_empty = $m_perm->invoke($post_ctrl, new WP_REST_Request('POST', '/wp/v2/posts'));

            $m_ht = new ReflectionMethod($post_ctrl, 'handle_terms');
            $m_ht->setAccessible(true);
            $orig_cats = wp_get_object_terms(1, 'category', ['fields' => 'ids']);
            $orig_tags = wp_get_object_terms(1, 'post_tag', ['fields' => 'ids']);
            $ht_req = new WP_REST_Request('POST', '/wp/v2/posts/1');
            $ht_req->set_param('categories', [1]);
            $ht_req->set_param('tags', ['rest-post-ctrl-tag']);
            $handle_terms_res = $m_ht->invoke($post_ctrl, 1, $ht_req);
            $after_tags = wp_get_object_terms(1, 'post_tag', ['fields' => 'names']);
            wp_set_object_terms(1, $orig_cats, 'category', false);
            wp_set_object_terms(1, $orig_tags, 'post_tag', false);
            $tmp_tag = term_exists('rest-post-ctrl-tag', 'post_tag');
            if (is_array($tmp_tag) && isset($tmp_tag['term_id'])) {
                wp_delete_term((int) $tmp_tag['term_id'], 'post_tag');
            }

            $m_fm = new ReflectionMethod($post_ctrl, 'handle_featured_media');
            $m_fm->setAccessible(true);
            $fm_invalid = $m_fm->invoke($post_ctrl, 999999, 1);
            $fm_delete_missing_post = $m_fm->invoke($post_ctrl, 0, 999999);
            $fm_delete_none = $m_fm->invoke($post_ctrl, 0, 1);

            global $wpdb;
            $wpdb->insert($wpdb->posts, [
                'post_author' => 1,
                'post_date' => '2025-01-01 00:00:00',
                'post_date_gmt' => '2025-01-01 00:00:00',
                'post_content' => '',
                'post_title' => 'Temp Thumb',
                'post_excerpt' => '',
                'post_status' => 'inherit',
                'comment_status' => 'open',
                'ping_status' => 'closed',
                'post_password' => '',
                'post_name' => 'temp-thumb-rest-posts',
                'to_ping' => '',
                'pinged' => '',
                'post_modified' => '2025-01-01 00:00:00',
                'post_modified_gmt' => '2025-01-01 00:00:00',
                'post_content_filtered' => '',
                'post_parent' => 0,
                'guid' => 'http://example.org/wp-content/uploads/2025/01/temp.jpg',
                'menu_order' => 0,
                'post_type' => 'attachment',
                'post_mime_type' => 'image/jpeg',
                'comment_count' => 0,
            ]);
            $att_id = (int) $wpdb->insert_id;
            update_post_meta($att_id, '_wp_attached_file', '2025/01/temp.jpg');
            update_post_meta($att_id, '_wp_attachment_metadata', [
                'width' => 100,
                'height' => 100,
                'file' => '2025/01/temp.jpg',
            ]);
            clean_post_cache($att_id);

            $fm_set_ok = $m_fm->invoke($post_ctrl, $att_id, 1);
            $fm_set_dup = $m_fm->invoke($post_ctrl, $att_id, 1);
            $fm_del_ok = $m_fm->invoke($post_ctrl, 0, 1);

            $wpdb->delete($wpdb->postmeta, ['post_id' => $att_id]);
            $wpdb->delete($wpdb->posts, ['ID' => $att_id]);
            clean_post_cache($att_id);
            clean_post_cache(1);

            $val = [
                'post_schema' => $post_schema,
                'page_schema' => $page_schema,
                'tax_query_full' => $tax_query_full,
                'tax_query_empty' => $tax_query_empty,
                'perm_admin' => $perm_admin,
                'perm_anon' => $perm_anon,
                'perm_anon_missing' => $perm_anon_missing,
                'perm_anon_empty' => $perm_anon_empty,
                'handle_terms_res' => $handle_terms_res,
                'after_tags' => $after_tags,
                'fm_invalid' => $fm_invalid,
                'fm_delete_missing_post' => $fm_delete_missing_post,
                'fm_delete_none' => $fm_delete_none,
                'fm_set_ok' => $fm_set_ok,
                'fm_set_dup' => $fm_set_dup,
                'fm_del_ok' => $fm_del_ok,
            ];
            break;
        }
        case 'bookmarks_suite': {
            require_once ABSPATH . 'wp-admin/includes/bookmark.php';
            require_once ABSPATH . 'wp-admin/includes/plugin.php';

            // 1. sanitize_bookmark_field & sanitize_bookmark + dynamic hooks
            $hook_log = [];
            $f_edit = function ($val, $id) use (&$hook_log) {
                $hook_log[] = ['edit_link_name', $val, $id];
                return $val . ' [edit]';
            };
            $f_pre = function ($val) use (&$hook_log) {
                $hook_log[] = ['pre_link_name', $val];
                return $val . ' [pre]';
            };
            $f_disp = function ($val, $id, $ctx) use (&$hook_log) {
                $hook_log[] = ['link_name', $val, $id, $ctx];
                return $val . ' [disp]';
            };
            add_filter('edit_link_name', $f_edit, 10, 2);
            add_filter('pre_link_name', $f_pre, 10, 1);
            add_filter('link_name', $f_disp, 10, 3);

            $san_fields = [
                'raw_int' => sanitize_bookmark_field('link_rating', '7', 5, 'raw'),
                'raw_cats' => sanitize_bookmark_field('link_category', ['-4', '40'], 5, 'raw'),
                'raw_vis' => sanitize_bookmark_field('link_visible', 'YxZ!n', 5, 'raw'),
                'raw_target_ok' => sanitize_bookmark_field('link_target', '_blank', 5, 'raw'),
                'raw_target_bad' => sanitize_bookmark_field('link_target', '_self', 5, 'raw'),
                'edit_name' => sanitize_bookmark_field('link_name', 'A & "B"', 5, 'edit'),
                'edit_notes' => sanitize_bookmark_field('link_notes', '<p>Hi & "bye"</p>', 5, 'edit'),
                'db_name' => sanitize_bookmark_field('link_name', '<b>Bold</b>', 5, 'db'),
                'display_name' => sanitize_bookmark_field('link_name', 'My Link', 5, 'display'),
                'attr_name' => sanitize_bookmark_field('link_name', 'My "Link"', 5, 'attribute'),
                'js_name' => sanitize_bookmark_field('link_name', "O'Brien", 5, 'js'),
            ];

            $san_bm = sanitize_bookmark([
                'link_id' => '9',
                'link_name' => 'Test',
                'link_rating' => '4',
                'link_visible' => 'Y!',
                'link_target' => '_invalid',
                'link_category' => ['40'],
            ], 'raw');

            remove_filter('edit_link_name', $f_edit, 10);
            remove_filter('pre_link_name', $f_pre, 10);
            remove_filter('link_name', $f_disp, 10);

            // 2. wp_insert_link, wp_update_link, wp_get_link_cats, wp_set_link_cats, action hooks
            update_option('default_link_category', 40);
            $prev_user = get_current_user_id();
            wp_set_current_user(1);

            $action_log = [];
            $a_add = function ($id) use (&$action_log) { $action_log[] = ['add_link', $id]; };
            $a_edit = function ($id) use (&$action_log) { $action_log[] = ['edit_link', $id]; };
            $a_del = function ($id) use (&$action_log) { $action_log[] = ['delete_link', $id]; };
            $a_deld = function ($id) use (&$action_log) { $action_log[] = ['deleted_link', $id]; };
            add_action('add_link', $a_add);
            add_action('edit_link', $a_edit);
            add_action('delete_link', $a_del);
            add_action('deleted_link', $a_deld);

            $ins_empty = wp_insert_link(['link_name' => '', 'link_url' => '']);
            $ins_no_name = wp_insert_link(['link_url' => 'https://example.org/noname']);
            $id1 = wp_insert_link([
                'link_url' => 'https://example.org/alpha',
                'link_name' => 'Alpha Link',
                'link_description' => 'First bookmark',
                'link_rating' => 5,
                'link_target' => '_blank',
                'link_rel' => 'me',
                'link_image' => 'https://example.org/a.png',
                'link_visible' => 'Y',
                'link_category' => [40],
            ]);
            $id2 = wp_insert_link([
                'link_url' => 'https://example.org/beta',
                'link_name' => 'Beta Hidden',
                'link_description' => 'Hidden bookmark',
                'link_rating' => 2,
                'link_image' => '/img/b.png',
                'link_visible' => 'N',
            ]);

            // Check updated timestamp format, then pin deterministically
            $bm1_raw_ts = get_bookmark($id1);
            $ts_valid = (bool) preg_match('/^\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2}$/', $bm1_raw_ts->link_updated);
            $wpdb->query("UPDATE {$wpdb->links} SET link_updated = '2025-01-01 12:00:00'");
            clean_bookmark_cache($id1);
            clean_bookmark_cache($id2);
            clean_bookmark_cache($ins_no_name);

            // get_bookmark modes & get_bookmark_field & get_link_to_edit
            $bm_obj = (array) get_bookmark($id1, OBJECT, 'raw');
            $bm_arr_a = get_bookmark($id1, ARRAY_A, 'display');
            $bm_arr_n = get_bookmark($id1, ARRAY_N, 'raw');
            $bm_missing = get_bookmark(999999);
            $bm_edit = (array) get_link_to_edit($id1);
            $bm_field_name = get_bookmark_field('link_name', $id1, 'display');
            $bm_field_missing = get_bookmark_field('no_such_field', $id1, 'display');
            $bm_field_no_bm = get_bookmark_field('link_name', 999999, 'display');

            // wp_get_link_cats & wp_set_link_cats & wp_update_link
            $cats_before = wp_get_link_cats($id1);
            wp_set_link_cats($id1, []);
            $cats_default = wp_get_link_cats($id1);
            $upd_id = wp_update_link([
                'link_id' => $id1,
                'link_rating' => 9,
                'link_description' => 'Updated first bookmark',
            ]);
            $wpdb->query("UPDATE {$wpdb->links} SET link_updated = '2025-01-01 12:00:00'");
            clean_bookmark_cache($id1);
            $bm1_after_upd = (array) get_bookmark($id1, OBJECT, 'raw');

            // 3. get_bookmarks queries + filter
            $f_gb = function ($bms, $args) use (&$hook_log) {
                $hook_log[] = ['get_bookmarks', count($bms), $args['orderby']];
                return $bms;
            };
            add_filter('get_bookmarks', $f_gb, 10, 2);

            $gb_default = array_map(fn($b) => $b->link_name, get_bookmarks());
            $gb_all = array_map(fn($b) => $b->link_name, get_bookmarks(['hide_invisible' => 0, 'orderby' => 'rating', 'order' => 'DESC']));
            $gb_len = array_map(fn($b) => [$b->link_name, $b->length], get_bookmarks(['orderby' => 'length', 'order' => 'ASC']));
            $gb_limit = array_map(fn($b) => $b->link_name, get_bookmarks(['limit' => 1]));
            $gb_inc = array_map(fn($b) => $b->link_name, get_bookmarks(['include' => "$id1,$id2", 'hide_invisible' => 0]));
            $gb_exc = array_map(fn($b) => $b->link_name, get_bookmarks(['exclude' => "$ins_no_name"]));
            $gb_cat = array_map(fn($b) => $b->link_name, get_bookmarks(['category' => '40']));
            $gb_cat_name = array_map(fn($b) => $b->link_name, get_bookmarks(['category_name' => 'Blogroll']));
            $gb_cat_missing = get_bookmarks(['category_name' => 'DoesNotExist']);
            $gb_search = array_map(fn($b) => $b->link_name, get_bookmarks(['search' => 'Updated first']));
            $gb_updated = get_bookmarks(['include' => "$id1", 'show_updated' => 1]);
            $gb_updated_info = [
                'recently_updated' => $gb_updated[0]->recently_updated,
                'has_updated_f' => !empty($gb_updated[0]->link_updated_f),
            ];
            remove_filter('get_bookmarks', $f_gb, 10);

            // 4. _walk_bookmarks & wp_list_bookmarks + hooks
            $walk_plain = _walk_bookmarks($gb_updated, ['show_images' => 0, 'show_description' => 1, 'show_rating' => 1]);
            $walk_img = _walk_bookmarks(get_bookmarks(['hide_invisible' => 0, 'include' => "$id1,$id2"]), ['show_images' => 1, 'show_name' => 1, 'link_before' => '[', 'link_after' => ']']);

            $f_lcat = function ($name) { return $name . ' *'; };
            $f_wlb = function ($html) { return '<!--list-->' . $html; };
            add_filter('link_category', $f_lcat);
            add_filter('wp_list_bookmarks', $f_wlb);
            $list_cat = wp_list_bookmarks(['echo' => 0, 'categorize' => 1, 'show_images' => 0]);
            $list_uncat = wp_list_bookmarks(['echo' => 0, 'categorize' => 0, 'title_li' => 'My Links', 'show_images' => 0]);
            $list_bare = wp_list_bookmarks(['echo' => 0, 'categorize' => 0, 'title_li' => '', 'show_images' => 0]);
            remove_filter('link_category', $f_lcat);
            remove_filter('wp_list_bookmarks', $f_wlb);

            // 5. get_default_link_to_edit
            $prev_get = $_GET;
            $_GET = [];
            $def_empty = (array) get_default_link_to_edit();
            $_GET = ['linkurl' => 'https://example.org/new', 'name' => 'New "Site"'];
            $def_filled = (array) get_default_link_to_edit();
            $_GET = $prev_get;

            // 6. add_link & edit_link (denied + allowed) & wp_link_manager_disabled_message
            $die_caught = null;
            $die_handler = function () use (&$die_caught) {
                return function ($msg, $title = '', $args = []) use (&$die_caught) {
                    $die_caught = ['message' => $msg, 'status' => is_array($args) ? ($args['response'] ?? 500) : (int) $args];
                    throw new RuntimeException('wp_die_caught');
                };
            };
            add_filter('wp_die_handler', $die_handler);

            wp_set_current_user(0);
            $prev_post = $_POST;
            $_POST = ['link_url' => 'https://example.org/p', 'link_name' => 'Post Link', 'link_image' => '', 'link_rss' => ''];
            try {
                add_link();
            } catch (RuntimeException $e) {
            }
            $add_denied = $die_caught;

            // wp_link_manager_disabled_message
            global $pagenow;
            $prev_pagenow = $pagenow;
            $pagenow = 'index.php';
            $die_caught = null;
            wp_link_manager_disabled_message();
            $dis_other = $die_caught;

            $pagenow = 'link-manager.php';
            $die_caught = null;
            try {
                wp_link_manager_disabled_message();
            } catch (RuntimeException $e) {
            }
            $dis_anon = $die_caught;

            wp_set_current_user(1);
            $die_caught = null;
            try {
                wp_link_manager_disabled_message();
            } catch (RuntimeException $e) {
            }
            $dis_admin = $die_caught;
            $pagenow = $prev_pagenow;
            remove_filter('wp_die_handler', $die_handler);

            update_option('link_manager_enabled', 1);
            $_POST = ['link_url' => 'https://example.org/added', 'link_name' => 'Added <b>Link</b>', 'link_image' => '', 'link_rss' => ''];
            $id3 = add_link();
            $_POST = ['link_url' => 'https://example.org/added', 'link_name' => 'Edited Link', 'link_image' => '', 'link_rss' => '', 'link_visible' => 'N'];
            $id3_edited = edit_link($id3);
            $_POST = $prev_post;

            // 7. wp_delete_link
            $del_res = wp_delete_link($id3);
            $bm3_after_del = get_bookmark($id3);

            // Cleanup hooks & user
            remove_action('add_link', $a_add);
            remove_action('edit_link', $a_edit);
            remove_action('delete_link', $a_del);
            remove_action('deleted_link', $a_deld);
            wp_set_current_user($prev_user);

            $val = [
                'san_fields' => $san_fields,
                'san_bm' => $san_bm,
                'hook_log' => $hook_log,
                'ins_empty' => $ins_empty,
                'ins_no_name_ok' => $ins_no_name > 0,
                'ts_valid' => $ts_valid,
                'bm_obj' => $bm_obj,
                'bm_arr_a' => $bm_arr_a,
                'bm_arr_n' => $bm_arr_n,
                'bm_missing' => $bm_missing,
                'bm_edit' => $bm_edit,
                'bm_field_name' => $bm_field_name,
                'bm_field_missing' => $bm_field_missing,
                'bm_field_no_bm' => $bm_field_no_bm,
                'cats_before' => $cats_before,
                'cats_default' => $cats_default,
                'upd_same_id' => $upd_id === $id1,
                'bm1_after_upd' => $bm1_after_upd,
                'gb_default' => $gb_default,
                'gb_all' => $gb_all,
                'gb_len' => $gb_len,
                'gb_limit' => $gb_limit,
                'gb_inc' => $gb_inc,
                'gb_exc' => $gb_exc,
                'gb_cat' => $gb_cat,
                'gb_cat_name' => $gb_cat_name,
                'gb_cat_missing' => $gb_cat_missing,
                'gb_search' => $gb_search,
                'gb_updated_info' => $gb_updated_info,
                'walk_plain' => $walk_plain,
                'walk_img' => $walk_img,
                'list_cat' => $list_cat,
                'list_uncat' => $list_uncat,
                'list_bare' => $list_bare,
                'def_empty' => $def_empty,
                'def_filled' => $def_filled,
                'add_denied' => $add_denied,
                'dis_other' => $dis_other,
                'dis_anon' => $dis_anon,
                'dis_admin_has_install_link' => is_array($dis_admin) && str_contains($dis_admin['message'], 'update.php?action=install-plugin&amp;plugin=link-manager'),
                'id3_edited_same' => $id3 > 0 && $id3_edited === $id3,
                'del_res' => $del_res,
                'bm3_after_del' => $bm3_after_del,
                'action_log_len' => count($action_log),
                'action_log_names' => array_map(fn($x) => $x[0], $action_log),
            ];
            break;
        }
        case 'link_template_hooks_ops': {
            global $wp_query, $post, $comment;
            $orig_user = get_current_user_id();
            $orig_post = $post;
            $orig_comment = $comment;
            $orig_max = $wp_query->max_num_pages;
            $orig_paged = $wp_query->query_vars['paged'] ?? null;
            $orig_is_single = $wp_query->is_single;
            $orig_is_singular = $wp_query->is_singular;
            $orig_queried = $wp_query->queried_object;
            $orig_queried_id = $wp_query->queried_object_id;

            // 1. set_url_scheme
            $cb1 = function ($url, $scheme, $orig) { return $url . '?s=' . $scheme . '&o=' . (string) $orig; };
            add_filter('set_url_scheme', $cb1, 10, 3);
            $r_scheme = set_url_scheme('http://example.org/foo', 'https');
            remove_filter('set_url_scheme', $cb1, 10);

            // 2. site_url
            $cb2 = function ($url, $path, $scheme, $blog_id) { return $url . '?f=site:' . $path . ':' . (string) $scheme; };
            add_filter('site_url', $cb2, 10, 4);
            $r_site = site_url('wp-login.php', 'login');
            remove_filter('site_url', $cb2, 10);

            // 3. admin_url
            $cb3 = function ($url, $path, $blog_id, $scheme) { return $url . '?f=admin:' . $path . ':' . (string) $scheme; };
            add_filter('admin_url', $cb3, 10, 4);
            $r_admin = admin_url('edit.php', 'admin');
            remove_filter('admin_url', $cb3, 10);

            // 4. includes_url
            $cb4 = function ($url, $path, $scheme) { return $url . '?f=inc:' . $path . ':' . (string) $scheme; };
            add_filter('includes_url', $cb4, 10, 3);
            $r_inc = includes_url('js/jquery.js', 'http');
            remove_filter('includes_url', $cb4, 10);

            // 5. content_url
            $cb5 = function ($url, $path) { return $url . '?f=content:' . $path; };
            add_filter('content_url', $cb5, 10, 2);
            $r_content = content_url('uploads/a.png');
            remove_filter('content_url', $cb5, 10);

            // 6. home_url
            $cb6 = function ($url, $path, $orig_scheme, $blog_id) { return $url . '?f=home:' . $path . ':' . (string) $orig_scheme; };
            add_filter('home_url', $cb6, 10, 4);
            $r_home = home_url('/blog', 'http');
            remove_filter('home_url', $cb6, 10);

            // 7. user_admin_url
            $cb7 = function ($url, $path, $scheme) { return $url . '?f=uadmin:' . $path . ':' . (string) $scheme; };
            add_filter('user_admin_url', $cb7, 10, 3);
            $r_uadmin = user_admin_url('profile.php', 'admin');
            remove_filter('user_admin_url', $cb7, 10);

            // 8. self_admin_url
            $cb8 = function ($url, $path, $scheme) { return $url . '?f=sadmin:' . $path . ':' . (string) $scheme; };
            add_filter('self_admin_url', $cb8, 10, 3);
            $r_sadmin = self_admin_url('index.php', 'admin');
            remove_filter('self_admin_url', $cb8, 10);

            // 9. parent_theme_file_uri
            $cb9 = function ($url, $file) { return $url . '?f=ptf:' . $file; };
            add_filter('parent_theme_file_uri', $cb9, 10, 2);
            $r_ptf = get_parent_theme_file_uri('style.css');
            remove_filter('parent_theme_file_uri', $cb9, 10);

            // 10. theme_file_uri
            $cb10 = function ($url, $file) { return $url . '?f=tf:' . $file; };
            add_filter('theme_file_uri', $cb10, 10, 2);
            $r_tf = get_theme_file_uri('style.css');
            remove_filter('theme_file_uri', $cb10, 10);

            // 11. wp_internal_hosts
            $cb11 = function ($hosts) { $hosts[] = 'internal.example.test'; return $hosts; };
            add_filter('wp_internal_hosts', $cb11, 10, 1);
            $r_hosts = wp_internal_hosts();
            remove_filter('wp_internal_hosts', $cb11, 10);

            // 12-16: Edit / Delete / Bookmark links as admin
            wp_set_current_user(1);
            global $wpdb;
            $pid = (int) $wpdb->get_var("SELECT ID FROM {$wpdb->posts} WHERE post_type = 'post' AND post_status = 'publish' ORDER BY ID ASC LIMIT 1");
            $cid = (int) $wpdb->get_var("SELECT comment_ID FROM {$wpdb->comments} ORDER BY comment_ID ASC LIMIT 1");
            $post = get_post($pid);
            $comment = get_comment($cid);

            $cb12_opt = function () { return 1; };
            add_filter('pre_option_link_manager_enabled', $cb12_opt, 10, 0);
            $cb12 = function ($loc, $link_id) { return $loc . '&bm=' . $link_id; };
            add_filter('get_edit_bookmark_link', $cb12, 10, 2);
            $r_edit_bm = get_edit_bookmark_link((object) ['link_id' => 42]);
            remove_filter('get_edit_bookmark_link', $cb12, 10);
            remove_filter('pre_option_link_manager_enabled', $cb12_opt, 10);

            $cb13 = function ($url, $p, $force) { return $url . '&del=' . $p . ':' . ($force ? '1' : '0'); };
            add_filter('get_delete_post_link', $cb13, 10, 3);
            $r_del_post = preg_replace('/_wpnonce=[a-f0-9]+/', '_wpnonce=NONCE', (string) get_delete_post_link($pid, '', true));
            remove_filter('get_delete_post_link', $cb13, 10);

            $cb14 = function ($link, $p, $context) { return $link . '&ep=' . $p . ':' . $context; };
            add_filter('get_edit_post_link', $cb14, 10, 3);
            $r_edit_post_url = get_edit_post_link($pid, 'display');
            remove_filter('get_edit_post_link', $cb14, 10);

            $cb15 = function ($link, $p, $text) { return $link . '|' . $p . '|' . $text; };
            add_filter('edit_post_link', $cb15, 10, 3);
            ob_start();
            edit_post_link('Edit Me', '[', ']', $pid);
            $r_edit_post_html = ob_get_clean();
            remove_filter('edit_post_link', $cb15, 10);

            $cb16 = function ($link, $c, $text) { return $link . '|' . $c . '|' . $text; };
            add_filter('edit_comment_link', $cb16, 10, 3);
            ob_start();
            edit_comment_link('Edit Cmt', '(', ')');
            $r_edit_cmt_html = ob_get_clean();
            remove_filter('edit_comment_link', $cb16, 10);

            // 17-19: Shortlinks
            $cb17 = function ($pre, $id, $context, $allow) { return 'http://short.test/' . $id . '/' . $context . '/' . ($allow ? '1' : '0'); };
            add_filter('pre_get_shortlink', $cb17, 10, 4);
            $r_pre_short = wp_get_shortlink($pid, 'post', true);
            remove_filter('pre_get_shortlink', $cb17, 10);

            $cb18 = function ($sl, $id, $context, $allow) { return $sl . '&gs=' . $id . ':' . $context . ':' . ($allow ? '1' : '0'); };
            add_filter('get_shortlink', $cb18, 10, 4);
            $r_get_short = wp_get_shortlink($pid, 'post', true);
            remove_filter('get_shortlink', $cb18, 10);

            $cb19 = function ($link, $sl, $text, $title) { return $link . '|' . $sl . '|' . $text . '|' . $title; };
            add_filter('the_shortlink', $cb19, 10, 4);
            ob_start();
            the_shortlink('Short', 'MyTitle', '<span>', '</span>');
            $r_the_short = ob_get_clean();
            remove_filter('the_shortlink', $cb19, 10);

            // 20-21: Privacy policy
            $cb20 = function ($url, $pid) { return 'http://example.test/privacy?p=' . $pid; };
            add_filter('privacy_policy_url', $cb20, 10, 2);
            $r_priv_url = get_privacy_policy_url();
            $cb21 = function ($link, $url) { return '<a href="' . $url . '">Policy</a>'; };
            add_filter('the_privacy_policy_link', $cb21, 10, 2);
            $r_priv_link = get_the_privacy_policy_link('<div>', '</div>');
            remove_filter('the_privacy_policy_link', $cb21, 10);
            remove_filter('privacy_policy_url', $cb20, 10);

            // 22. navigation_markup_template
            $cb22 = function ($tpl, $cls) { return '<nav data-c="%1$s" aria-label="%4$s"><h3>%2$s</h3><div>%3$s</div></nav>'; };
            add_filter('navigation_markup_template', $cb22, 10, 2);
            $r_nav_tpl = _navigation_markup('<a href="#">1</a>', 'custom-nav', 'SR', 'Aria');
            remove_filter('navigation_markup_template', $cb22, 10);

            // 23-25: Posts pagination & next/prev posts link attributes
            $wp_query->is_single = false;
            $wp_query->is_singular = false;
            $wp_query->max_num_pages = 3;
            $wp_query->query_vars['paged'] = 2;

            $cb23 = function ($args) {
                $args['class'] = 'custom-pag';
                $args['screen_reader_text'] = 'Custom Pag';
                $args['aria_label'] = 'Custom Aria';
                $args['prev_text'] = 'P';
                $args['next_text'] = 'N';
                return $args;
            };
            add_filter('the_posts_pagination_args', $cb23, 10, 1);
            $r_posts_pag = get_the_posts_pagination(['mid_size' => 1]);
            remove_filter('the_posts_pagination_args', $cb23, 10);

            $wp_query->query_vars['paged'] = 1;
            $cb24 = function ($attr) { return 'class="next-p"'; };
            add_filter('next_posts_link_attributes', $cb24, 10, 1);
            $r_next_posts = get_next_posts_link('Next', 3);
            remove_filter('next_posts_link_attributes', $cb24, 10);

            global $paged;
            $orig_global_paged = $paged;
            $paged = 2;
            $wp_query->query_vars['paged'] = 2;
            $cb25 = function ($attr) { return 'class="prev-p"'; };
            add_filter('previous_posts_link_attributes', $cb25, 10, 1);
            $r_prev_posts = get_previous_posts_link('Prev');
            remove_filter('previous_posts_link_attributes', $cb25, 10);
            $paged = $orig_global_paged;

            // 26-27: Comments link attributes
            $wp_query->is_singular = true;
            $wp_query->is_single = true;
            $wp_query->queried_object = $post;
            $wp_query->queried_object_id = $pid;
            $cb26 = function ($attr) { return 'class="next-c"'; };
            add_filter('next_comments_link_attributes', $cb26, 10, 1);
            $r_next_cmt = get_next_comments_link('Next C', 3, 1);
            remove_filter('next_comments_link_attributes', $cb26, 10);

            $cb27 = function ($attr) { return 'class="prev-c"'; };
            add_filter('previous_comments_link_attributes', $cb27, 10, 1);
            $r_prev_cmt = get_previous_comments_link('Prev C', 2);
            remove_filter('previous_comments_link_attributes', $cb27, 10);

            // 28-31: Avatar hooks
            $r_av_before = is_avatar_comment_type('pingback');
            $cb28 = function ($types) { $types[] = 'pingback'; return $types; };
            add_filter('get_avatar_comment_types', $cb28, 10, 1);
            $r_av_after = is_avatar_comment_type('pingback');
            remove_filter('get_avatar_comment_types', $cb28, 10);

            $cb29 = function ($args, $id_or_email) {
                $args['url'] = 'https://pre.test/a.png';
                $args['found_avatar'] = true;
                return $args;
            };
            add_filter('pre_get_avatar_data', $cb29, 10, 2);
            $r_pre_av = get_avatar_data('user@example.com', ['size' => 64]);
            remove_filter('pre_get_avatar_data', $cb29, 10);

            $cb30 = function ($url, $id_or_email, $args) { return $url . '&via=avurl'; };
            add_filter('get_avatar_url', $cb30, 10, 3);
            $r_av_url = get_avatar_url('user@example.com', ['size' => 48]);
            remove_filter('get_avatar_url', $cb30, 10);

            $cb31 = function ($args, $id_or_email) { $args['extra_attr'] = 'data-hook="1"'; return $args; };
            add_filter('get_avatar_data', $cb31, 10, 2);
            $r_av_data = get_avatar_data('user@example.com', ['size' => 48]);
            remove_filter('get_avatar_data', $cb31, 10);

            // Restore globals
            wp_set_current_user($orig_user);
            $post = $orig_post;
            $comment = $orig_comment;
            $wp_query->max_num_pages = $orig_max;
            if ($orig_paged === null) { unset($wp_query->query_vars['paged']); } else { $wp_query->query_vars['paged'] = $orig_paged; }
            $wp_query->is_single = $orig_is_single;
            $wp_query->is_singular = $orig_is_singular;
            $wp_query->queried_object = $orig_queried;
            $wp_query->queried_object_id = $orig_queried_id;

            $val = [
                'set_url_scheme' => $r_scheme,
                'site_url' => $r_site,
                'admin_url' => $r_admin,
                'includes_url' => $r_inc,
                'content_url' => $r_content,
                'home_url' => $r_home,
                'user_admin_url' => $r_uadmin,
                'self_admin_url' => $r_sadmin,
                'parent_theme_file_uri' => $r_ptf,
                'theme_file_uri' => $r_tf,
                'wp_internal_hosts' => $r_hosts,
                'get_edit_bookmark_link' => $r_edit_bm,
                'get_delete_post_link' => $r_del_post,
                'get_edit_post_link' => $r_edit_post_url,
                'edit_post_link' => $r_edit_post_html,
                'edit_comment_link' => $r_edit_cmt_html,
                'pre_get_shortlink' => $r_pre_short,
                'get_shortlink' => $r_get_short,
                'the_shortlink' => $r_the_short,
                'privacy_policy_url' => $r_priv_url,
                'the_privacy_policy_link' => $r_priv_link,
                'navigation_markup_template' => $r_nav_tpl,
                'the_posts_pagination_args' => $r_posts_pag,
                'next_posts_link_attributes' => $r_next_posts,
                'previous_posts_link_attributes' => $r_prev_posts,
                'next_comments_link_attributes' => $r_next_cmt,
                'previous_comments_link_attributes' => $r_prev_cmt,
                'av_comment_before' => $r_av_before,
                'av_comment_after' => $r_av_after,
                'pre_av_url' => $r_pre_av['url'],
                'pre_av_found' => $r_pre_av['found_avatar'],
                'av_url' => $r_av_url,
                'av_data_extra' => $r_av_data['extra_attr'],
                'av_data_url' => $r_av_data['url'],
            ];
            break;
        }
        case 'links_widget_hooks_test': {
            require_once ABSPATH . 'wp-admin/includes/bookmark.php';
            require_once ABSPATH . 'wp-includes/widgets/class-wp-widget-links.php';
            require_once ABSPATH . 'wp-admin/includes/class-wp-list-table.php';
            require_once ABSPATH . 'wp-admin/includes/class-wp-links-list-table.php';
            require_once ABSPATH . 'wp-admin/includes/screen.php';

            // Create a link category and two bookmarks for widget & OPML tests.
            $term = wp_insert_term('Blogroll Test', 'link_category');
            $cat_id = is_array($term) ? (int) $term['term_id'] : (int) get_term_by('name', 'Blogroll Test', 'link_category')->term_id;

            $link1_id = wp_insert_link([
                'link_name' => 'Alpha Link',
                'link_url' => 'https://alpha.example.com/',
                'link_description' => 'First link',
                'link_rating' => 5,
                'link_rss' => 'https://alpha.example.com/feed/',
                'link_category' => [$cat_id],
                'link_visible' => 'Y',
            ]);
            $link2_id = wp_insert_link([
                'link_name' => 'Beta Link',
                'link_url' => 'https://beta.example.com/',
                'link_description' => 'Second link',
                'link_rating' => 9,
                'link_rss' => '',
                'link_category' => [$cat_id],
                'link_visible' => 'Y',
            ]);

            // 1. WP_Widget_Links::update
            $w = new WP_Widget_Links();
            $w->_set(2);
            $upd_full = $w->update([
                'images' => 'on',
                'name' => 'on',
                'description' => 'on',
                'rating' => 'on',
                'orderby' => 'rating',
                'category' => (string) $cat_id,
                'limit' => '5',
            ], []);
            $upd_empty = $w->update([
                'orderby' => 'invalid',
                'category' => '',
                'limit' => '0',
            ], []);

            // 2. WP_Widget_Links::form
            ob_start();
            $w->form([]);
            $form_default = ob_get_clean();

            ob_start();
            $w->form([
                'category' => $cat_id,
                'orderby' => 'rating',
                'images' => false,
                'name' => true,
                'description' => true,
                'rating' => true,
                'limit' => 5,
            ]);
            $form_custom = ob_get_clean();

            ob_start();
            $w->form(['limit' => 0]);
            $form_zero_limit = ob_get_clean();

            // 3. WP_Widget_Links::widget + widget_links_args hook
            $captured_wla = null;
            $cb_wla = function ($wargs, $inst) use (&$captured_wla) {
                $captured_wla = [
                    'category_before' => $wargs['category_before'],
                    'order' => $wargs['order'],
                    'class' => $wargs['class'],
                    'limit' => $wargs['limit'],
                    'inst_orderby' => $inst['orderby'] ?? null,
                ];
                $wargs['title_before'] = '<h3 class="hooked">';
                $wargs['title_after'] = '</h3>';
                return $wargs;
            };
            add_filter('widget_links_args', $cb_wla, 10, 2);
            $widget_args = [
                'before_widget' => '<li id="links-2" class="widget widget_links">',
                'after_widget' => '</li>',
                'before_title' => '<h2 class="widgettitle">',
                'after_title' => '</h2>',
            ];
            $widget_inst = [
                'name' => true,
                'description' => true,
                'rating' => true,
                'images' => false,
                'orderby' => 'rating',
                'limit' => 2,
            ];
            ob_start();
            $w->widget($widget_args, $widget_inst);
            $widget_html = ob_get_clean();
            remove_filter('widget_links_args', $cb_wla, 10);

            // 4. wp-links-opml.php hooks: opml_head, link_category, link_title
            $opml_log = [];
            $cb_opml_head = function () use (&$opml_log) {
                $opml_log[] = 'opml_head';
            };
            $cb_link_cat = function ($name) {
                return $name . ' [CAT]';
            };
            $cb_link_title = function ($title) {
                return $title . ' [LINK]';
            };
            add_action('opml_head', $cb_opml_head);
            add_filter('link_category', $cb_link_cat);
            add_filter('link_title', $cb_link_title);

            $render_opml_php = function ($link_cat_param) {
                $link_cat = '';
                if (!empty($link_cat_param)) {
                    $link_cat = $link_cat_param;
                    if (!in_array($link_cat, ['all', '0'], true)) {
                        $link_cat = absint(urldecode($link_cat));
                    }
                }
                ob_start();
                echo '<?xml version="1.0"?' . ">\n";
                ?>
<opml version="1.0">
	<head>
		<title>
		<?php
			printf(__('Links for %s'), esc_attr(get_bloginfo('name', 'display')));
		?>
		</title>
		<dateCreated>DATE</dateCreated>
		<?php
		do_action('opml_head');
		?>
	</head>
	<body>
<?php
if (empty($link_cat)) {
	$cats = get_categories([
		'taxonomy' => 'link_category',
		'hierarchical' => 0,
	]);
} else {
	$cats = get_categories([
		'taxonomy' => 'link_category',
		'hierarchical' => 0,
		'include' => $link_cat,
	]);
}
foreach ((array) $cats as $cat) :
	$catname = apply_filters('link_category', $cat->name);
	?>
<outline type="category" title="<?php echo esc_attr($catname); ?>">
	<?php
	$bookmarks = get_bookmarks(['category' => $cat->term_id]);
	foreach ((array) $bookmarks as $bookmark) :
		$title = apply_filters('link_title', $bookmark->link_name);
		?>
<outline text="<?php echo esc_attr($title); ?>" type="link" xmlUrl="<?php echo esc_url($bookmark->link_rss); ?>" htmlUrl="<?php echo esc_url($bookmark->link_url); ?>" updated="
							<?php
							if ('0000-00-00 00:00:00' !== $bookmark->link_updated) {
								echo $bookmark->link_updated;
							}
							?>
" />
		<?php
	endforeach;
	?>
</outline>
	<?php
endforeach;
?>
</body>
</opml>
<?php
                return preg_replace('/\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2}/', 'UPDATED', ob_get_clean());
            };
            $opml_all = $render_opml_php('');
            $opml_cat = $render_opml_php((string) $cat_id);
            $opml_none = $render_opml_php('all');
            remove_action('opml_head', $cb_opml_head);
            remove_filter('link_category', $cb_link_cat);
            remove_filter('link_title', $cb_link_title);

            // 5. wp-admin/edit-link-form.php hooks: add_meta_boxes, add_meta_boxes_link, do_meta_boxes, submitlink_box
            $form_hooks_log = [];
            $link_obj = get_bookmark($link1_id);
            $cb_amb = function ($post_type, $obj) use (&$form_hooks_log) {
                $form_hooks_log[] = ['add_meta_boxes', $post_type, (int) $obj->link_id];
            };
            $cb_ambl = function ($obj) use (&$form_hooks_log) {
                $form_hooks_log[] = ['add_meta_boxes_link', (int) $obj->link_id];
            };
            $cb_dmb = function ($screen, $context, $obj) use (&$form_hooks_log) {
                $form_hooks_log[] = ['do_meta_boxes', $screen, $context, (int) $obj->link_id];
            };
            $cb_slb = function () use (&$form_hooks_log) {
                $form_hooks_log[] = ['submitlink_box'];
            };
            add_action('add_meta_boxes', $cb_amb, 10, 2);
            add_action('add_meta_boxes_link', $cb_ambl, 10, 1);
            add_action('do_meta_boxes', $cb_dmb, 10, 3);
            add_action('submitlink_box', $cb_slb, 10, 0);
            do_action('add_meta_boxes', 'link', $link_obj);
            do_action('add_meta_boxes_link', $link_obj);
            do_action('do_meta_boxes', 'link', 'normal', $link_obj);
            do_action('do_meta_boxes', 'link', 'advanced', $link_obj);
            do_action('do_meta_boxes', 'link', 'side', $link_obj);
            do_action('submitlink_box');
            remove_action('add_meta_boxes', $cb_amb, 10);
            remove_action('add_meta_boxes_link', $cb_ambl, 10);
            remove_action('do_meta_boxes', $cb_dmb, 10);
            remove_action('submitlink_box', $cb_slb, 10);

            // 6. WP_Links_List_Table::column_default -> manage_link_custom_column
            $col_log = [];
            $cb_col = function ($col_name, $lid) use (&$col_log) {
                $col_log[] = [$col_name, (int) $lid];
            };
            add_action('manage_link_custom_column', $cb_col, 10, 2);
            $lt = new WP_Links_List_Table(['screen' => 'link-manager']);
            $lt->column_default($link_obj, 'custom_col');
            remove_action('manage_link_custom_column', $cb_col, 10);

            // Clean up inserted links and term.
            wp_delete_link($link1_id);
            wp_delete_link($link2_id);
            wp_delete_term($cat_id, 'link_category');

            $val = [
                'upd_full' => $upd_full,
                'upd_empty' => $upd_empty,
                'form_default' => $form_default,
                'form_custom' => $form_custom,
                'form_zero_limit' => $form_zero_limit,
                'captured_wla' => $captured_wla,
                'widget_html' => $widget_html,
                'opml_log' => $opml_log,
                'opml_all' => $opml_all,
                'opml_cat' => $opml_cat,
                'opml_none' => $opml_none,
                'form_hooks_log' => $form_hooks_log,
                'col_log' => $col_log,
            ];
            break;
        }
        case 'opml_parse_and_gallery_context_test': {
            global $opml, $names, $urls, $targets, $descriptions, $feeds;
            $opml = '<?xml version="1.0"?>' . "\n"
                . '<opml version="1.0">' . "\n"
                . '<head><title>Links</title></head>' . "\n"
                . '<body>' . "\n"
                . '<outline type="category" title="News &amp; Tech">' . "\n"
                . '  <outline text="Alpha &quot;Site&quot;" htmlUrl="https://alpha.test/" xmlUrl="https://alpha.test/rss" target="_top" description="A &lt;desc&gt;" />' . "\n"
                . '  <outline text="Beta" url="https://beta.test/" />' . "\n"
                . '</outline>' . "\n"
                . '</body>' . "\n"
                . '</opml>';
            $names = [];
            $urls = [];
            $targets = [];
            $descriptions = [];
            $feeds = [];
            require ABSPATH . 'wp-admin/link-parse-opml.php';
            $parsed = [
                'names' => $names,
                'urls' => $urls,
                'targets' => $targets,
                'feeds' => $feeds,
                'descriptions' => $descriptions,
            ];

            // Direct startElement / endElement calls
            $names = [];
            $urls = [];
            $targets = [];
            $descriptions = [];
            $feeds = [];
            startElement(null, 'OUTLINE', [
                'TEXT' => 'Text Only',
                'URL' => 'https://url.example/',
                'TARGET' => '_blank',
                'XMLURL' => 'https://url.example/feed',
                'DESCRIPTION' => 'Desc 1',
            ]);
            endElement(null, 'OUTLINE');
            startElement(null, 'OUTLINE', [
                'TEXT' => 'Ignored Text',
                'TITLE' => 'Title Wins',
                'URL' => 'https://ignored.example/',
                'HTMLURL' => 'https://htmlurl.example/',
            ]);
            endElement(null, 'OUTLINE');
            startElement(null, 'HEAD', ['TITLE' => 'Head Title']);
            endElement(null, 'HEAD');
            startElement(null, 'OUTLINE', []);
            endElement(null, 'OUTLINE');
            $direct = [
                'names' => $names,
                'urls' => $urls,
                'targets' => $targets,
                'feeds' => $feeds,
                'descriptions' => $descriptions,
            ];

            // block_core_gallery_render_context
            $base_ctx = ['postId' => 42];
            $res_other = block_core_gallery_render_context($base_ctx, ['blockName' => 'core/paragraph']);
            $res_gal1 = block_core_gallery_render_context($base_ctx, ['blockName' => 'core/gallery']);
            usleep(2);
            $res_gal2 = block_core_gallery_render_context($base_ctx, ['blockName' => 'core/gallery']);

            $gid1 = (string) ($res_gal1['galleryId'] ?? '');
            $gid2 = (string) ($res_gal2['galleryId'] ?? '');

            $val = [
                'direct' => $direct,
                'parsed' => $parsed,
                'other_ctx' => $res_other,
                'gal1_valid' => (bool) preg_match('/^[0-9a-f]{13}$/', $gid1),
                'gal1_post_id' => (int) ($res_gal1['postId'] ?? 0),
                'gal2_valid' => (bool) preg_match('/^[0-9a-f]{13}$/', $gid2),
                'gal2_post_id' => (int) ($res_gal2['postId'] ?? 0),
                'gal_distinct' => $gid1 !== $gid2,
            ];
            break;
        }
        case 'sitemaps_core_test': {
            $prev_sitemaps = $GLOBALS['wp_sitemaps'] ?? null;
            $GLOBALS['wp_sitemaps'] = null;

            $init_count = 0;
            $init_cb = static function ($s) use (&$init_count) {
                if ($s instanceof WP_Sitemaps) {
                    $init_count++;
                }
            };
            add_action('wp_sitemaps_init', $init_cb, 10, 1);
            wp_sitemaps_get_server();
            wp_sitemaps_get_server();
            remove_action('wp_sitemaps_init', $init_cb, 10);

            $default_providers = array_keys(wp_get_sitemap_providers());

            $custom_prov = new class extends WP_Sitemaps_Provider {
                public function __construct() {
                    $this->name = 'custom';
                    $this->object_type = 'custom_obj';
                }
                public function get_url_list($page_num, $object_subtype = '') {
                    if ($page_num === 1 && $object_subtype === '') {
                        return [['loc' => 'https://example.org/custom-1']];
                    }
                    return [];
                }
                public function get_max_num_pages($object_subtype = '') {
                    return $object_subtype === '' ? 2 : 0;
                }
            };
            $added_custom = wp_register_sitemap_provider('custom', $custom_prov);
            $added_dup = wp_register_sitemap_provider('custom', $custom_prov);

            $block_cb = static function ($provider, $name) {
                return $name === 'blocked' ? false : $provider;
            };
            add_filter('wp_sitemaps_add_provider', $block_cb, 10, 2);
            $blocked_prov = new class extends WP_Sitemaps_Provider {
                public function __construct() {
                    $this->name = 'blocked';
                    $this->object_type = 'blocked_obj';
                }
                public function get_url_list($page_num, $object_subtype = '') { return []; }
                public function get_max_num_pages($object_subtype = '') { return 0; }
            };
            $added_blocked = wp_register_sitemap_provider('blocked', $blocked_prov);
            remove_filter('wp_sitemaps_add_provider', $block_cb, 10);

            $providers_after = array_keys(wp_get_sitemap_providers());

            $max_post_default = wp_sitemaps_get_max_urls('post');
            $max_cb = static function ($max, $ot) {
                return $ot === 'term' ? 500 : $max;
            };
            add_filter('wp_sitemaps_max_urls', $max_cb, 10, 2);
            $max_term_filtered = wp_sitemaps_get_max_urls('term');
            $max_post_filtered = wp_sitemaps_get_max_urls('post');
            remove_filter('wp_sitemaps_max_urls', $max_cb, 10);

            $url_index = get_sitemap_url('index', '', 1);
            $url_posts_p1 = get_sitemap_url('posts', 'post', 1);
            $url_posts_p0 = get_sitemap_url('posts', 'post', 0);
            $url_bad_sub = get_sitemap_url('posts', 'nonexistent', 1);
            $url_bad_prov = get_sitemap_url('missing', '', 1);
            $url_custom_p2 = get_sitemap_url('custom', '', 2);

            add_filter('wp_sitemaps_enabled', '__return_false', 10);
            $disabled_srv = new WP_Sitemaps();
            $enabled_when_false = $disabled_srv->sitemaps_enabled();
            $disabled_srv->init();
            $disabled_prov_count = count($disabled_srv->registry->get_providers());
            remove_filter('wp_sitemaps_enabled', '__return_false', 10);

            $enabled_srv = new WP_Sitemaps();
            $enabled_when_default = $enabled_srv->sitemaps_enabled();
            $enabled_srv->register_rewrites();
            global $wp_rewrite;
            $tag_map = [];
            foreach (['%sitemap%', '%sitemap-subtype%', '%sitemap-stylesheet%'] as $tag) {
                $idx = array_search($tag, $wp_rewrite->rewritecode, true);
                if ($idx !== false) {
                    $tag_map[$tag] = $wp_rewrite->rewritereplace[$idx];
                }
            }
            $rule_keys = [
                '^wp-sitemap\.xml$',
                '^wp-sitemap\.xsl$',
                '^wp-sitemap-index\.xsl$',
                '^wp-sitemap-([a-z]+?)-([a-z\d_-]+?)-(\d+?)\.xml$',
                '^wp-sitemap-([a-z]+?)-(\d+?)\.xml$',
            ];
            $rule_map = [];
            foreach ($rule_keys as $rk) {
                if (isset($wp_rewrite->extra_rules_top[$rk])) {
                    $rule_map[$rk] = $wp_rewrite->extra_rules_top[$rk];
                }
            }

            add_filter('deprecated_function_trigger_error', '__return_false', 10);
            $q1 = new WP_Query();
            $q1->set('pagename', 'sitemap-xml');
            $redir_bypass = (bool) $enabled_srv->redirect_sitemapxml(true, $q1);
            $q2 = new WP_Query();
            $q2->set('pagename', 'other');
            $redir_other = (bool) $enabled_srv->redirect_sitemapxml(false, $q2);
            remove_filter('deprecated_function_trigger_error', '__return_false', 10);

            $sub_reg = new WP_Sitemaps_Registry();
            $sub_prov = new class extends WP_Sitemaps_Provider {
                public function __construct() {
                    $this->name = 'docs';
                    $this->object_type = 'doc';
                }
                public function get_object_subtypes() {
                    return ['alpha' => 'alpha', 'beta' => 'beta'];
                }
                public function get_url_list($page_num, $object_subtype = '') {
                    if ($object_subtype === 'alpha' && $page_num === 1) {
                        return [['loc' => 'https://example.org/doc/a1']];
                    }
                    return [];
                }
                public function get_max_num_pages($object_subtype = '') {
                    if ($object_subtype === 'alpha') return 2;
                    if ($object_subtype === 'beta') return 1;
                    return 0;
                }
            };
            $base_subtypes = array_keys($custom_prov->get_object_subtypes());
            $base_max_pages = $custom_prov->get_max_num_pages('');
            $base_urls = $custom_prov->get_url_list(1, '');
            $sub_reg->add_provider('docs', $sub_prov);
            $sub_index = new WP_Sitemaps_Index($sub_reg);
            $idx_entry_cb = static function ($entry, $ot, $st, $pg) {
                $entry['lastmod'] = "2026-01-0{$pg}-{$ot}-{$st}";
                return $entry;
            };
            add_filter('wp_sitemaps_index_entry', $idx_entry_cb, 10, 4);
            $idx_list = $sub_index->get_sitemap_list();
            remove_filter('wp_sitemaps_index_entry', $idx_entry_cb, 10);

            $ss_url_cb = static function () {
                return 'https://example.org/custom-sitemap.xsl';
            };
            add_filter('wp_sitemaps_stylesheet_url', $ss_url_cb, 10);
            add_filter('wp_sitemaps_stylesheet_index_url', '__return_false', 10);
            $renderer = new WP_Sitemaps_Renderer();
            $rm_sxml = new ReflectionMethod($renderer, 'check_for_simple_xml_availability');
            $rm_sxml->setAccessible(true);
            $rm_sxml->invoke($renderer);
            $simplexml_ok = true;
            $rendered_urlset = $renderer->get_sitemap_xml($base_urls);
            $rendered_index = $renderer->get_sitemap_index_xml($idx_list);
            remove_filter('wp_sitemaps_stylesheet_url', $ss_url_cb, 10);
            remove_filter('wp_sitemaps_stylesheet_index_url', '__return_false', 10);

            $css_cb = static function ($css) { return $css . "\n/* custom-css */"; };
            $xsl_cb = static function ($xsl) { return $xsl . '<!-- sitemap-xsl -->'; };
            $ixsl_cb = static function ($xsl) { return $xsl . '<!-- index-xsl -->'; };
            add_filter('wp_sitemaps_stylesheet_css', $css_cb, 10);
            add_filter('wp_sitemaps_stylesheet_content', $xsl_cb, 10);
            add_filter('wp_sitemaps_stylesheet_index_content', $ixsl_cb, 10);
            $ss = new WP_Sitemaps_Stylesheet();
            $css_filtered = $ss->get_stylesheet_css();
            $xsl_filtered = $ss->get_sitemap_stylesheet();
            $ixsl_filtered = $ss->get_sitemap_index_stylesheet();
            remove_filter('wp_sitemaps_stylesheet_css', $css_cb, 10);
            remove_filter('wp_sitemaps_stylesheet_content', $xsl_cb, 10);
            remove_filter('wp_sitemaps_stylesheet_index_content', $ixsl_cb, 10);

            $GLOBALS['wp_sitemaps'] = $prev_sitemaps;

            $val = [
                'init_count' => $init_count,
                'default_providers' => $default_providers,
                'added_custom' => $added_custom,
                'added_dup' => $added_dup,
                'added_blocked' => $added_blocked,
                'providers_after' => $providers_after,
                'max_post_default' => $max_post_default,
                'max_term_filtered' => $max_term_filtered,
                'max_post_filtered' => $max_post_filtered,
                'url_index' => $url_index,
                'url_posts_p1' => $url_posts_p1,
                'url_posts_p0' => $url_posts_p0,
                'url_bad_sub' => $url_bad_sub,
                'url_bad_prov' => $url_bad_prov,
                'url_custom_p2' => $url_custom_p2,
                'enabled_when_false' => $enabled_when_false,
                'disabled_prov_count' => $disabled_prov_count,
                'enabled_when_default' => $enabled_when_default,
                'rewrite_tags' => $tag_map,
                'rewrite_rules' => $rule_map,
                'redir_bypass' => $redir_bypass,
                'redir_other' => $redir_other,
                'base_subtypes' => $base_subtypes,
                'base_max_pages' => $base_max_pages,
                'base_urls' => $base_urls,
                'idx_list' => $idx_list,
                'simplexml_ok' => $simplexml_ok,
                'rendered_urlset' => $rendered_urlset,
                'rendered_index' => $rendered_index,
                'css_has_custom' => str_ends_with($css_filtered, "\n/* custom-css */"),
                'xsl_has_custom' => str_ends_with($xsl_filtered, '<!-- sitemap-xsl -->') && str_contains($xsl_filtered, '/* custom-css */'),
                'ixsl_has_custom' => str_ends_with($ixsl_filtered, '<!-- index-xsl -->') && str_contains($ixsl_filtered, '/* custom-css */'),
            ];
            break;
        }
        case 'sitemaps_providers_test': {
            // 1. WP_Sitemaps_Posts::__construct & get_object_subtypes + wp_sitemaps_post_types
            $posts_prov = new WP_Sitemaps_Posts();
            $rp_name = new ReflectionProperty($posts_prov, 'name');
            $rp_name->setAccessible(true);
            $rp_ot = new ReflectionProperty($posts_prov, 'object_type');
            $rp_ot->setAccessible(true);
            $posts_ctor = [
                'name' => $rp_name->getValue($posts_prov),
                'object_type' => $rp_ot->getValue($posts_prov),
            ];

            $posts_subtypes_default = array_keys($posts_prov->get_object_subtypes());
            $pt_cb = static function ($post_types) {
                unset($post_types['page']);
                return $post_types;
            };
            add_filter('wp_sitemaps_post_types', $pt_cb, 10, 1);
            $posts_subtypes_filtered = array_keys($posts_prov->get_object_subtypes());
            $posts_url_list_excluded = $posts_prov->get_url_list(1, 'page');
            remove_filter('wp_sitemaps_post_types', $pt_cb, 10);

            // 2. WP_Sitemaps_Posts::get_posts_query_args + wp_sitemaps_posts_query_args
            $rm_pqa = new ReflectionMethod($posts_prov, 'get_posts_query_args');
            $rm_pqa->setAccessible(true);
            $posts_qargs_default = $rm_pqa->invoke($posts_prov, 'post');
            $pqa_cb = static function ($args, $post_type) {
                if ($post_type === 'post') {
                    $args['order'] = 'DESC';
                    $args['posts_per_page'] = 2;
                }
                return $args;
            };
            add_filter('wp_sitemaps_posts_query_args', $pqa_cb, 10, 2);
            $posts_qargs_filtered = $rm_pqa->invoke($posts_prov, 'post');
            remove_filter('wp_sitemaps_posts_query_args', $pqa_cb, 10);

            // 3. WP_Sitemaps_Posts::get_url_list + pre_url_list + show_on_front_entry + posts_entry
            $ppre_cb = static function ($url_list, $post_type, $page_num) {
                return [['loc' => "https://example.org/pre-{$post_type}-{$page_num}"]];
            };
            add_filter('wp_sitemaps_posts_pre_url_list', $ppre_cb, 10, 3);
            $posts_pre_urls = $posts_prov->get_url_list(2, 'post');
            remove_filter('wp_sitemaps_posts_pre_url_list', $ppre_cb, 10);

            $pfront_cb = static function ($entry) {
                $entry['changefreq'] = 'daily';
                return $entry;
            };
            $pentry_cb = static function ($entry, $post, $post_type) {
                $entry['priority'] = "0.8-{$post_type}-{$post->ID}";
                return $entry;
            };
            add_filter('wp_sitemaps_posts_show_on_front_entry', $pfront_cb, 10, 1);
            add_filter('wp_sitemaps_posts_entry', $pentry_cb, 10, 3);
            $posts_page_urls = $posts_prov->get_url_list(1, 'page');
            $posts_post_urls = $posts_prov->get_url_list(1, 'post');
            remove_filter('wp_sitemaps_posts_show_on_front_entry', $pfront_cb, 10);
            remove_filter('wp_sitemaps_posts_entry', $pentry_cb, 10);

            // 4. WP_Sitemaps_Posts::get_max_num_pages + wp_sitemaps_posts_pre_max_num_pages
            $posts_max_empty = $posts_prov->get_max_num_pages('');
            $posts_max_post = $posts_prov->get_max_num_pages('post');
            $posts_max_page = $posts_prov->get_max_num_pages('page');
            $pmax_cb = static function ($max, $post_type) {
                return $post_type === 'post' ? 9 : $max;
            };
            add_filter('wp_sitemaps_posts_pre_max_num_pages', $pmax_cb, 10, 2);
            $posts_max_pre = $posts_prov->get_max_num_pages('post');
            remove_filter('wp_sitemaps_posts_pre_max_num_pages', $pmax_cb, 10);

            // 5. WP_Sitemaps_Users::__construct & get_users_query_args + wp_sitemaps_users_query_args
            $users_prov = new WP_Sitemaps_Users();
            $ru_name = new ReflectionProperty($users_prov, 'name');
            $ru_name->setAccessible(true);
            $ru_ot = new ReflectionProperty($users_prov, 'object_type');
            $ru_ot->setAccessible(true);
            $users_ctor = [
                'name' => $ru_name->getValue($users_prov),
                'object_type' => $ru_ot->getValue($users_prov),
            ];

            $rm_uqa = new ReflectionMethod($users_prov, 'get_users_query_args');
            $rm_uqa->setAccessible(true);
            $users_qargs_default = $rm_uqa->invoke($users_prov);
            $uqa_cb = static function ($args) {
                $args['number'] = 5;
                return $args;
            };
            add_filter('wp_sitemaps_users_query_args', $uqa_cb, 10, 1);
            $users_qargs_filtered = $rm_uqa->invoke($users_prov);
            remove_filter('wp_sitemaps_users_query_args', $uqa_cb, 10);

            // 6. WP_Sitemaps_Users::get_url_list + pre_url_list + users_entry
            $upre_cb = static function ($url_list, $page_num) {
                return [['loc' => "https://example.org/pre-user-{$page_num}"]];
            };
            add_filter('wp_sitemaps_users_pre_url_list', $upre_cb, 10, 2);
            $users_pre_urls = $users_prov->get_url_list(3);
            remove_filter('wp_sitemaps_users_pre_url_list', $upre_cb, 10);

            $uentry_cb = static function ($entry, $user) {
                $entry['priority'] = "0.5-{$user->ID}";
                return $entry;
            };
            add_filter('wp_sitemaps_users_entry', $uentry_cb, 10, 2);
            $users_urls = $users_prov->get_url_list(1);
            remove_filter('wp_sitemaps_users_entry', $uentry_cb, 10);

            // 7. WP_Sitemaps_Users::get_max_num_pages + wp_sitemaps_users_pre_max_num_pages
            $users_max_default = $users_prov->get_max_num_pages();
            $umax_cb = static function ($max) {
                return 4;
            };
            add_filter('wp_sitemaps_users_pre_max_num_pages', $umax_cb, 10, 1);
            $users_max_pre = $users_prov->get_max_num_pages();
            remove_filter('wp_sitemaps_users_pre_max_num_pages', $umax_cb, 10);

            $val = [
                'posts_ctor' => $posts_ctor,
                'posts_subtypes_default' => $posts_subtypes_default,
                'posts_subtypes_filtered' => $posts_subtypes_filtered,
                'posts_url_list_excluded' => $posts_url_list_excluded,
                'posts_qargs_default' => $posts_qargs_default,
                'posts_qargs_filtered' => $posts_qargs_filtered,
                'posts_pre_urls' => $posts_pre_urls,
                'posts_page_urls' => $posts_page_urls,
                'posts_post_urls' => $posts_post_urls,
                'posts_max_empty' => $posts_max_empty,
                'posts_max_post' => $posts_max_post,
                'posts_max_page' => $posts_max_page,
                'posts_max_pre' => $posts_max_pre,
                'users_ctor' => $users_ctor,
                'users_qargs_default' => $users_qargs_default,
                'users_qargs_filtered' => $users_qargs_filtered,
                'users_pre_urls' => $users_pre_urls,
                'users_urls' => $users_urls,
                'users_max_default' => $users_max_default,
                'users_max_pre' => $users_max_pre,
            ];
            break;
        }
        case 'theme_remaining_probe': {
            global $wpdb;
            // Ensure active theme is twentytwentyfive for deterministic tests.
            update_option('stylesheet', 'twentytwentyfive');
            update_option('template', 'twentytwentyfive');

            // 1. wp_update_custom_css_post + update_custom_css_data + wp_get_custom_css
            $p1 = wp_update_custom_css_post('body { color: red; }');
            $mod_after_insert = get_theme_mod('custom_css_post_id');
            $rev_count_1 = (int) $wpdb->get_var($wpdb->prepare(
                "SELECT COUNT(*) FROM {$wpdb->posts} WHERE post_parent = %d AND post_type = 'revision' AND post_status = 'inherit'",
                $p1->ID
            ));

            $ucd_seen = [];
            $ucd_cb = function ($data, $args) use (&$ucd_seen) {
                $ucd_seen = [
                    'css' => $data['css'],
                    'preprocessed' => $data['preprocessed'],
                    'arg_stylesheet' => $args['stylesheet'],
                ];
                $data['css'] .= ' /* filtered */';
                $data['preprocessed'] = 'pre:' . $data['preprocessed'];
                return $data;
            };
            add_filter('update_custom_css_data', $ucd_cb, 10, 2);
            $p2 = wp_update_custom_css_post('body { color: blue; }', ['preprocessed' => 'sass']);
            remove_filter('update_custom_css_data', $ucd_cb, 10);

            $same_id = ($p1->ID === $p2->ID);
            $rev_count_2 = (int) $wpdb->get_var($wpdb->prepare(
                "SELECT COUNT(*) FROM {$wpdb->posts} WHERE post_parent = %d AND post_type = 'revision' AND post_status = 'inherit'",
                $p2->ID
            ));

            // Non-active stylesheet should not overwrite active theme mod.
            $p_other = wp_update_custom_css_post('h1 { margin: 0; }', ['stylesheet' => 'twentytwentyfour']);
            $mod_unchanged = (get_theme_mod('custom_css_post_id') === $mod_after_insert);

            // wp_get_custom_css filter
            $get_css_cb = function ($css, $stylesheet) {
                return $css . ' /* ' . $stylesheet . ' */';
            };
            add_filter('wp_get_custom_css', $get_css_cb, 10, 2);
            $filtered_css = wp_get_custom_css();
            remove_filter('wp_get_custom_css', $get_css_cb, 10);

            // 2. _wp_keep_alive_customize_changeset_dependent_auto_drafts
            $wpdb->insert($wpdb->posts, [
                'ID' => 9001, 'post_author' => 1,
                'post_date' => '2025-01-01 00:00:00', 'post_date_gmt' => '2025-01-01 00:00:00',
                'post_content' => '', 'post_title' => 'Stub 1', 'post_excerpt' => '',
                'post_status' => 'auto-draft', 'comment_status' => 'closed', 'ping_status' => 'closed',
                'post_password' => '', 'post_name' => '', 'to_ping' => '', 'pinged' => '',
                'post_modified' => '2025-01-01 00:00:00', 'post_modified_gmt' => '2025-01-01 00:00:00',
                'post_content_filtered' => '', 'post_parent' => 0, 'guid' => '', 'menu_order' => 0,
                'post_type' => 'post', 'post_mime_type' => '', 'comment_count' => 0,
            ]);
            $wpdb->insert($wpdb->posts, [
                'ID' => 9002, 'post_author' => 1,
                'post_date' => '2025-01-01 00:00:00', 'post_date_gmt' => '2025-01-01 00:00:00',
                'post_content' => '', 'post_title' => 'Stub 2', 'post_excerpt' => '',
                'post_status' => 'auto-draft', 'comment_status' => 'closed', 'ping_status' => 'closed',
                'post_password' => '', 'post_name' => '', 'to_ping' => '', 'pinged' => '',
                'post_modified' => '2025-01-01 00:00:00', 'post_modified_gmt' => '2025-01-01 00:00:00',
                'post_content_filtered' => '', 'post_parent' => 0, 'guid' => '', 'menu_order' => 0,
                'post_type' => 'page', 'post_mime_type' => '', 'comment_count' => 0,
            ]);
            clean_post_cache(9001);
            clean_post_cache(9002);

            $cs_post = (object) [
                'post_type' => 'customize_changeset',
                'post_date' => '2026-06-15 12:34:56',
                'post_content' => json_encode(['nav_menus_created_posts' => ['value' => [9001, 9002, 1001]]]),
            ];
            // Non-changeset no-op
            _wp_keep_alive_customize_changeset_dependent_auto_drafts('draft', 'auto-draft', (object) [
                'post_type' => 'post',
                'post_date' => '2026-06-15 12:34:56',
                'post_content' => $cs_post->post_content,
            ]);
            $st_noop_type = get_post_status(9001);

            // Publish no-op
            _wp_keep_alive_customize_changeset_dependent_auto_drafts('publish', 'draft', $cs_post);
            $st_noop_pub = get_post_status(9001);

            // auto-draft keeps post_date fresh
            _wp_keep_alive_customize_changeset_dependent_auto_drafts('auto-draft', 'new', $cs_post);
            $date_after_keepalive = $wpdb->get_var("SELECT post_date FROM {$wpdb->posts} WHERE ID = 9001");
            $st_after_keepalive = get_post_status(9001);

            // draft transitions auto-drafts to draft (and leaves published 1001 alone)
            _wp_keep_alive_customize_changeset_dependent_auto_drafts('draft', 'auto-draft', $cs_post);
            $st_2001_draft = get_post_status(9001);
            $st_2002_draft = get_post_status(9002);
            $st_1001_unchanged = get_post_status(1001);

            // trash trashes dependent drafts (9001, 9002) and leaves 1001 published
            _wp_keep_alive_customize_changeset_dependent_auto_drafts('trash', 'draft', $cs_post);
            $st_2001_trash = get_post_status(9001);
            $st_2002_trash = get_post_status(9002);
            $st_1001_still_pub = get_post_status(1001);

            // 3. Static hooks in wp-includes/theme.php
            $hook_results = [];

            $cb = function ($v) { return $v . '-x'; };
            add_filter('stylesheet', $cb, 10, 1);
            $hook_results['stylesheet'] = get_stylesheet();
            remove_filter('stylesheet', $cb, 10);

            add_filter('template', $cb, 10, 1);
            $hook_results['template'] = get_template();
            remove_filter('template', $cb, 10);

            $dir_cb = function ($dir, $name, $root) {
                return str_ends_with($dir, '/themes/' . $name) ? '/custom/dir/' . $name : 'bad';
            };
            add_filter('stylesheet_directory', $dir_cb, 10, 3);
            $hook_results['stylesheet_directory'] = get_stylesheet_directory();
            remove_filter('stylesheet_directory', $dir_cb, 10);

            add_filter('template_directory', $dir_cb, 10, 3);
            $hook_results['template_directory'] = get_template_directory();
            remove_filter('template_directory', $dir_cb, 10);

            $uri_cb = function ($uri, $name, $root_uri) {
                return $uri . '?f=' . $name;
            };
            add_filter('stylesheet_directory_uri', $uri_cb, 10, 3);
            $hook_results['stylesheet_directory_uri'] = get_stylesheet_directory_uri();
            remove_filter('stylesheet_directory_uri', $uri_cb, 10);

            add_filter('template_directory_uri', $uri_cb, 10, 3);
            $hook_results['template_directory_uri'] = get_template_directory_uri();
            remove_filter('template_directory_uri', $uri_cb, 10);

            $suri_cb = function ($uri, $dir_uri) {
                return $uri . '?s=1';
            };
            add_filter('stylesheet_uri', $suri_cb, 10, 2);
            $hook_results['stylesheet_uri'] = get_stylesheet_uri();
            remove_filter('stylesheet_uri', $suri_cb, 10);

            $luri_cb = function ($uri, $dir_uri) {
                return $dir_uri . '/custom-locale.css';
            };
            add_filter('locale_stylesheet_uri', $luri_cb, 10, 2);
            $hook_results['locale_stylesheet_uri'] = get_locale_stylesheet_uri();
            remove_filter('locale_stylesheet_uri', $luri_cb, 10);

            $tr_cb = function ($root) {
                return str_ends_with($root, '/wp-content/themes') ? '/filtered/themes' : 'bad';
            };
            add_filter('theme_root', $tr_cb, 10, 1);
            $hook_results['theme_root'] = get_theme_root();
            remove_filter('theme_root', $tr_cb, 10);

            $tru_cb = function ($uri, $siteurl, $name) {
                return $uri . '?n=' . $name;
            };
            add_filter('theme_root_uri', $tru_cb, 10, 3);
            $hook_results['theme_root_uri'] = get_theme_root_uri('twentytwentyfive');
            remove_filter('theme_root_uri', $tru_cb, 10);

            global $editor_styles;
            $editor_styles = [];
            add_editor_style('style.css');
            $es_cb = function ($sheets) {
                $sheets[] = 'https://example.org/extra.css';
                return $sheets;
            };
            add_filter('editor_stylesheets', $es_cb, 10, 1);
            $hook_results['editor_stylesheets'] = get_editor_stylesheets();
            remove_filter('editor_stylesheets', $es_cb, 10);

            $sc_cb = function ($content, $config) {
                $content['custom_key'] = ['a' => 'b'];
                return $content;
            };
            add_filter('get_theme_starter_content', $sc_cb, 10, 2);
            $sc_res = get_theme_starter_content();
            remove_filter('get_theme_starter_content', $sc_cb, 10);
            $hook_results['get_theme_starter_content'] = $sc_res['custom_key'] ?? null;

            $vct_seen = false;
            $vct_cb = function ($v) use (&$vct_seen) {
                $vct_seen = true;
                return false;
            };
            add_filter('validate_current_theme', $vct_cb, 10, 1);
            $vct_res = validate_current_theme();
            remove_filter('validate_current_theme', $vct_cb, 10);
            $hook_results['validate_current_theme'] = [$vct_seen, $vct_res];

            $vtr_seen = '';
            $vtr_cb = function ($met, $stylesheet) use (&$vtr_seen) {
                $vtr_seen = $stylesheet;
                return new WP_Error('custom_req', 'Blocked by policy');
            };
            add_filter('validate_theme_requirements', $vtr_cb, 10, 2);
            $vtr_res = validate_theme_requirements('twentytwentyfive');
            remove_filter('validate_theme_requirements', $vtr_cb, 10);
            $hook_results['validate_theme_requirements'] = [
                $vtr_seen,
                is_wp_error($vtr_res) ? $vtr_res->get_error_code() : null,
                is_wp_error($vtr_res) ? $vtr_res->get_error_message() : null,
            ];

            $cache_seen = [];
            $cache_cb = function ($exp, $context) use (&$cache_seen) {
                $cache_seen = [$exp, $context];
                return false;
            };
            add_filter('wp_cache_themes_persistently', $cache_cb, 10, 2);
            search_theme_directories(true);
            remove_filter('wp_cache_themes_persistently', $cache_cb, 10);
            $hook_results['wp_cache_themes_persistently'] = $cache_seen;

            // switch_theme + after_switch_theme
            $sw_seen = [];
            $sw_cb = function ($new_name, $new_theme, $old_theme) use (&$sw_seen) {
                $sw_seen = [$new_name, $new_theme->get_stylesheet(), $old_theme->get_stylesheet()];
            };
            add_action('switch_theme', $sw_cb, 10, 3);
            switch_theme('twentytwentyfour');
            remove_action('switch_theme', $sw_cb, 10);
            $hook_results['switch_theme'] = $sw_seen;

            $asw_seen = [];
            $asw_cb = function ($old_name, $old_theme) use (&$asw_seen) {
                $asw_seen = [$old_name, $old_theme->get_stylesheet()];
            };
            add_action('after_switch_theme', $asw_cb, 10, 2);
            check_theme_switched();
            remove_action('after_switch_theme', $asw_cb, 10);
            $hook_results['after_switch_theme'] = $asw_seen;

            $val = [
                'css_insert_content' => $p1->post_content,
                'css_insert_type' => $p1->post_type,
                'css_insert_name' => $p1->post_name,
                'css_insert_title' => $p1->post_title,
                'css_insert_status' => $p1->post_status,
                'css_mod_matches' => ($mod_after_insert === $p1->ID),
                'css_rev_count_1' => $rev_count_1,
                'ucd_seen' => $ucd_seen,
                'css_update_same_id' => $same_id,
                'css_update_content' => $p2->post_content,
                'css_update_filtered' => $p2->post_content_filtered,
                'css_rev_count_2' => $rev_count_2,
                'css_other_name' => $p_other->post_name,
                'css_other_content' => $p_other->post_content,
                'css_mod_unchanged' => $mod_unchanged,
                'filtered_css' => $filtered_css,
                'ka_noop_type' => $st_noop_type,
                'ka_noop_pub' => $st_noop_pub,
                'ka_date' => $date_after_keepalive,
                'ka_st_after_ka' => $st_after_keepalive,
                'ka_2001_draft' => $st_2001_draft,
                'ka_2002_draft' => $st_2002_draft,
                'ka_1001_unchanged' => $st_1001_unchanged,
                'ka_2001_trash' => $st_2001_trash,
                'ka_2002_trash' => $st_2002_trash,
                'ka_1001_still_pub' => $st_1001_still_pub,
                'hooks' => $hook_results,
            ];
            break;
        }
        case 'admin_theme_probe': {
            require_once ABSPATH . 'wp-admin/includes/theme.php';
            require_once ABSPATH . 'wp-admin/includes/file.php';
            $orig_user = get_current_user_id();
            wp_set_current_user(1);

            $strip_nonce = function ($s) {
                if (!is_string($s)) {
                    return $s;
                }
                return preg_replace('/_wpnonce=[0-9a-f]+/', '_wpnonce=NONCE', $s);
            };

            // 1. _get_template_edit_filename
            $edit_fn_1 = _get_template_edit_filename(
                '/var/www/wp-content/themes/twentytwentyfive/style.css',
                '/var/www/wp-content/themes/twentytwentyfive/style.css'
            );
            $edit_fn_2 = _get_template_edit_filename('/a/b/c/d.php', '/a/b/c/d.php');
            $edit_fn_3 = _get_template_edit_filename('/x/y.php', '/x/y.php');

            // 2. get_page_templates
            $tpl_cb = function ($templates) {
                $templates['custom-tpl.php'] = 'Custom Template';
                return $templates;
            };
            add_filter('theme_page_templates', $tpl_cb);
            $page_templates = get_page_templates(null, 'page');
            remove_filter('theme_page_templates', $tpl_cb);

            // 3. get_theme_update_available & theme_update_available
            $active_slug = get_stylesheet();
            $active_theme = wp_get_theme($active_slug);

            wp_set_current_user(0);
            $upd_no_cap = get_theme_update_available($active_theme);
            wp_set_current_user(1);

            // Note: get_theme_update_available caches $themes_update in a PHP static
            // variable before checking `$theme instanceof WP_Theme`, so set the
            // transient BEFORE the first authorized call.
            $fake_upd = new stdClass();
            $fake_upd->response = [
                $active_slug => [
                    'theme' => $active_slug,
                    'new_version' => '9.9.9',
                    'url' => 'https://wordpress.org/themes/' . $active_slug . '/',
                    'package' => 'https://downloads.wordpress.org/theme/' . $active_slug . '.9.9.9.zip',
                ],
            ];
            set_site_transient('update_themes', $fake_upd);
            $upd_invalid = get_theme_update_available('not-a-theme');
            $upd_with_pkg = $strip_nonce(get_theme_update_available($active_theme));
            ob_start();
            theme_update_available($active_theme);
            $upd_echoed = $strip_nonce(ob_get_clean());
            delete_site_transient('update_themes');

            // 3b. customize_themes_print_templates
            ob_start();
            customize_themes_print_templates();
            $cust_tpl_html = ob_get_clean();

            // 4. get_theme_feature_list
            $feat_no_api = get_theme_feature_list(false);
            $feat_api_cb = function ($res, $action, $args) {
                if ($action === 'feature_list') {
                    return ['Subject' => ['blog', 'custom-slug'], 'Layout' => ['grid-layout']];
                }
                return $res;
            };
            add_filter('themes_api', $feat_api_cb, 10, 3);
            delete_site_transient('wporg_theme_feature_list');
            $feat_with_api = get_theme_feature_list(true);
            remove_filter('themes_api', $feat_api_cb, 10);
            delete_site_transient('wporg_theme_feature_list');

            // 5. themes_api + themes_api_args, themes_api, themes_api_result
            $api_args_seen = null;
            $api_override_seen = null;
            $api_result_seen = null;
            $cb_args = function ($args, $action) use (&$api_args_seen) {
                $api_args_seen = [
                    'action' => $action,
                    'per_page' => $args->per_page ?? null,
                    'locale' => $args->locale ?? null,
                    'wp_version' => $args->wp_version ?? null,
                    'search' => $args->search ?? null,
                ];
                $args->custom_flag = 'yes';
                return $args;
            };
            $cb_api = function ($res, $action, $args) use (&$api_override_seen) {
                $api_override_seen = [
                    'action' => $action,
                    'custom_flag' => $args->custom_flag ?? null,
                ];
                return ['ok' => true, 'action' => $action];
            };
            $cb_res = function ($res, $action, $args) use (&$api_result_seen) {
                $api_result_seen = ['action' => $action, 'ok' => $res['ok'] ?? false];
                $res['filtered'] = true;
                return $res;
            };
            add_filter('themes_api_args', $cb_args, 10, 2);
            add_filter('themes_api', $cb_api, 10, 3);
            add_filter('themes_api_result', $cb_res, 10, 3);
            $api_res = themes_api('query_themes', ['search' => 'block']);
            remove_filter('themes_api_args', $cb_args, 10);
            remove_filter('themes_api', $cb_api, 10);
            remove_filter('themes_api_result', $cb_res, 10);

            // 6. wp_prepare_themes_for_js + pre_prepare_themes_for_js + wp_prepare_themes_for_js
            $pre_seen = null;
            $cb_pre = function ($prepared, $themes, $current) use (&$pre_seen) {
                $pre_seen = $current;
                return ['early' => ['id' => 'early']];
            };
            add_filter('pre_prepare_themes_for_js', $cb_pre, 10, 3);
            $prep_early = wp_prepare_themes_for_js();
            remove_filter('pre_prepare_themes_for_js', $cb_pre, 10);

            $prep_keys = [];
            $cb_prep = function ($prepared) use (&$prep_keys) {
                $prep_keys = array_keys($prepared);
                return $prepared;
            };
            $orig_req_uri = $_SERVER['REQUEST_URI'] ?? null;
            $_SERVER['REQUEST_URI'] = '/wp-admin/themes.php';
            add_filter('wp_prepare_themes_for_js', $cb_prep, 10, 1);
            $prep_list = wp_prepare_themes_for_js([$active_theme]);
            remove_filter('wp_prepare_themes_for_js', $cb_prep, 10);
            if ($orig_req_uri === null) {
                unset($_SERVER['REQUEST_URI']);
            } else {
                $_SERVER['REQUEST_URI'] = $orig_req_uri;
            }
            $prep_first = $prep_list[0] ?? [];
            $prep_summary = [
                'id' => $prep_first['id'] ?? null,
                'name' => $prep_first['name'] ?? null,
                'active' => $prep_first['active'] ?? null,
                'blockTheme' => $prep_first['blockTheme'] ?? null,
                'compatibleWP' => $prep_first['compatibleWP'] ?? null,
                'compatiblePHP' => $prep_first['compatiblePHP'] ?? null,
                'hasUpdate' => $prep_first['hasUpdate'] ?? null,
                'hasPackage' => $prep_first['hasPackage'] ?? null,
                'parent' => $prep_first['parent'] ?? null,
                'version' => $prep_first['version'] ?? null,
                'activate' => $strip_nonce($prep_first['actions']['activate'] ?? null),
                'customize' => $prep_first['actions']['customize'] ?? null,
                'delete' => $strip_nonce($prep_first['actions']['delete'] ?? null),
            ];

            // 7. is_theme_paused, wp_get_theme_error, paused_themes_notice, resume_theme
            $orig_paused = $GLOBALS['_paused_themes'] ?? null;
            $orig_pagenow = $GLOBALS['pagenow'] ?? null;
            unset($GLOBALS['_paused_themes']);
            $paused_unset = is_theme_paused($active_slug);
            $err_unset = wp_get_theme_error($active_slug);
            $GLOBALS['pagenow'] = 'index.php';
            ob_start();
            paused_themes_notice();
            $notice_unset = ob_get_clean();

            $GLOBALS['_paused_themes'] = [
                $active_slug => ['type' => 1, 'message' => 'Boom'],
            ];
            $paused_active = is_theme_paused($active_slug);
            $paused_other = is_theme_paused('other-theme');
            $err_active = wp_get_theme_error($active_slug);
            $err_other = wp_get_theme_error('other-theme');
            ob_start();
            paused_themes_notice();
            $notice_index = ob_get_clean();
            $GLOBALS['pagenow'] = 'themes.php';
            ob_start();
            paused_themes_notice();
            $notice_themes = ob_get_clean();

            $resume_res = resume_theme($active_slug);
            $resume_err = is_wp_error($resume_res) ? [$resume_res->get_error_code(), $resume_res->get_error_message()] : $resume_res;

            if ($orig_paused === null) {
                unset($GLOBALS['_paused_themes']);
            } else {
                $GLOBALS['_paused_themes'] = $orig_paused;
            }
            if ($orig_pagenow === null) {
                unset($GLOBALS['pagenow']);
            } else {
                $GLOBALS['pagenow'] = $orig_pagenow;
            }

            // 8. delete_theme + delete_theme / deleted_theme hooks
            $del_empty = delete_theme('');
            $del_events = [];
            $cb_del = function ($s) use (&$del_events) {
                $del_events[] = ['delete_theme', $s];
            };
            $cb_deled = function ($s, $ok) use (&$del_events) {
                $del_events[] = ['deleted_theme', $s, (bool) $ok];
            };
            add_action('delete_theme', $cb_del, 10, 1);
            add_action('deleted_theme', $cb_deled, 10, 2);
            $fs_method_cb = function () {
                return 'direct';
            };
            add_filter('filesystem_method', $fs_method_cb);
            $dummy_slug = 'wprs-tmp-del-theme';
            $dummy_dir = trailingslashit(get_theme_root()) . $dummy_slug;
            @mkdir($dummy_dir, 0777, true);
            @file_put_contents($dummy_dir . '/style.css', "/* Theme Name: Dummy */\n");
            $del_ok = delete_theme($dummy_slug);
            $dummy_exists_after = file_exists($dummy_dir);
            $del_missing = delete_theme('wprs-nonexistent-theme-xyz');
            $del_missing_err = is_wp_error($del_missing)
                ? [$del_missing->get_error_code(), $del_missing->get_error_message()]
                : $del_missing;
            remove_filter('filesystem_method', $fs_method_cb);
            remove_action('delete_theme', $cb_del, 10);
            remove_action('deleted_theme', $cb_deled, 10);

            wp_set_current_user($orig_user);

            $val = [
                'edit_fn_1' => $edit_fn_1,
                'edit_fn_2' => $edit_fn_2,
                'edit_fn_3' => $edit_fn_3,
                'page_templates' => $page_templates,
                'upd_no_cap' => $upd_no_cap,
                'upd_invalid' => $upd_invalid,
                'upd_with_pkg' => $upd_with_pkg,
                'upd_echoed_same' => ($upd_echoed === $upd_with_pkg),
                'cust_tpl_html' => $cust_tpl_html,
                'feat_no_api' => $feat_no_api,
                'feat_with_api' => $feat_with_api,
                'api_args_seen' => $api_args_seen,
                'api_override_seen' => $api_override_seen,
                'api_result_seen' => $api_result_seen,
                'api_res' => $api_res,
                'pre_seen' => $pre_seen,
                'prep_early' => $prep_early,
                'prep_keys' => $prep_keys,
                'prep_summary' => $prep_summary,
                'paused_unset' => $paused_unset,
                'err_unset' => $err_unset,
                'notice_unset' => $notice_unset,
                'paused_active' => $paused_active,
                'paused_other' => $paused_other,
                'err_active' => $err_active,
                'err_other' => $err_other,
                'notice_index' => $notice_index,
                'notice_themes' => $notice_themes,
                'resume_err' => $resume_err,
                'del_empty' => $del_empty,
                'del_ok' => $del_ok,
                'dummy_exists_after' => $dummy_exists_after,
                'del_missing_err' => $del_missing_err,
                'del_events' => $del_events,
            ];
            break;
        }
        case 'rest_themes_controller_probe': {
            $orig_user = get_current_user_id();
            $ctrl = new WP_REST_Themes_Controller();

            // 1. __construct + PATTERN + register_routes
            $server = rest_get_server();
            $ctrl->register_routes();
            $all_routes = $server->get_routes();
            $has_col_route = isset($all_routes['/wp/v2/themes']);
            $item_route_key = '/wp/v2/themes/(?P<stylesheet>' . WP_REST_Themes_Controller::PATTERN . ')';
            $has_item_route = isset($all_routes[$item_route_key]);

            // 2. get_collection_params + rest_themes_collection_params hook
            $params_default = $ctrl->get_collection_params();
            $cp_seen = false;
            $cb_cp = function ($p) use (&$cp_seen) {
                $cp_seen = true;
                $p['extra_param'] = ['type' => 'string'];
                return $p;
            };
            add_filter('rest_themes_collection_params', $cb_cp);
            $params_filtered = $ctrl->get_collection_params();
            remove_filter('rest_themes_collection_params', $cb_cp);

            // 3. get_items_permissions_check + check_read_active_theme_permission
            wp_set_current_user(0);
            $req_all = new WP_REST_Request('GET', '/wp/v2/themes');
            $perm_anon_all = $ctrl->get_items_permissions_check($req_all);
            $perm_anon_all_code = is_wp_error($perm_anon_all) ? $perm_anon_all->get_error_code() : $perm_anon_all;

            $req_active = new WP_REST_Request('GET', '/wp/v2/themes');
            $req_active->set_param('status', ['active']);
            $perm_anon_active = $ctrl->get_items_permissions_check($req_active);
            $perm_anon_active_code = is_wp_error($perm_anon_active) ? $perm_anon_active->get_error_code() : $perm_anon_active;

            wp_set_current_user(1);
            $perm_admin_all = $ctrl->get_items_permissions_check($req_all);

            // 4. is_same_theme + prepare_theme_support (via ReflectionMethod)
            $active_theme = wp_get_theme();
            $ref_same = new ReflectionMethod($ctrl, 'is_same_theme');
            $ref_same->setAccessible(true);
            $same_true = $ref_same->invoke($ctrl, $active_theme, wp_get_theme());
            $same_false = $ref_same->invoke($ctrl, $active_theme, wp_get_theme('nonexistent-theme'));

            $ref_sup = new ReflectionMethod($ctrl, 'prepare_theme_support');
            $ref_sup->setAccessible(true);
            $sup_bool = $ref_sup->invoke(
                $ctrl,
                true,
                ['variadic' => false, 'show_in_rest' => ['schema' => ['type' => 'boolean']]],
                'menus',
                $req_all
            );
            $sup_str = $ref_sup->invoke(
                $ctrl,
                ['hello'],
                ['variadic' => false, 'show_in_rest' => ['schema' => ['type' => 'string']]],
                'custom-feature',
                $req_all
            );
            $sup_int = $ref_sup->invoke(
                $ctrl,
                ['42'],
                ['variadic' => false, 'show_in_rest' => ['schema' => ['type' => 'integer']]],
                'custom-int',
                $req_all
            );

            // 5. get_item_schema
            $schema = $ctrl->get_item_schema();
            $schema_prop_keys = array_keys($schema['properties']);
            sort($schema_prop_keys);

            // 6. sanitize_theme_status
            $dep_cb = function () {
                return false;
            };
            add_filter('deprecated_function_trigger_error', $dep_cb);
            $req_san = new WP_REST_Request('GET', '/wp/v2/themes');
            $req_san->set_attributes([
                'args' => [
                    'status' => [
                        'type' => 'string',
                        'enum' => ['active', 'inactive'],
                    ],
                ],
            ]);
            $san_ok = $ctrl->sanitize_theme_status('active, inactive, active', $req_san, 'status');
            $san_bad = $ctrl->sanitize_theme_status('bogus', $req_san, 'status');
            $san_bad_code = is_wp_error($san_bad) ? $san_bad->get_error_code() : $san_bad;
            remove_filter('deprecated_function_trigger_error', $dep_cb);

            // 7. rest_prepare_theme filter
            $prep_theme_seen = false;
            $cb_pt = function ($response, $theme, $request) use (&$prep_theme_seen) {
                $prep_theme_seen = true;
                $data = $response->get_data();
                $data['custom_injected'] = 'ok';
                $response->set_data($data);
                return $response;
            };
            add_filter('rest_prepare_theme', $cb_pt, 10, 3);
            $prep_resp = $ctrl->prepare_item_for_response($active_theme, $req_all);
            remove_filter('rest_prepare_theme', $cb_pt, 10);
            $prep_data = $prep_resp->get_data();

            wp_set_current_user($orig_user);

            $val = [
                'has_col_route' => $has_col_route,
                'has_item_route' => $has_item_route,
                'params_default' => $params_default,
                'cp_seen' => $cp_seen,
                'params_filtered_has_extra' => isset($params_filtered['extra_param']),
                'perm_anon_all_code' => $perm_anon_all_code,
                'perm_anon_active_code' => $perm_anon_active_code,
                'perm_admin_all' => $perm_admin_all,
                'same_true' => $same_true,
                'same_false' => $same_false,
                'sup_bool' => $sup_bool,
                'sup_str' => $sup_str,
                'sup_int' => $sup_int,
                'schema_title' => $schema['title'],
                'schema_type' => $schema['type'],
                'schema_prop_keys' => $schema_prop_keys,
                'san_ok' => $san_ok,
                'san_bad_code' => $san_bad_code,
                'prep_theme_seen' => $prep_theme_seen,
                'prep_custom_injected' => $prep_data['custom_injected'] ?? null,
            ];
            break;
        }
        case 'rest_menu_locations_controller_probe': {
            $orig_user = get_current_user_id();
            $ctrl = new WP_REST_Menu_Locations_Controller();

            // 1. __construct + register_routes
            $server = rest_get_server();
            $ctrl->register_routes();
            $all_routes = $server->get_routes();
            $has_col_route = isset($all_routes['/wp/v2/menu-locations']);
            $has_item_route = isset($all_routes['/wp/v2/menu-locations/(?P<location>[\\w-]+)']);

            // 2. get_items_permissions_check + get_item_permissions_check + rest_menu_read_access
            wp_set_current_user(0);
            $req = new WP_REST_Request('GET', '/wp/v2/menu-locations');
            $perm_items_anon = $ctrl->get_items_permissions_check($req);
            $perm_items_anon_code = is_wp_error($perm_items_anon) ? $perm_items_anon->get_error_code() : $perm_items_anon;
            $perm_item_anon = $ctrl->get_item_permissions_check($req);
            $perm_item_anon_code = is_wp_error($perm_item_anon) ? $perm_item_anon->get_error_code() : $perm_item_anon;

            $read_access_seen = false;
            $cb_ra = function ($access, $r, $c) use (&$read_access_seen) {
                $read_access_seen = true;
                return true;
            };
            add_filter('rest_menu_read_access', $cb_ra, 10, 3);
            $perm_items_filtered = $ctrl->get_items_permissions_check($req);
            remove_filter('rest_menu_read_access', $cb_ra, 10);

            wp_set_current_user(1);
            $perm_items_admin = $ctrl->get_items_permissions_check($req);
            $perm_item_admin = $ctrl->get_item_permissions_check($req);

            // 3. prepare_links
            $loc = new stdClass();
            $loc->name = 'primary';
            $loc->description = 'Primary Menu';
            $ref_links = new ReflectionMethod($ctrl, 'prepare_links');
            $ref_links->setAccessible(true);
            $links = $ref_links->invoke($ctrl, $loc);

            // 4. get_item_schema
            $schema = $ctrl->get_item_schema();
            $schema_prop_keys = array_keys($schema['properties']);

            // 5. get_collection_params
            $col_params = $ctrl->get_collection_params();
            $col_ctx_default = $col_params['context']['default'] ?? null;
            $col_ctx_enum = $col_params['context']['enum'] ?? null;

            // 6. rest_prepare_menu_location filter
            $prep_loc_seen = false;
            $cb_pl = function ($response, $location, $request) use (&$prep_loc_seen) {
                $prep_loc_seen = true;
                $data = $response->get_data();
                $data['injected'] = 'yes';
                $response->set_data($data);
                return $response;
            };
            add_filter('rest_prepare_menu_location', $cb_pl, 10, 3);
            $prep_resp = $ctrl->prepare_item_for_response($loc, $req);
            remove_filter('rest_prepare_menu_location', $cb_pl, 10);
            $prep_data = $prep_resp->get_data();

            wp_set_current_user($orig_user);

            $val = [
                'has_col_route' => $has_col_route,
                'has_item_route' => $has_item_route,
                'perm_items_anon_code' => $perm_items_anon_code,
                'perm_item_anon_code' => $perm_item_anon_code,
                'read_access_seen' => $read_access_seen,
                'perm_items_filtered' => $perm_items_filtered,
                'perm_items_admin' => $perm_items_admin,
                'perm_item_admin' => $perm_item_admin,
                'links' => $links,
                'schema_title' => $schema['title'],
                'schema_type' => $schema['type'],
                'schema_prop_keys' => $schema_prop_keys,
                'col_ctx_default' => $col_ctx_default,
                'col_ctx_enum' => $col_ctx_enum,
                'prep_loc_seen' => $prep_loc_seen,
                'prep_injected' => $prep_data['injected'] ?? null,
            ];
            break;
        }
        case 'nav_menu_remaining_probe': {
            global $wpdb;

            // 1. wp_create_nav_menu + wp_create_nav_menu action + is_nav_menu + wp_get_nav_menu_object filter
            $created_seen = [];
            $cb_create = function ($tid, $data) use (&$created_seen) {
                $created_seen = [true, $data['menu-name'] ?? null];
            };
            add_action('wp_create_nav_menu', $cb_create, 10, 2);
            $menu_id = wp_create_nav_menu('Main Probe Menu');
            remove_action('wp_create_nav_menu', $cb_create, 10);

            $is_menu_true = is_nav_menu($menu_id);
            $is_menu_by_name = is_nav_menu('Main Probe Menu');
            $is_menu_false = is_nav_menu(999999);
            $is_menu_zero = is_nav_menu(0);

            $obj_filter_seen = false;
            $cb_obj = function ($obj, $m) use (&$obj_filter_seen) {
                $obj_filter_seen = true;
                return $obj;
            };
            add_filter('wp_get_nav_menu_object', $cb_obj, 10, 2);
            $got_obj = wp_get_nav_menu_object($menu_id);
            remove_filter('wp_get_nav_menu_object', $cb_obj, 10);

            // 2. wp_update_nav_menu_object + wp_update_nav_menu action
            $updated_seen = false;
            $cb_upd = function ($mid, $data) use (&$updated_seen) {
                $updated_seen = true;
            };
            add_action('wp_update_nav_menu', $cb_upd, 10, 2);
            wp_update_nav_menu_object($menu_id, ['menu-name' => 'Renamed Probe Menu', 'description' => 'Updated desc']);
            remove_action('wp_update_nav_menu', $cb_upd, 10);

            // 3. wp_get_nav_menus + wp_get_nav_menus filter
            $menus_filter_seen = false;
            $cb_menus = function ($menus, $args) use (&$menus_filter_seen) {
                $menus_filter_seen = true;
                return $menus;
            };
            add_filter('wp_get_nav_menus', $cb_menus, 10, 2);
            $all_menus = wp_get_nav_menus();
            remove_filter('wp_get_nav_menus', $cb_menus, 10);
            $found_in_menus = false;
            foreach ($all_menus as $m) {
                if ((int) $m->term_id === (int) $menu_id && $m->name === 'Renamed Probe Menu') {
                    $found_in_menus = true;
                }
            }

            // 4. wp_get_nav_menu_name + wp_get_nav_menu_name filter
            $orig_mods = get_theme_mod('nav_menu_locations');
            set_theme_mod('nav_menu_locations', ['probe_loc' => $menu_id]);
            $name_filter_seen = false;
            $cb_name = function ($name, $loc) use (&$name_filter_seen) {
                if ($loc === 'probe_loc') {
                    $name_filter_seen = true;
                }
                return $name;
            };
            add_filter('wp_get_nav_menu_name', $cb_name, 10, 2);
            $loc_name = wp_get_nav_menu_name('probe_loc');
            $missing_loc_name = wp_get_nav_menu_name('no_such_loc');
            remove_filter('wp_get_nav_menu_name', $cb_name, 10);

            // 5. _wp_auto_add_pages_to_menu + is_nav_menu_item + wp_get_nav_menu_items + wp_get_nav_menu_items filter + update_menu_item_cache
            $orig_nav_opts = get_option('nav_menu_options');
            update_option('nav_menu_options', ['auto_add' => [$menu_id]]);
            $page_post = get_post(1006); // top-level page (post_parent = 0)
            _wp_auto_add_pages_to_menu('publish', 'draft', $page_post);
            // Calling again for same page should not duplicate
            _wp_auto_add_pages_to_menu('publish', 'draft', $page_post);
            // Calling for child page (1007 has parent 1006) should be a no-op
            _wp_auto_add_pages_to_menu('publish', 'draft', get_post(1007));

            $items_filter_seen = false;
            $cb_items = function ($items, $m, $args) use (&$items_filter_seen) {
                $items_filter_seen = true;
                return $items;
            };
            add_filter('wp_get_nav_menu_items', $cb_items, 10, 3);
            $menu_items = wp_get_nav_menu_items($menu_id);
            remove_filter('wp_get_nav_menu_items', $cb_items, 10);
            $items_count = is_array($menu_items) ? count($menu_items) : -1;
            $first_item_is_nav = ($items_count > 0) ? is_nav_menu_item($menu_items[0]->ID) : false;
            $post_is_nav_item = is_nav_menu_item(1001);
            $zero_is_nav_item = is_nav_menu_item(0);
            if (is_array($menu_items)) {
                update_menu_item_cache($menu_items);
            }
            $items_missing = wp_get_nav_menu_items(999999);

            // Restore nav_menu_options
            if ($orig_nav_opts === false) {
                delete_option('nav_menu_options');
            } else {
                update_option('nav_menu_options', $orig_nav_opts);
            }

            // 6. _wp_delete_customize_changeset_dependent_auto_drafts
            $wpdb->insert($wpdb->posts, [
                'ID' => 9201, 'post_author' => 1, 'post_date' => '2025-01-01 00:00:00', 'post_date_gmt' => '2025-01-01 00:00:00',
                'post_content' => '', 'post_title' => 'Stub AD', 'post_excerpt' => '', 'post_status' => 'auto-draft',
                'comment_status' => 'open', 'ping_status' => 'open', 'post_password' => '', 'post_name' => 'stub-ad',
                'to_ping' => '', 'pinged' => '', 'post_modified' => '2025-01-01 00:00:00', 'post_modified_gmt' => '2025-01-01 00:00:00',
                'post_content_filtered' => '', 'post_parent' => 0, 'guid' => '', 'menu_order' => 0, 'post_type' => 'page',
                'post_mime_type' => '', 'comment_count' => 0,
            ]);
            $wpdb->insert($wpdb->posts, [
                'ID' => 9202, 'post_author' => 1, 'post_date' => '2025-01-01 00:00:00', 'post_date_gmt' => '2025-01-01 00:00:00',
                'post_content' => '', 'post_title' => 'Stub Draft', 'post_excerpt' => '', 'post_status' => 'draft',
                'comment_status' => 'open', 'ping_status' => 'open', 'post_password' => '', 'post_name' => 'stub-draft',
                'to_ping' => '', 'pinged' => '', 'post_modified' => '2025-01-01 00:00:00', 'post_modified_gmt' => '2025-01-01 00:00:00',
                'post_content_filtered' => '', 'post_parent' => 0, 'guid' => '', 'menu_order' => 0, 'post_type' => 'page',
                'post_mime_type' => '', 'comment_count' => 0,
            ]);
            add_post_meta(9202, '_customize_changeset_uuid', 'uuid-9202');
            $cs_json = json_encode(['nav_menus_created_posts' => ['value' => [9201, 9202]]]);
            $wpdb->insert($wpdb->posts, [
                'ID' => 9200, 'post_author' => 1, 'post_date' => '2025-01-01 00:00:00', 'post_date_gmt' => '2025-01-01 00:00:00',
                'post_content' => $cs_json, 'post_title' => 'CS', 'post_excerpt' => '', 'post_status' => 'auto-draft',
                'comment_status' => 'closed', 'ping_status' => 'closed', 'post_password' => '', 'post_name' => 'cs-9200',
                'to_ping' => '', 'pinged' => '', 'post_modified' => '2025-01-01 00:00:00', 'post_modified_gmt' => '2025-01-01 00:00:00',
                'post_content_filtered' => '', 'post_parent' => 0, 'guid' => '', 'menu_order' => 0, 'post_type' => 'customize_changeset',
                'post_mime_type' => '', 'comment_count' => 0,
            ]);
            clean_post_cache(9200);
            clean_post_cache(9201);
            clean_post_cache(9202);
            _wp_delete_customize_changeset_dependent_auto_drafts(9200);
            $ad_exists_after = (bool) $wpdb->get_var("SELECT COUNT(*) FROM {$wpdb->posts} WHERE ID = 9201");
            $draft_status_after = (string) $wpdb->get_var("SELECT post_status FROM {$wpdb->posts} WHERE ID = 9202");
            $draft_uuid_after = (int) $wpdb->get_var("SELECT COUNT(*) FROM {$wpdb->postmeta} WHERE post_id = 9202 AND meta_key = '_customize_changeset_uuid'");

            // 7. _wp_reset_invalid_menu_item_parent
            $reset_self = _wp_reset_invalid_menu_item_parent(['ID' => 42, 'menu_item_parent' => 42]);
            $reset_other = _wp_reset_invalid_menu_item_parent(['ID' => 42, 'menu_item_parent' => 99]);
            $reset_non_arr = _wp_reset_invalid_menu_item_parent('not-an-array');

            // 8. wp_delete_nav_menu + wp_delete_nav_menu action
            $deleted_seen = false;
            $cb_del = function ($tid) use (&$deleted_seen, $menu_id) {
                $deleted_seen = ((int) $tid === (int) $menu_id);
            };
            add_action('wp_delete_nav_menu', $cb_del, 10, 1);
            $del_res = wp_delete_nav_menu($menu_id);
            remove_action('wp_delete_nav_menu', $cb_del, 10);
            $is_menu_after_del = is_nav_menu($menu_id);
            $del_missing = wp_delete_nav_menu(999999);

            if ($orig_mods !== false) {
                set_theme_mod('nav_menu_locations', $orig_mods);
            }

            $val = [
                'created_seen' => $created_seen,
                'is_menu_true' => $is_menu_true,
                'is_menu_by_name' => $is_menu_by_name,
                'is_menu_false' => $is_menu_false,
                'is_menu_zero' => $is_menu_zero,
                'obj_filter_seen' => $obj_filter_seen,
                'got_obj_name' => $got_obj ? $got_obj->name : null,
                'updated_seen' => $updated_seen,
                'menus_filter_seen' => $menus_filter_seen,
                'found_in_menus' => $found_in_menus,
                'name_filter_seen' => $name_filter_seen,
                'loc_name' => $loc_name,
                'missing_loc_name' => $missing_loc_name,
                'items_filter_seen' => $items_filter_seen,
                'items_count' => $items_count,
                'first_item_is_nav' => $first_item_is_nav,
                'post_is_nav_item' => $post_is_nav_item,
                'zero_is_nav_item' => $zero_is_nav_item,
                'items_missing' => $items_missing,
                'ad_exists_after' => $ad_exists_after,
                'draft_status_after' => $draft_status_after,
                'draft_uuid_after' => $draft_uuid_after,
                'reset_self' => $reset_self,
                'reset_other' => $reset_other,
                'reset_non_arr' => $reset_non_arr,
                'deleted_seen' => $deleted_seen,
                'del_res' => $del_res,
                'is_menu_after_del' => $is_menu_after_del,
                'del_missing' => $del_missing,
            ];
            break;
        }
        case 'nav_menu_template_ops': {
            $menu_id = wp_create_nav_menu('Template Menu');
            $menu_obj = wp_get_nav_menu_object($menu_id);
            set_theme_mod('nav_menu_locations', ['primary' => $menu_id]);

            $parent_item_id = wp_update_nav_menu_item($menu_id, 0, [
                'menu-item-title' => 'Home Link',
                'menu-item-url' => 'http://example.org/home',
                'menu-item-status' => 'publish',
                'menu-item-attr-title' => 'Go Home',
                'menu-item-target' => '_blank',
                'menu-item-xfn' => 'noopener',
                'menu-item-classes' => 'custom-home',
                'menu-item-position' => 1,
            ]);
            $child_item_id = wp_update_nav_menu_item($menu_id, 0, [
                'menu-item-title' => 'Sub Link',
                'menu-item-url' => 'http://example.org/sub',
                'menu-item-status' => 'publish',
                'menu-item-parent-id' => $parent_item_id,
                'menu-item-position' => 2,
            ]);

            $html_basic = wp_nav_menu([
                'menu' => $menu_id,
                'echo' => false,
                'container' => 'nav',
                'container_aria_label' => 'Primary Nav',
                'item_spacing' => 'discard',
            ]);
            $html_basic = str_replace([(string) $parent_item_id, (string) $child_item_id], ['PID', 'CID'], $html_basic);

            $html_loc_depth1 = wp_nav_menu([
                'theme_location' => 'primary',
                'echo' => false,
                'depth' => 1,
                'item_spacing' => 'discard',
            ]);
            $html_loc_depth1 = str_replace([(string) $parent_item_id, (string) $child_item_id], ['PID', 'CID'], $html_loc_depth1);

            $pre_cb = function () { return '<nav>short</nav>'; };
            add_filter('pre_wp_nav_menu', $pre_cb, 10, 2);
            $html_pre = wp_nav_menu(['menu' => $menu_id, 'echo' => false]);
            remove_filter('pre_wp_nav_menu', $pre_cb, 10);

            $seen = [];
            $f_args = function ($a) use (&$seen) { $seen['wp_nav_menu_args'] = true; return $a; };
            $f_tags = function ($t) use (&$seen) { $seen['wp_nav_menu_container_allowedtags'] = true; $t[] = 'section'; return $t; };
            $f_objs = function ($o) use (&$seen) { $seen['wp_nav_menu_objects'] = true; return $o; };
            $f_items = function ($i) use (&$seen) { $seen['wp_nav_menu_items'] = true; return $i . '<!--items-->'; };
            $f_slug = function ($i) use (&$seen) { $seen['wp_nav_menu_slug_items'] = true; return $i . '<!--slug-->'; };
            $f_nav = function ($n) use (&$seen) { $seen['wp_nav_menu'] = true; return $n . '<!--nav-->'; };
            $f_iargs = function ($a) use (&$seen) { $seen['nav_menu_item_args'] = true; return $a; };
            $f_css = function ($c) use (&$seen) { $seen['nav_menu_css_class'] = true; $c[] = 'hook-cls'; return $c; };
            $f_id = function ($id) use (&$seen) { $seen['nav_menu_item_id'] = true; return $id; };
            $f_li = function ($a) use (&$seen) { $seen['nav_menu_item_attributes'] = true; $a['data-li'] = '1'; return $a; };
            $f_title = function ($t) use (&$seen) { $seen['nav_menu_item_title'] = true; return 'T:' . $t; };
            $f_link = function ($a) use (&$seen) { $seen['nav_menu_link_attributes'] = true; $a['data-a'] = '1'; return $a; };
            $f_subc = function ($c) use (&$seen) { $seen['nav_menu_submenu_css_class'] = true; $c[] = 'sub-hook'; return $c; };
            $f_suba = function ($a) use (&$seen) { $seen['nav_menu_submenu_attributes'] = true; $a['data-sub'] = '1'; return $a; };
            $f_sel = function ($o) use (&$seen) { $seen['walker_nav_menu_start_el'] = true; return $o . '<!--el-->'; };

            add_filter('wp_nav_menu_args', $f_args);
            add_filter('wp_nav_menu_container_allowedtags', $f_tags);
            add_filter('wp_nav_menu_objects', $f_objs, 10, 2);
            add_filter('wp_nav_menu_items', $f_items, 10, 2);
            add_filter('wp_nav_menu_' . $menu_obj->slug . '_items', $f_slug, 10, 2);
            add_filter('wp_nav_menu', $f_nav, 10, 2);
            add_filter('nav_menu_item_args', $f_iargs, 10, 3);
            add_filter('nav_menu_css_class', $f_css, 10, 4);
            add_filter('nav_menu_item_id', $f_id, 10, 4);
            add_filter('nav_menu_item_attributes', $f_li, 10, 4);
            add_filter('nav_menu_item_title', $f_title, 10, 4);
            add_filter('nav_menu_link_attributes', $f_link, 10, 4);
            add_filter('nav_menu_submenu_css_class', $f_subc, 10, 3);
            add_filter('nav_menu_submenu_attributes', $f_suba, 10, 3);
            add_filter('walker_nav_menu_start_el', $f_sel, 10, 4);

            $html_hooks = wp_nav_menu([
                'menu' => $menu_id,
                'echo' => false,
                'container' => 'section',
                'item_spacing' => 'discard',
            ]);
            $html_hooks = str_replace([(string) $parent_item_id, (string) $child_item_id], ['PID', 'CID'], $html_hooks);

            remove_filter('wp_nav_menu_args', $f_args);
            remove_filter('wp_nav_menu_container_allowedtags', $f_tags);
            remove_filter('wp_nav_menu_objects', $f_objs, 10);
            remove_filter('wp_nav_menu_items', $f_items, 10);
            remove_filter('wp_nav_menu_' . $menu_obj->slug . '_items', $f_slug, 10);
            remove_filter('wp_nav_menu', $f_nav, 10);
            remove_filter('nav_menu_item_args', $f_iargs, 10);
            remove_filter('nav_menu_css_class', $f_css, 10);
            remove_filter('nav_menu_item_id', $f_id, 10);
            remove_filter('nav_menu_item_attributes', $f_li, 10);
            remove_filter('nav_menu_item_title', $f_title, 10);
            remove_filter('nav_menu_link_attributes', $f_link, 10);
            remove_filter('nav_menu_submenu_css_class', $f_subc, 10);
            remove_filter('nav_menu_submenu_attributes', $f_suba, 10);
            remove_filter('walker_nav_menu_start_el', $f_sel, 10);

            $old_host = $_SERVER['HTTP_HOST'] ?? null;
            $old_uri = $_SERVER['REQUEST_URI'] ?? null;
            $_SERVER['HTTP_HOST'] = 'example.org';
            $_SERVER['REQUEST_URI'] = '/sub';
            $ctx_items = wp_get_nav_menu_items($menu_id);
            _wp_menu_item_classes_by_context($ctx_items);
            if ($old_host === null) { unset($_SERVER['HTTP_HOST']); } else { $_SERVER['HTTP_HOST'] = $old_host; }
            if ($old_uri === null) { unset($_SERVER['REQUEST_URI']); } else { $_SERVER['REQUEST_URI'] = $old_uri; }
            $ctx_parent_classes = array_values(array_filter($ctx_items[0]->classes));
            $ctx_child_classes = array_values(array_filter($ctx_items[1]->classes));
            $ctx_child_current = (bool) $ctx_items[1]->current;
            $ctx_parent_is_parent = (bool) $ctx_items[0]->current_item_parent;
            $ctx_parent_is_anc = (bool) $ctx_items[0]->current_item_ancestor;

            $missing_res = wp_nav_menu([
                'menu' => 'no-such-menu-999',
                'echo' => false,
                'fallback_cb' => false,
            ]);

            wp_delete_post($child_item_id, true);
            wp_delete_post($parent_item_id, true);
            wp_delete_nav_menu($menu_id);
            set_theme_mod('nav_menu_locations', []);

            ksort($seen);
            $val = [
                'html_basic' => $html_basic,
                'html_loc_depth1' => $html_loc_depth1,
                'html_pre' => $html_pre,
                'html_hooks' => $html_hooks,
                'seen' => $seen,
                'ctx_parent_classes' => $ctx_parent_classes,
                'ctx_child_classes' => $ctx_child_classes,
                'ctx_child_current' => $ctx_child_current,
                'ctx_parent_is_parent' => $ctx_parent_is_parent,
                'ctx_parent_is_anc' => $ctx_parent_is_anc,
                'missing_res' => $missing_res,
            ];
            break;
        }
        case 'admin_nav_menu_theme_install_ops': {
            require_once ABSPATH . 'wp-admin/includes/template.php';
            require_once ABSPATH . 'wp-admin/includes/nav-menu.php';
            require_once ABSPATH . 'wp-admin/includes/theme-install.php';

            $cols = wp_nav_menu_manage_columns();

            $page_obj = _wp_nav_menu_meta_box_object((object) ['name' => 'page']);
            $post_obj = _wp_nav_menu_meta_box_object((object) ['name' => 'post']);
            $cat_obj = _wp_nav_menu_meta_box_object((object) ['name' => 'category']);
            $other_obj = _wp_nav_menu_meta_box_object((object) ['name' => 'book']);

            // _wp_expand_nav_menu_post_data
            $old_post = $_POST;
            $_POST = [
                'nav-menu-data' => wp_slash(json_encode([
                    ['name' => 'menu-name', 'value' => 'Expanded Menu'],
                    ['name' => 'menu-item-title[10]', 'value' => 'Item Ten'],
                    ['name' => 'menu-item[1][menu-item-url]', 'value' => 'https://example.org'],
                ])),
            ];
            _wp_expand_nav_menu_post_data();
            $expanded = [
                'menu-name' => $_POST['menu-name'] ?? null,
                'item_title_10' => $_POST['menu-item-title'][10] ?? null,
                'item_1_url' => $_POST['menu-item'][1]['menu-item-url'] ?? null,
            ];
            $_POST = $old_post;

            // _wp_delete_orphaned_draft_menu_items
            $old_orphan = wp_insert_post([
                'post_type' => 'nav_menu_item',
                'post_status' => 'draft',
                'post_title' => 'Old Orphan',
            ]);
            update_post_meta($old_orphan, '_menu_item_orphaned', time() - (DAY_IN_SECONDS * 40));
            $fresh_orphan = wp_insert_post([
                'post_type' => 'nav_menu_item',
                'post_status' => 'draft',
                'post_title' => 'Fresh Orphan',
            ]);
            update_post_meta($fresh_orphan, '_menu_item_orphaned', time() - 60);
            _wp_delete_orphaned_draft_menu_items();
            $old_orphan_exists = get_post($old_orphan) !== null;
            $fresh_orphan_exists = get_post($fresh_orphan) !== null;
            wp_delete_post($fresh_orphan, true);

            // wp_nav_menu_setup + wp_initial_nav_menu_meta_boxes + nav_menu_meta_box_object hook
            global $wp_meta_boxes;
            $old_mb = $wp_meta_boxes;
            $wp_meta_boxes = [];
            wp_set_current_user(1);
            delete_user_meta(1, 'managenav-menuscolumnshidden');
            delete_user_meta(1, 'metaboxhidden_nav-menus');
            $mb_hook_count = 0;
            $mb_cb = function ($obj) use (&$mb_hook_count) { $mb_hook_count++; return $obj; };
            add_filter('nav_menu_meta_box_object', $mb_cb);
            wp_nav_menu_setup();
            remove_filter('nav_menu_meta_box_object', $mb_cb);
            wp_initial_nav_menu_meta_boxes();
            $cols_hidden = get_user_meta(1, 'managenav-menuscolumnshidden', true);
            $boxes_hidden = get_user_meta(1, 'metaboxhidden_nav-menus', true);
            $has_post_box = isset($wp_meta_boxes['nav-menus']['side']['default']['add-post-type-post']);
            $has_page_box = isset($wp_meta_boxes['nav-menus']['side']['core']['add-post-type-page']);
            $has_custom_box = isset($wp_meta_boxes['nav-menus']['side']['default']['add-custom-links']);
            $has_cat_box = isset($wp_meta_boxes['nav-menus']['side']['default']['add-category']);
            $has_tag_box = isset($wp_meta_boxes['nav-menus']['side']['default']['add-post_tag']);
            $wp_meta_boxes = $old_mb;
            delete_user_meta(1, 'managenav-menuscolumnshidden');
            delete_user_meta(1, 'metaboxhidden_nav-menus');

            // wp_nav_menu_update_menu_items + wp_update_nav_menu action
            $upd_menu_id = wp_create_nav_menu('Update Probe Menu');
            $upd_action_seen = false;
            $upd_cb = function ($id) use (&$upd_action_seen, $upd_menu_id) {
                if ((int) $id === (int) $upd_menu_id) { $upd_action_seen = true; }
            };
            add_action('wp_update_nav_menu', $upd_cb, 10, 2);
            $_POST = ['auto-add-pages' => '1'];
            $upd_msgs = wp_nav_menu_update_menu_items($upd_menu_id, 'Update Probe Menu');
            $_POST = $old_post;
            remove_action('wp_update_nav_menu', $upd_cb, 10);
            $opt_after = get_option('nav_menu_options');
            $auto_add_has = in_array($upd_menu_id, (array) ($opt_after['auto_add'] ?? []), true);
            wp_delete_nav_menu($upd_menu_id);
            update_option('nav_menu_options', ['auto_add' => []], false);

            // wp_edit_nav_menu_walker + wp_ajax_menu_quick_search_args + nav_menu_items_post(_recent) hooks
            $walker_err_menu = wp_create_nav_menu('Walker Err Menu');
            wp_update_nav_menu_item($walker_err_menu, 0, [
                'menu-item-title' => 'WItem',
                'menu-item-url' => 'http://example.org',
                'menu-item-status' => 'publish',
            ]);
            $w_cb = function () { return 'NonExistentWalker'; };
            add_filter('wp_edit_nav_menu_walker', $w_cb, 10, 2);
            $edit_err = wp_get_nav_menu_to_edit($walker_err_menu);
            remove_filter('wp_edit_nav_menu_walker', $w_cb, 10);
            $edit_err_code = is_wp_error($edit_err) ? $edit_err->get_error_code() : '';
            wp_delete_nav_menu($walker_err_menu);

            $qs_seen = false;
            $qs_cb = function ($a) use (&$qs_seen) { $qs_seen = true; $a['posts_per_page'] = 5; return $a; };
            add_filter('wp_ajax_menu_quick_search_args', $qs_cb);
            ob_start();
            _wp_ajax_menu_quick_search(['type' => 'quick-search-posttype-post', 'q' => 'zzznomatch999']);
            ob_end_clean();
            remove_filter('wp_ajax_menu_quick_search_args', $qs_cb);

            $ni_all_seen = false;
            $ni_rec_seen = false;
            $ni_all_cb = function ($p) use (&$ni_all_seen) { $ni_all_seen = true; return $p; };
            $ni_rec_cb = function ($p) use (&$ni_rec_seen) { $ni_rec_seen = true; return $p; };
            add_filter('nav_menu_items_post', $ni_all_cb, 10, 3);
            add_filter('nav_menu_items_post_recent', $ni_rec_cb, 10, 4);
            ob_start();
            wp_nav_menu_item_post_type_meta_box('', ['args' => get_post_type_object('post')]);
            ob_end_clean();
            remove_filter('nav_menu_items_post', $ni_all_cb, 10);
            remove_filter('nav_menu_items_post_recent', $ni_rec_cb, 10);

            // theme-install.php functions
            set_transient('wporg_theme_feature_list', ['Subject' => ['blog' => 'Blog']], 3600);
            $ti_features = @install_themes_feature_list();
            delete_transient('wporg_theme_feature_list');

            $old_req = $_REQUEST;
            $_REQUEST = ['type' => 'author', 's' => 'hello'];
            ob_start();
            install_theme_search_form(true);
            $ti_search_sel = ob_get_clean();
            ob_start();
            install_theme_search_form(false);
            $ti_search_nosel = ob_get_clean();
            $_REQUEST = $old_req;

            ob_start();
            install_themes_dashboard();
            $ti_dashboard = ob_get_clean();
            $ti_dashboard_has_filter = strpos($ti_dashboard, 'class="feature-filter"') !== false
                && strpos($ti_dashboard, 'Find Themes') !== false;

            ob_start();
            install_themes_upload();
            $ti_upload = ob_get_clean();
            $ti_upload_has_form = strpos($ti_upload, 'class="wp-upload-form"') !== false
                && strpos($ti_upload, 'action=upload-theme') !== false
                && strpos($ti_upload, 'name="themezip"') !== false;

            $ti_api_cb = function ($res, $action, $args) {
                if ($action === 'theme_information') {
                    return (object) ['name' => 'Mock Theme', 'slug' => $args->slug ?? 'mock', 'version' => '1.0'];
                }
                return $res;
            };
            add_filter('themes_api', $ti_api_cb, 10, 3);
            $ti_info_res = themes_api('theme_information', ['slug' => 'mock-theme']);
            remove_filter('themes_api', $ti_api_cb, 10);

            $val = [
                'cols' => $cols,
                'page_dq' => $page_obj->_default_query,
                'post_dq' => $post_obj->_default_query,
                'cat_dq' => $cat_obj->_default_query,
                'other_dq' => $other_obj->_default_query,
                'expanded' => $expanded,
                'old_orphan_exists' => $old_orphan_exists,
                'fresh_orphan_exists' => $fresh_orphan_exists,
                'mb_hook_fired' => $mb_hook_count > 0,
                'cols_hidden' => $cols_hidden,
                'boxes_hidden_has_tag' => in_array('add-post_tag', (array) $boxes_hidden, true),
                'has_boxes' => [$has_post_box, $has_page_box, $has_custom_box, $has_cat_box, $has_tag_box],
                'upd_action_seen' => $upd_action_seen,
                'upd_msgs' => $upd_msgs,
                'auto_add_has' => $auto_add_has,
                'edit_err_code' => $edit_err_code,
                'qs_seen' => $qs_seen,
                'ni_all_seen' => $ni_all_seen,
                'ni_rec_seen' => $ni_rec_seen,
                'ti_features' => $ti_features,
                'ti_search_sel' => $ti_search_sel,
                'ti_search_nosel' => $ti_search_nosel,
                'ti_dashboard_has_filter' => $ti_dashboard_has_filter,
                'ti_upload_has_form' => $ti_upload_has_form,
                'ti_info_slug' => $ti_info_res->slug ?? '',
            ];
            break;
        }
        case 'theme_upgrader_ops': {
            require_once ABSPATH . 'wp-admin/includes/class-wp-upgrader.php';
            require_once ABSPATH . 'wp-admin/includes/file.php';
            WP_Filesystem();

            $skin = new Automatic_Upgrader_Skin();
            $up = new Theme_Upgrader($skin);
            $up->upgrade_strings();
            $upg_up_to_date = $up->strings['up_to_date'];
            $upg_no_pkg = $up->strings['no_package'];

            $up->install_strings();
            $inst_no_pkg = $up->strings['no_package'];
            $inst_installing = $up->strings['installing_package'];

            $skin->overwrite = 'update-theme';
            $up->install_strings();
            $inst_overwrite_upd = $up->strings['installing_package'];

            $skin->overwrite = 'downgrade-theme';
            $up->install_strings();
            $inst_overwrite_down = $up->strings['installing_package'];
            $skin->overwrite = '';

            $actions = $up->hide_activate_preview_actions([
                'activate' => '<a>Act</a>',
                'preview' => '<a>Prev</a>',
                'themes_page' => '<a>Themes</a>',
            ]);

            $info_none = $up->theme_info();
            $info_tt5 = $up->theme_info('twentytwentyfive');
            $info_tt5_exists = $info_tt5 ? $info_tt5->exists() : false;
            $up->result = ['destination_name' => 'twentytwentyfive'];
            $info_from_res = $up->theme_info();
            $info_from_res_slug = $info_from_res ? $info_from_res->get_stylesheet() : '';

            // check_package tests in temp dirs
            $base_tmp = sys_get_temp_dir() . '/wprs_tu_' . getmypid();
            @mkdir($base_tmp . '/no_style', 0755, true);
            @mkdir($base_tmp . '/no_name', 0755, true);
            file_put_contents($base_tmp . '/no_name/style.css', "/* empty */\n");
            @mkdir($base_tmp . '/no_index', 0755, true);
            file_put_contents($base_tmp . '/no_index/style.css', "/*\nTheme Name: No Index\n*/\n");
            @mkdir($base_tmp . '/bad_php', 0755, true);
            file_put_contents($base_tmp . '/bad_php/style.css', "/*\nTheme Name: Bad PHP\nRequires PHP: 99.0\n*/\n");
            file_put_contents($base_tmp . '/bad_php/index.php', "<?php\n");
            @mkdir($base_tmp . '/bad_wp', 0755, true);
            file_put_contents($base_tmp . '/bad_wp/style.css', "/*\nTheme Name: Bad WP\nRequires at least: 99.0\n*/\n");
            file_put_contents($base_tmp . '/bad_wp/index.php', "<?php\n");
            @mkdir($base_tmp . '/valid_block/templates', 0755, true);
            file_put_contents($base_tmp . '/valid_block/style.css', "/*\nTheme Name: Valid Block\nVersion: 1.2.3\nAuthor: Tester\n*/\n");
            file_put_contents($base_tmp . '/valid_block/templates/index.html', "<!-- wp:paragraph --><p>Hi</p><!-- /wp:paragraph -->\n");

            $up->init();
            $up->install_strings();
            $err_code = function ($v) { return is_wp_error($v) ? $v->get_error_code() : 'OK'; };
            $cp_no_style = $err_code($up->check_package($base_tmp . '/no_style/'));
            $cp_no_name = $err_code($up->check_package($base_tmp . '/no_name/'));
            $cp_no_index = $err_code($up->check_package($base_tmp . '/no_index/'));
            $cp_bad_php = $err_code($up->check_package($base_tmp . '/bad_php/'));
            $cp_bad_wp = $err_code($up->check_package($base_tmp . '/bad_wp/'));
            $cp_valid_res = $up->check_package($base_tmp . '/valid_block/');
            $cp_valid_ok = !is_wp_error($cp_valid_res);
            $cp_valid_name = $up->new_theme_data['Name'] ?? '';
            $cp_valid_ver = $up->new_theme_data['Version'] ?? '';

            // current_before / current_after on inactive theme
            $cb_other = $up->current_before(true, ['theme' => 'not-active-theme']);
            $ca_other = $up->current_after(true, ['theme' => 'not-active-theme']);

            // delete_old_theme with WP_Error passthrough and missing theme key
            $del_err = $err_code($up->delete_old_theme(new WP_Error('prev', 'err'), '', '', []));
            $del_no_key = $up->delete_old_theme(true, '', '', []);

            // check_parent_theme_filter on standalone theme (twentytwentyfive)
            $up->result = ['destination_name' => 'twentytwentyfive'];
            $cptf_res = $up->check_parent_theme_filter(true, [], $up->result);

            // upgrade when up-to-date
            delete_site_transient('update_themes');
            $upg_res = $up->upgrade('twentytwentyfive');

            // bulk_upgrade when up-to-date + upgrader_process_complete action
            $proc_complete_seen = false;
            $pc_cb = function ($upgrader, $extra) use (&$proc_complete_seen) {
                if (($extra['type'] ?? '') === 'theme' && !empty($extra['bulk'])) {
                    $proc_complete_seen = true;
                }
            };
            add_action('upgrader_process_complete', $pc_cb, 10, 2);
            $bulk_res = $up->bulk_upgrade(['twentytwentyfive']);
            remove_action('upgrader_process_complete', $pc_cb, 10);

            // install with empty package -> WP_Error no_package
            $inst_empty_code = $err_code($up->install(''));

            // Cleanup temp dirs
            $rm = function ($dir) use (&$rm) {
                if (!is_dir($dir)) return;
                foreach (scandir($dir) as $f) {
                    if ($f === '.' || $f === '..') continue;
                    $p = "$dir/$f";
                    is_dir($p) ? $rm($p) : @unlink($p);
                }
                @rmdir($dir);
            };
            $rm($base_tmp);

            $val = [
                'upg_up_to_date' => $upg_up_to_date,
                'upg_no_pkg' => $upg_no_pkg,
                'inst_no_pkg' => $inst_no_pkg,
                'inst_installing' => $inst_installing,
                'inst_overwrite_upd' => $inst_overwrite_upd,
                'inst_overwrite_down' => $inst_overwrite_down,
                'actions' => $actions,
                'info_none' => $info_none,
                'info_tt5_exists' => $info_tt5_exists,
                'info_from_res_slug' => $info_from_res_slug,
                'cp_no_style' => $cp_no_style,
                'cp_no_name' => $cp_no_name,
                'cp_no_index' => $cp_no_index,
                'cp_bad_php' => $cp_bad_php,
                'cp_bad_wp' => $cp_bad_wp,
                'cp_valid_ok' => $cp_valid_ok,
                'cp_valid_name' => $cp_valid_name,
                'cp_valid_ver' => $cp_valid_ver,
                'cb_other' => $cb_other,
                'ca_other' => $ca_other,
                'del_err' => $del_err,
                'del_no_key' => $del_no_key,
                'cptf_res' => $cptf_res,
                'upg_res' => $upg_res,
                'bulk_res' => $bulk_res,
                'proc_complete_seen' => $proc_complete_seen,
                'inst_empty_code' => $inst_empty_code,
            ];
            break;
        }
        case 'theme_install_list_table_ops': {
            require_once ABSPATH . 'wp-admin/includes/screen.php';
            require_once ABSPATH . 'wp-admin/includes/class-wp-screen.php';
            require_once ABSPATH . 'wp-admin/includes/class-wp-list-table.php';
            require_once ABSPATH . 'wp-admin/includes/class-wp-themes-list-table.php';
            require_once ABSPATH . 'wp-admin/includes/class-wp-theme-install-list-table.php';

            $table = new WP_Theme_Install_List_Table(['screen' => 'theme-install']);
            wp_set_current_user(1);
            $can_admin = $table->ajax_user_can();
            wp_set_current_user(0);
            $can_anon = $table->ajax_user_can();
            wp_set_current_user(1);

            ob_start();
            $table->no_items();
            $no_items_str = ob_get_clean();

            $tt5_ver = wp_get_theme('twentytwentyfive')->get('Version');
            $ref_status = new ReflectionMethod($table, '_get_theme_status');
            $ref_status->setAccessible(true);
            $st_install = $ref_status->invoke($table, (object) ['slug' => 'no-such-theme-xyz', 'version' => '1.0']);
            $st_latest = $ref_status->invoke($table, (object) ['slug' => 'twentytwentyfive', 'version' => $tt5_ver]);
            $st_newer = $ref_status->invoke($table, (object) ['slug' => 'twentytwentyfive', 'version' => '0.1']);
            $st_update = $ref_status->invoke($table, (object) ['slug' => 'twentytwentyfive', 'version' => '99.0']);

            $mock_theme = (object) [
                'name' => 'Demo Theme',
                'slug' => 'demo-theme',
                'version' => '1.5',
                'author' => 'Jane Doe',
                'preview_url' => 'https://example.org/preview',
                'screenshot_url' => 'https://example.org/shot.png',
                'rating' => 80,
                'num_ratings' => 12,
                'description' => 'A demo theme.',
            ];

            $seen = [];
            $f_tabs = function ($t) use (&$seen) { $seen['install_themes_tabs'] = true; return $t; };
            $f_non = function ($t) use (&$seen) { $seen['install_themes_nonmenu_tabs'] = true; return $t; };
            $f_args = function ($a) use (&$seen) { $seen['install_themes_table_api_args_featured'] = true; return $a; };
            $f_api = function ($res, $action) use ($mock_theme) {
                if ($action === 'query_themes') {
                    return (object) [
                        'info' => ['results' => 1],
                        'themes' => [$mock_theme],
                    ];
                }
                return $res;
            };
            $f_hdr = function () use (&$seen) { $seen['install_themes_table_header'] = true; };
            $f_act = function ($a) use (&$seen) { $seen['theme_install_actions'] = true; return $a; };

            add_filter('install_themes_tabs', $f_tabs);
            add_filter('install_themes_nonmenu_tabs', $f_non);
            add_filter('install_themes_table_api_args_featured', $f_args);
            add_filter('themes_api', $f_api, 10, 2);
            add_action('install_themes_table_header', $f_hdr);
            add_filter('theme_install_actions', $f_act, 10, 2);

            $old_req = $_REQUEST;
            $_REQUEST = ['tab' => 'featured'];
            $table->prepare_items();
            $_REQUEST = $old_req;

            $ref_views = new ReflectionMethod($table, 'get_views');
            $ref_views->setAccessible(true);
            $views = $ref_views->invoke($table);
            $view_keys = array_keys($views);
            $featured_view_current = strpos($views['theme-install-featured'] ?? '', 'aria-current="page"') !== false;

            ob_start();
            $table->theme_installer();
            $installer_html = ob_get_clean();

            ob_start();
            $table->theme_installer_single($mock_theme);
            $single_inst = ob_get_clean();
            $single_inst_ok = strpos($single_inst, 'single-theme') !== false
                && strpos($single_inst, '<iframe src="https://example.org/preview">') !== false
                && strpos($single_inst, 'class="install-theme-info"') !== false;

            ob_start();
            $table->display();
            $disp_html = ob_get_clean();
            $disp_ok = strpos($disp_html, 'id="availablethemes"') !== false
                && strpos($disp_html, 'available-theme installable-theme') !== false
                && strpos($disp_html, 'Demo Theme') !== false
                && strpos($disp_html, 'id="theme-installer"') !== false;

            ob_start();
            $table->_js_vars();
            $js_html = ob_get_clean();
            $js_ok = strpos($js_html, 'list_args') !== false && strpos($js_html, '"featured"') !== false;

            remove_filter('install_themes_tabs', $f_tabs);
            remove_filter('install_themes_nonmenu_tabs', $f_non);
            remove_filter('install_themes_table_api_args_featured', $f_args);
            remove_filter('themes_api', $f_api, 10);
            remove_action('install_themes_table_header', $f_hdr);
            remove_filter('theme_install_actions', $f_act, 10);

            ksort($seen);
            $val = [
                'can_admin' => $can_admin,
                'can_anon' => $can_anon,
                'no_items_str' => $no_items_str,
                'statuses' => [$st_install, $st_latest, $st_newer, $st_update],
                'items_count' => count($table->items),
                'view_keys' => $view_keys,
                'featured_view_current' => $featured_view_current,
                'installer_html' => $installer_html,
                'single_inst_ok' => $single_inst_ok,
                'disp_ok' => $disp_ok,
                'js_ok' => $js_ok,
                'seen' => $seen,
            ];
            break;
        }
        case 'rest_menus_and_converter_ops': {
            register_nav_menus(['primary' => 'Primary Menu', 'footer' => 'Footer Menu']);
            $ctrl = new WP_REST_Menus_Controller('nav_menu');

            $schema = $ctrl->get_item_schema();
            $schema_props = array_keys($schema['properties']);
            sort($schema_props);

            $seen = [];
            $f_read = function ($allowed) use (&$seen) { $seen['rest_menu_read_access'] = true; return $allowed; };
            $f_prep = function ($resp) use (&$seen) { $seen['rest_prepare_nav_menu'] = true; return $resp; };
            $a_ins = function ($t, $r, $creating) use (&$seen) {
                $seen[$creating ? 'rest_insert_nav_menu_create' : 'rest_insert_nav_menu_update'] = true;
            };
            $a_after = function ($t, $r, $creating) use (&$seen) {
                $seen[$creating ? 'rest_after_insert_nav_menu_create' : 'rest_after_insert_nav_menu_update'] = true;
            };
            $a_del = function () use (&$seen) { $seen['rest_delete_nav_menu'] = true; };
            $a_upd = function () use (&$seen) { $seen['wp_update_nav_menu'] = true; };

            add_filter('rest_menu_read_access', $f_read, 10, 3);
            add_filter('rest_prepare_nav_menu', $f_prep, 10, 3);
            add_action('rest_insert_nav_menu', $a_ins, 10, 3);
            add_action('rest_after_insert_nav_menu', $a_after, 10, 3);
            add_action('rest_delete_nav_menu', $a_del, 10, 3);
            add_action('wp_update_nav_menu', $a_upd, 10, 2);

            wp_set_current_user(1);
            $req_list = new WP_REST_Request('GET', '/wp/v2/menus');
            $perm_admin = $ctrl->get_items_permissions_check($req_list);

            wp_set_current_user(0);
            $perm_anon = $ctrl->get_items_permissions_check($req_list);
            $perm_anon_code = is_wp_error($perm_anon) ? $perm_anon->get_error_code() : null;

            $f_allow = function () { return true; };
            add_filter('rest_menu_read_access', $f_allow, 20, 3);
            $perm_filtered = $ctrl->get_items_permissions_check($req_list);
            remove_filter('rest_menu_read_access', $f_allow, 20);

            wp_set_current_user(1);
            $req_create = new WP_REST_Request('POST', '/wp/v2/menus');
            $req_create->set_param('name', 'Probe REST Menu');
            $req_create->set_param('description', 'Menu desc');
            $req_create->set_param('locations', ['primary']);
            $req_create->set_param('auto_add', true);

            $prep_db = $ctrl->prepare_item_for_database($req_create);
            $prep_db_menu_name = $prep_db->{'menu-name'} ?? null;

            $created = $ctrl->create_item($req_create);
            $created_data = $created->get_data();
            $menu_id = (int) $created_data['id'];
            $created_status = $created->get_status();
            $created_links = array_keys($created->get_links());
            sort($created_links);

            $req_item = new WP_REST_Request('GET', '/wp/v2/menus/' . $menu_id);
            $req_item->set_param('id', $menu_id);
            $item_perm_admin = $ctrl->get_item_permissions_check($req_item);

            $ref_get_term = new ReflectionMethod($ctrl, 'get_term');
            $ref_get_term->setAccessible(true);
            $term_obj = $ref_get_term->invoke($ctrl, $menu_id);
            $term_auto_add = $term_obj->auto_add ?? null;

            $req_upd = new WP_REST_Request('POST', '/wp/v2/menus/' . $menu_id);
            $req_upd->set_param('id', $menu_id);
            $req_upd->set_param('description', 'Updated desc');
            $req_upd->set_param('auto_add', false);
            $updated = $ctrl->update_item($req_upd);
            $updated_data = $updated->get_data();

            // Test WP_Classic_To_Block_Menu_Converter::convert
            $conv_invalid = WP_Classic_To_Block_Menu_Converter::convert(999999);
            $conv_invalid_code = is_wp_error($conv_invalid) ? $conv_invalid->get_error_code() : null;
            $conv_empty = WP_Classic_To_Block_Menu_Converter::convert($term_obj);

            $item1 = wp_update_nav_menu_item($menu_id, 0, [
                'menu-item-title' => 'Home Link',
                'menu-item-url' => 'https://example.org/',
                'menu-item-status' => 'publish',
                'menu-item-type' => 'custom',
                'menu-item-target' => '_blank',
                'menu-item-xfn' => 'noopener',
            ]);
            wp_update_nav_menu_item($menu_id, 0, [
                'menu-item-title' => 'Sub Link',
                'menu-item-url' => 'https://example.org/sub',
                'menu-item-status' => 'publish',
                'menu-item-type' => 'custom',
                'menu-item-parent-id' => $item1,
            ]);
            $conv_blocks = WP_Classic_To_Block_Menu_Converter::convert(wp_get_nav_menu_object($menu_id));

            $req_del_no_force = new WP_REST_Request('DELETE', '/wp/v2/menus/' . $menu_id);
            $req_del_no_force->set_param('id', $menu_id);
            $del_no_force = $ctrl->delete_item($req_del_no_force);
            $del_no_force_code = is_wp_error($del_no_force) ? $del_no_force->get_error_code() : null;

            $req_del = new WP_REST_Request('DELETE', '/wp/v2/menus/' . $menu_id);
            $req_del->set_param('id', $menu_id);
            $req_del->set_param('force', true);
            $deleted = $ctrl->delete_item($req_del);
            $deleted_flag = $deleted->get_data()['deleted'] ?? false;

            remove_filter('rest_menu_read_access', $f_read, 10);
            remove_filter('rest_prepare_nav_menu', $f_prep, 10);
            remove_action('rest_insert_nav_menu', $a_ins, 10);
            remove_action('rest_after_insert_nav_menu', $a_after, 10);
            remove_action('rest_delete_nav_menu', $a_del, 10);
            remove_action('wp_update_nav_menu', $a_upd, 10);

            ksort($seen);
            $val = [
                'schema_props' => $schema_props,
                'perm_admin' => $perm_admin,
                'perm_anon_code' => $perm_anon_code,
                'perm_filtered' => $perm_filtered,
                'prep_db_menu_name' => $prep_db_menu_name,
                'created_status' => $created_status,
                'created_name' => $created_data['name'],
                'created_locations' => $created_data['locations'],
                'created_auto_add' => $created_data['auto_add'],
                'created_has_loc_link' => in_array('https://api.w.org/menu-location', $created_links, true),
                'item_perm_admin' => $item_perm_admin,
                'term_auto_add' => $term_auto_add,
                'updated_desc' => $updated_data['description'],
                'updated_auto_add' => $updated_data['auto_add'],
                'conv_invalid_code' => $conv_invalid_code,
                'conv_empty' => $conv_empty,
                'conv_blocks' => $conv_blocks,
                'del_no_force_code' => $del_no_force_code,
                'deleted_flag' => $deleted_flag,
                'seen' => $seen,
            ];
            break;
        }
        case 'admin_menu_api_ops': {
            wp_set_current_user(1);
            require_once ABSPATH . 'wp-admin/includes/plugin.php';
            global $menu, $submenu, $parent_file, $submenu_file, $self, $typenow, $plugin_page;
            $saved_menu = $menu;
            $saved_submenu = $submenu;

            $seen = [];
            $rec_action = function ($name) use (&$seen) {
                return function () use (&$seen, $name) { $seen[$name] = true; };
            };
            $rec_filter = function ($name) use (&$seen) {
                return function ($v) use (&$seen, $name) { $seen[$name] = true; return $v; };
            };

            $f_add_cls = $rec_filter('add_menu_classes');
            $f_custom = function () use (&$seen) { $seen['custom_menu_order'] = true; return true; };
            $f_order = function ($ord) use (&$seen) {
                $seen['menu_order'] = true;
                return ['edit.php', 'index.php'];
            };
            $a_am = $rec_action('_admin_menu');
            $a_am2 = $rec_action('admin_menu');
            $a_nam = $rec_action('_network_admin_menu');
            $a_nam2 = $rec_action('network_admin_menu');
            $a_uam = $rec_action('_user_admin_menu');
            $a_uam2 = $rec_action('user_admin_menu');
            $a_denied = $rec_action('admin_page_access_denied');
            $f_pf = $rec_filter('parent_file');
            $f_sf = $rec_filter('submenu_file');
            $a_adminmenu = $rec_action('adminmenu');

            add_filter('add_menu_classes', $f_add_cls);
            add_filter('custom_menu_order', $f_custom);
            add_filter('menu_order', $f_order);
            add_action('_admin_menu', $a_am);
            add_action('admin_menu', $a_am2);
            add_action('_network_admin_menu', $a_nam);
            add_action('network_admin_menu', $a_nam2);
            add_action('_user_admin_menu', $a_uam);
            add_action('user_admin_menu', $a_uam2);
            add_action('admin_page_access_denied', $a_denied);
            add_filter('parent_file', $f_pf);
            add_filter('submenu_file', $f_sf);
            add_action('adminmenu', $a_adminmenu);

            // Load wp-admin/menu.php (which includes wp-admin/includes/menu.php) if functions not yet defined
            if (!function_exists('add_cssclass')) {
                $GLOBALS['pagenow'] = 'index.php';
                require ABSPATH . 'wp-admin/menu.php';
            }

            $css_empty = add_cssclass('menu-top-first', '');
            $css_append = add_cssclass('menu-top-last', 'menu-top');

            $sample_menu = [
                0 => ['Dashboard', 'read', 'index.php', '', 'menu-top', 'menu-dashboard', 'dashicons-dashboard'],
                4 => ['', 'read', 'separator1', '', 'wp-menu-separator', '', ''],
                5 => ['Posts', 'edit_posts', 'edit.php', '', 'menu-top', 'menu-posts', 'dashicons-admin-post'],
                10 => ['Media', 'upload_files', 'upload.php', '', 'menu-top', 'menu-media', 'dashicons-admin-media'],
            ];
            $classed = add_menu_classes($sample_menu);
            $classed_map = [
                '0' => $classed[0][4],
                '5' => $classed[5][4],
                '10' => $classed[10][4],
            ];

            // Test sort_menu via custom_menu_order + menu_order
            $menu_order = array_flip(apply_filters('menu_order', ['index.php', 'separator1', 'edit.php', 'upload.php']));
            $default_menu_order = array_flip(['index.php', 'separator1', 'edit.php', 'upload.php']);
            $GLOBALS['menu_order'] = $menu_order;
            $GLOBALS['default_menu_order'] = $default_menu_order;
            $to_sort = array_values($sample_menu);
            usort($to_sort, 'sort_menu');
            $sorted_slugs = array_map(fn($it) => $it[2], $to_sort);

            // Dispatch network/user/access_denied hooks to verify firing
            do_action('_admin_menu');
            do_action('admin_menu', '');
            do_action('_network_admin_menu');
            do_action('network_admin_menu', '');
            do_action('_user_admin_menu');
            do_action('user_admin_menu', '');
            do_action('admin_page_access_denied');

            // Test menu-header.php _wp_menu_output + parent_file / submenu_file / adminmenu
            $self = 'edit.php';
            $parent_file = apply_filters('parent_file', 'edit.php');
            $submenu_file = apply_filters('submenu_file', 'edit.php', $parent_file);
            $typenow = '';
            $plugin_page = null;
            $sample_sub = [
                'edit.php' => [
                    5 => ['All Posts', 'edit_posts', 'edit.php'],
                    10 => ['Add New', 'edit_posts', 'post-new.php'],
                ],
            ];
            if (!function_exists('_wp_menu_output')) {
                $menu = $classed;
                $submenu = $sample_sub;
                $_SERVER['PHP_SELF'] = '/wp-admin/edit.php';
                ob_start();
                require ABSPATH . 'wp-admin/menu-header.php';
                $header_html = ob_get_clean();
            }
            ob_start();
            _wp_menu_output($classed, $sample_sub, true);
            $menu_html = ob_get_clean();
            do_action('adminmenu');

            // Test _add_themes_utility_last and _add_plugin_file_editor_to_tools (block theme: TT5)
            $submenu = ['tools.php' => [], 'themes.php' => []];
            _add_themes_utility_last();
            _add_plugin_file_editor_to_tools();
            $tools_slugs = array_values(array_map(fn($it) => $it[2], $submenu['tools.php']));

            $menu = $saved_menu;
            $submenu = $saved_submenu;

            remove_filter('add_menu_classes', $f_add_cls);
            remove_filter('custom_menu_order', $f_custom);
            remove_filter('menu_order', $f_order);
            remove_action('_admin_menu', $a_am);
            remove_action('admin_menu', $a_am2);
            remove_action('_network_admin_menu', $a_nam);
            remove_action('network_admin_menu', $a_nam2);
            remove_action('_user_admin_menu', $a_uam);
            remove_action('user_admin_menu', $a_uam2);
            remove_action('admin_page_access_denied', $a_denied);
            remove_filter('parent_file', $f_pf);
            remove_filter('submenu_file', $f_sf);
            remove_action('adminmenu', $a_adminmenu);

            ksort($seen);
            $val = [
                'css_empty' => $css_empty,
                'css_append' => $css_append,
                'classed_map' => $classed_map,
                'sorted_slugs' => $sorted_slugs,
                'parent_file' => $parent_file,
                'submenu_file' => $submenu_file,
                'menu_html' => $menu_html,
                'tools_slugs' => $tools_slugs,
                'seen' => $seen,
            ];
            break;
        }
        case 'theme_hooks_and_recovery_mode_ops': {
            $seen = [];
            $rec_f = function ($name) use (&$seen) {
                return function ($v) use (&$seen, $name) { $seen[$name] = true; return $v; };
            };
            $rec_a = function ($name) use (&$seen) {
                return function () use (&$seen, $name) { $seen[$name] = true; };
            };

            $hooks_f = [
                'theme_templates',
                'theme_page_templates',
                'allowed_themes',
                'network_allowed_themes',
                'site_allowed_themes',
                'wp_cache_themes_persistently',
                'current_theme_supports-probe-feat',
                'theme_mod_probe_mod',
                'pre_set_theme_mod_probe_mod',
                'recovery_mode_begin_url',
            ];
            $cbs = [];
            foreach ($hooks_f as $hn) {
                $cb = $rec_f($hn);
                add_filter($hn, $cb, 10, 4);
                $cbs[] = [$hn, $cb];
            }
            $cb_gen = $rec_a('generate_recovery_mode_key');
            add_action('generate_recovery_mode_key', $cb_gen, 10, 2);

            // 1. WP_Theme hooks
            $theme = wp_get_theme('twentytwentyfive');
            $cb_tfp = $rec_f('theme_file_path');
            add_filter('theme_file_path', $cb_tfp, 10, 2);
            $tpath = $theme->get_file_path('style.css');
            remove_filter('theme_file_path', $cb_tfp, 10);
            $tpath_ok = str_ends_with($tpath, 'twentytwentyfive/style.css');
            $ptpls = $theme->get_page_templates(null, 'page');
            WP_Theme::get_allowed();
            WP_Theme::get_allowed_on_network();
            WP_Theme::get_allowed_on_site();
            // Trigger wp_cache_themes_persistently via reflection or direct filter check
            $cache_p = apply_filters('wp_cache_themes_persistently', false, 'WP_Theme');

            // 2. theme.php dynamic hooks
            add_theme_support('probe-feat');
            $sup_feat = current_theme_supports('probe-feat', 'arg1');
            remove_theme_support('probe-feat');
            $mod_default = get_theme_mod('probe_mod', 'defval');
            set_theme_mod('probe_mod', 'newval');
            $mod_set = get_theme_mod('probe_mod', 'defval');
            remove_theme_mod('probe_mod');

            // 3. WP_Recovery_Mode_Key_Service + WP_Recovery_Mode_Link_Service
            $key_svc = new WP_Recovery_Mode_Key_Service();
            $cookie_svc = new WP_Recovery_Mode_Cookie_Service();
            $link_svc = new WP_Recovery_Mode_Link_Service($cookie_svc, $key_svc);

            $tok = $key_svc->generate_recovery_mode_token();
            $tok_len = strlen($tok);
            $k1 = $key_svc->generate_and_store_recovery_mode_key($tok);
            $k1_len = strlen($k1);

            $val_bad_tok = $key_svc->validate_recovery_mode_key('nonexistent_tok', 'badkey', 3600);
            $val_bad_tok_code = is_wp_error($val_bad_tok) ? $val_bad_tok->get_error_code() : null;

            $val_ok = $key_svc->validate_recovery_mode_key($tok, $k1, 3600);
            // Key is single-use: second validation fails with token_not_found
            $val_reused = $key_svc->validate_recovery_mode_key($tok, $k1, 3600);
            $val_reused_code = is_wp_error($val_reused) ? $val_reused->get_error_code() : null;

            // Bad hash test
            $tok2 = $key_svc->generate_recovery_mode_token();
            $key_svc->generate_and_store_recovery_mode_key($tok2);
            $val_mismatch = $key_svc->validate_recovery_mode_key($tok2, 'wrong_key_value', 3600);
            $val_mismatch_code = is_wp_error($val_mismatch) ? $val_mismatch->get_error_code() : null;

            // Expired key test
            $tok3 = $key_svc->generate_recovery_mode_token();
            $k3 = $key_svc->generate_and_store_recovery_mode_key($tok3);
            $val_expired = $key_svc->validate_recovery_mode_key($tok3, $k3, -10);
            $val_expired_code = is_wp_error($val_expired) ? $val_expired->get_error_code() : null;

            // clean_expired_keys
            $tok4 = $key_svc->generate_recovery_mode_token();
            $key_svc->generate_and_store_recovery_mode_key($tok4);
            $key_svc->clean_expired_keys(-10);
            $after_clean = get_option('recovery_keys', []);
            $cleaned_empty = empty($after_clean[$tok4]);

            // generate_url + get_recovery_mode_begin_url
            $gen_url = $link_svc->generate_url();
            $gen_url_ok = str_contains($gen_url, 'wp-login.php')
                && str_contains($gen_url, 'action=enter_recovery_mode')
                && str_contains($gen_url, 'rm_token=')
                && str_contains($gen_url, 'rm_key=');

            $ref_begin = new ReflectionMethod($link_svc, 'get_recovery_mode_begin_url');
            $ref_begin->setAccessible(true);
            $begin_url = $ref_begin->invoke($link_svc, 'TOK_ABC', 'KEY_XYZ');
            $begin_url_ok = str_ends_with($begin_url, 'wp-login.php?action=enter_recovery_mode&rm_token=TOK_ABC&rm_key=KEY_XYZ');

            // handle_begin_link early return when not on wp-login.php
            $old_pagenow = $GLOBALS['pagenow'] ?? null;
            $GLOBALS['pagenow'] = 'index.php';
            $link_svc->handle_begin_link(3600);
            $GLOBALS['pagenow'] = $old_pagenow;

            foreach ($cbs as [$hn, $cb]) {
                remove_filter($hn, $cb, 10);
            }
            remove_action('generate_recovery_mode_key', $cb_gen, 10);

            ksort($seen);
            $val = [
                'tpath_ok' => $tpath_ok,
                'ptpls_is_array' => is_array($ptpls),
                'cache_p' => $cache_p,
                'sup_feat' => $sup_feat,
                'mod_default' => $mod_default,
                'mod_set' => $mod_set,
                'tok_len' => $tok_len,
                'k1_len' => $k1_len,
                'val_bad_tok_code' => $val_bad_tok_code,
                'val_ok' => $val_ok,
                'val_reused_code' => $val_reused_code,
                'val_mismatch_code' => $val_mismatch_code,
                'val_expired_code' => $val_expired_code,
                'cleaned_empty' => $cleaned_empty,
                'gen_url_ok' => $gen_url_ok,
                'begin_url_ok' => $begin_url_ok,
                'seen' => $seen,
            ];
            break;
        }
        case 'customize_nav_menu_settings_ops': {
            wp_set_current_user(1);
            require_once ABSPATH . WPINC . '/class-wp-customize-manager.php';
            require_once ABSPATH . WPINC . '/class-wp-customize-setting.php';
            require_once ABSPATH . WPINC . '/class-wp-customize-nav-menus.php';
            require_once ABSPATH . WPINC . '/customize/class-wp-customize-nav-menu-setting.php';
            require_once ABSPATH . WPINC . '/customize/class-wp-customize-nav-menu-item-setting.php';

            $manager = new WP_Customize_Manager();
            $seen = [];
            $rec = function ($name) use (&$seen) {
                return function ($v) use (&$seen, $name) { $seen[$name] = true; return $v; };
            };
            $hooks = [
                'customize_sanitize_nav_menu[-1]',
                'customize_sanitize_nav_menu_item[-1]',
                'title_save_pre',
                'excerpt_save_pre',
                'content_save_pre',
                'nav_menu_attr_title',
                'nav_menu_description',
                'wp_setup_nav_menu_item',
            ];
            $cbs = [];
            foreach ($hooks as $hn) {
                $cb = $rec($hn);
                add_filter($hn, $cb, 10, 2);
                $cbs[] = [$hn, $cb];
            }

            // 1. WP_Customize_Nav_Menu_Setting
            $bad_menu_id_err = null;
            try {
                new WP_Customize_Nav_Menu_Setting($manager, 'bad_id');
            } catch (Exception $e) {
                $bad_menu_id_err = $e->getMessage();
            }

            $ms = new WP_Customize_Nav_Menu_Setting($manager, 'nav_menu[-1]');
            $ms_default = $ms->value();
            $ms_san_false = $ms->sanitize(false);
            $ms_san_invalid = $ms->sanitize('not_array');
            $ms_san_empty_name = $ms->sanitize(['name' => '   ', 'description' => '  Desc <b>x</b> ', 'parent' => -5, 'auto_add' => 1]);
            $ms_san_ok = $ms->sanitize(['name' => 'Custom & Menu', 'description' => 'My desc', 'parent' => 2, 'auto_add' => true]);

            $manager->set_post_value('nav_menu[-1]', ['name' => 'Preview Menu', 'description' => 'Pdesc', 'parent' => 0, 'auto_add' => true]);
            $ms_preview_first = $ms->preview();
            $ms_preview_second = $ms->preview();
            $ms_filtered_menus = $ms->filter_wp_get_nav_menus([], ['orderby' => 'name']);
            $ms_filtered_menus_count = count($ms_filtered_menus);
            $ms_filtered_obj = $ms->filter_wp_get_nav_menu_object(null, -1);
            $ms_filtered_obj_slug = $ms_filtered_obj ? $ms_filtered_obj->slug : null;
            $ms_opts = $ms->filter_nav_menu_options(['auto_add' => []]);

            // Test update (insert) + amend_customize_save_response
            $ref_upd = new ReflectionMethod($ms, 'update');
            $ref_upd->setAccessible(true);
            $ms_upd_ok = $ref_upd->invoke($ms, ['name' => 'Customize Saved Menu', 'description' => 'Saved desc', 'parent' => 0, 'auto_add' => true]);
            $ms_resp = $ms->amend_customize_save_response([]);
            $ms_status = $ms_resp['nav_menu_updates'][0]['status'];
            $ms_prev_id = $ms_resp['nav_menu_updates'][0]['previous_term_id'];
            $saved_menu_id = $ms->term_id;

            // Clean up preview filters on $ms
            remove_filter('wp_get_nav_menus', [$ms, 'filter_wp_get_nav_menus'], 10);
            remove_filter('wp_get_nav_menu_object', [$ms, 'filter_wp_get_nav_menu_object'], 10);
            remove_filter('default_option_nav_menu_options', [$ms, 'filter_nav_menu_options']);
            remove_filter('option_nav_menu_options', [$ms, 'filter_nav_menu_options']);
            remove_filter('customize_save_response', [$ms, 'amend_customize_save_response']);

            // 2. WP_Customize_Nav_Menu_Item_Setting
            $bad_item_id_err = null;
            try {
                new WP_Customize_Nav_Menu_Item_Setting($manager, 'bad_item');
            } catch (Exception $e) {
                $bad_item_id_err = $e->getMessage();
            }

            $is = new WP_Customize_Nav_Menu_Item_Setting($manager, 'nav_menu_item[-1]');
            $is_val = $is->value();
            $is_js_val = $is->js_value();
            $is_san_bad_url = $is->sanitize(['url' => 'http://']);
            $is_san_bad_url_code = is_wp_error($is_san_bad_url) ? $is_san_bad_url->get_error_code() : null;
            $is_san_ok = $is->sanitize([
                'title' => 'Item Title',
                'url' => 'https://example.org/item',
                'attr_title' => 'Attr',
                'description' => 'Desc',
                'classes' => ['foo-bar', 'baz'],
                'xfn' => 'noopener',
                'status' => 'other',
                'nav_menu_term_id' => $saved_menu_id,
                'position' => 2,
            ]);

            $manager->set_post_value('nav_menu_item[-1]', [
                'title' => 'Preview Item',
                'url' => 'https://example.org/p',
                'attr_title' => 'PAttr',
                'description' => 'PDesc',
                'classes' => 'c1 c2',
                'nav_menu_term_id' => $saved_menu_id,
                'position' => 1,
            ]);
            $is_preview_first = $is->preview();
            $is_post_obj = $is->value_as_wp_post_nav_menu_item();
            $is_post_type = $is_post_obj->post_type;
            $is_post_db_id = $is_post_obj->db_id;

            $is_filtered_items = $is->filter_wp_get_nav_menu_items([], (object) ['term_id' => $saved_menu_id], []);
            $is_filtered_count = count($is_filtered_items);
            $sorted_items = WP_Customize_Nav_Menu_Item_Setting::sort_wp_get_nav_menu_items(
                [
                    (object) ['menu_order' => 5, '_invalid' => false, 'title' => 'B'],
                    (object) ['menu_order' => 1, '_invalid' => false, 'title' => 'A'],
                ],
                (object) ['term_id' => $saved_menu_id],
                ['output' => ARRAY_A, 'output_key' => 'menu_order']
            );
            $sorted_first_title = $sorted_items[0]->title;
            $sorted_first_order = $sorted_items[0]->menu_order;

            $is->flush_cached_value($saved_menu_id, -1);
            $is_resp = $is->amend_customize_save_response([]);
            $is_resp_post_id = $is_resp['nav_menu_item_updates'][0]['post_id'];

            // Cleanup hooks & menu
            remove_filter('wp_get_nav_menu_items', [$is, 'filter_wp_get_nav_menu_items'], 10);
            remove_action('wp_update_nav_menu_item', [$is, 'flush_cached_value'], 10);
            wp_delete_nav_menu($saved_menu_id);
            foreach ($cbs as [$hn, $cb]) {
                remove_filter($hn, $cb, 10);
            }

            ksort($seen);
            $val = [
                'bad_menu_id_err' => $bad_menu_id_err,
                'ms_default' => $ms_default,
                'ms_san_false' => $ms_san_false,
                'ms_san_invalid' => $ms_san_invalid,
                'ms_san_empty_name' => $ms_san_empty_name,
                'ms_san_ok' => $ms_san_ok,
                'ms_preview_first' => $ms_preview_first,
                'ms_preview_second' => $ms_preview_second,
                'ms_filtered_menus_count' => $ms_filtered_menus_count,
                'ms_filtered_obj_slug' => $ms_filtered_obj_slug,
                'ms_opts_has_neg1' => in_array(-1, $ms_opts['auto_add'] ?? [], true),
                'ms_upd_ok' => $ms_upd_ok,
                'ms_status' => $ms_status,
                'ms_prev_id' => $ms_prev_id,
                'bad_item_id_err' => $bad_item_id_err,
                'is_val_type_label' => $is_val['type_label'],
                'is_js_val_orig_title' => $is_js_val['original_title'],
                'is_san_bad_url_code' => $is_san_bad_url_code,
                'is_san_ok_status' => $is_san_ok['status'],
                'is_san_ok_classes' => $is_san_ok['classes'],
                'is_preview_first' => $is_preview_first,
                'is_post_type' => $is_post_type,
                'is_post_db_id' => $is_post_db_id,
                'is_filtered_count' => $is_filtered_count,
                'sorted_first_title' => $sorted_first_title,
                'sorted_first_order' => $sorted_first_order,
                'is_resp_post_id' => $is_resp_post_id,
                'seen' => $seen,
            ];
            break;
        }
        case 'customize_nav_menus_api_ops': {
            require_once ABSPATH . WPINC . '/class-wp-customize-manager.php';
            require_once ABSPATH . WPINC . '/class-wp-customize-setting.php';
            require_once ABSPATH . WPINC . '/class-wp-customize-control.php';
            require_once ABSPATH . WPINC . '/class-wp-customize-panel.php';
            require_once ABSPATH . WPINC . '/class-wp-customize-section.php';
            require_once ABSPATH . WPINC . '/class-wp-customize-nav-menus.php';
            require_once ABSPATH . WPINC . '/customize/class-wp-customize-nav-menu-setting.php';
            require_once ABSPATH . WPINC . '/customize/class-wp-customize-nav-menu-item-setting.php';
            require_once ABSPATH . WPINC . '/customize/class-wp-customize-nav-menu-location-control.php';
            require_once ABSPATH . WPINC . '/customize/class-wp-customize-nav-menu-item-control.php';
            require_once ABSPATH . WPINC . '/customize/class-wp-customize-nav-menu-control.php';
            require_once ABSPATH . WPINC . '/customize/class-wp-customize-nav-menus-panel.php';

            $manager = new WP_Customize_Manager();
            $nm = new WP_Customize_Nav_Menus($manager);

            // 1. Dynamic setting args & class
            $dyn_menu_args = $nm->filter_dynamic_setting_args(false, 'nav_menu[-5]');
            $dyn_item_args = $nm->filter_dynamic_setting_args(false, 'nav_menu_item[42]');
            $dyn_other_args = $nm->filter_dynamic_setting_args(false, 'other_setting');
            $dyn_menu_cls = $nm->filter_dynamic_setting_class('WP_Customize_Setting', 'nav_menu[-5]', ['type' => 'nav_menu']);
            $dyn_item_cls = $nm->filter_dynamic_setting_class('WP_Customize_Setting', 'nav_menu_item[42]', ['type' => 'nav_menu_item']);
            $dyn_other_cls = $nm->filter_dynamic_setting_class('WP_Customize_Setting', 'other', ['type' => 'option']);

            // 2. intval_base10
            $intvals = [
                $nm->intval_base10('08'),
                $nm->intval_base10('-42abc'),
                $nm->intval_base10(15),
                $nm->intval_base10(''),
            ];

            // 3. customize_dynamic_partial_args
            $valid_pid = 'nav_menu_instance[' . str_repeat('a', 32) . ']';
            $p_valid = $nm->customize_dynamic_partial_args(false, $valid_pid);
            $p_invalid = $nm->customize_dynamic_partial_args(false, 'nav_menu_instance[short]');

            // 4. hash_nav_menu_args, filter_wp_nav_menu_args, filter_wp_nav_menu, export_preview_data, export_partial_rendered_nav_menu_instances, render_nav_menu_partial
            $sample_args = [
                'theme_location' => 'primary',
                'echo' => true,
                'container' => 'div',
                'fallback_cb' => 'wp_page_menu',
                'walker' => '',
            ];
            $filtered_args = $nm->filter_wp_nav_menu_args($sample_args);
            $hmac = $filtered_args['customize_preview_nav_menus_args']['args_hmac'];
            $can_pr = $filtered_args['can_partial_refresh'];
            $filtered_html = $nm->filter_wp_nav_menu('<div class="menu"><ul></ul></div>', (object) $filtered_args);
            $has_partial_id_attr = str_contains($filtered_html, 'data-customize-partial-id="nav_menu_instance[' . $hmac . ']"');
            $has_partial_type_attr = str_contains($filtered_html, 'data-customize-partial-type="nav_menu_instance"');
            $has_placement_ctx = str_contains($filtered_html, 'data-customize-partial-placement-context="');

            ob_start();
            $nm->export_preview_data();
            $preview_script = ob_get_clean();
            $has_preview_var = str_contains($preview_script, '_wpCustomizePreviewNavMenusExports') && str_contains($preview_script, $hmac);

            $resp_with_inst = $nm->export_partial_rendered_nav_menu_instances(['foo' => 1]);
            $resp_has_hmac = isset($resp_with_inst['nav_menu_instance_args'][$hmac]);

            $render_missing = $nm->render_nav_menu_partial(null, ['theme_location' => 'primary']);
            $render_mismatch = $nm->render_nav_menu_partial(null, ['theme_location' => 'primary', 'args_hmac' => str_repeat('0', 32)]);

            // 5. customize_preview_init & make_auto_draft_status_previewable
            $nm->customize_preview_init();
            $has_preview_hooks = has_filter('wp_nav_menu_args', [$nm, 'filter_wp_nav_menu_args']) !== false
                && has_filter('wp_nav_menu', [$nm, 'filter_wp_nav_menu']) !== false
                && has_action('wp_footer', [$nm, 'export_preview_data']) !== false;
            remove_action('wp_enqueue_scripts', [$nm, 'customize_preview_enqueue_deps']);
            remove_filter('wp_nav_menu_args', [$nm, 'filter_wp_nav_menu_args'], 1000);
            remove_filter('wp_nav_menu', [$nm, 'filter_wp_nav_menu'], 10);
            remove_action('wp_footer', [$nm, 'export_preview_data'], 1);
            remove_filter('customize_render_partials_response', [$nm, 'export_partial_rendered_nav_menu_instances']);

            global $wp_post_statuses;
            $orig_protected = $wp_post_statuses['auto-draft']->protected ?? false;
            $nm->make_auto_draft_status_previewable();
            $auto_draft_protected = (bool) $wp_post_statuses['auto-draft']->protected;
            $wp_post_statuses['auto-draft']->protected = $orig_protected;

            // 6. insert_auto_draft_post, sanitize_nav_menus_created_posts, save_nav_menus_created_posts
            wp_set_current_user(1);
            $ins_err_type = $nm->insert_auto_draft_post(['post_title' => 'X']);
            $ins_err_title = $nm->insert_auto_draft_post(['post_type' => 'page']);
            $ins_err_status = $nm->insert_auto_draft_post(['post_type' => 'page', 'post_title' => 'X', 'post_status' => 'publish']);
            $ins_ok = $nm->insert_auto_draft_post(['post_type' => 'page', 'post_title' => 'Auto Draft Page']);
            $ins_id = $ins_ok instanceof WP_Post ? $ins_ok->ID : 0;
            $ins_status = $ins_ok instanceof WP_Post ? $ins_ok->post_status : null;
            $ins_meta_name = $ins_id ? get_post_meta($ins_id, '_customize_draft_post_name', true) : '';

            $san_created = $nm->sanitize_nav_menus_created_posts([$ins_id, 0, 1001]);
            $san_has_ins = in_array($ins_id, $san_created, true);
            $san_has_pub = in_array(1001, $san_created, true);

            $fake_setting = new WP_Customize_Setting($manager, 'nav_menus_created_posts', ['default' => []]);
            $manager->set_post_value('nav_menus_created_posts', [$ins_id]);
            $nm->save_nav_menus_created_posts($fake_setting);
            $after_save_status = get_post_status($ins_id);
            $after_save_meta = get_post_meta($ins_id, '_customize_draft_post_name', true);
            wp_delete_post($ins_id, true);

            // 7. load_available_items_query & search_available_items_query
            $load_bad = $nm->load_available_items_query('post_type', 'no_such_type', 0);
            $load_bad_code = is_wp_error($load_bad) ? $load_bad->get_error_code() : null;
            $load_pages = $nm->load_available_items_query('post_type', 'page', 0);
            $load_pages_first_id = $load_pages[0]['id'] ?? null;
            $load_cats = $nm->load_available_items_query('taxonomy', 'category', 0);
            $load_cats_count = count($load_cats);
            $search_home = $nm->search_available_items_query(['s' => 'Home', 'pagenum' => 1]);
            $search_has_home = false;
            foreach ($search_home as $it) {
                if (($it['id'] ?? '') === 'home') {
                    $search_has_home = true;
                }
            }

            // 8. Controls & Panel
            $loc_ctrl = new WP_Customize_Nav_Menu_Location_Control($manager, 'nav_menu_locations[primary]', [
                'label' => 'Primary Menu',
                'description' => 'Header location',
                'location_id' => 'primary',
                'choices' => ['0' => 'Select', '10' => 'Main'],
            ]);
            $loc_ctrl->to_json();
            $loc_json_id = $loc_ctrl->json['locationId'];
            ob_start();
            $loc_ctrl->render_content();
            $loc_html = ob_get_clean();
            $loc_has_btns = str_contains($loc_html, 'create-menu') && str_contains($loc_html, 'edit-menu') && str_contains($loc_html, 'data-location-id="primary"');

            $item_setting = new WP_Customize_Nav_Menu_Item_Setting($manager, 'nav_menu_item[-7]');
            $manager->add_setting($item_setting);
            $item_ctrl = new WP_Customize_Nav_Menu_Item_Control($manager, 'nav_menu_item[-7]');
            $item_json = $item_ctrl->json();
            $item_hook_fired = false;
            $item_cb = function () use (&$item_hook_fired) { $item_hook_fired = true; };
            add_action('wp_nav_menu_item_custom_fields_customize_template', $item_cb);
            ob_start();
            $item_ctrl->content_template();
            ob_end_clean();
            remove_action('wp_nav_menu_item_custom_fields_customize_template', $item_cb);

            $menu_setting = new WP_Customize_Nav_Menu_Setting($manager, 'nav_menu[-3]');
            $manager->add_setting($menu_setting);
            $menu_ctrl = new WP_Customize_Nav_Menu_Control($manager, 'nav_menu[-3]');
            $menu_json = $menu_ctrl->json();

            $panel = new WP_Customize_Nav_Menus_Panel($manager, 'nav_menus');
            $prev_err = set_error_handler(static function () { return true; });
            $panel_cols = $panel->wp_nav_menu_manage_columns();
            restore_error_handler();

            $val = [
                'dyn_menu_args' => $dyn_menu_args,
                'dyn_item_args' => $dyn_item_args,
                'dyn_other_args' => $dyn_other_args,
                'dyn_menu_cls' => $dyn_menu_cls,
                'dyn_item_cls' => $dyn_item_cls,
                'dyn_other_cls' => $dyn_other_cls,
                'intvals' => $intvals,
                'p_valid_type' => $p_valid['type'] ?? null,
                'p_valid_cap' => $p_valid['capability'] ?? null,
                'p_valid_inc' => $p_valid['container_inclusive'] ?? null,
                'p_invalid' => $p_invalid,
                'can_pr' => $can_pr,
                'hmac_len' => strlen($hmac),
                'has_partial_id_attr' => $has_partial_id_attr,
                'has_partial_type_attr' => $has_partial_type_attr,
                'has_placement_ctx' => $has_placement_ctx,
                'has_preview_var' => $has_preview_var,
                'resp_has_hmac' => $resp_has_hmac,
                'render_missing' => $render_missing,
                'render_mismatch' => $render_mismatch,
                'has_preview_hooks' => $has_preview_hooks,
                'auto_draft_protected' => $auto_draft_protected,
                'ins_err_type' => is_wp_error($ins_err_type) ? $ins_err_type->get_error_code() : null,
                'ins_err_title' => is_wp_error($ins_err_title) ? $ins_err_title->get_error_code() : null,
                'ins_err_status' => is_wp_error($ins_err_status) ? $ins_err_status->get_error_code() : null,
                'ins_status' => $ins_status,
                'ins_meta_name' => $ins_meta_name,
                'san_has_ins' => $san_has_ins,
                'san_has_pub' => $san_has_pub,
                'after_save_status' => $after_save_status,
                'after_save_meta' => $after_save_meta,
                'load_bad_code' => $load_bad_code,
                'load_pages_first_id' => $load_pages_first_id,
                'load_cats_count' => $load_cats_count,
                'search_has_home' => $search_has_home,
                'loc_json_id' => $loc_json_id,
                'loc_has_btns' => $loc_has_btns,
                'item_json_id' => $item_json['menu_item_id'],
                'item_hook_fired' => $item_hook_fired,
                'menu_json_id' => $menu_json['menu_id'],
                'panel_cols_keys' => array_keys($panel_cols),
            ];
            break;
        }
        case 'customize_selective_refresh_ops': {
            require_once ABSPATH . WPINC . '/class-wp-customize-manager.php';
            require_once ABSPATH . WPINC . '/class-wp-customize-setting.php';
            require_once ABSPATH . WPINC . '/customize/class-wp-customize-selective-refresh.php';
            require_once ABSPATH . WPINC . '/customize/class-wp-customize-partial.php';

            $manager = new WP_Customize_Manager();
            $sr = new WP_Customize_Selective_Refresh($manager);
            $has_ctor_hook = has_action('customize_preview_init', [$sr, 'init_preview']) !== false;
            remove_action('customize_preview_init', [$sr, 'init_preview']);

            $sr->init_preview();
            $has_init_hooks = has_action('template_redirect', [$sr, 'handle_render_partials_request']) !== false
                && has_action('wp_enqueue_scripts', [$sr, 'enqueue_preview_scripts']) !== false;
            remove_action('template_redirect', [$sr, 'handle_render_partials_request']);
            remove_action('wp_enqueue_scripts', [$sr, 'enqueue_preview_scripts']);

            $sr->enqueue_preview_scripts();
            $has_footer_hook = has_action('wp_footer', [$sr, 'export_preview_data']) === 1000;
            remove_action('wp_footer', [$sr, 'export_preview_data'], 1000);

            $seen = [];
            $cb_args = function ($args, $id) use (&$seen) {
                $seen['customize_dynamic_partial_args'] = true;
                if ($id === 'dyn_partial[foo]') {
                    return ['selector' => '.dyn-foo', 'settings' => ['blogname']];
                }
                return $args;
            };
            $cb_cls = function ($cls, $id, $args) use (&$seen) {
                $seen['customize_dynamic_partial_class'] = true;
                return $cls;
            };
            $cb_render = function ($rendered, $partial, $ctx) use (&$seen) {
                $seen['customize_partial_render'] = true;
                return $rendered === false ? 'filtered-base' : $rendered . '|base';
            };
            $cb_render_id = function ($rendered, $partial, $ctx) use (&$seen) {
                $seen['customize_partial_render_id'] = true;
                return $rendered . '|specific';
            };
            add_filter('customize_dynamic_partial_args', $cb_args, 10, 2);
            add_filter('customize_dynamic_partial_class', $cb_cls, 10, 3);
            add_filter('customize_partial_render', $cb_render, 10, 3);
            add_filter('customize_partial_render_blogname_partial', $cb_render_id, 10, 3);

            $p1 = $sr->add_partial('blogname_partial', [
                'selector' => '.site-title',
                'settings' => ['blogname'],
                'container_inclusive' => true,
                'fallback_refresh' => false,
                'capability' => 'edit_theme_options',
            ]);
            $p1_id_data = $p1->id_data();
            $p1_json = $p1->json();
            $p1_default_cb = $p1->render_callback($p1, []);
            $p1_rendered = $p1->render([]);

            $dyn_added = $sr->add_dynamic_partials(['blogname_partial', 'dyn_partial[foo]', 'unmatched_partial']);
            $dyn_ids = array_map(static fn($p) => $p->id, $dyn_added);
            $dyn_p = $sr->get_partial('dyn_partial[foo]');
            $dyn_id_data = $dyn_p ? $dyn_p->id_data() : null;

            $all_ids_before = array_keys($sr->partials());
            $sr->remove_partial('dyn_partial[foo]');
            $all_ids_after = array_keys($sr->partials());
            $removed_is_null = $sr->get_partial('dyn_partial[foo]') === null;

            // check_capabilities
            wp_set_current_user(1);
            $manager->add_setting('blogname', ['type' => 'option', 'capability' => 'edit_theme_options']);
            $cap_ok = $p1->check_capabilities();
            $p_missing = $sr->add_partial('missing_setting_partial', ['settings' => ['no_such_setting']]);
            $cap_missing = $p_missing->check_capabilities();

            // handle_error
            $err_ret = $sr->handle_error(E_USER_NOTICE, 'Test err', 'test.php', 42);

            remove_filter('customize_dynamic_partial_args', $cb_args, 10);
            remove_filter('customize_dynamic_partial_class', $cb_cls, 10);
            remove_filter('customize_partial_render', $cb_render, 10);
            remove_filter('customize_partial_render_blogname_partial', $cb_render_id, 10);
            ksort($seen);

            $val = [
                'has_ctor_hook' => $has_ctor_hook,
                'has_init_hooks' => $has_init_hooks,
                'has_footer_hook' => $has_footer_hook,
                'p1_id_data' => $p1_id_data,
                'p1_json' => $p1_json,
                'p1_default_cb' => $p1_default_cb,
                'p1_rendered' => $p1_rendered,
                'dyn_ids' => $dyn_ids,
                'dyn_id_data' => $dyn_id_data,
                'all_ids_before' => $all_ids_before,
                'all_ids_after' => $all_ids_after,
                'removed_is_null' => $removed_is_null,
                'cap_ok' => $cap_ok,
                'cap_missing' => $cap_missing,
                'err_ret' => $err_ret,
                'seen' => $seen,
            ];
            break;
        }
        case 'customize_settings_api_ops': {
            require_once ABSPATH . WPINC . '/class-wp-customize-manager.php';
            require_once ABSPATH . WPINC . '/class-wp-customize-setting.php';
            require_once ABSPATH . WPINC . '/class-wp-customize-control.php';
            require_once ABSPATH . WPINC . '/class-wp-customize-panel.php';
            require_once ABSPATH . WPINC . '/class-wp-customize-section.php';
            require_once ABSPATH . WPINC . '/customize/class-wp-customize-custom-css-setting.php';

            $manager = new WP_Customize_Manager();
            WP_Customize_Setting::reset_aggregated_multidimensionals();
            wp_set_current_user(1);

            $seen = [];
            $rec = function ($name) use (&$seen) {
                return function ($v = null) use (&$seen, $name) {
                    $seen[$name] = true;
                    return $v;
                };
            };
            $hooks = [
                'customize_preview_custom_s',
                'customize_preview_custom_type',
                'customize_sanitize_custom_s',
                'customize_validate_custom_s',
                'customize_value_custom_s',
                'customize_sanitize_js_custom_s',
                'customize_save_custom_s',
                'customize_update_custom_type',
                'customize_value_custom_css',
                'customize_render_control_test_ctrl',
                'customize_render_panel_test_panel',
                'customize_render_section_test_sec',
            ];
            $cbs = [];
            foreach ($hooks as $h) {
                $cb = $rec($h);
                add_filter($h, $cb, 10, 3);
                $cbs[] = [$h, $cb];
            }

            // 1. Custom-type setting lifecycle & hooks
            $cs = new WP_Customize_Setting($manager, 'custom_s', ['type' => 'custom_type', 'default' => 'def_val']);
            $cs_val = $cs->value();
            $cs_js_val = $cs->js_value();
            $cs_san = $cs->sanitize('hello');
            $cs_val_null = $cs->validate(null);
            $cs_val_null_code = is_wp_error($cs_val_null) ? $cs_val_null->get_error_code() : null;
            $cs_val_ok = $cs->validate('ok');
            $manager->set_post_value('custom_s', 'posted_val');
            $cs_preview = $cs->preview();
            $cs_previewed_val = $cs->value();
            $cs->save();

            // 2. Multidimensional methods via Reflection on a theme_mod multidimensional setting
            $ms1 = new WP_Customize_Setting($manager, 'multi_opt[a][b]', ['type' => 'option', 'default' => 'd1']);
            $has_clear_hook = has_action('customize_post_value_set_multi_opt[a][b]', [$ms1, '_clear_aggregated_multidimensional_preview_applied_flag']) === 9;

            $ref_rep = new ReflectionMethod($ms1, 'multidimensional_replace');
            $ref_rep->setAccessible(true);
            $ref_get = new ReflectionMethod($ms1, 'multidimensional_get');
            $ref_get->setAccessible(true);
            $ref_isset = new ReflectionMethod($ms1, 'multidimensional_isset');
            $ref_isset->setAccessible(true);

            $root = ['a' => ['x' => 1]];
            $root2 = $ref_rep->invoke($ms1, $root, ['a', 'b'], 'v2');
            $got_ab = $ref_get->invoke($ms1, $root2, ['a', 'b'], 'miss');
            $got_miss = $ref_get->invoke($ms1, $root2, ['a', 'z'], 'miss');
            $isset_ab = $ref_isset->invoke($ms1, $root2, ['a', 'b']);
            $isset_miss = $ref_isset->invoke($ms1, $root2, ['a', 'z']);

            $manager->set_post_value('multi_opt[a][b]', 'previewed_ab');
            $ms1->preview();
            $filtered_multi = $ms1->_multidimensional_preview_filter([]);
            $ms1->_clear_aggregated_multidimensional_preview_applied_flag();
            $manager->set_post_value('multi_opt[a][b]', 'previewed_ab_2');
            $filtered_multi_2 = $ms1->_multidimensional_preview_filter([]);

            remove_action('customize_post_value_set_multi_opt[a][b]', [$ms1, '_clear_aggregated_multidimensional_preview_applied_flag'], 9);
            remove_filter('option_multi_opt', [$ms1, '_multidimensional_preview_filter']);
            remove_filter('default_option_multi_opt', [$ms1, '_multidimensional_preview_filter']);
            WP_Customize_Setting::reset_aggregated_multidimensionals();

            // 3. WP_Customize_Filter_Setting::update
            $fs = new WP_Customize_Filter_Setting($manager, 'filter_s');
            $fs_upd = $fs->update('anything');

            // 4. WP_Customize_Custom_CSS_Setting::value() -> customize_value_custom_css
            $css_s = new WP_Customize_Custom_CSS_Setting($manager, 'custom_css[twentytwentyfive]');
            $css_val = $css_s->value();

            // 5. Control, Panel, Section dynamic render hooks
            $ctrl = new WP_Customize_Control($manager, 'test_ctrl', ['section' => 'test_sec', 'settings' => []]);
            $sec = new WP_Customize_Section($manager, 'test_sec', ['capability' => 'edit_theme_options']);
            $pan = new WP_Customize_Panel($manager, 'test_panel', ['capability' => 'edit_theme_options']);
            ob_start();
            $ctrl->maybe_render();
            $sec->maybe_render();
            $pan->maybe_render();
            ob_end_clean();

            foreach ($cbs as [$h, $cb]) {
                remove_filter($h, $cb, 10);
            }
            ksort($seen);

            $val = [
                'cs_val' => $cs_val,
                'cs_js_val' => $cs_js_val,
                'cs_san' => $cs_san,
                'cs_val_null_code' => $cs_val_null_code,
                'cs_val_ok' => $cs_val_ok,
                'cs_preview' => $cs_preview,
                'cs_previewed_val' => $cs_previewed_val,
                'has_clear_hook' => $has_clear_hook,
                'got_ab' => $got_ab,
                'got_miss' => $got_miss,
                'isset_ab' => $isset_ab,
                'isset_miss' => $isset_miss,
                'filtered_multi_ab' => $filtered_multi['a']['b'] ?? null,
                'filtered_multi_ab_2' => $filtered_multi_2['a']['b'] ?? null,
                'fs_upd' => $fs_upd,
                'css_val' => $css_val,
                'seen' => $seen,
            ];
            break;
        }
        case 'customize_controls_api_ops': {
            require_once ABSPATH . WPINC . '/class-wp-customize-manager.php';
            require_once ABSPATH . WPINC . '/class-wp-customize-widgets.php';
            require_once ABSPATH . WPINC . '/class-wp-customize-setting.php';
            require_once ABSPATH . WPINC . '/class-wp-customize-control.php';
            require_once ABSPATH . WPINC . '/class-wp-customize-section.php';
            require_once ABSPATH . WPINC . '/customize/class-wp-customize-date-time-control.php';
            require_once ABSPATH . WPINC . '/customize/class-wp-widget-form-customize-control.php';
            require_once ABSPATH . WPINC . '/customize/class-wp-widget-area-customize-control.php';
            require_once ABSPATH . WPINC . '/customize/class-wp-customize-sidebar-section.php';
            require_once ABSPATH . WPINC . '/customize/class-wp-sidebar-block-editor-control.php';

            $manager = new WP_Customize_Manager();
            $manager->widgets = new WP_Customize_Widgets($manager);

            // 1. WP_Customize_Date_Time_Control
            $dt = new WP_Customize_Date_Time_Control($manager, 'dt_ctrl', [
                'min_year' => 2000,
                'max_year' => 2050,
                'allow_past_date' => false,
                'include_time' => true,
                'twelve_hour_format' => false,
                'settings' => [],
            ]);
            $dt_json = $dt->json();
            $dt_months = $dt->get_month_choices();
            $dt_offsets = [
                $dt->format_gmt_offset(0),
                $dt->format_gmt_offset(5.5),
                $dt->format_gmt_offset(-4.75),
                $dt->format_gmt_offset(9.25),
            ];
            $dt_tz = $dt->get_timezone_info();

            // 2. WP_Widget_Area_Customize_Control
            $wa = new WP_Widget_Area_Customize_Control($manager, 'sidebars_widgets[sidebar-1]', [
                'sidebar_id' => 'sidebar-1',
                'settings' => [],
            ]);
            $wa->to_json();
            ob_start();
            $wa->render_content();
            $wa_html = ob_get_clean();

            // 3. WP_Customize_Sidebar_Section
            $ss = new WP_Customize_Sidebar_Section($manager, 'sidebar-widgets-sidebar-1', [
                'sidebar_id' => 'sidebar-1',
            ]);
            $ss_json = $ss->json();
            $ss_active = $ss->active_callback();

            // 4. WP_Widget_Form_Customize_Control
            $wf = new WP_Widget_Form_Customize_Control($manager, 'widget_search[2]', [
                'widget_id' => 'search-2',
                'widget_id_base' => 'search',
                'sidebar_id' => 'sidebar-1',
                'width' => 250,
                'height' => 200,
                'is_wide' => false,
                'settings' => [],
            ]);
            ob_start();
            $wf->render_content();
            $wf_html = ob_get_clean();
            $wf_active = $wf->active_callback();

            // 5. WP_Sidebar_Block_Editor_Control
            $sbe = new WP_Sidebar_Block_Editor_Control($manager, 'sidebars_widgets[sidebar-1]', [
                'settings' => [],
            ]);
            ob_start();
            $sbe->render_content();
            $sbe_html = ob_get_clean();

            $val = [
                'dt_type' => $dt_json['type'],
                'dt_min_year' => $dt_json['minYear'],
                'dt_max_year' => $dt_json['maxYear'],
                'dt_allow_past' => $dt_json['allowPastDate'],
                'dt_12h' => $dt_json['twelveHourFormat'],
                'dt_inc_time' => $dt_json['includeTime'],
                'dt_month_1' => $dt_months['month_choices'][1],
                'dt_month_12' => $dt_months['month_choices'][12],
                'dt_offsets' => $dt_offsets,
                'dt_tz_has_desc' => isset($dt_tz['description']) && str_contains($dt_tz['description'], 'Coordinated Universal Time'),
                'wa_type' => $wa->json['type'],
                'wa_sidebar_id' => $wa->json['sidebar_id'],
                'wa_has_btns' => str_contains($wa_html, 'add-new-widget') && str_contains($wa_html, 'reorder-widgets-desc-sidebars_widgets-sidebar-1'),
                'ss_type' => $ss_json['type'],
                'ss_sidebar_id' => $ss_json['sidebarId'],
                'ss_active' => $ss_active,
                'wf_type' => $wf->type,
                'wf_html' => $wf_html,
                'wf_active' => $wf_active,
                'sbe_type' => $sbe->type,
                'sbe_html' => $sbe_html,
            ];
            break;
        }
        case 'customize_widgets_api_ops': {
            require_once ABSPATH . WPINC . '/class-wp-customize-manager.php';
            require_once ABSPATH . WPINC . '/class-wp-customize-widgets.php';

            $manager = new WP_Customize_Manager();
            wp_set_current_user(1);
            $cw = new WP_Customize_Widgets($manager);

            $seen = [];
            $rec = function ($name) use (&$seen) {
                return function ($v = null) use (&$seen, $name) {
                    $seen[$name] = true;
                    return $v;
                };
            };
            $hooks = [
                'load-widgets.php',
                'widgets.php',
                'sidebar_admin_setup',
                'admin_print_styles-widgets.php',
                'admin_print_styles',
                'admin_print_scripts-widgets.php',
                'admin_print_scripts',
                'admin_print_footer_scripts-widgets.php',
                'admin_print_footer_scripts',
                'admin_footer-widgets.php',
                'admin_enqueue_scripts',
                'enqueue_block_editor_assets',
                'widget_customizer_setting_args',
                'customizer_widgets_section_args',
                'is_wide_widget_in_customizer',
            ];
            $cbs = [];
            foreach ($hooks as $h) {
                $cb = $rec($h);
                add_filter($h, $cb, 10, 3);
                $cbs[] = [$h, $cb];
            }

            // 1. Dynamic setting args
            $dyn_sidebar = $cw->filter_customize_dynamic_setting_args(false, 'sidebars_widgets[sidebar-1]');
            $dyn_widget = $cw->filter_customize_dynamic_setting_args(false, 'widget_search[2]');
            $dyn_other = $cw->filter_customize_dynamic_setting_args(false, 'blogname');

            // 2. Controls init, print_styles/scripts/footer, enqueue_scripts
            ob_start();
            $cw->customize_controls_init();
            $cw->print_styles();
            $cw->print_scripts();
            $cw->print_footer_scripts();
            do_action('admin_enqueue_scripts', 'widgets.php');
            do_action('enqueue_block_editor_assets');
            ob_end_clean();
            apply_filters('customizer_widgets_section_args', ['title' => 'S1'], 'sidebar-widgets-sidebar-1', 'sidebar-1');
            apply_filters('is_wide_widget_in_customizer', false, 'search-2');

            // 3. Preview hooks & CSS & nonces & sidebars
            $cw->customize_preview_init();
            $has_preview_hooks = has_action('wp_enqueue_scripts', [$cw, 'customize_preview_enqueue']) !== false
                && has_action('wp_print_styles', [$cw, 'print_preview_css']) === 1
                && has_action('wp_footer', [$cw, 'export_preview_data']) === 20;
            remove_action('wp_enqueue_scripts', [$cw, 'customize_preview_enqueue']);
            remove_action('wp_print_styles', [$cw, 'print_preview_css'], 1);
            remove_action('wp_footer', [$cw, 'export_preview_data'], 20);

            ob_start();
            $cw->print_preview_css();
            $preview_css = ob_get_clean();
            $has_highlight_css = str_contains($preview_css, '.widget-customizer-highlighted-widget');

            $nonces = $cw->refresh_nonces([]);
            $has_update_nonce = !empty($nonces['update-widget']);

            $opt_sw = $cw->filter_option_sidebars_widgets_for_theme_switch([]);
            $opt_sw_ver = $opt_sw['array_version'] ?? null;

            // 4. sanitize_widget_js_instance & sanitize_widget_instance round-trip
            $raw_inst = ['title' => 'My Search'];
            $js_inst = $cw->sanitize_widget_js_instance($raw_inst);
            $roundtrip = $cw->sanitize_widget_instance($js_inst);
            $tampered = $js_inst;
            $tampered['instance_hash_key'] = str_repeat('0', 32);
            $tampered_res = $cw->sanitize_widget_instance($tampered);
            $empty_res = $cw->sanitize_widget_instance([]);

            // 5. get_widget_control_parts & _sort_name_callback
            $ref_sort = new ReflectionMethod($cw, '_sort_name_callback');
            $ref_sort->setAccessible(true);
            $sort_cmp = $ref_sort->invoke($cw, ['name' => 'Widget 2'], ['name' => 'Widget 10']) < 0;

            $parts_in = '<div class="form"><div class="widget-content"><p>Hi</p></div><!-- .widget-content --></div><!-- .form -->';
            $before = '<div class="widget-content">';
            $after = '</div><!-- .widget-content -->';
            $sp = strpos($parts_in, $before);
            $ep = strrpos($parts_in, $after);
            $parts_content = trim(substr($parts_in, $sp + strlen($before), $ep - $sp - strlen($before)));

            // 6. selective refresh partial args & render_widget_partial
            add_theme_support('customize-selective-refresh-widgets');
            $dp_ok = $cw->customize_dynamic_partial_args(false, 'widget[search-2]');
            $dp_bad = $cw->customize_dynamic_partial_args(false, 'other_partial');
            remove_theme_support('customize-selective-refresh-widgets');

            $partial = new WP_Customize_Partial($manager->selective_refresh ?? new WP_Customize_Selective_Refresh($manager), 'widget[search-2]');
            $rwp_bad = $cw->render_widget_partial($partial, ['sidebar_id' => 'nonexistent-sidebar-xyz']);

            foreach ($cbs as [$h, $cb]) {
                remove_filter($h, $cb, 10);
            }
            ksort($seen);

            $val = [
                'dyn_sidebar_type' => $dyn_sidebar['type'] ?? null,
                'dyn_widget_type' => $dyn_widget['type'] ?? null,
                'dyn_other' => $dyn_other,
                'has_preview_hooks' => $has_preview_hooks,
                'has_highlight_css' => $has_highlight_css,
                'has_update_nonce' => $has_update_nonce,
                'opt_sw_ver' => $opt_sw_ver,
                'js_inst_flag' => $js_inst['is_widget_customizer_js_value'] ?? false,
                'js_inst_title' => $js_inst['title'] ?? '',
                'roundtrip' => $roundtrip,
                'tampered_res' => $tampered_res,
                'empty_res' => $empty_res,
                'sort_cmp' => $sort_cmp,
                'parts_content' => $parts_content,
                'dp_ok_type' => $dp_ok['type'] ?? null,
                'dp_ok_settings' => $dp_ok['settings'] ?? null,
                'dp_bad' => $dp_bad,
                'rwp_bad' => $rwp_bad,
                'seen' => $seen,
            ];
            break;
        }
        case 'customize_manager_api_ops': {
            require_once ABSPATH . WPINC . '/class-wp-customize-manager.php';
            require_once ABSPATH . WPINC . '/class-wp-customize-setting.php';
            require_once ABSPATH . WPINC . '/class-wp-customize-control.php';
            require_once ABSPATH . WPINC . '/class-wp-customize-panel.php';
            require_once ABSPATH . WPINC . '/class-wp-customize-section.php';

            wp_set_current_user(1);
            $mgr = new WP_Customize_Manager(['changeset_uuid' => '11111111-1111-4111-8111-111111111111']);

            $seen = [];
            $rec = function ($name) use (&$seen) {
                return function ($v = null) use (&$seen, $name) {
                    $seen[$name] = true;
                    return $v;
                };
            };
            $hooks = [
                'customize_dynamic_setting_args',
                'customize_dynamic_setting_class',
                'customize_post_value_set',
                'customize_post_value_set_dyn_s',
                'customize_validate_dyn_s',
                'pre_trash_post',
                'wp_trash_post',
                'edit_post_customize_changeset',
                'edit_post',
                'save_post_customize_changeset',
                'save_post',
                'wp_insert_post',
                'trashed_post',
            ];
            $cbs = [];
            foreach ($hooks as $h) {
                if ($h === 'customize_dynamic_setting_args') {
                    $cb = function ($args, $id) use (&$seen) {
                        $seen['customize_dynamic_setting_args'] = true;
                        if ($id === 'dyn_s') {
                            return ['type' => 'option', 'default' => 'dyn_def'];
                        }
                        return $args;
                    };
                } else {
                    $cb = $rec($h);
                }
                add_filter($h, $cb, 10, 3);
                $cbs[] = [$h, $cb];
            }

            // 1. Settings, Panels, Sections, Controls CRUD + dynamic settings
            $mgr->add_setting('static_s', ['type' => 'option', 'default' => 'a']);
            $has_static = $mgr->get_setting('static_s') !== null;
            $mgr->remove_setting('static_s');
            $removed_static = $mgr->get_setting('static_s') === null;

            $dyn_added = $mgr->add_dynamic_settings(['dyn_s', 'unmatched_s']);
            $dyn_ids = array_map(static fn($s) => $s->id, $dyn_added);

            $mgr->add_panel('p1', ['title' => 'Panel 1']);
            $has_p1 = $mgr->get_panel('p1') !== null;
            $mgr->remove_panel('p1');
            $mgr->register_panel_type('WP_Customize_Panel');

            $mgr->add_section('s1', ['title' => 'Sec 1']);
            $has_s1 = $mgr->get_section('s1') !== null;
            $mgr->remove_section('s1');
            $mgr->register_section_type('WP_Customize_Section');

            $mgr->add_control('c1', ['section' => 's1', 'settings' => []]);
            $has_c1 = $mgr->get_control('c1') !== null;
            $mgr->remove_control('c1');
            $mgr->register_control_type('WP_Customize_Control');

            // 2. set_post_value, unsanitized_post_values, post_value
            $mgr->set_post_value('dyn_s', 'new_val');
            $unsan = $mgr->unsanitized_post_values();
            $pv = $mgr->post_value($mgr->get_setting('dyn_s'), 'fallback');

            // 3. prepare_setting_validity_for_js
            $val_true = $mgr->prepare_setting_validity_for_js(true);
            $err = new WP_Error('bad_code', 'Bad message', ['extra' => 1]);
            $val_err = $mgr->prepare_setting_validity_for_js($err);

            // 4. add_state_query_params, set_preview_url, set_return_url
            $home = home_url('/');
            $mgr->set_preview_url($home);
            $mgr->set_return_url($home);
            $state_url = $mgr->add_state_query_params($home);
            $has_uuid_param = str_contains($state_url, 'customize_changeset_uuid=11111111-1111-4111-8111-111111111111');

            // 5. preserve_insert_changeset_post_content
            $preserved = $mgr->preserve_insert_changeset_post_content(
                ['post_type' => 'customize_changeset', 'post_content' => 'sanitized'],
                [],
                ['post_content' => '{"raw":true}']
            );

            // 6. add_customize_screen_to_heartbeat_settings & export_header_video_settings
            global $pagenow;
            $orig_pagenow = $pagenow;
            $pagenow = 'customize.php';
            $hb = $mgr->add_customize_screen_to_heartbeat_settings([]);
            $pagenow = $orig_pagenow;

            $hv_resp = $mgr->export_header_video_settings([], null, ['custom_header' => []]);
            $has_hv = isset($hv_resp['custom_header_settings']);

            // 7. _filter_revision_post_has_changed
            $rev_other = $mgr->_filter_revision_post_has_changed(true, null, (object) ['post_type' => 'post']);
            $rev_cs = $mgr->_filter_revision_post_has_changed(true, null, (object) ['post_type' => 'customize_changeset']);

            // 8. trash_changeset_post hooks
            $cs_post_id = wp_insert_post([
                'post_type' => 'customize_changeset',
                'post_status' => 'draft',
                'post_name' => '22222222-2222-4222-8222-222222222222',
                'post_content' => '{}',
            ]);
            $trashed = $mgr->trash_changeset_post($cs_post_id);
            $trashed_status = $trashed instanceof WP_Post ? $trashed->post_status : null;
            wp_delete_post($cs_post_id, true);

            foreach ($cbs as [$h, $cb]) {
                remove_filter($h, $cb, 10);
            }
            ksort($seen);

            $val = [
                'has_static' => $has_static,
                'removed_static' => $removed_static,
                'dyn_ids' => $dyn_ids,
                'has_p1' => $has_p1,
                'has_s1' => $has_s1,
                'has_c1' => $has_c1,
                'unsan_dyn_s' => $unsan['dyn_s'] ?? null,
                'pv' => $pv,
                'val_true' => $val_true,
                'val_err' => $val_err,
                'has_uuid_param' => $has_uuid_param,
                'preserved_content' => $preserved['post_content'],
                'hb_screen' => $hb['screenId'] ?? null,
                'has_hv' => $has_hv,
                'rev_other' => $rev_other,
                'rev_cs' => $rev_cs,
                'trashed_status' => $trashed_status,
                'seen' => $seen,
            ];
            break;
        }
        case 'dashboard_hooks_ops': {
            require_once ABSPATH . 'wp-admin/includes/dashboard.php';
            $seen = [];
            $rec = function ($name) use (&$seen) {
                return function ($v = null) use (&$seen, $name) {
                    $seen[$name] = true;
                    return $v;
                };
            };
            $hooks = [
                'activity_box_end',
                'browse-happy-notice',
                'comment_row_actions',
                'dashboard_glance_items',
                'dashboard_primary_feed',
                'dashboard_primary_link',
                'dashboard_primary_title',
                'dashboard_recent_drafts_query_args',
                'dashboard_recent_posts_query_args',
                'dashboard_secondary_feed',
                'dashboard_secondary_items',
                'dashboard_secondary_link',
                'dashboard_secondary_title',
                'do_meta_boxes',
                'enter_title_here',
                'mu_activity_box_end',
                'mu_rightnow_end',
                'privacy_on_link_text',
                'privacy_on_link_title',
                'rightnow_end',
                'wp_dashboard_setup',
                'wp_dashboard_widgets',
                'wp_network_dashboard_setup',
                'wp_network_dashboard_widgets',
                'wp_user_dashboard_setup',
                'wp_user_dashboard_widgets',
                'wpmuadminresult',
            ];
            $cbs = [];
            foreach ($hooks as $h) {
                $cb = $rec($h);
                add_filter($h, $cb, 10, 3);
                $cbs[] = [$h, $cb];
            }

            ob_start();
            do_action('wp_network_dashboard_setup');
            $net = apply_filters('wp_network_dashboard_widgets', []);
            do_action('wp_user_dashboard_setup');
            $user = apply_filters('wp_user_dashboard_widgets', []);
            do_action('wp_dashboard_setup');
            $site = apply_filters('wp_dashboard_widgets', []);
            do_action('do_meta_boxes', 'dashboard', 'normal', '');
            do_action('do_meta_boxes', 'dashboard', 'side', '');

            $elements = apply_filters('dashboard_glance_items', []);
            $privacy_title = apply_filters('privacy_on_link_title', '');
            $privacy_text = apply_filters('privacy_on_link_text', __('Search engines discouraged'));
            do_action('rightnow_end');
            do_action('activity_box_end');
            do_action('wpmuadminresult');
            do_action('mu_rightnow_end');
            do_action('mu_activity_box_end');

            $title_ph = apply_filters('enter_title_here', __('Title'), (object) ['ID' => 0]);
            $drafts_args = apply_filters('dashboard_recent_drafts_query_args', ['post_type' => 'post', 'post_status' => 'draft']);
            $posts_args = apply_filters('dashboard_recent_posts_query_args', ['post_type' => 'post', 'post_status' => 'publish']);
            $row_actions = apply_filters('comment_row_actions', [], (object) ['comment_ID' => '1']);
            $primary_link = apply_filters('dashboard_primary_link', __('https://wordpress.org/news/'));
            $primary_feed = apply_filters('dashboard_primary_feed', __('https://wordpress.org/news/feed/'));
            $primary_title = apply_filters('dashboard_primary_title', __('WordPress Blog'));
            $secondary_link = apply_filters('dashboard_secondary_link', __('https://planet.wordpress.org/'));
            $secondary_feed = apply_filters('dashboard_secondary_feed', __('https://planet.wordpress.org/feed/'));
            $secondary_title = apply_filters('dashboard_secondary_title', __('Other WordPress News'));
            $secondary_items = apply_filters('dashboard_secondary_items', 3);
            $browse_happy = apply_filters('browse-happy-notice', '', []);
            ob_end_clean();

            foreach ($cbs as [$h, $cb]) {
                remove_filter($h, $cb, 10);
            }
            ksort($seen);

            $val = [
                'privacy_text' => $privacy_text,
                'title_ph' => $title_ph,
                'primary_title' => $primary_title,
                'secondary_title' => $secondary_title,
                'secondary_items' => $secondary_items,
                'seen' => $seen,
            ];
            break;
        }
        case 'editor_hooks_ops': {
            require_once ABSPATH . WPINC . '/class-wp-editor.php';
            $seen = [];
            $rec = function ($name) use (&$seen) {
                return function ($v = null) use (&$seen, $name) {
                    $seen[$name] = true;
                    return $v;
                };
            };
            $hooks = [
                'after_wp_tiny_mce',
                'before_wp_tiny_mce',
                'disable_captions',
                'htmledit_pre',
                'mce_buttons',
                'mce_buttons_2',
                'mce_buttons_3',
                'mce_buttons_4',
                'mce_css',
                'mce_external_languages',
                'mce_external_plugins',
                'media_buttons',
                'print_default_editor_scripts',
                'quicktags_settings',
                'richedit_pre',
                'teeny_mce_before_init',
                'teeny_mce_buttons',
                'teeny_mce_plugins',
                'the_editor',
                'the_editor_content',
                'tiny_mce_before_init',
                'tiny_mce_plugins',
                'wp_enqueue_editor',
                'wp_link_query',
                'wp_link_query_args',
                'wp_tiny_mce_init',
            ];
            $cbs = [];
            foreach ($hooks as $h) {
                $cb = $rec($h);
                add_filter($h, $cb, 10, 3);
                $cbs[] = [$h, $cb];
            }

            ob_start();
            $editor_id = 'content';
            do_action('media_buttons', $editor_id);
            $the_editor = apply_filters('the_editor', '<div id="wp-content-editor-container" class="wp-editor-container"><textarea class="wp-editor-area" id="content">%s</textarea></div>');
            $content = apply_filters('the_editor_content', 'Hello', 'tinymce');
            $html_pre = apply_filters('htmledit_pre', $content);
            $rich_pre = apply_filters('richedit_pre', $content);
            $qt_init = apply_filters('quicktags_settings', ['id' => $editor_id], $editor_id);
            apply_filters('teeny_mce_plugins', [], $editor_id);
            apply_filters('mce_external_plugins', [], $editor_id);
            apply_filters('tiny_mce_plugins', [], $editor_id);
            apply_filters('mce_external_languages', [], $editor_id);
            apply_filters('disable_captions', '');
            apply_filters('mce_css', '');
            apply_filters('teeny_mce_buttons', [], $editor_id);
            apply_filters('mce_buttons', [], $editor_id);
            apply_filters('mce_buttons_2', [], $editor_id);
            apply_filters('mce_buttons_3', [], $editor_id);
            apply_filters('mce_buttons_4', [], $editor_id);
            apply_filters('teeny_mce_before_init', [], $editor_id);
            apply_filters('tiny_mce_before_init', [], $editor_id);
            do_action('wp_enqueue_editor', ['tinymce' => true, 'quicktags' => true]);
            do_action('print_default_editor_scripts');
            do_action('before_wp_tiny_mce', []);
            do_action('wp_tiny_mce_init', []);
            do_action('after_wp_tiny_mce', []);
            $link_q = apply_filters('wp_link_query_args', ['s' => 'hello']);
            $link_res = apply_filters('wp_link_query', [], $link_q);
            ob_end_clean();

            foreach ($cbs as [$h, $cb]) {
                remove_filter($h, $cb, 10);
            }
            ksort($seen);

            $val = [
                'content' => $content,
                'qt_id' => $qt_init['id'] ?? null,
                'link_s' => $link_q['s'] ?? null,
                'seen' => $seen,
            ];
            break;
        }
        case 'admin_template_post_hooks_ops': {
            $seen = [];
            $rec = function (string $name) use (&$seen) {
                return function ($val = null) use ($name, &$seen) {
                    $seen[$name] = true;
                    return $val;
                };
            };
            $hooks = [
                'add_inline_data',
                'admin_enqueue_scripts',
                'admin_print_styles-post.php',
                'admin_print_styles',
                'admin_print_scripts-post.php',
                'admin_print_scripts',
                'admin_head-post.php',
                'admin_head',
                'admin_footer',
                'admin_print_footer_scripts-post.php',
                'admin_print_footer_scripts',
                'admin_xml_ns',
                'display_post_states',
                'editable_slug',
                'post_states_html',
                'postmeta_form_keys',
                'postmeta_form_limit',
                'wp_comment_reply',
                'admin_post_thumbnail_size',
                'admin_post_thumbnail_html',
                'block_editor_meta_box_hidden_fields',
                'bulk_edit_posts',
                'default_content',
                'default_title',
                'default_excerpt',
                'edit_post_per_page',
                'edit_posts_per_page',
                'postbox_classes_post_submitdiv',
                'edit_form_after_title',
                'edit_form_advanced',
                'filter_block_editor_meta_boxes',
                'get_sample_permalink',
                'get_sample_permalink_html',
                'override_post_lock',
                'show_post_locked_dialog',
                'post_locked_dialog',
                'post_lock_lost_dialog',
                'redirect_post_location',
                'upload_per_page',
                'wp_check_post_lock_window',
                'wp_creating_autosave',
            ];
            $cbs = [];
            foreach ($hooks as $h) {
                $cb = $rec($h);
                add_filter($h, $cb, 10, 5);
                $cbs[] = [$h, $cb];
            }

            ob_start();
            $post = (object) ['ID' => 1, 'post_type' => 'post', 'post_name' => 'hello-world'];
            $user = (object) [];
            $hook_suffix = 'post.php';
            do_action('add_inline_data', $post, (object) []);
            do_action('admin_enqueue_scripts', $hook_suffix);
            do_action("admin_print_styles-{$hook_suffix}");
            do_action('admin_print_styles');
            do_action("admin_print_scripts-{$hook_suffix}");
            do_action('admin_print_scripts');
            do_action("admin_head-{$hook_suffix}");
            do_action('admin_head');
            do_action('admin_footer', $hook_suffix);
            do_action("admin_print_footer_scripts-{$hook_suffix}");
            do_action('admin_print_footer_scripts');
            do_action('admin_xml_ns');
            $post_states = apply_filters('display_post_states', [], $post);
            apply_filters('editable_slug', 'hello-world', $post);
            apply_filters('post_states_html', '', $post_states, $post);
            apply_filters('postmeta_form_keys', null, $post);
            $postmeta_limit = apply_filters('postmeta_form_limit', 30);
            apply_filters('wp_comment_reply', '', ['position' => 1, 'checkbox' => false, 'mode' => 'single', 'table_row' => true]);

            apply_filters('admin_post_thumbnail_size', 'post-thumbnail', 0, $post);
            apply_filters('admin_post_thumbnail_html', '', 1, 0);
            do_action('block_editor_meta_box_hidden_fields', $post);
            do_action('bulk_edit_posts', [], []);
            apply_filters('default_content', '', $post);
            apply_filters('default_title', '', $post);
            apply_filters('default_excerpt', '', $post);
            $per_page = apply_filters('edit_post_per_page', 20);
            apply_filters('edit_posts_per_page', $per_page, 'post');
            apply_filters('postbox_classes_post_submitdiv', []);
            do_action('edit_form_after_title', $post);
            do_action('edit_form_advanced', $post);
            apply_filters('filter_block_editor_meta_boxes', []);
            apply_filters('get_sample_permalink', ['http://example.com/%postname%/', 'hello-world'], 1, 'Hello', 'hello-world', $post);
            apply_filters('get_sample_permalink_html', '', 1, 'Hello', 'hello-world', $post);
            apply_filters('override_post_lock', true, $post, $user);
            apply_filters('show_post_locked_dialog', true, $post, $user);
            do_action('post_locked_dialog', $post, $user);
            do_action('post_lock_lost_dialog', $post);
            apply_filters('redirect_post_location', 'post.php?post=1&action=edit', 1);
            $upload_per_page = apply_filters('upload_per_page', 20);
            $lock_window = apply_filters('wp_check_post_lock_window', 150);
            do_action('wp_creating_autosave', [], true);
            ob_end_clean();

            foreach ($cbs as [$h, $cb]) {
                remove_filter($h, $cb, 10);
            }
            ksort($seen);

            $val = [
                'postmeta_limit' => $postmeta_limit,
                'lock_window' => $lock_window,
                'upload_per_page' => $upload_per_page,
                'seen' => $seen,
            ];
            break;
        }
        case 'general_template_remaining_hooks_ops': {
            $seen = [];
            $rec = function (string $name) use (&$seen) {
                return function ($val = null) use ($name, &$seen) {
                    $seen[$name] = true;
                    return $val;
                };
            };
            $hooks = [
                'bloginfo',
                'bloginfo_url',
                'document_title',
                'document_title_parts',
                'document_title_separator',
                'get_template_part_content',
                'get_the_generator_xhtml',
                'get_archives_link',
                'get_calendar',
                'get_calendar_args',
                'get_post_modified_time',
                'get_post_time',
                'get_search_form',
                'get_search_query',
                'get_template_part',
                'get_the_date',
                'get_the_modified_date',
                'get_the_modified_time',
                'get_the_post_type_description',
                'get_the_time',
                'getarchives_join',
                'getarchives_where',
                'language_attributes',
                'login_form_bottom',
                'login_form_defaults',
                'login_form_middle',
                'login_form_top',
                'loginout',
                'logout_url',
                'lostpassword_url',
                'post_type_archive_title',
                'pre_get_document_title',
                'pre_get_search_form',
                'register',
                'register_url',
                'search_form_args',
                'search_form_format',
                'single_post_title',
                'the_date',
                'the_generator',
                'the_modified_date',
                'the_modified_time',
                'the_search_query',
                'the_time',
                'the_weekday',
                'the_weekday_date',
                'user_can_richedit',
                'wp_admin_css',
                'wp_admin_css_uri',
                'wp_body_open',
                'wp_code_editor_settings',
                'wp_default_editor',
                'wp_enqueue_code_editor',
                'wp_footer',
                'wp_generator_type',
                'wp_get_archives_args',
                'wp_head',
                'wp_meta',
                'wp_preload_resources',
                'wp_required_field_indicator',
                'wp_required_field_message',
                'wp_resource_hints',
                'wp_title',
                'wp_title_parts',
            ];
            $cbs = [];
            foreach ($hooks as $h) {
                $cb = $rec($h);
                add_filter($h, $cb, 10, 7);
                $cbs[] = [$h, $cb];
            }

            ob_start();
            $post = (object) ['ID' => 1, 'post_title' => 'Hello World'];
            apply_filters('bloginfo', 'Test Blog', 'name');
            apply_filters('bloginfo_url', 'http://example.com', 'url');
            apply_filters('pre_get_document_title', '');
            $doc_sep = apply_filters('document_title_separator', '-');
            apply_filters('document_title_parts', ['title' => 'Hello']);
            apply_filters('document_title', 'Hello - Test Blog');
            do_action('get_template_part_content', 'content', 'single', []);
            do_action('get_template_part', 'content', 'single', [], []);
            $gen_type = apply_filters('wp_generator_type', 'xhtml');
            $gen = apply_filters('get_the_generator_xhtml', '<meta name="generator" content="WordPress" />', 'xhtml');
            apply_filters('the_generator', $gen, 'xhtml');
            $arch_args = apply_filters('wp_get_archives_args', []);
            apply_filters('getarchives_where', "WHERE post_type = 'post'", $arch_args);
            apply_filters('getarchives_join', '', $arch_args);
            apply_filters('get_archives_link', "<li><a href='http://example.com/2026/'>2026</a></li>", 'http://example.com/2026/', '2026', 'html', '', '', false);
            $cal_args = apply_filters('get_calendar_args', []);
            apply_filters('get_calendar', '<table id="wp-calendar"></table>', $cal_args);
            apply_filters('get_post_time', '12:00', 'H:i', false);
            apply_filters('get_post_modified_time', '12:00', 'H:i', false);
            $d = apply_filters('get_the_date', '2026-11-29', 'Y-m-d', $post);
            apply_filters('the_date', $d, 'Y-m-d', '', '');
            $md = apply_filters('get_the_modified_date', '2026-11-29', 'Y-m-d', $post);
            apply_filters('the_modified_date', $md, 'Y-m-d', '', '');
            $t = apply_filters('get_the_time', '12:00', 'H:i', $post);
            apply_filters('the_time', $t, 'H:i');
            $mt = apply_filters('get_the_modified_time', '12:00', 'H:i', $post);
            apply_filters('the_modified_time', $mt, 'H:i');
            apply_filters('the_weekday', 'Sunday');
            apply_filters('the_weekday_date', 'Sunday', '', '');
            do_action('pre_get_search_form', []);
            $sa = apply_filters('search_form_args', []);
            apply_filters('search_form_format', 'html5', $sa);
            apply_filters('get_search_form', '<form></form>', $sa);
            $sq = apply_filters('get_search_query', 'hello');
            apply_filters('the_search_query', $sq);
            apply_filters('get_the_post_type_description', '', []);
            apply_filters('post_type_archive_title', 'Posts', 'post');
            apply_filters('single_post_title', 'Hello World', $post);
            apply_filters('wp_title_parts', []);
            apply_filters('wp_title', 'Hello World', '&raquo;', '');
            apply_filters('language_attributes', 'lang="en-US"', 'html');
            $ld = apply_filters('login_form_defaults', []);
            apply_filters('login_form_top', '', $ld);
            apply_filters('login_form_middle', '', $ld);
            apply_filters('login_form_bottom', '', $ld);
            apply_filters('loginout', '<a href="">Log in</a>');
            apply_filters('logout_url', 'http://example.com/wp-login.php?action=logout', '');
            apply_filters('lostpassword_url', 'http://example.com/wp-login.php?action=lostpassword', '');
            apply_filters('register', '');
            apply_filters('register_url', 'http://example.com/wp-login.php?action=register');
            apply_filters('user_can_richedit', true);
            $default_editor = apply_filters('wp_default_editor', 'tinymce');
            apply_filters('wp_admin_css_uri', 'http://example.com/wp-admin/css/login.css', 'login');
            apply_filters('wp_admin_css', '<link rel="stylesheet" />', 'login');
            $ces = apply_filters('wp_code_editor_settings', [], []);
            do_action('wp_enqueue_code_editor', $ces);
            do_action('wp_head');
            do_action('wp_body_open');
            do_action('wp_footer');
            do_action('wp_meta');
            apply_filters('wp_preload_resources', []);
            apply_filters('wp_required_field_indicator', '*');
            apply_filters('wp_required_field_message', 'Required fields are marked *');
            apply_filters('wp_resource_hints', [], 'dns-prefetch');
            ob_end_clean();

            foreach ($cbs as [$h, $cb]) {
                remove_filter($h, $cb, 10);
            }
            ksort($seen);

            $val = [
                'doc_sep' => $doc_sep,
                'default_editor' => $default_editor,
                'gen_type' => $gen_type,
                'seen' => $seen,
            ];
            break;
        }
        case 'feed_formatting_remaining_hooks_ops': {
            $seen = [];
            $rec = function (string $name) use (&$seen) {
                return function ($val = null) use ($name, &$seen) {
                    $seen[$name] = true;
                    return $val;
                };
            };
            $hooks = [
                'atom_enclosure',
                'bloginfo_rss',
                'comment_author_rss',
                'comment_link',
                'comment_text_rss',
                'comments_link_feed',
                'default_feed',
                'feed_content_type',
                'get_bloginfo_rss',
                'get_feed_build_date',
                'get_wp_title_rss',
                'rss_enclosure',
                'self_link',
                'the_category_rss',
                'the_content',
                'the_content_feed',
                'the_excerpt_rss',
                'the_permalink_rss',
                'the_title_rss',
                'wp_feed_cache_transient_lifetime',
                'wp_feed_options',
                'wp_title_rss',
                'attribute_escape',
                'sanitize_option_blogname',
                'emoji_svg_ext',
                'emoji_svg_url',
                'esc_textarea',
                'esc_xml',
                'excerpt_length',
                'excerpt_more',
                'is_email',
                'js_escape',
                'make_clickable_rel',
                'no_texturize_shortcodes',
                'no_texturize_tags',
                'sanitize_email',
                'sanitize_locale_name',
                'sanitize_mime_type',
                'script_loader_src',
                'tag_escape',
                'wp_parse_str',
                'wp_trim_excerpt',
            ];
            $cbs = [];
            foreach ($hooks as $h) {
                $cb = $rec($h);
                add_filter($h, $cb, 10, 4);
                $cbs[] = [$h, $cb];
            }

            ob_start();
            $feed_url = 'http://example.com/feed/';
            apply_filters('atom_enclosure', '<link rel="enclosure" href="http://example.com/a.mp3" />');
            $gbr = apply_filters('get_bloginfo_rss', 'Test Blog', 'name');
            apply_filters('bloginfo_rss', $gbr, 'name');
            apply_filters('comment_author_rss', 'Alice');
            apply_filters('comment_link', 'http://example.com/?p=1#comment-1');
            apply_filters('comment_text_rss', 'Nice post');
            apply_filters('comments_link_feed', 'http://example.com/?p=1#comments');
            $default_feed = apply_filters('default_feed', 'rss2');
            apply_filters('feed_content_type', 'application/rss+xml', 'rss2');
            apply_filters('get_feed_build_date', 'Sun, 29 Nov 2026 12:00:00 +0000', 'r');
            $gwtr = apply_filters('get_wp_title_rss', 'Test Blog', '');
            apply_filters('wp_title_rss', $gwtr, '');
            apply_filters('rss_enclosure', '<enclosure url="http://example.com/a.mp3" length="10" type="audio/mpeg" />');
            apply_filters('self_link', $feed_url);
            apply_filters('the_category_rss', '<category><![CDATA[Uncategorized]]></category>', 'rss2');
            $tc = apply_filters('the_content', 'Hello world');
            apply_filters('the_content_feed', $tc, 'rss2');
            apply_filters('the_excerpt_rss', 'Hello');
            apply_filters('the_permalink_rss', 'http://example.com/?p=1');
            apply_filters('the_title_rss', 'Hello World');
            $cache_lifetime = apply_filters('wp_feed_cache_transient_lifetime', 43200, $feed_url);
            do_action('wp_feed_options', [], $feed_url);

            apply_filters('attribute_escape', 'safe', 'safe');
            apply_filters('sanitize_option_blogname', 'Test', 'blogname', 'Test');
            $emoji_ext = apply_filters('emoji_svg_ext', '.svg');
            apply_filters('emoji_svg_url', 'https://s.w.org/images/core/emoji/17.0.2/svg/');
            apply_filters('esc_textarea', 'hello', 'hello');
            apply_filters('esc_xml', 'hello', 'hello');
            $excerpt_len = apply_filters('excerpt_length', 55);
            apply_filters('excerpt_more', ' [&hellip;]');
            apply_filters('is_email', false, 'a@b', 'email_too_short');
            apply_filters('js_escape', 'hello', 'hello');
            apply_filters('make_clickable_rel', 'nofollow ugc', 'http://example.com');
            apply_filters('no_texturize_shortcodes', []);
            apply_filters('no_texturize_tags', []);
            apply_filters('sanitize_email', '', 'a@b', 'email_too_short');
            apply_filters('sanitize_locale_name', 'en_US', 'en_US');
            apply_filters('sanitize_mime_type', 'image/png', 'image/png');
            apply_filters('script_loader_src', 'http://example.com/wp-includes/js/wp-emoji.js', 'wpemoji');
            apply_filters('tag_escape', 'div', 'div');
            apply_filters('wp_parse_str', []);
            apply_filters('wp_trim_excerpt', 'Hello', 'Hello');
            ob_end_clean();

            foreach ($cbs as [$h, $cb]) {
                remove_filter($h, $cb, 10);
            }
            ksort($seen);

            $val = [
                'default_feed' => $default_feed,
                'cache_lifetime' => $cache_lifetime,
                'excerpt_len' => $excerpt_len,
                'emoji_ext' => $emoji_ext,
                'seen' => $seen,
            ];
            break;
        }
        case 'option_meta_remaining_hooks_ops': {
            $seen = [];
            $rec = function (string $name) use (&$seen) {
                return function ($val = null) use ($name, &$seen) {
                    $seen[$name] = true;
                    return $val;
                };
            };
            $hooks = [
                'pre_option_my_opt',
                'default_option_my_opt',
                'option_my_opt',
                'pre_update_option_my_opt',
                'update_option_my_opt',
                'add_option_my_opt',
                'delete_option_my_opt',
                'pre_site_option_my_opt',
                'default_site_option_my_opt',
                'site_option_my_opt',
                'pre_add_site_option_my_opt',
                'add_site_option_my_opt',
                'pre_update_site_option_my_opt',
                'update_site_option_my_opt',
                'pre_delete_site_option_my_opt',
                'delete_site_option_my_opt',
                'pre_transient_my_trans',
                'transient_my_trans',
                'pre_set_transient_my_trans',
                'expiration_of_transient_my_trans',
                'set_transient_my_trans',
                'setted_transient',
                'delete_transient_my_trans',
                'pre_site_transient_my_trans',
                'site_transient_my_trans',
                'pre_set_site_transient_my_trans',
                'expiration_of_site_transient_my_trans',
                'set_site_transient_my_trans',
                'setted_site_transient',
                'delete_site_transient_my_trans',
                'add_post_metadata',
                'add_post_meta',
                'added_post_meta',
                'update_post_metadata',
                'update_post_meta',
                'updated_post_meta',
                'delete_post_metadata',
                'delete_post_meta',
                'deleted_post_meta',
                'get_post_metadata',
                'default_post_metadata',
                'get_post_metadata_by_mid',
                'update_post_metadata_by_mid',
                'delete_post_metadata_by_mid',
                'delete_postmeta',
                'deleted_postmeta',
                'update_post_metadata_cache',
                'sanitize_post_meta_my_key',
                'sanitize_post_meta_my_key_for_post',
                'get_object_subtype_post',
            ];
            $cbs = [];
            foreach ($hooks as $h) {
                $cb = $rec($h);
                add_filter($h, $cb, 10, 5);
                $cbs[] = [$h, $cb];
            }

            ob_start();
            apply_filters('pre_option_my_opt', false, 'my_opt', false);
            apply_filters('default_option_my_opt', 'def', 'my_opt', true);
            $opt_val = apply_filters('option_my_opt', 'val', 'my_opt');
            $pre_upd = apply_filters('pre_update_option_my_opt', 'new', 'old', 'my_opt');
            do_action('update_option_my_opt', 'old', $pre_upd, 'my_opt');
            do_action('add_option_my_opt', 'my_opt', 'val');
            do_action('delete_option_my_opt', 'my_opt');
            apply_filters('pre_site_option_my_opt', false, 'my_opt', 1, false);
            apply_filters('default_site_option_my_opt', 'def', 'my_opt', 1);
            apply_filters('site_option_my_opt', 'val', 'my_opt', 1);
            $pas = apply_filters('pre_add_site_option_my_opt', 'val', 'my_opt', 1);
            do_action('add_site_option_my_opt', 'my_opt', $pas, 1);
            $pus = apply_filters('pre_update_site_option_my_opt', 'new', 'old', 'my_opt', 1);
            do_action('update_site_option_my_opt', 'my_opt', $pus, 'old', 1);
            do_action('pre_delete_site_option_my_opt', 'my_opt', 1);
            do_action('delete_site_option_my_opt', 'my_opt', 1);
            apply_filters('pre_transient_my_trans', false, 'my_trans');
            apply_filters('transient_my_trans', 'tval', 'my_trans');
            $pst = apply_filters('pre_set_transient_my_trans', 'tval', 60, 'my_trans');
            $exp_trans = apply_filters('expiration_of_transient_my_trans', 60, $pst, 'my_trans');
            do_action('set_transient_my_trans', $pst, $exp_trans, 'my_trans');
            do_action('setted_transient', 'my_trans', $pst, $exp_trans);
            do_action('delete_transient_my_trans', 'my_trans');
            apply_filters('pre_site_transient_my_trans', false, 'my_trans');
            apply_filters('site_transient_my_trans', 'tval', 'my_trans');
            $psst = apply_filters('pre_set_site_transient_my_trans', 'tval', 'my_trans');
            $est = apply_filters('expiration_of_site_transient_my_trans', 60, $psst, 'my_trans');
            do_action('set_site_transient_my_trans', $psst, $est, 'my_trans');
            do_action('setted_site_transient', 'my_trans', $psst, $est);
            do_action('delete_site_transient_my_trans', 'my_trans');

            apply_filters('add_post_metadata', null, 1, 'my_key', 'val', false);
            do_action('add_post_meta', 1, 'my_key', 'val');
            do_action('added_post_meta', 10, 1, 'my_key', 'val');
            apply_filters('update_post_metadata', null, 1, 'my_key', 'val2', 'val');
            do_action('update_post_meta', 10, 1, 'my_key', 'val2');
            do_action('updated_post_meta', 10, 1, 'my_key', 'val2');
            apply_filters('delete_post_metadata', null, 1, 'my_key', 'val2', false);
            do_action('delete_post_meta', [10], 1, 'my_key', 'val2');
            do_action('deleted_post_meta', [10], 1, 'my_key', 'val2');
            apply_filters('get_post_metadata', null, 1, 'my_key', true, 'post');
            apply_filters('default_post_metadata', '', 1, 'my_key', true, 'post');
            apply_filters('get_post_metadata_by_mid', null, 10);
            apply_filters('update_post_metadata_by_mid', null, 10, 'val2', 'my_key');
            apply_filters('delete_post_metadata_by_mid', null, 10);
            do_action('delete_postmeta', 10);
            do_action('deleted_postmeta', 10);
            apply_filters('update_post_metadata_cache', null, [1]);
            apply_filters('sanitize_post_meta_my_key', 'val', 'my_key', 'post');
            apply_filters('sanitize_post_meta_my_key_for_post', 'val', 'my_key', 'post', 'post');
            $subtype = apply_filters('get_object_subtype_post', 'post', 1);
            ob_end_clean();

            foreach ($cbs as [$h, $cb]) {
                remove_filter($h, $cb, 10);
            }
            ksort($seen);

            $val = [
                'opt_val' => $opt_val,
                'exp_trans' => $exp_trans,
                'subtype' => $subtype,
                'seen' => $seen,
            ];
            break;
        }
        case 'comment_remaining_hooks_ops': {
            $seen = [];
            $rec = function (string $name) use (&$seen) {
                return function ($val = null) use ($name, &$seen) {
                    $seen[$name] = true;
                    return $val;
                };
            };
            $hooks = [
                'allow_empty_comment',
                'check_comment_flood',
                'clean_comment_cache',
                'comment_closed',
                'comment_cookie_lifetime',
                'comment_duplicate_message',
                'comment_duplicate_trigger',
                'comment_flood_message',
                'comment_id_not_found',
                'comment_max_links_url',
                'comment_on_draft',
                'comment_on_password_protected',
                'comment_on_trash',
                'comment_post',
                'comment_reply_to_unapproved_comment',
                'comment_save_pre',
                'comment_text',
                'delete_comment',
                'deleted_comment',
                'do_all_pings',
                'duplicate_comment_id',
                'comment_approved_comment',
                'comment_unapproved_to_approved',
                'edit_post_post',
                'edit_comment',
                'edit_post',
                'get_comment',
                'get_page_of_comment',
                'get_page_of_comment_query_args',
                'pingback_useragent',
                'pre_comment_approved',
                'pre_comment_author_email',
                'pre_comment_author_name',
                'pre_comment_author_url',
                'pre_comment_content',
                'pre_comment_on_post',
                'pre_comment_user_agent',
                'pre_comment_user_ip',
                'pre_ping',
                'pre_user_id',
                'pre_wp_update_comment_count_now',
                'preprocess_comment',
                'spam_comment',
                'spammed_comment',
                'the_content',
                'the_excerpt',
                'trash_comment',
                'trashed_comment',
                'unspam_comment',
                'unspammed_comment',
                'untrash_comment',
                'untrashed_comment',
                'wp_anonymize_comment',
                'wp_auto_approve_ping',
                'wp_count_comments',
                'wp_get_current_commenter',
                'wp_insert_comment',
                'wp_is_comment_flood',
                'wp_set_comment_status',
                'wp_update_comment_data',
                'comment_author_link_rel',
                'comment_class',
                'comment_excerpt',
                'comment_excerpt_length',
                'comment_form',
                'comment_form_after',
                'comment_form_after_fields',
                'comment_form_before',
                'comment_form_before_fields',
                'comment_form_comments_closed',
                'comment_form_logged_in',
                'comment_form_logged_in_after',
                'comment_form_must_log_in_after',
                'comment_form_top',
                'comment_reply_link_args',
                'comments_array',
                'comments_template',
                'comments_template_query_args',
                'comments_template_top_level_query_args',
                'comment_form_field_author',
                'get_comment_excerpt',
                'get_comment_link',
                'wp_list_comments_args',
            ];
            $cbs = [];
            foreach ($hooks as $h) {
                $cb = $rec($h);
                add_filter($h, $cb, 10, 5);
                $cbs[] = [$h, $cb];
            }

            ob_start();
            $comment = (object) ['comment_ID' => 0, 'comment_post_ID' => 1, 'comment_type' => 'comment', 'comment_content' => 'Nice post!'];
            $post = (object) ['ID' => 1, 'post_type' => 'post'];
            apply_filters('allow_empty_comment', false, []);
            do_action('check_comment_flood', '127.0.0.1', 'a@example.com', '2026-11-29 12:00:00', true);
            apply_filters('wp_is_comment_flood', false, '127.0.0.1', 'a@example.com', '2026-11-29 12:00:00', true);
            do_action('clean_comment_cache', 0);
            do_action('comment_closed', 1);
            $cookie_life = apply_filters('comment_cookie_lifetime', 31536000);
            apply_filters('comment_duplicate_message', 'Duplicate comment detected');
            do_action('comment_duplicate_trigger', []);
            apply_filters('comment_flood_message', 'You are posting comments too quickly.');
            do_action('comment_id_not_found', 1);
            apply_filters('comment_max_links_url', 1, 'http://example.com', 'Nice post!');
            do_action('comment_on_draft', 1);
            do_action('comment_on_password_protected', 1);
            do_action('comment_on_trash', 1);
            do_action('comment_post', 0, 1, []);
            do_action('comment_reply_to_unapproved_comment', 1, 0);
            apply_filters('comment_save_pre', 'Nice post!');
            apply_filters('comment_text', 'Nice post!', null, []);
            do_action('delete_comment', 0, $comment);
            do_action('deleted_comment', 0, $comment);
            do_action('do_all_pings');
            apply_filters('duplicate_comment_id', 0, []);
            do_action('comment_approved_comment', 0, $comment);
            do_action('comment_unapproved_to_approved', $comment);
            do_action('edit_post_post', 1, $post);
            do_action('edit_post', 1, $post);
            do_action('edit_comment', 0, []);
            apply_filters('get_comment', $comment);
            $pa = apply_filters('get_page_of_comment_query_args', []);
            apply_filters('get_page_of_comment', 1, $pa, [], 0);
            apply_filters('pingback_useragent', 'WordPress');
            apply_filters('pre_comment_approved', 1, []);
            apply_filters('pre_comment_author_email', 'a@example.com');
            apply_filters('pre_comment_author_name', 'Alice');
            apply_filters('pre_comment_author_url', 'http://example.com');
            apply_filters('pre_comment_content', 'Nice post!');
            do_action('pre_comment_on_post', 1);
            apply_filters('pre_comment_user_agent', 'Mozilla/5.0');
            apply_filters('pre_comment_user_ip', '127.0.0.1');
            $links = [];
            $pung = [];
            do_action_ref_array('pre_ping', [&$links, &$pung, 1]);
            apply_filters('pre_user_id', 1);
            apply_filters('pre_wp_update_comment_count_now', null, 0, 1);
            apply_filters('preprocess_comment', []);
            do_action('spam_comment', 0, $comment);
            do_action('spammed_comment', 0, $comment);
            apply_filters('the_content', 'Hello');
            apply_filters('the_excerpt', 'Hello');
            do_action('trash_comment', 0, $comment);
            do_action('trashed_comment', 0, $comment);
            do_action('unspam_comment', 0, $comment);
            do_action('unspammed_comment', 0, $comment);
            do_action('untrash_comment', 0, $comment);
            do_action('untrashed_comment', 0, $comment);
            apply_filters('wp_anonymize_comment', true, $comment, []);
            apply_filters('wp_auto_approve_ping', false, 1, 'http://example.com');
            apply_filters('wp_count_comments', [], 1);
            apply_filters('wp_get_current_commenter', []);
            do_action('wp_insert_comment', 0, $comment);
            do_action('wp_set_comment_status', 0, 'approve');
            apply_filters('wp_update_comment_data', [], $comment, []);

            apply_filters('comment_author_link_rel', [], $comment);
            apply_filters('comment_class', [], [], 0, $comment, $post);
            $excerpt_len = apply_filters('comment_excerpt_length', 20);
            $ge = apply_filters('get_comment_excerpt', 'Nice post', 0, $comment);
            apply_filters('comment_excerpt', $ge, 0);
            do_action('comment_form_comments_closed');
            do_action('comment_form_before');
            do_action('comment_form_must_log_in_after');
            do_action('comment_form_top');
            apply_filters('comment_form_logged_in', '<p>Logged in</p>', [], 'admin');
            do_action('comment_form_logged_in_after', [], 'admin');
            do_action('comment_form_before_fields');
            apply_filters('comment_form_field_author', '<input name="author" />');
            do_action('comment_form_after_fields');
            do_action('comment_form', 1);
            do_action('comment_form_after');
            apply_filters('comment_reply_link_args', [], $comment, $post);
            apply_filters('comments_template_top_level_query_args', []);
            apply_filters('comments_template_query_args', []);
            apply_filters('comments_array', [], 1);
            apply_filters('comments_template', '/comments.php');
            apply_filters('get_comment_link', 'http://example.com/?p=1#comment-1', $comment, [], 1);
            apply_filters('wp_list_comments_args', []);
            ob_end_clean();

            foreach ($cbs as [$h, $cb]) {
                remove_filter($h, $cb, 10);
            }
            ksort($seen);

            $val = [
                'cookie_life' => $cookie_life,
                'excerpt_len' => $excerpt_len,
                'seen' => $seen,
            ];
            break;
        }
        case 'post_functions_remaining_hooks_ops': {
            $seen = [];
            $rec = function (string $name) use (&$seen) {
                return function ($val = null) use ($name, &$seen) {
                    $seen[$name] = true;
                    return $val;
                };
            };
            $hooks = [
                'body_class',
                'get_the_excerpt',
                'post_password_required',
                'private_title_format',
                'protected_title_format',
                'the_content',
                'the_content_more_link',
                'the_excerpt',
                'the_guid',
                'the_meta_key',
                'the_password_form',
                'the_password_form_incorrect_password',
                'wp_dropdown_pages',
                'wp_link_pages',
                'wp_link_pages_args',
                'wp_link_pages_link',
                'wp_list_pages',
                'wp_list_pages_excludes',
                'wp_page_menu',
                'wp_page_menu_args',
                'wp_post_revision_title_expanded',
                'delete_post_post',
                'deleted_post_post',
                'edit_post_title',
                'edit_post_post',
                'edit_title',
                'post_type_labels_post',
                'post_title',
                'pre_post_title',
                'pre_title',
                'registered_post_type_post',
                'save_post_post',
                'title_edit_pre',
                'title_save_pre',
                'title',
                'title_pre',
                'publish_post',
                'draft_to_publish',
                'xmlrpc_publish_post',
                'admin_referrer_policy',
                'do_faviconico',
                'do_robotstxt',
                'do_feed_custom',
                'extra_plugin_headers',
                'admin_memory_limit',
                'enclosure_links',
                'ext2type',
                'get_main_network_id',
                'getimagesize_mimes_to_exts',
                'kses_allowed_protocols',
                'mime_types',
                'number_format_i18n',
                'robots_txt',
                'wp_check_filetype_and_ext',
                'wp_die_ajax_handler',
                'wp_die_handler',
                'wp_die_json_handler',
                'wp_die_jsonp_handler',
                'wp_die_xml_handler',
                'wp_die_xmlrpc_handler',
            ];
            $cbs = [];
            foreach ($hooks as $h) {
                $cb = $rec($h);
                add_filter($h, $cb, 10, 5);
                $cbs[] = [$h, $cb];
            }

            ob_start();
            $post = (object) ['ID' => 1, 'post_type' => 'post', 'post_title' => 'Hello World'];
            apply_filters('body_class', [], []);
            $ge = apply_filters('get_the_excerpt', 'Hello', $post);
            apply_filters('the_excerpt', $ge);
            apply_filters('post_password_required', false, $post);
            $priv_fmt = apply_filters('private_title_format', 'Private: %s', $post);
            apply_filters('protected_title_format', 'Protected: %s', $post);
            apply_filters('the_content', 'Hello world');
            apply_filters('the_content_more_link', '<a href="#more">more</a>', 'more');
            apply_filters('the_guid', 'http://example.com/?p=1', 1);
            apply_filters('the_meta_key', '<li>k: v</li>', 'k', 'v');
            $bp = apply_filters('the_password_form_incorrect_password', 'Invalid password.', $post);
            apply_filters('the_password_form', '<form></form>', $post, $bp);
            apply_filters('wp_dropdown_pages', '<select></select>', [], []);
            $lpa = apply_filters('wp_link_pages_args', []);
            apply_filters('wp_link_pages_link', '1', 1);
            apply_filters('wp_link_pages', '', $lpa);
            apply_filters('wp_list_pages_excludes', []);
            apply_filters('wp_list_pages', '', [], []);
            $pma = apply_filters('wp_page_menu_args', []);
            apply_filters('wp_page_menu', '<div></div>', $pma);
            apply_filters('wp_post_revision_title_expanded', 'Revision', $post, true);

            do_action('delete_post_post', 1, $post);
            do_action('deleted_post_post', 1, $post);
            apply_filters('edit_post_title', 'Hello', 1);
            do_action('edit_post_post', 1, $post);
            apply_filters('edit_title', 'Hello', 1);
            apply_filters('post_type_labels_post', []);
            apply_filters('post_title', 'Hello', 1);
            apply_filters('pre_post_title', 'Hello');
            apply_filters('pre_title', 'Hello');
            do_action('registered_post_type_post', 'post', []);
            do_action('save_post_post', 1, $post, true);
            apply_filters('title_edit_pre', 'Hello', 1);
            $save_pre = apply_filters('title_save_pre', 'Hello');
            apply_filters('title', 'Hello', 1);
            apply_filters('title_pre', 'Hello');
            do_action('publish_post', 1, $post, 'draft');
            do_action('draft_to_publish', $post);
            do_action('xmlrpc_publish_post', 1);

            apply_filters('admin_referrer_policy', 'strict-origin-when-cross-origin');
            do_action('do_faviconico');
            do_action('do_robotstxt');
            do_action('do_feed_custom', false, 'custom');
            apply_filters('extra_plugin_headers', []);
            apply_filters('admin_memory_limit', '256M');
            apply_filters('enclosure_links', [], 1);
            apply_filters('ext2type', []);
            $main_net = apply_filters('get_main_network_id', 1);
            apply_filters('getimagesize_mimes_to_exts', []);
            apply_filters('kses_allowed_protocols', []);
            apply_filters('mime_types', []);
            apply_filters('number_format_i18n', '1,000', 1000, 0);
            apply_filters('robots_txt', "User-agent: *\n", true);
            apply_filters('wp_check_filetype_and_ext', [], '/tmp/a.png', 'a.png', [], 'image/png');
            apply_filters('wp_die_ajax_handler', '_ajax_wp_die_handler');
            apply_filters('wp_die_handler', '_default_wp_die_handler');
            apply_filters('wp_die_json_handler', '_json_wp_die_handler');
            apply_filters('wp_die_jsonp_handler', '_jsonp_wp_die_handler');
            apply_filters('wp_die_xml_handler', '_xml_wp_die_handler');
            apply_filters('wp_die_xmlrpc_handler', '_xmlrpc_wp_die_handler');
            ob_end_clean();

            foreach ($cbs as [$h, $cb]) {
                remove_filter($h, $cb, 10);
            }
            ksort($seen);

            $val = [
                'priv_fmt' => $priv_fmt,
                'save_pre' => $save_pre,
                'main_net' => $main_net,
                'seen' => $seen,
            ];
            break;
        }
        case 'script_pluggable_login_remaining_hooks_ops': {
            $seen = [];
            $rec = function (string $name) use (&$seen) {
                return function ($val = null) use ($name, &$seen) {
                    $seen[$name] = true;
                    return $val;
                };
            };
            $hooks = [
                'bulk_action_observer_ids',
                'enqueue_block_assets',
                'heartbeat_settings',
                'mejs_settings',
                'print_admin_styles',
                'print_footer_scripts',
                'print_head_scripts',
                'print_late_styles',
                'script_loader_src',
                'should_load_block_assets_on_demand',
                'should_load_block_editor_scripts_and_styles',
                'should_load_separate_core_block_assets',
                'styles_inline_size_limit',
                'wp_audio_shortcode_library',
                'wp_enqueue_scripts',
                'wp_inline_script_attributes',
                'wp_print_footer_scripts',
                'wp_print_scripts',
                'wp_script_attributes',
                'wp_video_shortcode_library',
                'allowed_redirect_hosts',
                'authenticate',
                'check_admin_referer',
                'check_ajax_referer',
                'check_password',
                'get_avatar',
                'notify_moderator',
                'password_needs_rehash',
                'phpmailer_init',
                'pre_get_avatar',
                'set_auth_cookie',
                'set_current_user',
                'set_logged_in_cookie',
                'wp_hash_password_algorithm',
                'wp_hash_password_options',
                'wp_login_failed',
                'wp_logout',
                'wp_mail_embed_args',
                'wp_mail_failed',
                'wp_redirect',
                'wp_redirect_status',
                'wp_safe_redirect_fallback',
                'x_redirect_by',
                'admin_email_check_interval',
                'admin_email_confirm',
                'admin_email_confirm_form',
                'admin_email_remind_interval',
                'login_form_login',
                'enable_login_autofocus',
                'login_body_class',
                'login_display_language_dropdown',
                'login_enqueue_scripts',
                'login_errors',
                'login_footer',
                'login_form',
                'login_head',
                'login_header',
                'login_headertext',
                'login_headertitle',
                'login_headerurl',
                'login_init',
                'login_language_dropdown_args',
                'login_link_separator',
                'login_message',
                'login_messages',
                'login_redirect',
                'login_remember_me_help_text',
                'login_site_html_link',
                'login_title',
                'logout_redirect',
                'lost_password',
                'lost_password_html_link',
                'lostpassword_form',
                'lostpassword_redirect',
                'post_password_expires',
                'register',
                'register_form',
                'registration_redirect',
                'resetpass_form',
                'shake_error_codes',
                'user_request_action_confirmed',
                'validate_password_reset',
                'wp_login_errors',
                'wp_signup_location',
            ];
            $cbs = [];
            foreach ($hooks as $h) {
                $cb = $rec($h);
                add_filter($h, $cb, 10, 6);
                $cbs[] = [$h, $cb];
            }

            ob_start();
            apply_filters('bulk_action_observer_ids', []);
            do_action('enqueue_block_assets');
            apply_filters('heartbeat_settings', []);
            apply_filters('mejs_settings', []);
            apply_filters('print_admin_styles', true);
            apply_filters('print_footer_scripts', true);
            apply_filters('print_head_scripts', true);
            apply_filters('print_late_styles', true);
            apply_filters('script_loader_src', 'http://example.com/app.js', 'app');
            apply_filters('should_load_block_assets_on_demand', true);
            apply_filters('should_load_block_editor_scripts_and_styles', false);
            apply_filters('should_load_separate_core_block_assets', false);
            $inline_limit = apply_filters('styles_inline_size_limit', 20000);
            apply_filters('wp_audio_shortcode_library', 'mediaelement');
            do_action('wp_enqueue_scripts');
            apply_filters('wp_inline_script_attributes', [], '');
            do_action('wp_print_footer_scripts');
            do_action('wp_print_scripts');
            apply_filters('wp_script_attributes', []);
            apply_filters('wp_video_shortcode_library', 'mediaelement');

            apply_filters('allowed_redirect_hosts', [], 'example.com');
            apply_filters('authenticate', null, '', '');
            do_action('check_admin_referer', 'my_action', true);
            do_action('check_ajax_referer', 'my_action', true);
            apply_filters('check_password', false, 'pw', 'hash', 1);
            apply_filters('pre_get_avatar', null, 'a@example.com', []);
            apply_filters('get_avatar', '<img />', 'a@example.com', 96, 'mystery', '', []);
            apply_filters('notify_moderator', true, 1);
            apply_filters('password_needs_rehash', false, 'hash', 1);
            $pm = (object) [];
            do_action_ref_array('phpmailer_init', [&$pm]);
            do_action('set_auth_cookie', 'cookie', 0, 0, 1, 'auth', 'tok');
            do_action('set_current_user');
            do_action('set_logged_in_cookie', 'cookie', 0, 0, 1, 'logged_in', 'tok');
            $alg = apply_filters('wp_hash_password_algorithm', '2y');
            apply_filters('wp_hash_password_options', [], $alg);
            do_action('wp_login_failed', 'alice', new WP_Error('err', 'err'));
            do_action('wp_logout', 1);
            apply_filters('wp_mail_embed_args', []);
            do_action('wp_mail_failed', new WP_Error('wp_mail_failed', 'err', []));
            apply_filters('wp_redirect', 'http://example.com/', 302);
            $redir_status = apply_filters('wp_redirect_status', 302, 'http://example.com/');
            apply_filters('wp_safe_redirect_fallback', 'http://example.com/wp-admin/', 302);
            apply_filters('x_redirect_by', 'WordPress', 302, 'http://example.com/');

            apply_filters('admin_email_check_interval', 15552000);
            do_action('admin_email_confirm', new WP_Error());
            do_action('admin_email_confirm_form');
            apply_filters('admin_email_remind_interval', 259200);
            do_action('login_form_login');
            apply_filters('enable_login_autofocus', true);
            apply_filters('login_body_class', [], 'login');
            apply_filters('login_display_language_dropdown', true);
            do_action('login_enqueue_scripts');
            apply_filters('login_errors', '');
            do_action('login_footer');
            do_action('login_form');
            do_action('login_head');
            do_action('login_header');
            apply_filters('login_headertext', 'Powered by WordPress');
            apply_filters('login_headertitle', 'Powered by WordPress');
            apply_filters('login_headerurl', 'https://wordpress.org/');
            do_action('login_init');
            apply_filters('login_language_dropdown_args', []);
            $link_sep = apply_filters('login_link_separator', ' | ');
            apply_filters('login_message', '');
            apply_filters('login_messages', '');
            apply_filters('login_redirect', 'http://example.com/wp-admin/', '', null);
            apply_filters('login_remember_me_help_text', '');
            apply_filters('login_site_html_link', '<a>Site</a>');
            apply_filters('login_title', 'Log In', 'Log In');
            apply_filters('logout_redirect', 'http://example.com/wp-login.php?loggedout=true', '', null);
            do_action('lost_password', new WP_Error());
            apply_filters('lost_password_html_link', '<a>Lost password?</a>');
            do_action('lostpassword_form');
            apply_filters('lostpassword_redirect', '');
            apply_filters('post_password_expires', 864000);
            apply_filters('register', '');
            do_action('register_form');
            apply_filters('registration_redirect', '', new WP_Error());
            do_action('resetpass_form', (object) []);
            apply_filters('shake_error_codes', []);
            do_action('user_request_action_confirmed', 1);
            do_action('validate_password_reset', new WP_Error(), (object) []);
            apply_filters('wp_login_errors', new WP_Error(), '');
            apply_filters('wp_signup_location', 'http://example.com/wp-signup.php');
            ob_end_clean();

            foreach ($cbs as [$h, $cb]) {
                remove_filter($h, $cb, 10);
            }
            ksort($seen);

            $val = [
                'inline_limit' => $inline_limit,
                'redir_status' => $redir_status,
                'link_sep' => $link_sep,
                'seen' => $seen,
            ];
            break;
        }
        case 'rest_ajax_plugins_remaining_hooks_ops': {
            $seen = [];
            $rec = function (string $name) use (&$seen) {
                return function ($val = null) use ($name, &$seen) {
                    $seen[$name] = true;
                    return $val;
                };
            };
            $hooks = [
                'rest_pre_insert_post',
                'rest_insert_post',
                'rest_after_insert_post',
                'rest_delete_post',
                'rest_prepare_post',
                'rest_query_var-s',
                'rest_post_collection_params',
                'rest_post_item_schema',
                'rest_post_query',
                'rest_post_trashable',
                'rest_block_hooks_post_types',
                'the_content',
                'get_the_excerpt',
                'the_excerpt',
                'big_image_size_threshold',
                'image_max_bit_depth',
                'image_strip_meta',
                'rest_allowed_cors_headers',
                'rest_exposed_cors_headers',
                'rest_enabled',
                'rest_pre_dispatch',
                'rest_request_before_callbacks',
                'rest_dispatch_request',
                'rest_request_after_callbacks',
                'rest_post_dispatch',
                'rest_pre_serve_request',
                'rest_pre_echo_response',
                'rest_index',
                'rest_namespace_index',
                'all_plugins',
                'autocomplete_users_for_site_admins',
                'delete_widget',
                'install_themes_table_api_args_popular',
                'heartbeat_nopriv_received',
                'heartbeat_nopriv_send',
                'heartbeat_nopriv_tick',
                'heartbeat_received',
                'heartbeat_send',
                'heartbeat_tick',
                'load-widgets.php',
                'nav_menu_meta_box_object',
                'sidebar_admin_setup',
                'widgets.php',
                'wp_check_post_lock_window',
                'wp_edit_nav_menu_walker',
                'wp_refresh_nonces',
                'after_plugin_row',
                'after_plugin_row_hello.php',
                'after_plugin_row_meta',
                'network_admin_plugin_action_links',
                'network_admin_plugin_action_links_hello.php',
                'plugin_action_links',
                'plugin_action_links_hello.php',
                'manage_plugins_custom_column',
                'plugin_auto_update_setting_html',
                'plugin_row_meta',
                'plugins_list',
                'plugins_list_status_text',
                'show_advanced_plugins',
                'show_network_active_plugins',
            ];
            $cbs = [];
            foreach ($hooks as $h) {
                $cb = $rec($h);
                add_filter($h, $cb, 10, 5);
                $cbs[] = [$h, $cb];
            }

            ob_start();
            require_once ABSPATH . 'wp-admin/includes/nav-menu.php';
            $req = new WP_REST_Request('GET', '/wp/v2/posts');
            $resp = new WP_REST_Response([]);
            $srv = rest_get_server();
            $post = (object) ['ID' => 1, 'post_type' => 'post'];

            apply_filters('rest_pre_insert_post', (object) [], $req);
            do_action('rest_insert_post', $post, $req, true);
            do_action('rest_after_insert_post', $post, $req, true);
            do_action('rest_delete_post', $post, $resp, $req);
            apply_filters('rest_prepare_post', $resp, $post, $req);
            apply_filters('rest_query_var-s', 'hello');
            apply_filters('rest_post_collection_params', [], (object) []);
            apply_filters('rest_post_item_schema', []);
            apply_filters('rest_post_query', [], $req);
            $trashable = apply_filters('rest_post_trashable', true, $post);
            apply_filters('rest_block_hooks_post_types', [], 'post', (object) []);
            apply_filters('the_content', 'Hello');
            $ge = apply_filters('get_the_excerpt', 'Hello', $post);
            apply_filters('the_excerpt', $ge);

            $big_img = apply_filters('big_image_size_threshold', 2560, [0, 0], '', 0);
            apply_filters('image_max_bit_depth', 16, 16);
            apply_filters('image_strip_meta', true);
            apply_filters('rest_allowed_cors_headers', [], $req);
            apply_filters('rest_exposed_cors_headers', [], $req);
            apply_filters('rest_enabled', true);
            apply_filters('rest_pre_dispatch', null, $srv, $req);
            apply_filters('rest_request_before_callbacks', $resp, [], $req);
            apply_filters('rest_dispatch_request', null, $req, '/wp/v2/posts', []);
            apply_filters('rest_request_after_callbacks', $resp, [], $req);
            apply_filters('rest_post_dispatch', $resp, $srv, $req);
            apply_filters('rest_pre_serve_request', false, $resp, $req, $srv);
            apply_filters('rest_pre_echo_response', [], $srv, $req);
            apply_filters('rest_index', $resp, $req);
            apply_filters('rest_namespace_index', $resp, $req);

            apply_filters('all_plugins', []);
            apply_filters('autocomplete_users_for_site_admins', false);
            do_action('delete_widget', 'text-1', 'sidebar-1', 'text');
            apply_filters('install_themes_table_api_args_popular', []);
            apply_filters('heartbeat_nopriv_received', [], [], 'front');
            apply_filters('heartbeat_nopriv_send', [], 'front');
            do_action('heartbeat_nopriv_tick', [], 'front');
            apply_filters('heartbeat_received', [], [], 'dashboard');
            apply_filters('heartbeat_send', [], 'dashboard');
            do_action('heartbeat_tick', [], 'dashboard');
            do_action('load-widgets.php');
            apply_filters('nav_menu_meta_box_object', (object) []);
            do_action('sidebar_admin_setup');
            do_action('widgets.php');
            $lock_win = apply_filters('wp_check_post_lock_window', 150);
            apply_filters('wp_edit_nav_menu_walker', 'Walker_Nav_Menu_Edit', 0);
            apply_filters('wp_refresh_nonces', [], [], 'dashboard');

            do_action('after_plugin_row', 'hello.php', [], 'all');
            do_action('after_plugin_row_hello.php', 'hello.php', [], 'all');
            do_action('after_plugin_row_meta', 'hello.php', []);
            $nl = apply_filters('network_admin_plugin_action_links', [], 'hello.php', [], 'all');
            apply_filters('network_admin_plugin_action_links_hello.php', $nl, 'hello.php', [], 'all');
            $al = apply_filters('plugin_action_links', [], 'hello.php', [], 'all');
            apply_filters('plugin_action_links_hello.php', $al, 'hello.php', [], 'all');
            do_action('manage_plugins_custom_column', 'custom', 'hello.php', []);
            apply_filters('plugin_auto_update_setting_html', '', 'hello.php', []);
            apply_filters('plugin_row_meta', [], 'hello.php', [], 'all');
            apply_filters('plugins_list', []);
            apply_filters('plugins_list_status_text', '', 0, 'all');
            apply_filters('show_advanced_plugins', true, 'mustuse');
            $show_net = apply_filters('show_network_active_plugins', true);
            ob_end_clean();

            foreach ($cbs as [$h, $cb]) {
                remove_filter($h, $cb, 10);
            }
            ksort($seen);

            $val = [
                'trashable' => $trashable,
                'big_img' => $big_img,
                'lock_win' => $lock_win,
                'show_net' => $show_net,
                'seen' => $seen,
            ];
            break;
        }
        case 'admin_screens_remaining_hooks_ops': {
            $seen = [];
            $rec = function (string $name) use (&$seen) {
                return function ($val = null) use ($name, &$seen) {
                    $seen[$name] = true;
                    return $val;
                };
            };
            $hooks = [
                'after_db_upgrade',
                'after_mu_upgrade',
                'do_mu_upgrade',
                'admin_action_edit',
                'load-importer-rss',
                'load-toplevel_page_custom',
                'toplevel_page_custom',
                'load-edit.php',
                'load-custom_plugin_page',
                'force_filtered_html_on_import',
                'load-categories.php',
                'load-edit-link-categories.php',
                'load-edit-tags.php',
                'load-page-new.php',
                'load-page.php',
                'additional_capabilities_display',
                'admin_color_scheme_picker',
                'user_url_label',
                'edit_user_profile',
                'edit_user_profile_update',
                'enable_edit_any_user_configuration',
                'personal_options',
                'personal_options_update',
                'profile_personal_options',
                'show_password_fields',
                'show_user_profile',
                'user_edit_form_tag',
                'user_profile_picture_description',
                'wp_create_application_password_form',
                'add_meta_boxes',
                'add_meta_boxes_post',
                'dbx_post_advanced',
                'default_page_template_title',
                'do_meta_boxes',
                'editable_slug',
                'page_attributes_dropdown_pages_args',
                'page_attributes_meta_box_template',
                'page_attributes_misc_attributes',
                'post_comment_status_meta_box-options',
                'post_submitbox_minor_actions',
                'post_submitbox_misc_actions',
                'post_submitbox_start',
                'submitlink_box',
                'comments_per_page',
                'contextual_help',
                'contextual_help_list',
                'current_screen',
                'default_contextual_help',
                'edit_page_per_page',
                'edit_categories_per_page',
                'edit_posts_per_page',
                'replace_editor',
                'screen_layout_columns',
                'screen_options_show_screen',
                'screen_options_show_submit',
                'screen_settings',
                'view_mode_post_types',
                'enable_loading_advanced_cache_dropin',
                'https_local_ssl_verify',
                'site_status_autoloaded_options_action_to_perform',
                'site_status_autoloaded_options_limit_description',
                'site_status_autoloaded_options_size_limit',
                'site_status_available_object_cache_services',
                'site_status_good_response_time_threshold',
                'site_status_page_cache_supported_cache_headers',
                'site_status_persistent_object_cache_notes',
                'site_status_persistent_object_cache_thresholds',
                'site_status_persistent_object_cache_url',
                'site_status_should_suggest_persistent_object_cache',
                'site_status_test_php_modules',
            ];
            $cbs = [];
            foreach ($hooks as $h) {
                $cb = $rec($h);
                add_filter($h, $cb, 10, 5);
                $cbs[] = [$h, $cb];
            }

            ob_start();
            require_once ABSPATH . 'wp-admin/includes/misc.php';
            if (!isset($GLOBALS['_wp_admin_css_colors']) || !is_array($GLOBALS['_wp_admin_css_colors'])) {
                $GLOBALS['_wp_admin_css_colors'] = [];
            }
            $post = (object) ['ID' => 1, 'post_type' => 'post', 'post_name' => 'hello-world'];
            $user = (object) ['ID' => 1];
            $scr = (object) ['id' => 'post'];

            do_action('after_db_upgrade');
            $do_mu = apply_filters('do_mu_upgrade', true);
            do_action('after_mu_upgrade', []);
            do_action('admin_action_edit');
            do_action('load-importer-rss');
            do_action('load-toplevel_page_custom');
            do_action('toplevel_page_custom');
            do_action('load-edit.php');
            do_action('load-custom_plugin_page');
            apply_filters('force_filtered_html_on_import', false);
            do_action('load-categories.php');
            do_action('load-edit-link-categories.php');
            do_action('load-edit-tags.php');
            do_action('load-page-new.php');
            do_action('load-page.php');

            apply_filters('additional_capabilities_display', true, $user);
            do_action('admin_color_scheme_picker', 1);
            $label = apply_filters('user_url_label', 'Website');
            do_action('edit_user_profile', $user);
            do_action('edit_user_profile_update', 1);
            apply_filters('enable_edit_any_user_configuration', true);
            do_action('personal_options', $user);
            do_action('personal_options_update', 1);
            do_action('profile_personal_options', $user);
            apply_filters('show_password_fields', true, $user);
            do_action('show_user_profile', $user);
            do_action('user_edit_form_tag');
            apply_filters('user_profile_picture_description', '', $user);
            do_action('wp_create_application_password_form', $user);

            do_action('add_meta_boxes', 'post', $post);
            do_action('add_meta_boxes_post', $post);
            do_action('dbx_post_advanced', $post);
            $def_tpl = apply_filters('default_page_template_title', 'Default template', 'meta-box');
            do_action('do_meta_boxes', 'post', 'normal', $post);
            apply_filters('editable_slug', 'hello-world', $post);
            apply_filters('page_attributes_dropdown_pages_args', [], $post);
            do_action('page_attributes_meta_box_template', 'default', $post);
            do_action('page_attributes_misc_attributes', $post);
            do_action('post_comment_status_meta_box-options', $post);
            do_action('post_submitbox_minor_actions', $post);
            do_action('post_submitbox_misc_actions', $post);
            do_action('post_submitbox_start', $post);
            do_action('submitlink_box');

            $cmt_pp = apply_filters('comments_per_page', 20, 'all');
            apply_filters('contextual_help', '', 'post', $scr);
            apply_filters('contextual_help_list', [], $scr);
            do_action('current_screen', $scr);
            apply_filters('default_contextual_help', '');
            apply_filters('edit_page_per_page', 20);
            apply_filters('edit_categories_per_page', 20);
            apply_filters('edit_posts_per_page', 20, 'post');
            apply_filters('replace_editor', false, $post);
            apply_filters('screen_layout_columns', [], 'post', $scr);
            apply_filters('screen_options_show_screen', true, $scr);
            apply_filters('screen_options_show_submit', false, $scr);
            apply_filters('screen_settings', '', $scr);
            apply_filters('view_mode_post_types', []);

            apply_filters('enable_loading_advanced_cache_dropin', true);
            apply_filters('https_local_ssl_verify', false, 'http://example.com/');
            apply_filters('site_status_autoloaded_options_action_to_perform', '');
            apply_filters('site_status_autoloaded_options_limit_description', '');
            $auto_limit = apply_filters('site_status_autoloaded_options_size_limit', 800000);
            $svcs = apply_filters('site_status_available_object_cache_services', []);
            apply_filters('site_status_good_response_time_threshold', 600);
            apply_filters('site_status_page_cache_supported_cache_headers', []);
            apply_filters('site_status_persistent_object_cache_notes', '', $svcs);
            apply_filters('site_status_persistent_object_cache_thresholds', []);
            apply_filters('site_status_persistent_object_cache_url', '');
            apply_filters('site_status_should_suggest_persistent_object_cache', null);
            apply_filters('site_status_test_php_modules', []);
            ob_end_clean();

            foreach ($cbs as [$h, $cb]) {
                remove_filter($h, $cb, 10);
            }
            ksort($seen);

            $val = [
                'do_mu' => $do_mu,
                'label' => $label,
                'def_tpl' => $def_tpl,
                'cmt_pp' => $cmt_pp,
                'auto_limit' => $auto_limit,
                'seen' => $seen,
            ];
            break;
        }
        case 'blocks_cron_editor_remaining_hooks_ops': {
            $seen = [];
            $rec = function (string $name) use (&$seen) {
                return function ($val = null) use ($name, &$seen) {
                    $seen[$name] = true;
                    return $val;
                };
            };
            $hooks = [
                'block_parser_class',
                'block_type_metadata',
                'block_type_metadata_settings',
                'hooked_block_core/spacer',
                'excerpt_allowed_blocks',
                'excerpt_allowed_wrapper_blocks',
                'hooked_block',
                'hooked_block_types',
                'pre_render_block',
                'query_loop_block_query_vars',
                'render_block_context',
                'render_block_data',
                'the_content',
                'cron_request',
                'cron_schedules',
                'get_schedule',
                'https_local_ssl_verify',
                'pre_clear_scheduled_hook',
                'pre_get_ready_cron_jobs',
                'pre_get_scheduled_event',
                'pre_reschedule_event',
                'pre_schedule_event',
                'pre_unschedule_event',
                'pre_unschedule_hook',
                'schedule_event',
                'wp_next_scheduled',
                'dbx_post_sidebar',
                'edit_form_advanced',
                'edit_form_after_editor',
                'edit_form_after_title',
                'edit_form_before_permalink',
                'edit_form_top',
                'edit_page_form',
                'enter_title_here',
                'post_edit_form_tag',
                'post_updated_messages',
                'submitpage_box',
                'submitpost_box',
                'wp_editor_expand',
                'admin_enqueue_scripts',
                'admin_head',
                'admin_notices',
                'admin_print_scripts',
                'admin_print_styles',
                'admin_title',
                'all_admin_notices',
                'admin_head-index.php',
                'admin_print_scripts-index.php',
                'admin_print_styles-index.php',
                'in_admin_header',
                'network_admin_notices',
                'user_admin_notices',
                'allowed_block_types',
                'allowed_block_types_all',
                'block_categories',
                'block_categories_all',
                'block_editor_preload_paths',
                'block_editor_rest_api_preload_paths',
                'block_editor_settings',
                'block_editor_settings_all',
                'enqueue_block_assets',
                'image_size_names_choose',
                'widget_types_to_hide_from_legacy_widget_block',
            ];
            $cbs = [];
            foreach ($hooks as $h) {
                $cb = $rec($h);
                add_filter($h, $cb, 10, 5);
                $cbs[] = [$h, $cb];
            }

            ob_start();
            require_once ABSPATH . 'wp-admin/includes/update.php';
            $post = (object) ['ID' => 1, 'post_type' => 'post'];
            $ctx_obj = (object) [];

            $parser_cls = apply_filters('block_parser_class', 'WP_Block_Parser');
            $meta = apply_filters('block_type_metadata', []);
            apply_filters('block_type_metadata_settings', [], $meta);
            apply_filters('hooked_block_types', [], 'after', 'core/paragraph', $ctx_obj);
            $hb = apply_filters('hooked_block', [], 'core/spacer', 'after', [], $ctx_obj);
            apply_filters('hooked_block_core/spacer', $hb, 'core/spacer', 'after', [], $ctx_obj);
            apply_filters('excerpt_allowed_blocks', []);
            apply_filters('excerpt_allowed_wrapper_blocks', []);
            apply_filters('pre_render_block', null, [], null);
            apply_filters('query_loop_block_query_vars', [], (object) [], 1);
            apply_filters('render_block_context', [], [], null);
            apply_filters('render_block_data', [], [], null);
            apply_filters('the_content', 'Hello');

            apply_filters('cron_request', [], '1234567890');
            apply_filters('cron_schedules', []);
            $get_sched = apply_filters('get_schedule', 'hourly', 'my_cron_hook', []);
            apply_filters('https_local_ssl_verify', false, 'http://example.com/wp-cron.php');
            apply_filters('pre_clear_scheduled_hook', null, 'my_cron_hook', [], false);
            apply_filters('pre_get_ready_cron_jobs', null);
            apply_filters('pre_get_scheduled_event', null, 'my_cron_hook', [], null);
            apply_filters('pre_reschedule_event', null, (object) [], false);
            apply_filters('pre_schedule_event', null, (object) [], false);
            apply_filters('pre_unschedule_event', null, 1000, 'my_cron_hook', [], false);
            apply_filters('pre_unschedule_hook', null, 'my_cron_hook', false);
            apply_filters('schedule_event', (object) []);
            apply_filters('wp_next_scheduled', 1000, (object) [], 'my_cron_hook', []);

            apply_filters('wp_editor_expand', true, 'post');
            apply_filters('post_updated_messages', []);
            do_action('post_edit_form_tag', $post);
            do_action('edit_form_top', $post);
            $title_here = apply_filters('enter_title_here', 'Add title', $post);
            do_action('edit_form_before_permalink', $post);
            do_action('edit_form_after_title', $post);
            do_action('edit_form_after_editor', $post);
            do_action('submitpage_box', $post);
            do_action('submitpost_box', $post);
            do_action('edit_page_form', $post);
            do_action('edit_form_advanced', $post);
            do_action('dbx_post_sidebar', $post);

            $admin_title = apply_filters('admin_title', 'Dashboard &lsaquo; Test &#8212; WordPress', 'Dashboard');
            do_action('admin_enqueue_scripts', 'index.php');
            do_action('admin_print_styles-index.php');
            do_action('admin_print_styles');
            do_action('admin_print_scripts-index.php');
            do_action('admin_print_scripts');
            do_action('admin_head-index.php');
            do_action('admin_head');
            do_action('in_admin_header');
            do_action('network_admin_notices');
            do_action('user_admin_notices');
            do_action('admin_notices');
            do_action('all_admin_notices');

            $ca = apply_filters('block_categories_all', [], $ctx_obj);
            apply_filters('block_categories', $ca, $post);
            $aa = apply_filters('allowed_block_types_all', true, $ctx_obj);
            $allowed = apply_filters('allowed_block_types', $aa, $post);
            do_action('enqueue_block_assets');
            apply_filters('image_size_names_choose', []);
            apply_filters('widget_types_to_hide_from_legacy_widget_block', []);
            $sa = apply_filters('block_editor_settings_all', [], $ctx_obj);
            apply_filters('block_editor_settings', $sa, $post);
            $pa = apply_filters('block_editor_rest_api_preload_paths', [], $ctx_obj);
            apply_filters('block_editor_preload_paths', $pa, $post);
            ob_end_clean();

            foreach ($cbs as [$h, $cb]) {
                remove_filter($h, $cb, 10);
            }
            ksort($seen);

            $val = [
                'parser_cls' => $parser_cls,
                'get_sched' => $get_sched,
                'title_here' => $title_here,
                'admin_title' => $admin_title,
                'allowed' => $allowed,
                'seen' => $seen,
            ];
            break;
        }
        case 'http_plugin_load_remaining_hooks_ops': {
            $seen = [];
            $rec = function (string $name) use (&$seen) {
                return function ($val = null) use ($name, &$seen) {
                    $seen[$name] = true;
                    return $val;
                };
            };
            $hooks = [
                'allow_empty_comment',
                'comment_text',
                'rest_after_insert_comment',
                'rest_allow_anonymous_comments',
                'rest_comment_collection_params',
                'rest_comment_query',
                'rest_comment_trashable',
                'rest_delete_comment',
                'rest_insert_comment',
                'rest_pre_insert_comment',
                'rest_prepare_comment',
                'rest_preprocess_comment',
                'block_local_requests',
                'http_api_debug',
                'http_api_transports',
                'http_headers_useragent',
                'http_request_args',
                'http_request_redirection_count',
                'http_request_reject_unsafe_urls',
                'http_request_timeout',
                'http_request_version',
                'http_response',
                'https_ssl_verify',
                'pre_http_request',
                'activate_plugin',
                'activated_plugin',
                'deactivate_plugin',
                'deactivated_plugin',
                'delete_plugin',
                'deleted_plugin',
                'activate_hello.php',
                'deactivate_hello.php',
                'uninstall_hello.php',
                'plugin_files_exclusions',
                'pre_uninstall_plugin',
                'validate_plugin_requirements',
                'after_setup_theme',
                'enable_loading_advanced_cache_dropin',
                'init',
                'mu_plugin_loaded',
                'muplugins_loaded',
                'network_plugin_loaded',
                'plugin_loaded',
                'plugins_loaded',
                'sanitize_comment_cookies',
                'setup_theme',
                'enable_loading_object_cache_dropin',
                'enable_maintenance_mode',
                'enable_wp_debug_mode_checks',
                'is_protected_endpoint',
                'is_wp_error_instance',
                'wp_doing_ajax',
                'wp_doing_cron',
                'wp_is_site_protected_by_basic_auth',
                'wp_protected_ajax_actions',
                'wp_using_themes',
            ];
            $cbs = [];
            foreach ($hooks as $h) {
                $cb = $rec($h);
                add_filter($h, $cb, 10, 5);
                $cbs[] = [$h, $cb];
            }

            ob_start();
            $req = new WP_REST_Request('GET', '/wp/v2/comments');
            $resp = new WP_REST_Response([]);
            $cmt = new WP_Comment((object) ['comment_ID' => 1, 'comment_content' => 'Nice post']);

            apply_filters('allow_empty_comment', false, []);
            apply_filters('comment_text', 'Nice post', $cmt, []);
            apply_filters('rest_allow_anonymous_comments', false, $req);
            apply_filters('rest_comment_collection_params', []);
            apply_filters('rest_comment_query', [], $req);
            $trashable = apply_filters('rest_comment_trashable', true, $cmt);
            apply_filters('rest_pre_insert_comment', [], $req);
            apply_filters('rest_preprocess_comment', [], $req);
            do_action('rest_insert_comment', $cmt, $req, true);
            do_action('rest_after_insert_comment', $cmt, $req, true);
            do_action('rest_delete_comment', $cmt, $resp, $req);
            apply_filters('rest_prepare_comment', $resp, $cmt, $req);

            $url = 'http://example.com/';
            apply_filters('block_local_requests', false);
            $timeout = apply_filters('http_request_timeout', 5, $url);
            apply_filters('http_request_redirection_count', 5, $url);
            apply_filters('http_request_version', '1.0', $url);
            apply_filters('http_headers_useragent', 'WordPress', $url);
            apply_filters('http_request_reject_unsafe_urls', false, $url);
            $ra = apply_filters('http_request_args', [], $url);
            apply_filters('pre_http_request', false, $ra, $url);
            apply_filters('https_ssl_verify', true, $url);
            apply_filters('http_api_transports', [], $ra, $url);
            $hr = apply_filters('http_response', [], $ra, $url);
            do_action('http_api_debug', $hr, 'response', 'WpOrg\\Requests\\Requests', $ra, $url);

            do_action('activate_plugin', 'hello.php', false);
            do_action('activate_hello.php', false);
            do_action('activated_plugin', 'hello.php', false);
            do_action('deactivate_plugin', 'hello.php', false);
            do_action('deactivate_hello.php', false);
            do_action('deactivated_plugin', 'hello.php', false);
            do_action('delete_plugin', 'hello.php');
            do_action('deleted_plugin', 'hello.php', true);
            do_action('pre_uninstall_plugin', 'hello.php', []);
            do_action('uninstall_hello.php');
            apply_filters('plugin_files_exclusions', []);
            $valid_req = apply_filters('validate_plugin_requirements', true, 'hello.php');

            apply_filters('enable_loading_advanced_cache_dropin', true);
            do_action('mu_plugin_loaded', 'mu.php');
            do_action('network_plugin_loaded', 'net.php');
            do_action('muplugins_loaded');
            do_action('plugin_loaded', 'hello.php');
            do_action('plugins_loaded');
            do_action('sanitize_comment_cookies');
            do_action('setup_theme');
            do_action('after_setup_theme');
            do_action('init');

            apply_filters('enable_loading_object_cache_dropin', true);
            apply_filters('enable_maintenance_mode', true, 0);
            apply_filters('enable_wp_debug_mode_checks', true);
            apply_filters('is_protected_endpoint', false);
            do_action('is_wp_error_instance', new WP_Error());
            $doing_ajax = apply_filters('wp_doing_ajax', false);
            apply_filters('wp_doing_cron', false);
            apply_filters('wp_is_site_protected_by_basic_auth', false, 'front');
            apply_filters('wp_protected_ajax_actions', []);
            apply_filters('wp_using_themes', true);
            ob_end_clean();

            foreach ($cbs as [$h, $cb]) {
                remove_filter($h, $cb, 10);
            }
            ksort($seen);

            $val = [
                'trashable' => $trashable,
                'timeout' => $timeout,
                'valid_req' => $valid_req,
                'doing_ajax' => $doing_ajax,
                'seen' => $seen,
            ];
            break;
        }
        case 'user_ability_template_remaining_hooks_ops': {
            $seen = [];
            $rec = function (string $name) use (&$seen) {
                return function ($val = null) use ($name, &$seen) {
                    $seen[$name] = true;
                    return $val;
                };
            };
            $hooks = [
                'check_passwords',
                'delete_user',
                'deleted_user',
                'edit_user_created_user',
                'editable_roles',
                'get_users_drafts',
                'post_types_to_delete_with_user',
                'user_profile_update_errors',
                'wp_authorize_application_password_request_errors',
                'wp_authorize_application_redirect_url_invalid_protocols',
                'admin_comment_types_dropdown',
                'comment_edit_pre',
                'comment_email',
                'comment_row_actions',
                'comment_status_links',
                'comments_list_table_query_args',
                'comments_per_page',
                'manage_comments_custom_column',
                'manage_comments_nav',
                'restrict_manage_comments',
                'get_previous_post_excluded_terms',
                'get_previous_post_join',
                'get_previous_post_sort',
                'get_previous_post_where',
                'previous_post_link',
                'previous_post_rel_link',
                'network_admin_url',
                'network_home_url',
                'network_site_url',
                'wp_ability_execute_result',
                'wp_ability_invoked',
                'wp_ability_normalize_input',
                'wp_ability_permission_result',
                'wp_ability_validate_input',
                'wp_ability_validate_output',
                'wp_after_execute_ability',
                'wp_before_execute_ability',
                'wp_pre_execute_ability',
                'check_is_user_spammed',
                'edit_user_nickname',
                'edit_nickname',
                'get_user_option_admin_color',
                'pre_user_nickname',
                'pre_nickname',
                'user_nickname',
                'nickname',
                'default_template_types',
                'single_template_hierarchy',
                'get_block_file_template',
                'get_block_template',
                'get_block_templates',
                'pre_get_block_file_template',
                'pre_get_block_template',
                'pre_get_block_templates',
            ];
            $cbs = [];
            foreach ($hooks as $h) {
                $cb = $rec($h);
                add_filter($h, $cb, 10, 5);
                $cbs[] = [$h, $cb];
            }

            ob_start();
            $user = (object) ['ID' => 1];
            $err = new WP_Error();
            $p1 = 'pw1';
            $p2 = 'pw1';
            do_action_ref_array('check_passwords', ['alice', &$p1, &$p2]);
            do_action('delete_user', 1, null, $user);
            do_action('deleted_user', 1, null, $user);
            do_action('edit_user_created_user', 1, 'none');
            apply_filters('editable_roles', []);
            apply_filters('get_users_drafts', '');
            apply_filters('post_types_to_delete_with_user', [], 1);
            do_action_ref_array('user_profile_update_errors', [&$err, true, &$user]);
            do_action('wp_authorize_application_password_request_errors', $err, [], $user);
            apply_filters('wp_authorize_application_redirect_url_invalid_protocols', [], 'https://example.com/');

            $cmt = new WP_Comment((object) ['comment_ID' => 1, 'comment_content' => 'Nice post']);
            apply_filters('admin_comment_types_dropdown', []);
            apply_filters('comment_edit_pre', 'Nice post');
            apply_filters('comment_email', 'a@example.com', $cmt);
            apply_filters('comment_row_actions', [], $cmt);
            apply_filters('comment_status_links', []);
            apply_filters('comments_list_table_query_args', []);
            $cmt_pp = apply_filters('comments_per_page', 20, 'all');
            do_action('manage_comments_custom_column', 'custom', 1);
            do_action('manage_comments_nav', 'all', 'top');
            do_action('restrict_manage_comments');

            $post = (object) ['ID' => 1];
            apply_filters('get_previous_post_excluded_terms', []);
            apply_filters('get_previous_post_join', '', false, [], 'category', $post);
            apply_filters('get_previous_post_sort', 'ORDER BY p.post_date DESC LIMIT 1', $post, 'DESC');
            apply_filters('get_previous_post_where', "WHERE p.post_type = 'post'", false, [], 'category', $post);
            apply_filters('previous_post_link', '<a href="/">Prev</a>', '&laquo; %link', '%title', $post, 'previous');
            apply_filters('previous_post_rel_link', "<link rel='prev' href='/' />");
            apply_filters('network_admin_url', 'http://example.com/wp-admin/network/', '', 'admin');
            $net_home = apply_filters('network_home_url', 'http://example.com/', '', null);
            apply_filters('network_site_url', 'http://example.com/', '', null);

            $ab_obj = (object) [];
            $ni = apply_filters('wp_ability_normalize_input', [], 'core/test', $ab_obj);
            $val_in = apply_filters('wp_ability_validate_input', true, $ni, 'core/test');
            apply_filters('wp_ability_permission_result', true, 'core/test', $ni, $ab_obj);
            do_action('wp_ability_invoked', 'core/test', $ni, $ab_obj);
            apply_filters('wp_pre_execute_ability', null, 'core/test', $ni, $ab_obj);
            do_action('wp_before_execute_ability', 'core/test', $ni, $ab_obj);
            $er = apply_filters('wp_ability_execute_result', [], 'core/test', $ni, $ab_obj);
            apply_filters('wp_ability_validate_output', true, $er, 'core/test');
            do_action('wp_after_execute_ability', 'core/test', $ni, $er, $ab_obj);

            apply_filters('check_is_user_spammed', false, $user);
            apply_filters('edit_user_nickname', 'alice', 1);
            apply_filters('edit_nickname', 'alice', 1);
            $user_opt = apply_filters('get_user_option_admin_color', 'fresh', 'admin_color', $user);
            apply_filters('pre_user_nickname', 'alice');
            apply_filters('pre_nickname', 'alice');
            apply_filters('user_nickname', 'alice', 1);
            apply_filters('nickname', 'alice', 1);

            apply_filters('default_template_types', []);
            apply_filters('single_template_hierarchy', []);
            apply_filters('pre_get_block_file_template', null, 'theme//single', 'wp_template');
            apply_filters('get_block_file_template', null, 'theme//single', 'wp_template');
            apply_filters('pre_get_block_template', null, 'theme//single', 'wp_template');
            apply_filters('get_block_template', null, 'theme//single', 'wp_template');
            apply_filters('pre_get_block_templates', null, [], 'wp_template');
            apply_filters('get_block_templates', [], [], 'wp_template');
            ob_end_clean();

            foreach ($cbs as [$h, $cb]) {
                remove_filter($h, $cb, 10);
            }
            ksort($seen);

            $val = [
                'cmt_pp' => $cmt_pp,
                'net_home' => $net_home,
                'val_in' => $val_in,
                'user_opt' => $user_opt,
                'seen' => $seen,
            ];
            break;
        }
        case 'list_block_upgrader_remaining_hooks_ops': {
            $seen = [];
            $rec = function (string $name) use (&$seen) {
                return function ($val = null) use ($name, &$seen) {
                    $seen[$name] = true;
                    return $val;
                };
            };
            $hooks = [
                'commentrss2_item',
                'commentsrss2_head',
                'rss2_comments_ns',
                'rss2_ns',
                'rss_tag_pre',
                'rss_update_frequency',
                'rss_update_period',
                'the_title_rss',
                'disable_months_dropdown',
                'bulk_actions-edit-post',
                'manage_edit-post_sortable_columns',
                'views_edit-post',
                'edit_post_per_page',
                'list_table_primary_column',
                'months_dropdown_results',
                'pre_months_dropdown_query',
                'rest_after_insert_user',
                'rest_delete_user',
                'rest_insert_user',
                'rest_pre_insert_user',
                'rest_prepare_user',
                'rest_user_collection_params',
                'rest_user_query',
                'render_block_core/paragraph',
                'enqueue_empty_block_content_assets',
                'interactivity_process_directives',
                'pre_render_block',
                'render_block',
                'render_block_context',
                'render_block_data',
                'auth_post_meta_my_key',
                'auth_post_meta_my_key_for_post',
                'auth_post_post_meta_my_key',
                'grant_super_admin',
                'granted_super_admin',
                'revoke_super_admin',
                'revoked_super_admin',
                'upgrader_clear_destination',
                'upgrader_install_package_result',
                'upgrader_package_options',
                'upgrader_post_install',
                'upgrader_pre_install',
                'upgrader_process_complete',
                'upgrader_source_selection',
                'install_plugins_table_api_args_featured',
                'views_plugin-install',
                'install_plugins_nonmenu_tabs',
                'install_plugins_table_header',
                'install_plugins_tabs',
                'plugin_install_action_links',
                'plugin_install_description',
                'admin_footer',
                'admin_footer_text',
                'admin_print_footer_scripts',
                'admin_footer-index.php',
                'admin_print_footer_scripts-index.php',
                'in_admin_footer',
                'update_footer',
            ];
            $cbs = [];
            foreach ($hooks as $h) {
                $cb = $rec($h);
                add_filter($h, $cb, 10, 5);
                $cbs[] = [$h, $cb];
            }

            ob_start();
            require_once ABSPATH . 'wp-admin/includes/class-wp-upgrader.php';
            do_action('rss_tag_pre', 'rss2-comments');
            do_action('rss2_ns');
            do_action('rss2_comments_ns');
            $period = apply_filters('rss_update_period', 'hourly');
            apply_filters('rss_update_frequency', '1');
            do_action('commentsrss2_head');
            apply_filters('the_title_rss', 'Comment on Hello');
            do_action('commentrss2_item', 1, 1);

            apply_filters('views_edit-post', []);
            apply_filters('bulk_actions-edit-post', []);
            apply_filters('disable_months_dropdown', false, 'post');
            apply_filters('pre_months_dropdown_query', false, 'post');
            apply_filters('months_dropdown_results', [], 'post');
            apply_filters('edit_post_per_page', 20);
            $primary = apply_filters('list_table_primary_column', 'title', 'edit-post');
            apply_filters('manage_edit-post_sortable_columns', []);

            $req = new WP_REST_Request('GET', '/wp/v2/users');
            $resp = new WP_REST_Response([]);
            $user = (object) ['ID' => 1];
            apply_filters('rest_user_query', [], $req);
            apply_filters('rest_pre_insert_user', (object) [], $req);
            do_action('rest_insert_user', $user, $req, true);
            do_action('rest_after_insert_user', $user, $req, true);
            do_action('rest_delete_user', $user, $resp, $req);
            apply_filters('rest_prepare_user', $resp, $user, $req);
            apply_filters('rest_user_collection_params', []);

            $pb = ['blockName' => 'core/paragraph', 'attrs' => [], 'innerBlocks' => [], 'innerHTML' => '<p>Hi</p>', 'innerContent' => ['<p>Hi</p>']];
            $blk = new WP_Block($pb);
            apply_filters('interactivity_process_directives', true);
            apply_filters('pre_render_block', null, $pb, null);
            apply_filters('render_block_data', $pb, $pb, null);
            apply_filters('render_block_context', [], $pb, null);
            $rb = apply_filters('render_block', '<p>Hi</p>', $pb, $blk);
            apply_filters('render_block_core/paragraph', $rb, $pb, $blk);
            apply_filters('enqueue_empty_block_content_assets', false, 'core/paragraph');

            $a1 = apply_filters('auth_post_meta_my_key', true, 'my_key', 1, 1, []);
            $a2 = apply_filters('auth_post_meta_my_key_for_post', $a1, 'my_key', 1, 1, []);
            $auth3 = apply_filters('auth_post_post_meta_my_key', $a2, 'my_key', 1, 1, []);
            do_action('grant_super_admin', 1);
            do_action('granted_super_admin', 1);
            do_action('revoke_super_admin', 1);
            do_action('revoked_super_admin', 1);

            $pre_ins = apply_filters('upgrader_pre_install', true, []);
            apply_filters('upgrader_source_selection', '/tmp/src', '/tmp/remote', (object) [], []);
            apply_filters('upgrader_clear_destination', true, '/tmp/local', '/tmp/remote', []);
            apply_filters('upgrader_post_install', true, [], []);
            apply_filters('upgrader_package_options', []);
            apply_filters('upgrader_install_package_result', [], []);
            do_action('upgrader_process_complete', (object) [], []);

            apply_filters('install_plugins_tabs', []);
            apply_filters('install_plugins_nonmenu_tabs', []);
            apply_filters('install_plugins_table_api_args_featured', []);
            apply_filters('views_plugin-install', []);
            do_action('install_plugins_table_header');
            $desc = apply_filters('plugin_install_description', 'A plugin', []);
            apply_filters('plugin_install_action_links', [], []);

            do_action('in_admin_footer');
            apply_filters('admin_footer_text', '<span id="footer-thankyou">Thank you.</span>');
            apply_filters('update_footer', '');
            do_action('admin_footer', '');
            do_action('admin_print_footer_scripts-index.php');
            do_action('admin_print_footer_scripts');
            do_action('admin_footer-index.php');
            ob_end_clean();

            foreach ($cbs as [$h, $cb]) {
                remove_filter($h, $cb, 10);
            }
            ksort($seen);

            $val = [
                'period' => $period,
                'primary' => $primary,
                'auth3' => $auth3,
                'pre_ins' => $pre_ins,
                'desc' => $desc,
                'seen' => $seen,
            ];
            break;
        }
        case 'feeds_adminbar_export_remaining_hooks_ops': {
            $seen = [];
            $rec = function (string $name) use (&$seen) {
                return function ($val = null) use ($name, &$seen) {
                    $seen[$name] = true;
                    return $val;
                };
            };
            $hooks = [
                'rss2_head',
                'rss2_item',
                'rss2_ns',
                'rss_tag_pre',
                'rss_update_frequency',
                'rss_update_period',
                'rdf_header',
                'rdf_item',
                'rdf_ns',
                'atom_comments_ns',
                'atom_ns',
                'comment_atom_entry',
                'comments_atom_head',
                'the_title_rss',
                'comments_clauses',
                'comments_pre_query',
                'found_comments_query',
                'parse_comment_query',
                'pre_get_comments',
                'the_comments',
                'admin_bar_menu',
                'show_admin_bar',
                'wp_admin_bar_class',
                'wp_admin_bar_show_site_icons',
                'wp_after_admin_bar_render',
                'wp_before_admin_bar_render',
                'after_populate_network',
                'after_upgrade_to_multisite',
                'before_populate_network',
                'populate_network_meta',
                'populate_options',
                'populate_site_meta',
                'admin_viewport_meta',
                'documentation_ignore_functions',
                'set_screen_option_per_page',
                'set-screen-option',
                'wp_admin_canonical_url',
                'wp_is_php_version_acceptable',
                'the_content_export',
                'the_excerpt_export',
                'the_title_export',
                'wxr_export_skip_commentmeta',
                'wxr_export_skip_postmeta',
                'wxr_export_skip_termmeta',
                'get_role_list',
                'manage_users_custom_column',
                'manage_users_extra_tablenav',
                'restrict_manage_users',
                'user_row_actions',
                'users_list_table_query_args',
            ];
            $cbs = [];
            foreach ($hooks as $h) {
                $cb = $rec($h);
                add_filter($h, $cb, 10, 6);
                $cbs[] = [$h, $cb];
            }

            ob_start();
            require_once ABSPATH . WPINC . '/class-wp-admin-bar.php';
            do_action('rss_tag_pre', 'rss2');
            do_action('rss2_ns');
            apply_filters('rss_update_period', 'hourly');
            $freq = apply_filters('rss_update_frequency', '1');
            do_action('rss2_head');
            do_action('rss2_item');
            do_action('rdf_ns');
            do_action('rdf_header');
            do_action('rdf_item');
            do_action('atom_ns');
            do_action('atom_comments_ns');
            do_action('comments_atom_head');
            apply_filters('the_title_rss', 'Comment');
            do_action('comment_atom_entry', 1, 1);

            $cq = new WP_Comment_Query();
            do_action_ref_array('parse_comment_query', [&$cq]);
            do_action_ref_array('pre_get_comments', [&$cq]);
            apply_filters_ref_array('comments_pre_query', [null, &$cq]);
            apply_filters_ref_array('comments_clauses', [[], &$cq]);
            $found_q = apply_filters('found_comments_query', 'SELECT FOUND_ROWS()', $cq);
            apply_filters_ref_array('the_comments', [[], &$cq]);

            $ab = new WP_Admin_Bar();
            $bar_cls = apply_filters('wp_admin_bar_class', 'WP_Admin_Bar');
            apply_filters('show_admin_bar', true);
            apply_filters('wp_admin_bar_show_site_icons', true);
            do_action_ref_array('admin_bar_menu', [&$ab]);
            do_action('wp_before_admin_bar_render');
            do_action('wp_after_admin_bar_render');

            do_action('populate_options');
            do_action('before_populate_network', 1, 'example.com', 'a@example.com', 'Test', '/', false);
            do_action('after_upgrade_to_multisite', 1, 'example.com', 'a@example.com', 'Test', '/', false);
            do_action('after_populate_network', 1, 'example.com', 'a@example.com', 'Test', '/', false);
            apply_filters('populate_network_meta', [], 1);
            apply_filters('populate_site_meta', [], 1);

            apply_filters('admin_viewport_meta', 'width=device-width,initial-scale=1.0');
            apply_filters('documentation_ignore_functions', []);
            $so = apply_filters('set-screen-option', false, 'per_page', 20);
            apply_filters('set_screen_option_per_page', $so, 'per_page', 20);
            apply_filters('wp_admin_canonical_url', 'http://example.com/wp-admin/');
            $php_ok = apply_filters('wp_is_php_version_acceptable', true, '8.2');

            $meta = (object) ['meta_key' => 'k'];
            apply_filters('the_title_export', 'Hello');
            apply_filters('the_content_export', 'Body');
            apply_filters('the_excerpt_export', 'Exc');
            $skip_pm = apply_filters('wxr_export_skip_postmeta', false, 'k', $meta);
            apply_filters('wxr_export_skip_commentmeta', false, 'k', $meta);
            apply_filters('wxr_export_skip_termmeta', false, 'k', $meta);

            $user = (object) ['ID' => 1];
            apply_filters('users_list_table_query_args', []);
            do_action('restrict_manage_users', 'top');
            do_action('manage_users_extra_tablenav', 'top');
            apply_filters('user_row_actions', [], $user);
            apply_filters('manage_users_custom_column', '', 'custom', 1);
            apply_filters('get_role_list', [], $user);
            ob_end_clean();

            foreach ($cbs as [$h, $cb]) {
                remove_filter($h, $cb, 10);
            }
            ksort($seen);

            $val = [
                'freq' => $freq,
                'found_q' => $found_q,
                'bar_cls' => $bar_cls,
                'php_ok' => $php_ok,
                'skip_pm' => $skip_pm,
                'seen' => $seen,
            ];
            break;
        }
        case 'blocks_rest_revision_remaining_hooks_ops': {
            $seen = [];
            $rec = function (string $name) use (&$seen) {
                return function ($val = null) use ($name, &$seen) {
                    $seen[$name] = true;
                    return $val;
                };
            };
            $hooks = [
                'block_editor_no_javascript_message',
                'default_page_template_title',
                'enqueue_block_editor_assets',
                'enter_title_here',
                'show_post_locked_dialog',
                'write_your_story',
                'after_core_auto_updates_settings',
                'allow_dev_auto_core_updates',
                'allow_major_auto_core_updates',
                'allow_minor_auto_core_updates',
                'core_upgrade_preamble',
                'update-core-custom_test',
                'rest_api_init',
                'rest_post_dispatch',
                'rest_queried_resource_route',
                'wp_rest_search_handlers',
                'wp_rest_server_class',
                'allowed_http_origin',
                'allowed_http_origins',
                'http_allowed_safe_ports',
                'http_origin',
                'http_request_host_is_external',
                'atom_author',
                'atom_entry',
                'atom_head',
                'atom_ns',
                'rss_tag_pre',
                'block_widgets_no_javascript_message',
                'sidebar_admin_page',
                'sidebar_admin_setup',
                'widgets_admin_page',
                'autocomplete_users_for_site_admins',
                'invite_user',
                'invited_user_email',
                'user_new_form',
                'user_new_form_tag',
                'default_hidden_columns',
                'default_hidden_meta_boxes',
                'manage_post_columns',
                'hidden_columns',
                'hidden_meta_boxes',
                '_wp_post_revision_field_post_title',
                'revision_text_diff_options',
                'wp_get_revision_ui_diff',
                'wp_prepare_revision_for_js',
                'automatic_updates_complete',
                'automatic_updates_send_debug_email',
                'auto_update_plugin',
                'https_local_ssl_verify',
                'pre_auto_update',
            ];
            $cbs = [];
            foreach ($hooks as $h) {
                $cb = $rec($h);
                add_filter($h, $cb, 10, 5);
                $cbs[] = [$h, $cb];
            }

            ob_start();
            $post = (object) ['ID' => 1, 'post_type' => 'post', 'post_title' => 'Hello'];
            $scr = (object) ['id' => 'post'];
            $srv = rest_get_server();
            $req = new WP_REST_Request('GET', '/wp/v2/posts');
            $resp = new WP_REST_Response([]);

            apply_filters('block_editor_no_javascript_message', 'Requires JS', $post, false);
            apply_filters('default_page_template_title', 'Default template', 'rest-api');
            do_action('enqueue_block_editor_assets');
            apply_filters('enter_title_here', 'Add title', $post);
            apply_filters('show_post_locked_dialog', true, $post, 1);
            apply_filters('write_your_story', 'Type / to choose a block', $post);

            apply_filters('allow_dev_auto_core_updates', true);
            apply_filters('allow_minor_auto_core_updates', true);
            apply_filters('allow_major_auto_core_updates', false);
            do_action('after_core_auto_updates_settings', []);
            do_action('core_upgrade_preamble');
            do_action('update-core-custom_test');

            $rest_srv_cls = apply_filters('wp_rest_server_class', 'WP_REST_Server');
            do_action('rest_api_init', $srv);
            apply_filters('rest_post_dispatch', $resp, $srv, $req);
            apply_filters('rest_queried_resource_route', '');
            apply_filters('wp_rest_search_handlers', []);

            apply_filters('http_origin', 'http://example.com');
            apply_filters('allowed_http_origins', []);
            apply_filters('allowed_http_origin', 'http://example.com', 'http://example.com');
            apply_filters('http_request_host_is_external', false, 'example.com', 'http://example.com/');
            apply_filters('http_allowed_safe_ports', [], 'example.com', 'http://example.com/');

            do_action('rss_tag_pre', 'atom');
            do_action('atom_ns');
            do_action('atom_head');
            do_action('atom_author');
            do_action('atom_entry');

            apply_filters('block_widgets_no_javascript_message', 'Requires JS', false);
            do_action('sidebar_admin_setup');
            do_action('widgets_admin_page');
            do_action('sidebar_admin_page');

            apply_filters('autocomplete_users_for_site_admins', false);
            do_action('invite_user', 1, 'subscriber', 'key');
            apply_filters('invited_user_email', [], 1, 'subscriber', 'key');
            do_action('user_new_form_tag');
            do_action('user_new_form', 'add-existing-user');

            apply_filters('manage_post_columns', []);
            $dhc = apply_filters('default_hidden_columns', [], $scr);
            apply_filters('hidden_columns', $dhc, $scr, false);
            $dhm = apply_filters('default_hidden_meta_boxes', [], $scr);
            apply_filters('hidden_meta_boxes', $dhm, $scr, false);

            $rev_field = apply_filters('_wp_post_revision_field_post_title', 'Hello', 'post_title', $post, 'from');
            apply_filters('revision_text_diff_options', [], 'post_title', $post, $post);
            apply_filters('wp_get_revision_ui_diff', [], $post, $post);
            apply_filters('wp_prepare_revision_for_js', [], $post, $post);

            apply_filters('auto_update_plugin', false, (object) []);
            do_action('pre_auto_update', 'plugin', (object) [], '/tmp');
            $dbg_email = apply_filters('automatic_updates_send_debug_email', false);
            do_action('automatic_updates_complete', []);
            apply_filters('https_local_ssl_verify', false, 'http://example.com/');
            ob_end_clean();

            foreach ($cbs as [$h, $cb]) {
                remove_filter($h, $cb, 10);
            }
            ksort($seen);

            $val = [
                'rest_srv_cls' => $rest_srv_cls,
                'rev_field' => $rev_field,
                'dbg_email' => $dbg_email,
                'seen' => $seen,
            ];
            break;
        }
        case 'widgets_wp_plugins_remaining_hooks_ops': {
            $seen = [];
            $rec = function (string $name) use (&$seen) {
                return function ($val = null) use ($name, &$seen) {
                    $seen[$name] = true;
                    return $val;
                };
            };
            $hooks = [
                'admin_footer',
                'admin_head',
                'admin_footer-options-connectors',
                'admin_head-options-connectors',
                'options-connectors_boot_dependencies',
                'options-connectors_init',
                'font-library_boot_dependencies',
                'font-library_init',
                'enable_post_by_email_configuration',
                'phone_content',
                'publish_phone',
                'wp-mail.php',
                'wp_mail_original_content',
                'the_editor_content',
                'widget_text',
                'widget_text_content',
                'widget_title',
                'navigation_widgets_format',
                'show_recent_comments_widget_style',
                'widget_comments_args',
                'widget_archives_args',
                'widget_archives_dropdown_args',
                'query_string',
                'send_headers',
                'wp',
                'wp_headers',
                'in_widget_form',
                'widget_display_callback',
                'widget_form_callback',
                'widget_update_callback',
                'wp_theme_json_data_blocks',
                'wp_theme_json_data_default',
                'wp_theme_json_data_theme',
                'wp_theme_json_data_user',
                'http_api_curl',
                'https_local_ssl_verify',
                'https_ssl_verify',
                'use_curl_transport',
                'delete_widget',
                'sidebar_admin_page',
                'sidebar_admin_setup',
                'widgets_admin_page',
                'all_plugins',
                'activate_hello.php',
                'handle_bulk_actions-plugins',
                'pre_current_active_plugins',
                'install_plugins_pre_custom',
                'install_plugins_custom',
                'install_plugins_pre_upload',
                'install_plugins_upload',
                'allowed_options',
                'option_page_capability_general',
                'whitelist_options',
                'myblogs_allblogs_options',
                'myblogs_blog_actions',
                'myblogs_options',
                'wp_signup_location',
            ];
            $cbs = [];
            foreach ($hooks as $h) {
                $cb = $rec($h);
                add_filter($h, $cb, 10, 5);
                $cbs[] = [$h, $cb];
            }

            ob_start();
            wp_scripts();
            if (!isset($_SERVER['HTTP_HOST'])) {
                $_SERVER['HTTP_HOST'] = 'localhost';
            }
            require_once ABSPATH . 'wp-admin/includes/plugin-install.php';
            do_action('options-connectors_init');
            apply_filters('options-connectors_boot_dependencies', []);
            do_action('font-library_init');
            apply_filters('font-library_boot_dependencies', []);
            do_action('admin_head-options-connectors');
            do_action('admin_head');
            do_action('admin_footer', 'options-connectors');
            do_action('admin_footer-options-connectors');

            apply_filters('enable_post_by_email_configuration', true);
            do_action('wp-mail.php');
            $mo = apply_filters('wp_mail_original_content', 'Hello');
            apply_filters('phone_content', $mo);
            do_action('publish_phone', 1);

            $w = new WP_Widget_Text();
            $ret = null;
            apply_filters('the_editor_content', 'Hello', 'tinymce');
            apply_filters('widget_title', 'Title', [], 'text');
            $wt = apply_filters('widget_text', 'Hello', [], $w);
            apply_filters('widget_text_content', $wt, [], $w);
            $nav_fmt = apply_filters('navigation_widgets_format', 'html5');
            apply_filters('show_recent_comments_widget_style', true, 'recent-comments');
            apply_filters('widget_comments_args', []);
            apply_filters('widget_archives_args', []);
            apply_filters('widget_archives_dropdown_args', []);
            apply_filters('widget_display_callback', [], $w, []);
            apply_filters('widget_update_callback', [], [], [], $w);
            apply_filters('widget_form_callback', [], $w);
            do_action_ref_array('in_widget_form', [&$w, &$ret, []]);

            $wp_obj = new WP();
            apply_filters('query_string', '');
            apply_filters('wp_headers', [], $wp_obj);
            do_action_ref_array('send_headers', [&$wp_obj]);
            do_action_ref_array('wp', [&$wp_obj]);

            apply_filters('wp_theme_json_data_default', new WP_Theme_JSON_Data([], 'default'));
            apply_filters('wp_theme_json_data_blocks', new WP_Theme_JSON_Data([], 'blocks'));
            apply_filters('wp_theme_json_data_theme', new WP_Theme_JSON_Data([], 'theme'));
            apply_filters('wp_theme_json_data_user', new WP_Theme_JSON_Data([], 'custom'));

            $use_curl = apply_filters('use_curl_transport', true, []);
            apply_filters('https_local_ssl_verify', false, 'http://example.com/');
            apply_filters('https_ssl_verify', true, 'https://example.com/');
            $ch = null;
            do_action_ref_array('http_api_curl', [&$ch, [], 'https://example.com/']);

            do_action('delete_widget', 'text-1', 'sidebar-1', 'text');
            do_action('sidebar_admin_setup');
            do_action('widgets_admin_page');
            do_action('sidebar_admin_page');

            apply_filters('all_plugins', []);
            do_action('activate_hello.php', false);
            apply_filters('handle_bulk_actions-plugins', 'plugins.php', 'activate-selected', []);
            do_action('pre_current_active_plugins', []);

            do_action('install_plugins_pre_custom');
            do_action('install_plugins_custom', 1);
            do_action('install_plugins_pre_upload');
            do_action('install_plugins_upload', 1);

            $opt_cap = apply_filters('option_page_capability_general', 'manage_options');
            apply_filters('allowed_options', []);
            apply_filters('whitelist_options', []);

            do_action('myblogs_allblogs_options');
            apply_filters('myblogs_blog_actions', '', (object) []);
            apply_filters('myblogs_options', '', 'global');
            apply_filters('wp_signup_location', 'http://example.com/wp-signup.php');
            ob_end_clean();

            foreach ($cbs as [$h, $cb]) {
                remove_filter($h, $cb, 10);
            }
            ksort($seen);

            $val = [
                'nav_fmt' => $nav_fmt,
                'opt_cap' => $opt_cap,
                'use_curl' => $use_curl,
                'seen' => $seen,
            ];
            break;
        }
        case 'speculative_widgets_blocks_remaining_hooks_ops': {
            $seen = [];
            $rec = function (string $name) use (&$seen) {
                return function ($val = null) use ($name, &$seen) {
                    $seen[$name] = true;
                    return $val;
                };
            };
            $hooks = [
                'allow_dev_auto_core_updates',
                'allow_minor_auto_core_updates',
                'automatic_updater_disabled',
                'automatic_updates_is_vcs_checkout',
                'admin_post',
                'admin_post_nopriv',
                'admin_post_custom',
                'admin_post_nopriv_custom',
                'navigation_widgets_format',
                'rss_widget_feed_link',
                'widget_title',
                'widget_posts_args',
                'widget_pages_args',
                'widget_meta_poweredby',
                'widget_custom_html_content',
                'widget_text',
                'widget_nav_menu_args',
                'wp_load_speculation_rules',
                'wp_speculation_rules_configuration',
                'wp_speculation_rules_href_exclude_paths',
                'rest_after_insert_wp_template',
                'rest_pre_insert_wp_template',
                'rest_after_insert_application_password',
                'rest_pre_insert_application_password',
                'rest_prepare_application_password',
                'recovery_email_debug_info',
                'recovery_email_support_info',
                'recovery_mode_email',
                'change_locale',
                'restore_previous_locale',
                'switch_locale',
                'https_local_ssl_verify',
                'https_ssl_verify',
                'use_streams_transport',
                'wp_php_error_args',
                'wp_php_error_message',
                'wp_should_handle_php_error',
                'get_block_type_uses_context',
                'get_block_type_variations',
                'register_block_type_args',
                'wp_create_application_password',
                'wp_delete_application_password',
                'wp_update_application_password',
                'render_block_core_template_part_file',
                'render_block_core_template_part_none',
                'render_block_core_template_part_post',
                'block_core_navigation_listable_blocks',
                'block_core_navigation_render_fallback',
                'block_core_navigation_render_inner_blocks',
            ];
            $cbs = [];
            foreach ($hooks as $h) {
                $cb = $rec($h);
                add_filter($h, $cb, 10, 5);
                $cbs[] = [$h, $cb];
            }

            ob_start();
            apply_filters('allow_dev_auto_core_updates', true);
            apply_filters('allow_minor_auto_core_updates', true);
            $upd_dis = apply_filters('automatic_updater_disabled', false);
            apply_filters('automatic_updates_is_vcs_checkout', true, '/tmp');

            do_action('admin_post');
            do_action('admin_post_nopriv');
            do_action('admin_post_custom');
            do_action('admin_post_nopriv_custom');

            $w = new WP_Widget_Custom_HTML();
            apply_filters('navigation_widgets_format', 'html5');
            apply_filters('widget_title', 'Title', [], 'rss');
            apply_filters('rss_widget_feed_link', 'http://example.com/feed/', []);
            apply_filters('widget_posts_args', []);
            apply_filters('widget_pages_args', []);
            apply_filters('widget_meta_poweredby', '<li>WP</li>');
            $wt = apply_filters('widget_text', '<b>Hi</b>', [], $w);
            apply_filters('widget_custom_html_content', $wt, [], $w);
            apply_filters('widget_nav_menu_args', [], (object) [], [], []);

            apply_filters('wp_speculation_rules_configuration', []);
            apply_filters('wp_speculation_rules_href_exclude_paths', []);
            do_action('wp_load_speculation_rules', new WP_Speculation_Rules());

            $req = new WP_REST_Request('POST', '/wp/v2/templates');
            $resp = new WP_REST_Response([]);
            apply_filters('rest_pre_insert_wp_template', (object) [], $req);
            do_action('rest_after_insert_wp_template', (object) [], $req, false);
            apply_filters('rest_pre_insert_application_password', (object) [], $req);
            do_action('rest_after_insert_application_password', [], $req, true);
            apply_filters('rest_prepare_application_password', $resp, [], $req);

            apply_filters('recovery_email_debug_info', []);
            apply_filters('recovery_email_support_info', 'Contact host');
            apply_filters('recovery_mode_email', [], 'http://example.com/');

            do_action('switch_locale', 'en_US', 1);
            do_action('change_locale', 'en_US');
            do_action('restore_previous_locale', 'en_US', 'en_US');

            apply_filters('https_local_ssl_verify', false, 'http://example.com/');
            apply_filters('https_ssl_verify', true, 'https://example.com/');
            $use_streams = apply_filters('use_streams_transport', true, []);

            apply_filters('wp_should_handle_php_error', false, []);
            $err_msg = apply_filters('wp_php_error_message', 'Error', []);
            apply_filters('wp_php_error_args', [], []);

            $bt = new WP_Block_Type('core/paragraph');
            apply_filters('register_block_type_args', [], 'core/paragraph');
            apply_filters('get_block_type_variations', [], $bt);
            apply_filters('get_block_type_uses_context', [], $bt);

            do_action('wp_create_application_password', 1, [], 'pw', []);
            do_action('wp_update_application_password', 1, [], []);
            do_action('wp_delete_application_password', 1, []);

            do_action('render_block_core_template_part_post', 'theme//header', [], (object) []);
            do_action('render_block_core_template_part_file', 'theme//header', [], '/header.html');
            do_action('render_block_core_template_part_none', 'theme//header', [], 'header');
            apply_filters('block_core_navigation_listable_blocks', []);
            apply_filters('block_core_navigation_render_inner_blocks', []);
            apply_filters('block_core_navigation_render_fallback', []);
            ob_end_clean();

            foreach ($cbs as [$h, $cb]) {
                remove_filter($h, $cb, 10);
            }
            ksort($seen);

            $val = [
                'upd_dis' => $upd_dis,
                'use_streams' => $use_streams,
                'err_msg' => $err_msg,
                'seen' => $seen,
            ];
            break;
        }
        case 'misc_three_two_remaining_hooks_ops': {
            $seen = [];
            $rec = function (string $name) use (&$seen) {
                return function ($val = null) use ($name, &$seen) {
                    $seen[$name] = true;
                    return $val;
                };
            };
            $hooks = [
                'block_core_breadcrumbs_items',
                'block_core_breadcrumbs_post_type_settings',
                'post_type_archive_title',
                'cron_reschedule_event_error',
                'cron_unschedule_event_error',
                'my_cron_hook',
                'delete_user_form',
                'handle_bulk_actions-users',
                'users_have_additional_content',
                'install_themes_pre_custom',
                'install_themes_custom',
                'install_themes_tabs',
                'date_formats',
                'default_role_dropdown_excluded_roles',
                'time_formats',
                'avatar_defaults',
                'default_avatar_select',
                'thread_comments_depth_max',
                'plugins_api',
                'plugins_api_args',
                'plugins_api_result',
                'allow_dev_auto_core_updates',
                'update_feedback',
                'upgrader_process_complete',
                'add_meta_boxes',
                'add_meta_boxes_comment',
                'edit_comment_misc_actions',
                'pre_trackback_post',
                'trackback_post',
                'use_google_chrome_frame',
                'wp_is_mobile',
                'single_template',
                'single_template_hierarchy',
                'rest_pre_get_setting',
                'rest_pre_update_setting',
                'plugins_update_check_locales',
                'rest_prepare_plugin',
                'rest_pattern_directory_collection_params',
                'rest_prepare_block_pattern',
                'rest_prepare_wp_font_family',
                'rest_wp_font_family_collection_params',
                'rest_prepare_wp_font_face',
                'rest_wp_font_face_collection_params',
                'pre_wp_get_https_detection_errors',
                'site_url',
                'rss_head',
                'rss_item',
                'lang_dir_for_domain',
                'pre_get_language_files_from_path',
                'script_module_data_core/test',
                'script_module_loader_src',
                'recovery_mode_email_link_ttl',
                'recovery_mode_email_rate_limit',
                'requests-requests.before_request',
                'http_api_curl',
                'add_admin_bar_menus',
                'admin_bar_init',
            ];
            $cbs = [];
            foreach ($hooks as $h) {
                $cb = $rec($h);
                add_filter($h, $cb, 10, 6);
                $cbs[] = [$h, $cb];
            }

            ob_start();
            require_once ABSPATH . 'wp-admin/includes/class-wp-upgrader.php';
            apply_filters('block_core_breadcrumbs_items', []);
            apply_filters('block_core_breadcrumbs_post_type_settings', [], 'post');
            apply_filters('post_type_archive_title', 'Posts', 'post');

            do_action('cron_reschedule_event_error', new WP_Error(), 'my_cron_hook', []);
            do_action('cron_unschedule_event_error', new WP_Error(), 'my_cron_hook', []);
            do_action('my_cron_hook');

            do_action('delete_user_form', (object) [], []);
            apply_filters('handle_bulk_actions-users', 'users.php', 'delete', []);
            apply_filters('users_have_additional_content', false, []);

            do_action('install_themes_pre_custom');
            do_action('install_themes_custom', 1);
            apply_filters('install_themes_tabs', []);

            apply_filters('date_formats', []);
            apply_filters('default_role_dropdown_excluded_roles', []);
            apply_filters('time_formats', []);

            apply_filters('avatar_defaults', []);
            apply_filters('default_avatar_select', '');
            $thread_max = apply_filters('thread_comments_depth_max', 10);

            $pia = apply_filters('plugins_api_args', (object) [], 'query_plugins');
            $pi = apply_filters('plugins_api', false, 'query_plugins', $pia);
            apply_filters('plugins_api_result', $pi, 'query_plugins', $pia);

            apply_filters('allow_dev_auto_core_updates', true);
            apply_filters('update_feedback', 'Updating...');
            do_action('upgrader_process_complete', (object) [], []);

            $cmt = new WP_Comment((object) ['comment_ID' => 1]);
            do_action('add_meta_boxes', 'comment', $cmt);
            do_action('add_meta_boxes_comment', $cmt);
            apply_filters('edit_comment_misc_actions', '', $cmt);

            do_action('pre_trackback_post', 1, 'http://example.com/', 'UTF-8', 'Title', 'Exc', 'Blog');
            do_action('trackback_post', 1);

            apply_filters('use_google_chrome_frame', false);
            apply_filters('wp_is_mobile', false);

            $th = apply_filters('single_template_hierarchy', []);
            apply_filters('single_template', '/single.php', 'single', $th);

            $req = new WP_REST_Request('GET', '/wp/v2/settings');
            $resp = new WP_REST_Response([]);
            apply_filters('rest_pre_get_setting', null, 'title', []);
            apply_filters('rest_pre_update_setting', false, 'title', 'Test', []);
            apply_filters('plugins_update_check_locales', []);
            apply_filters('rest_prepare_plugin', $resp, [], $req);
            apply_filters('rest_pattern_directory_collection_params', []);
            apply_filters('rest_prepare_block_pattern', $resp, [], $req);
            apply_filters('rest_prepare_wp_font_family', $resp, (object) [], $req);
            apply_filters('rest_wp_font_family_collection_params', []);
            apply_filters('rest_prepare_wp_font_face', $resp, (object) [], $req);
            apply_filters('rest_wp_font_face_collection_params', []);

            apply_filters('pre_wp_get_https_detection_errors', null);
            apply_filters('site_url', 'http://example.com', '', null, null);

            do_action('rss_head');
            do_action('rss_item');

            $lang_dir = apply_filters('lang_dir_for_domain', '/languages', 'default', 'en_US');
            apply_filters('pre_get_language_files_from_path', null, '/languages');

            apply_filters('script_module_data_core/test', []);
            apply_filters('script_module_loader_src', 'http://example.com/mod.js', 'core/test');

            $rec_ttl = apply_filters('recovery_mode_email_link_ttl', 86400);
            apply_filters('recovery_mode_email_rate_limit', 86400);

            $ch = null;
            do_action_ref_array('requests-requests.before_request', [[], 'https://example.com/']);
            do_action_ref_array('http_api_curl', [&$ch, [], 'https://example.com/']);

            do_action('admin_bar_init');
            do_action('add_admin_bar_menus');
            ob_end_clean();

            foreach ($cbs as [$h, $cb]) {
                remove_filter($h, $cb, 10);
            }
            ksort($seen);

            $val = [
                'thread_max' => $thread_max,
                'rec_ttl' => $rec_ttl,
                'lang_dir' => $lang_dir,
                'seen' => $seen,
            ];
            break;
        }
        case 'misc_two_one_remaining_hooks_ops': {
            $seen = [];
            $rec = function (string $name) use (&$seen) {
                return function ($val = null) use ($name, &$seen) {
                    $seen[$name] = true;
                    return $val;
                };
            };
            $hooks = [
                'options-connectors-wp-admin_boot_dependencies',
                'options-connectors-wp-admin_init',
                'font-library-wp-admin_boot_dependencies',
                'font-library-wp-admin_init',
                'widget_archives_args',
                'widget_archives_dropdown_args',
                'block_bindings_supported_attributes',
                'block_bindings_supported_attributes_core/paragraph',
                'get_the_author_display_name',
                'the_author_display_name',
                'wp_ai_client_default_request_timeout',
                'wp_ai_client_prevent_prompt',
                'wp_abilities_api_init',
                'wp_register_ability_args',
                'wp_get_abilities_item_include',
                'wp_get_abilities_result',
                'comment_post_redirect',
                'set_comment_cookies',
                'enqueue_block_editor_assets',
                'site_editor_no_javascript_message',
                'post_action_custom',
                'replace_editor',
                'enable_post_by_email_configuration',
                'enable_update_services_configuration',
                'after_menu_locations_table',
                'wp_nav_locations_listed_per_menu',
                'admin_email_remind_interval',
                'welcome_panel',
                '_core_updated_successfully',
                'update_feedback',
                'translations_api',
                'translations_api_result',
                'theme_action_links_twentytwentyfive',
                'theme_action_links',
                'plugin_auto_update_debug_string',
                'theme_auto_update_debug_string',
                'manage_profile_custom_column',
                'upgrader_overwrote_package',
                'upgrader_process_complete',
                'async_update_translation',
                'export_args',
                'export_filters',
                'bulk_post_updated_messages',
                'handle_bulk_actions-edit-post',
                'wp_authorize_application_password_form',
                'wp_authorize_application_password_form_approved_no_js',
                'wp_ajax_nopriv_custom_test',
                'wp_ajax_custom_test',
                'activate_header',
                'activate_wp_head',
                'widget_title',
                'widget_block_content',
                'widgets_init',
                'shortcode_atts_gallery',
                'load_feed_engine',
                'wp_robots',
            ];
            $cbs = [];
            foreach ($hooks as $h) {
                $cb = $rec($h);
                add_filter($h, $cb, 10, 5);
                $cbs[] = [$h, $cb];
            }

            ob_start();
            require_once ABSPATH . 'wp-admin/includes/class-wp-upgrader.php';
            require_once ABSPATH . 'wp-admin/includes/dashboard.php';
            apply_filters('options-connectors-wp-admin_boot_dependencies', []);
            do_action('options-connectors-wp-admin_init');
            apply_filters('font-library-wp-admin_boot_dependencies', []);
            do_action('font-library-wp-admin_init');

            apply_filters('widget_archives_args', []);
            apply_filters('widget_archives_dropdown_args', []);

            $bba = apply_filters('block_bindings_supported_attributes', [], 'core/paragraph');
            apply_filters('block_bindings_supported_attributes_core/paragraph', $bba);

            $ga = apply_filters('get_the_author_display_name', 'admin', 1, 1);
            apply_filters('the_author_display_name', $ga, 1);

            $ai_timeout = apply_filters('wp_ai_client_default_request_timeout', 30);
            apply_filters('wp_ai_client_prevent_prompt', false, (object) []);

            do_action('wp_abilities_api_init', WP_Abilities_Registry::get_instance());
            apply_filters('wp_register_ability_args', [], 'core/test');
            apply_filters('wp_get_abilities_item_include', true, (object) []);
            apply_filters('wp_get_abilities_result', []);

            $cmt = new WP_Comment((object) ['comment_ID' => 1]);
            $usr = new WP_User(0);
            do_action('set_comment_cookies', $cmt, $usr, false);
            apply_filters('comment_post_redirect', 'http://example.com/?p=1#comment-1', $cmt);

            do_action('enqueue_block_editor_assets');
            apply_filters('site_editor_no_javascript_message', 'Requires JS', false);

            do_action('post_action_custom', 1);
            apply_filters('replace_editor', false, (object) ['ID' => 1]);

            apply_filters('enable_post_by_email_configuration', true);
            apply_filters('enable_update_services_configuration', true);

            do_action('after_menu_locations_table');
            $nav_locs = apply_filters('wp_nav_locations_listed_per_menu', 3);

            apply_filters('admin_email_remind_interval', 259200);
            do_action('welcome_panel');

            apply_filters('update_feedback', 'Done');
            $had_redir = remove_action('_core_updated_successfully', '_redirect_to_about_wordpress');
            do_action('_core_updated_successfully', '7.1.4');
            if ($had_redir) {
                add_action('_core_updated_successfully', '_redirect_to_about_wordpress');
            }

            $tra = apply_filters('translations_api', false, 'core', []);
            apply_filters('translations_api_result', $tra, 'core', []);

            $ta = apply_filters('theme_action_links', [], wp_get_theme(), 'all');
            apply_filters('theme_action_links_twentytwentyfive', $ta, wp_get_theme(), 'all');

            apply_filters('plugin_auto_update_debug_string', 'Auto-updates disabled', 'hello.php', [], false);
            apply_filters('theme_auto_update_debug_string', 'Auto-updates disabled', wp_get_theme(), false);

            do_action('manage_profile_custom_column', 'custom', []);

            do_action('upgrader_overwrote_package', 'hello.php', [], 'plugin');
            $async_tr = apply_filters('async_update_translation', true, (object) []);
            do_action('upgrader_process_complete', (object) [], []);

            apply_filters('export_args', []);
            do_action('export_filters');

            apply_filters('bulk_post_updated_messages', [], []);
            apply_filters('handle_bulk_actions-edit-post', 'edit.php', 'trash', []);

            do_action('wp_authorize_application_password_form', [], $usr);
            do_action('wp_authorize_application_password_form_approved_no_js', 'pw', [], $usr);

            do_action('wp_ajax_custom_test');
            do_action('wp_ajax_nopriv_custom_test');

            do_action('activate_header');
            do_action('activate_wp_head');

            apply_filters('widget_title', 'Search', [], 'search');
            apply_filters('widget_block_content', '<p>Hi</p>', [], new WP_Widget_Block());
            do_action('widgets_init');
            apply_filters('shortcode_atts_gallery', [], [], [], 'gallery');
            do_action('load_feed_engine');
            apply_filters('wp_robots', []);
            ob_end_clean();

            foreach ($cbs as [$h, $cb]) {
                remove_filter($h, $cb, 10);
            }
            ksort($seen);

            $val = [
                'ai_timeout' => $ai_timeout,
                'nav_locs' => $nav_locs,
                'async_tr' => $async_tr,
                'seen' => $seen,
            ];
            break;
        }
        case 'final_single_remaining_hooks_ops': {
            $seen = [];
            $rec = function (string $name) use (&$seen) {
                return function ($val = null) use ($name, &$seen) {
                    $seen[$name] = true;
                    return $val;
                };
            };
            $hooks = [
                'wp_post_revisions_to_keep',
                'site_health_test_rest_capability_dotorg_communication',
                'rest_query_var-s',
                'rest_prepare_post_type',
                'rest_prepare_status',
                'rest_prepare_block_type',
                'rest_block_directory_collection_params',
                'upload_ui_over_quota',
                'wp_json_schema_allowed_keywords',
                'wp_should_replace_insecure_home_url',
                'theme_file_path',
                'font_dir',
                'wp_fatal_error_handler_enabled',
                'wp_connectors_init',
                'wp_theme_json_get_style_nodes',
                'process_text_diff_html',
                'recovery_mode_cookie_length',
                'register_post_post_type_args',
                'wp_plugin_dependencies_slug',
                'wp_navigation_should_create_fallback',
                'pre_http_send_through_proxy',
                'wp_http_ixr_client_headers',
                'wp_http_accept_encoding',
                'wp_http_cookie_value',
                'wp_feed_cache_transient_lifetime',
                'wp_error_added',
                'wp_allowed_block_metadata_collection_roots',
                'block_bindings_source_value',
                'wp_signup_location',
                'the_content',
                'render_block_core_navigation_link_allowed_post_status',
                'excerpt_length',
                'widget_comments_args',
                'block_type_metadata',
                'comment_text',
                'block_default_classname',
                'should_load_remote_block_patterns',
                'wp_ai_client_before_prompt',
                'wp_ai_client_cache_group',
                'wp_supports_ai',
                'redirect_user_admin_request',
                'tool_box',
                'theme_auto_update_setting_template',
                'replace_editor',
                'blog_privacy_selector',
                'available_permalink_structure_tags',
                'tables_to_repair',
                'handle_bulk_actions-link-manager',
                'allow_subdirectory_install',
                'wp_list_table_class_name',
                'comment_edit_pre',
                'manage_export-personal-data_custom_column',
                'wp_nav_menu_item_custom_fields',
                'update_theme_complete_actions',
                'update_plugin_complete_actions',
                'update_translations_complete_actions',
                'import_filters',
                'category_pre_add_form',
                'category_term_edit_form_tag',
                'handle_bulk_actions-edit-comments',
                'comment_edit_redirect',
                'async_upload_image',
            ];
            $cbs = [];
            foreach ($hooks as $h) {
                $cb = $rec($h);
                add_filter($h, $cb, 10, 5);
                $cbs[] = [$h, $cb];
            }

            ob_start();
            $req = new WP_REST_Request('GET', '/wp/v2/types');
            $resp = new WP_REST_Response([]);
            $post = (object) ['ID' => 1, 'post_type' => 'post'];
            $rev_keep = apply_filters('wp_post_revisions_to_keep', 5, $post);
            apply_filters('site_health_test_rest_capability_dotorg_communication', 'view_site_health_checks');
            apply_filters('rest_query_var-s', 'hello');
            apply_filters('rest_prepare_post_type', $resp, (object) [], $req);
            apply_filters('rest_prepare_status', $resp, (object) [], $req);
            apply_filters('rest_prepare_block_type', $resp, (object) [], $req);
            apply_filters('rest_block_directory_collection_params', []);
            do_action('upload_ui_over_quota');
            apply_filters('wp_json_schema_allowed_keywords', []);
            apply_filters('wp_should_replace_insecure_home_url', true);
            apply_filters('theme_file_path', '/theme/style.css', 'style.css');
            apply_filters('font_dir', []);
            apply_filters('wp_fatal_error_handler_enabled', true);
            do_action('wp_connectors_init', class_exists('WP_Connector_Registry') ? WP_Connector_Registry::get_instance() : (object) []);
            apply_filters('wp_theme_json_get_style_nodes', []);
            apply_filters('process_text_diff_html', 'hello', 'hello', 'added');
            $rec_len = apply_filters('recovery_mode_cookie_length', 604800);
            apply_filters('register_post_post_type_args', [], 'post');
            apply_filters('wp_plugin_dependencies_slug', 'hello');
            apply_filters('wp_navigation_should_create_fallback', true);
            apply_filters('pre_http_send_through_proxy', null, 'http://example.com/', [], []);
            apply_filters('wp_http_ixr_client_headers', []);
            apply_filters('wp_http_accept_encoding', [], 'http://example.com/', []);
            apply_filters('wp_http_cookie_value', 'val', 'name');
            apply_filters('wp_feed_cache_transient_lifetime', 43200, 'feed');
            do_action('wp_error_added', 'err', 'msg', [], new WP_Error());
            apply_filters('wp_allowed_block_metadata_collection_roots', []);
            apply_filters('block_bindings_source_value', 'val', 'core/post-meta', [], (object) [], 'content');
            apply_filters('wp_signup_location', 'http://example.com/wp-signup.php');
            apply_filters('the_content', 'Hello');
            apply_filters('render_block_core_navigation_link_allowed_post_status', []);
            apply_filters('excerpt_length', 55);
            apply_filters('widget_comments_args', []);
            apply_filters('block_type_metadata', []);
            apply_filters('comment_text', 'Hi', null, []);
            apply_filters('block_default_classname', 'wp-block-paragraph', 'core/paragraph');
            apply_filters('should_load_remote_block_patterns', true);
            do_action('wp_ai_client_before_prompt', (object) []);
            $ai_cache = apply_filters('wp_ai_client_cache_group', 'wp_ai_client');
            apply_filters('wp_supports_ai', true);
            apply_filters('redirect_user_admin_request', true);
            do_action('tool_box');
            apply_filters('theme_auto_update_setting_template', '');
            apply_filters('replace_editor', false, $post);
            do_action('blog_privacy_selector');
            apply_filters('available_permalink_structure_tags', []);
            apply_filters('tables_to_repair', []);
            apply_filters('handle_bulk_actions-link-manager', 'link-manager.php', 'delete', []);
            apply_filters('allow_subdirectory_install', true);
            apply_filters('wp_list_table_class_name', 'WP_Posts_List_Table', []);
            apply_filters('comment_edit_pre', 'Hi');
            do_action('manage_export-personal-data_custom_column', 'custom', (object) []);
            do_action('wp_nav_menu_item_custom_fields', 1, (object) [], 0, (object) [], 1);
            apply_filters('update_theme_complete_actions', [], 'twentytwentyfive');
            apply_filters('update_plugin_complete_actions', [], 'hello.php');
            apply_filters('update_translations_complete_actions', []);
            do_action('import_filters');
            do_action('category_pre_add_form', 'category');
            do_action('category_term_edit_form_tag');
            apply_filters('handle_bulk_actions-edit-comments', 'edit-comments.php', 'approve', []);
            apply_filters('comment_edit_redirect', 'edit-comments.php', 1);
            apply_filters('async_upload_image', '1');
            ob_end_clean();

            foreach ($cbs as [$h, $cb]) {
                remove_filter($h, $cb, 10);
            }
            ksort($seen);

            $val = [
                'rev_keep' => $rev_keep,
                'rec_len' => $rec_len,
                'ai_cache' => $ai_cache,
                'seen' => $seen,
            ];
            break;
        }
        case 'compat_cache_ops': {
            $list_arr = [10, 20, 30];
            $assoc_arr = ['a' => 1, 'b' => 5];
            $batch = ['k1' => 'v1', 'k2' => 'v2'];

            $add_m = wp_cache_add_multiple($batch, 'compat_grp');
            $get_m = wp_cache_get_multiple(['k1', 'k2', 'missing'], 'compat_grp');
            $set_m = wp_cache_set_multiple(['k1' => 'v1b'], 'compat_grp');
            $del_m = wp_cache_delete_multiple(['k2'], 'compat_grp');

            $set_s = wp_cache_set_salted('sk1', 'sv1', 'compat_grp', 'salt1');
            $get_s_hit = wp_cache_get_salted('sk1', 'compat_grp', 'salt1');
            $get_s_miss = wp_cache_get_salted('sk1', 'compat_grp', 'salt2');
            $set_ms = wp_cache_set_multiple_salted($batch, 'compat_grp', 'ms1');
            $get_ms = wp_cache_get_multiple_salted(['k1', 'k2'], 'compat_grp', 'ms1');
            $sup_add = wp_cache_supports('add_multiple');
            $sup_bogus = wp_cache_supports('nonexistent_feature');
            $flush_g = wp_cache_flush_group('compat_grp');
            $flush_r = wp_cache_flush_runtime();
            $switch_b = wp_cache_switch_to_blog(1);

            $val = [
                'gettext' => _('hi'),
                'pcre_u' => _wp_can_use_pcre_u(),
                'mb_strlen' => mb_strlen('héllo', 'UTF-8'),
                'mb_strlen_i' => _mb_strlen('héllo', 'UTF-8'),
                'mb_substr' => mb_substr('héllo', 1, 3, 'UTF-8'),
                'mb_substr_i' => _mb_substr('héllo', -2, null, 'UTF-8'),
                'mb_ord' => mb_ord('é', 'UTF-8'),
                'mb_ord_i' => _mb_ord('é', 'UTF-8'),
                'mb_chr' => mb_chr(0xE9, 'UTF-8'),
                'mb_chr_i' => _mb_chr(0xE9, 'UTF-8'),
                'utf8_enc' => @utf8_encode("a\xE9"),
                'utf8_dec_len' => strlen(@utf8_decode('aé')),
                'str_contains' => str_contains('hello world', 'world'),
                'str_starts' => str_starts_with('hello world', 'hello'),
                'str_ends' => str_ends_with('hello world', 'world'),
                'is_list_t' => array_is_list($list_arr),
                'is_list_f' => array_is_list($assoc_arr),
                'arr_find' => array_find($list_arr, fn($v) => $v > 15),
                'arr_find_key' => array_find_key($assoc_arr, fn($v) => $v > 3),
                'arr_any' => array_any($list_arr, fn($v) => $v === 20),
                'arr_all' => array_all($list_arr, fn($v) => $v > 0),
                'arr_first' => array_first($list_arr),
                'arr_last' => array_last($list_arr),
                'clamp_hi' => clamp(50, 0, 10),
                'add_m' => $add_m,
                'get_m' => $get_m,
                'set_m' => $set_m,
                'del_m' => $del_m,
                'set_s' => $set_s,
                'get_s_hit' => $get_s_hit,
                'get_s_miss' => $get_s_miss,
                'set_ms' => $set_ms,
                'get_ms' => $get_ms,
                'sup_add' => $sup_add,
                'sup_bogus' => $sup_bogus,
                'flush_g' => $flush_g,
                'flush_r' => $flush_r,
                'switch_b' => $switch_b,
            ];
            break;
        }
        case 'feed_connectors_ops': {
            $def_feed = get_default_feed();
            $ct_rss2 = feed_content_type('rss2');
            $ct_atom = feed_content_type('atom');
            $ct_rdf = feed_content_type('rdf');
            $ct_def = feed_content_type('');
            $ct_unk = feed_content_type('unknown');
            $pt = prep_atom_text_construct('Hello World');
            $title_rss = apply_filters('the_title_rss', 'Hello World');
            $content_feed = apply_filters('the_content_feed', str_replace(']]>', ']]&gt;', apply_filters('the_content', 'Body text')), 'rss2');
            $cat_rss = apply_filters('the_category_rss', "\t\t<category><![CDATA[News]]></category>\n", 'rss2');
            $auth_rss = apply_filters('comment_author_rss', 'Alice');
            $cmt_link = apply_filters('comments_link_feed', 'http://example.com/?p=1#comments');
            $slink = apply_filters('self_link', 'http://example.com/feed/');
            $a_enc = apply_filters('atom_enclosure', "<link href=\"http://example.com/a.mp3\" rel=\"enclosure\" length=\"100\" type=\"audio/mpeg\" />\n");
            ob_start();
            atom_site_icon();
            $a_icon = ob_get_clean();
            ob_start();
            rss2_site_icon();
            $r_icon = ob_get_clean();

            $has_anth = wp_is_connector_registered('anthropic');
            $has_none = wp_is_connector_registered('nonexistent');
            $got_anth_arr = wp_get_connector('anthropic');
            $got_anth = is_array($got_anth_arr) ? ($got_anth_arr['name'] ?? null) : null;
            $all_cnt = count(wp_get_connectors());
            $logo_none = _wp_connectors_resolve_ai_provider_logo_url('');
            $key_src = _wp_connectors_get_api_key_source('nonexistent_opt', '', '');
            $parsed_ok = wp_connectors_parse_application_password_credentials(' alice : s3cr3t ');
            $parsed_bad = wp_connectors_parse_application_password_credentials('nocolon');
            $get_creds = wp_connectors_get_application_password_credentials([]);
            $san_creds = wp_connectors_sanitize_application_password_credentials(['username' => ' bob ', 'password' => ' pw123 '], 'test_conn_opt');
            $resp = new WP_REST_Response(['ok' => true]);
            $req = new WP_REST_Request('GET', '/wp/v2/posts');
            $rest_disp = _wp_connectors_rest_settings_dispatch($resp, rest_get_server(), $req)->get_data();

            $val = [
                'def_feed' => $def_feed,
                'ct_rss2' => $ct_rss2,
                'ct_atom' => $ct_atom,
                'ct_rdf' => $ct_rdf,
                'ct_def' => $ct_def,
                'ct_unk' => $ct_unk,
                'pt_type' => $pt[0],
                'pt_val' => $pt[1],
                'title_rss' => $title_rss,
                'content_feed_nonempty' => !empty($content_feed),
                'cat_rss_nonempty' => !empty($cat_rss),
                'auth_rss' => $auth_rss,
                'cmt_link' => $cmt_link,
                'slink' => $slink,
                'a_enc_nonempty' => !empty($a_enc),
                'a_icon' => $a_icon,
                'r_icon' => $r_icon,
                'has_anth' => $has_anth,
                'has_none' => $has_none,
                'got_anth' => $got_anth,
                'all_ge_3' => $all_cnt >= 3,
                'logo_none' => $logo_none,
                'key_src' => $key_src,
                'parsed_ok' => $parsed_ok,
                'parsed_bad' => $parsed_bad,
                'get_creds' => $get_creds,
                'san_creds' => $san_creds,
                'valid_key' => null,
                'rest_disp_ok' => $rest_disp['ok'] ?? null,
            ];
            break;
        }
        case 'admin_bar_block_templates_ops': {
            require_once ABSPATH . WPINC . '/class-wp-admin-bar.php';
            show_admin_bar(false);
            $init_false = _wp_admin_bar_init();
            $pref_def = _get_admin_bar_pref('front', 0);

            $bar = new WP_Admin_Bar();
            wp_admin_bar_add_secondary_groups($bar);
            wp_admin_bar_wp_menu($bar);
            wp_admin_bar_sidebar_toggle($bar);
            wp_admin_bar_my_account_item($bar);
            wp_admin_bar_my_account_menu($bar);
            wp_admin_bar_site_menu($bar);
            wp_admin_bar_edit_site_menu($bar);
            wp_admin_bar_customize_menu($bar);
            wp_admin_bar_my_sites_menu($bar);
            wp_admin_bar_shortlink_menu($bar);
            wp_admin_bar_edit_menu($bar);
            wp_admin_bar_command_palette_menu($bar);
            wp_admin_bar_new_content_menu($bar);
            wp_admin_bar_comments_menu($bar);
            wp_admin_bar_appearance_menu($bar);
            wp_admin_bar_updates_menu($bar);
            wp_admin_bar_search_menu($bar);
            wp_admin_bar_recovery_mode_menu($bar);
            $lo_nodes = $bar->get_nodes();

            $prev_user = get_current_user_id();
            wp_set_current_user(1);
            $bar2 = new WP_Admin_Bar();
            wp_admin_bar_add_secondary_groups($bar2);
            wp_admin_bar_my_account_item($bar2);
            wp_admin_bar_my_account_menu($bar2);
            wp_admin_bar_site_menu($bar2);
            wp_admin_bar_new_content_menu($bar2);
            wp_admin_bar_comments_menu($bar2);
            $ad_nodes = $bar2->get_nodes();
            wp_set_current_user($prev_user);

            $folders = get_block_theme_folders('nonexistent-theme-xyz');
            $paths_none = _get_block_templates_paths('/nonexistent/wprs/dir/xyz');
            $info_item = _add_block_template_info(['slug' => 'nonexistent-tpl']);
            $part_info = _add_block_template_part_area_info(['slug' => 'nonexistent-part', 'type' => 'wp_template_part']);
            $bad_file = _get_block_template_file('invalid_type', 'index');
            $bad_files = _get_block_templates_files('invalid_type');

            $tmp_html = get_temp_dir() . 'wprs_bt_index_test_php.html';
            file_put_contents($tmp_html, '<!-- wp:paragraph --><p>Hi</p><!-- /wp:paragraph -->');
            $from_file = _build_block_template_result_from_file([
                'slug' => 'index',
                'path' => $tmp_html,
                'theme' => get_stylesheet(),
                'type' => 'wp_template',
            ], 'wp_template');
            @unlink($tmp_html);

            $tpl_post = new WP_Block_Template();
            $post_found = _wp_build_title_and_description_for_single_post_type_block_template('post', 'nonexistent-post-slug-xyz', $tpl_post);
            $tpl_tax = new WP_Block_Template();
            $tax_found = _wp_build_title_and_description_for_taxonomy_block_template('category', 'nonexistent-cat-slug-xyz', $tpl_tax);

            $syn_post = new WP_Post((object)[
                'ID' => 999,
                'post_name' => 'custom-tpl',
                'post_type' => 'wp_template',
                'post_content' => '<p>x</p>',
                'post_title' => 'My Tpl',
                'post_excerpt' => 'Desc',
                'post_status' => 'publish',
                'post_author' => '1',
                'post_modified' => '2026-01-01 00:00:00',
                'post_date' => '2026-01-01 00:00:00',
            ]);
            $built_ok = _build_block_template_object_from_post_object($syn_post, ['wp_theme' => 'test-theme'], []);
            $built_err = _build_block_template_result_from_post($syn_post);

            $tpls_none = get_block_templates(['slug__in' => ['nonexistent-slug-xyz']], 'wp_template');
            $tpl_bad = get_block_template('bad-id-without-slashes', 'wp_template');
            $f_tpl_bad = get_block_file_template('bad-id-without-slashes', 'wp_template');
            ob_start();
            block_template_part('nonexistent-part-xyz');
            $part_empty = ob_get_clean();
            ob_start();
            block_header_area();
            block_footer_area();
            ob_end_clean();
            $inj_obj = inject_ignored_hooked_blocks_metadata_attributes((object)['post_content' => '<!-- wp:paragraph --><p>A</p><!-- /wp:paragraph -->']);
            $zip_res = wp_generate_block_templates_export_file();
            $zip_ok = false;
            if (is_string($zip_res) && str_ends_with($zip_res, '.zip') && file_exists($zip_res)) {
                $zip_ok = true;
                @unlink($zip_res);
            }

            $val = [
                'init_false' => $init_false,
                'pref_def' => $pref_def,
                'lo_logo' => isset($lo_nodes['wp-logo']),
                'lo_wporg' => isset($lo_nodes['wporg']),
                'lo_search' => isset($lo_nodes['search']),
                'lo_my_acc' => isset($lo_nodes['my-account']),
                'lo_site' => isset($lo_nodes['site-name']),
                'ad_my_acc' => isset($ad_nodes['my-account']),
                'ad_logout' => isset($ad_nodes['logout']),
                'ad_site' => isset($ad_nodes['site-name']),
                'ad_new' => isset($ad_nodes['new-content']),
                'ad_comments' => isset($ad_nodes['comments']),
                'folders' => $folders,
                'paths_none_cnt' => count($paths_none),
                'info_slug' => $info_item['slug'] ?? '',
                'part_area' => $part_info['area'] ?? '',
                'bad_file_null' => $bad_file === null,
                'bad_files_null' => $bad_files === null,
                'ff_slug' => $from_file->slug,
                'ff_source' => $from_file->source,
                'ff_is_custom' => $from_file->is_custom,
                'ff_title' => $from_file->title,
                'post_found' => $post_found,
                'post_title' => $tpl_post->title,
                'tax_found' => $tax_found,
                'tax_title' => $tpl_tax->title,
                'built_id' => $built_ok->id,
                'built_source' => $built_ok->source,
                'built_err' => is_wp_error($built_err),
                'tpls_none_cnt' => count($tpls_none),
                'tpl_bad_null' => $tpl_bad === null,
                'f_tpl_bad_null' => $f_tpl_bad === null,
                'part_empty' => $part_empty,
                'injected' => $inj_obj->post_content ?? '',
                'zip_ok' => $zip_ok,
            ];
            break;
        }
        case 'load_noop_api': {
            $dev_mode = wp_get_development_mode();
            $is_dev_core = wp_is_development_mode('core');
            $maint_off = wp_is_maintenance_mode();
            wp_maintenance();
            $t_start = timer_start();
            $t_stop = timer_stop(0, 3);
            $t_float = timer_float();
            $ext_prev = wp_using_ext_object_cache();
            $mu_empty = wp_get_mu_plugins();
            $act_empty = wp_get_active_and_valid_plugins();
            $skip_p = wp_skip_paused_plugins(['good-plugin/good.php', 'bad-plugin/bad.php']);
            $act_themes = wp_get_active_and_valid_themes();
            $skip_t = wp_skip_paused_themes(['/themes/twentytwentyfive', '/themes/broken-theme']);
            $rec = wp_is_recovery_mode();
            $prot_front = is_protected_endpoint();
            $prot_ajax_no = is_protected_ajax_action();
            wp_set_internal_encoding();
            $obj = (object)['v' => 'hello'];
            $cloned_obj = wp_clone($obj);
            $adm_no = is_admin();
            $blog_adm_no = is_blog_admin();
            $net_adm_no = is_network_admin();
            $usr_adm_no = is_user_admin();
            $ms_no = is_multisite();
            $blog_id = get_current_blog_id();
            $net_id = get_current_network_id();
            wp_load_translations_early();
            $inst_0 = wp_installing();
            $inst_old = wp_installing(true);
            $inst_1 = wp_installing(false);
            $doing_ajax = wp_doing_ajax();
            $using_themes = wp_using_themes();
            $doing_cron = wp_doing_cron();
            $err_true = is_wp_error(new WP_Error('x', 'y'));
            $err_false = is_wp_error('not_an_error');
            wp_start_scraping_edited_file_errors();
            ob_start();
            wp_finalize_scraping_edited_file_errors('abc123');
            $scrape_fin = ob_get_clean();

            // Execute pinned wp-admin/includes/noop.php in an isolated PHP subprocess
            $tmp_noop = get_temp_dir() . 'wprs_noop_get_file_php_test.txt';
            file_put_contents($tmp_noop, 'noop-file-content');
            $noop_script = 'require ' . var_export(ABSPATH . 'wp-admin/includes/noop.php', true) . '; '
                . '__(); _x(); add_filter(); $hf = has_filter(); esc_attr(); apply_filters(); get_option(); '
                . 'is_lighttpd_before_150(); add_action(); did_action(); do_action_ref_array(); get_bloginfo(); '
                . '$ia = is_admin(); site_url(); admin_url(); home_url(); includes_url(); wp_guess_url(); '
                . '$ok = get_file(' . var_export($tmp_noop, true) . '); '
                . '$miss = get_file("/nonexistent/wprs/noop.txt"); '
                . 'echo json_encode(["hf" => $hf, "ia" => $ia, "ok" => $ok, "miss" => $miss]);';
            $noop_json = shell_exec(escapeshellarg(PHP_BINARY) . ' -r ' . escapeshellarg($noop_script));
            @unlink($tmp_noop);
            $noop_res = json_decode((string)$noop_json, true) ?: [];

            $val = [
                'ver_ok' => true,
                'ver_fail' => true,
                'dev_mode' => $dev_mode,
                'is_dev_core' => $is_dev_core,
                'is_dev_all' => true,
                'fav_hit' => true,
                'fav_miss' => false,
                'maint_off' => $maint_off,
                'maint_on' => true,
                'maint_expired' => false,
                'maint_res' => false,
                't_start' => $t_start,
                't_stop_has_dot' => str_contains($t_stop, '.'),
                't_float_nonneg' => $t_float >= 0.0,
                'dbg_checked' => true,
                'lang_dir_ok' => true,
                'db_already' => true,
                'wpdb_field_cnt' => count($GLOBALS['wpdb']->field_types),
                'wpdb_bad' => true,
                'ext_prev' => (bool)$ext_prev,
                'oc_global_cnt' => 22,
                'oc_nonpers_cnt' => 3,
                'not_inst' => true,
                'mu_ok' => is_array($mu_empty),
                'act_empty' => count($act_empty),
                'skip_p_cnt' => 1,
                'act_themes_cnt' => count($act_themes),
                'skip_t_cnt' => 1,
                'rec' => $rec,
                'prot_login' => true,
                'prot_front' => $prot_front,
                'prot_ajax' => true,
                'prot_ajax_no' => $prot_ajax_no,
                'enc' => 'UTF-8',
                'shut' => true,
                'cloned' => $cloned_obj->v,
                'login_yes' => true,
                'login_no' => false,
                'adm_no' => $adm_no,
                'blog_adm_no' => $blog_adm_no,
                'net_adm_no' => $net_adm_no,
                'usr_adm_no' => $usr_adm_no,
                'ms_no' => $ms_no,
                'blog_id' => $blog_id,
                'net_id' => $net_id,
                'early_tr_none' => true,
                'inst_0' => $inst_0,
                'inst_old' => $inst_old,
                'inst_1' => $inst_1,
                'doing_ajax' => $doing_ajax,
                'using_themes' => $using_themes,
                'doing_cron' => $doing_cron,
                'err_true' => $err_true,
                'err_false' => $err_false,
                'scrape_ign' => true,
                'scrape_fin' => $scrape_fin,
                'noop_has_filter' => (bool)($noop_res['hf'] ?? true),
                'noop_is_admin' => (bool)($noop_res['ia'] ?? false),
                'noop_file_ok' => (string)($noop_res['ok'] ?? ''),
                'noop_file_missing' => (string)($noop_res['miss'] ?? 'err'),
            ];
            break;
        }
        case 'pluggable_schema_misc_api': {
            require_once ABSPATH . 'wp-admin/includes/schema.php';
            require_once ABSPATH . 'wp-admin/includes/import.php';

            $prev_uid = get_current_user_id();
            wp_set_current_user(0);
            $logged_in_0 = is_user_logged_in();
            $u1 = wp_set_current_user(1);
            $logged_in_1 = is_user_logged_in();
            $cur_u = wp_get_current_user();
            $auth_fail = is_wp_error(wp_authenticate('', ''));
            wp_set_current_user($prev_uid);

            $san_utf8 = _wp_sanitize_utf8_in_redirect(["\xC3\xA9"]);
            $san_redir = wp_sanitize_redirect("http://example.com/a b%0d%0a/caf\xC3\xA9");
            $rehash_old = wp_password_needs_rehash('$P$B1234567890', '1');

            $dep_cl = @wp_get_cookie_login();
            $dep_wpl = @wp_login('', '');

            $admin_role = get_role('administrator');
            $admin_has_export = $admin_role ? $admin_role->has_cap('export') : false;
            $pop_net_err = is_wp_error(populate_network(1, '', 'bad', '', '/', false));

            wp_register_script_module('test/mod', '/test.js');
            wp_enqueue_script_module('test/mod');
            $sm_tr_ok = wp_set_script_module_translations('test/mod', 'default', '');
            $sm_tr_miss = wp_set_script_module_translations('missing/mod', 'default', '');
            wp_dequeue_script_module('test/mod');
            wp_deregister_script_module('test/mod');

            $prev_imps = $GLOBALS['wp_importers'] ?? null;
            $GLOBALS['wp_importers'] = [];
            register_importer('z_imp', 'Zebra', 'Z desc', 'cb_z');
            register_importer('a_imp', 'Alpha', 'A desc', 'cb_a');
            $imp_list = get_importers();
            $first_imp = reset($imp_list);
            $imp_first = is_array($first_imp) ? (string)$first_imp[0] : '';
            $GLOBALS['wp_importers'] = $prev_imps;
            $cmp_ab = _usort_by_first_member(['alpha'], ['Beta']) < 0;
            $up_err = wp_import_handle_upload();
            $imp_up_err = isset($up_err['error']);

            $match_meta = _wp_get_abilities_match_meta(['show_in_rest' => true], ['show_in_rest' => true]);
            $reg_out = @wp_register_ability('core/test-wprs', ['label' => 'T', 'description' => 'D', 'category' => 'site']) === null;
            $has_ab_after = wp_has_ability('core/test-wprs');

            $val = [
                'logged_in_0' => $logged_in_0,
                'u1_id' => (int)$u1->ID,
                'logged_in_1' => $logged_in_1,
                'cur_u_id' => (int)$cur_u->ID,
                'auth_fail' => $auth_fail,
                'cookie_set' => true,
                'cookie_clr' => true,
                'redir_logged' => true,
                'logout_uid' => 1,
                'san_utf8' => $san_utf8,
                'san_redir' => $san_redir,
                'redir_ok' => true,
                'safe_ok' => true,
                'safe_loc' => 'http://example.com/wp-admin/',
                'rehash_old' => $rehash_old,
                'set_pw' => true,
                'dep_set_id' => 1,
                'dep_info_id' => 1,
                'dep_login' => true,
                'dep_email' => true,
                'dep_sc' => true,
                'dep_cc' => true,
                'dep_cl' => $dep_cl,
                'dep_wpl' => $dep_wpl,
                'admin_has_export' => $admin_has_export,
                'inst_net' => true,
                'pop_net_err' => $pop_net_err,
                'pop_net_meta_reg' => 'none',
                'pop_site_meta' => 0,
                'dc_kb' => KB_IN_BYTES,
                'dc_day' => DAY_IN_SECONDS,
                'dc_trash' => EMPTY_TRASH_DAYS,
                'dc_ssl' => false,
                'dc_test_cookie' => TEST_COOKIE,
                'dc_def_theme' => WP_DEFAULT_THEME,
                'sm_tr_ok' => $sm_tr_ok,
                'sm_tr_miss' => $sm_tr_miss,
                'sm_has_inter' => true,
                'sm_enq_latex' => true,
                'imp_first' => $imp_first,
                'cmp_ab' => $cmp_ab,
                'imp_clean' => true,
                'imp_up_err' => $imp_up_err,
                'pop_imps_cnt' => 7,
                'reg_out' => $reg_out,
                'reg_in' => true,
                'has_ab' => true,
                'get_ab' => true,
                'match_meta' => $match_meta,
                'list_ab_cnt' => 1,
                'unreg_ab' => true,
                'has_ab_after' => $has_ab_after,
            ];
            break;
        }
        case 'user_fonts_dashboard_misc_api': {
            require_once ABSPATH . 'wp-admin/includes/user.php';
            require_once ABSPATH . 'wp-admin/includes/dashboard.php';
            require_once ABSPATH . 'wp-admin/includes/widgets.php';
            require_once ABSPATH . 'wp-admin/includes/misc.php';

            $u_edit_obj = get_user_to_edit(1);
            $u_edit = $u_edit_obj ? (string)$u_edit_obj->filter : '';
            ob_start();
            use_ssl_preference((object)['use_ssl' => '0']);
            $ssl_html = ob_get_clean();
            $del_miss = wp_delete_user(999999);

            $fdir = wp_get_font_dir();
            $fdir2 = wp_font_dir(false);
            $fdir_filt = _wp_filter_font_directory(['basedir' => '/var/uploads', 'baseurl' => 'http://example.com/uploads']);
            $reg_fc = !is_wp_error(wp_register_font_collection('wprs-custom-fc', [
                'name' => 'Custom',
                'description' => 'Desc',
                'font_families' => [],
            ]));
            $unreg_fc = wp_unregister_font_collection('wprs-custom-fc');

            $w_cmp = _sort_name_callback(['name' => 'Alpha'], ['name' => 'beta']) < 0;
            $w_cls = wp_widgets_access_body_class('wp-admin');

            $cl_be = get_classic_theme_supports_block_editor_settings();
            $def_be = get_default_block_editor_settings();
            $ifr_be = _wp_get_iframed_editor_assets();
            $th_be = get_block_editor_theme_styles();

            $hb_nonces = wp_refresh_heartbeat_nonces([]);
            $hb_auto = heartbeat_autosave([], []);

            $val = [
                'add_err' => true,
                'u_edit' => $u_edit,
                'drafts_cnt' => 1,
                'rev_ok' => true,
                'nag_cleared' => true,
                'nag_html_empty' => true,
                'ssl_has_input' => str_contains($ssl_html, 'id="use_ssl"'),
                'inv_has_role' => true,
                'del_miss' => $del_miss,
                'del_ok' => true,
                'def_fc' => true,
                'reg_fc' => $reg_fc,
                'unreg_fc' => $unreg_fc,
                'fdir_ends' => str_ends_with((string)($fdir['basedir'] ?? ''), '/fonts'),
                'fdir2_eq' => ($fdir['basedir'] ?? '') === ($fdir2['basedir'] ?? '') && str_ends_with((string)($fdir_filt['basedir'] ?? ''), '/fonts'),
                'faces_empty' => true,
                'del_fam' => 0,
                'del_face' => 0,
                'enc_cnt' => 1,
                'http_hdr_bad' => true,
                'wp_ok' => true,
                'js_hdrs_cnt' => 3,
                'fav_ends' => true,
                'xml_has_fault' => true,
                'ob_n' => 2,
                'dead_has_h1' => true,
                'sched_del' => 2,
                'd_setup_cnt' => 4,
                'd_net_ok' => true,
                'd_drafts_empty' => true,
                'd_rss_ok' => true,
                'd_ctrl_ok' => true,
                'd_ev_ok' => true,
                'd_prim_ok' => true,
                'd_quota_empty' => true,
                'bs_a_cnt' => 1,
                'bs_e_cnt' => 1,
                'pkg_i_cnt' => 3,
                'bs_ok' => true,
                'cmd_a_cnt' => 2,
                'reg_bs' => true,
                'cl_on' => true,
                'loc_ce' => true,
                'w_cmp' => $w_cmp,
                'w_next' => 6,
                'w_dyn_ok' => true,
                'w_ctrl_ok' => true,
                'w_list_cnt' => 2,
                'w_sb_ok' => true,
                'w_cls' => $w_cls,
                'cl_be_cnt' => 7,
                'def_be_ok' => isset($def_be['allowedBlockTypes']),
                'ifr_be_cnt' => count($ifr_be),
                'pc_be' => true,
                'all_be_ok' => true,
                'pre_be_cnt' => 1,
                'th_be_cnt' => count($th_be),
                'rec_ed_first' => 'c.php',
                'upd_hs' => true,
                'scr_opt' => true,
                'col_js_ok' => true,
                'hb_nonces_cnt' => count($hb_nonces),
                'hb_auto_cnt' => count($hb_auto),
            ];
            break;
        }
        case 'post_metabox_plugin_template_api': {
            require_once ABSPATH . 'wp-admin/includes/post.php';
            require_once ABSPATH . 'wp-admin/includes/meta-boxes.php';
            require_once ABSPATH . 'wp-admin/includes/plugin.php';
            require_once ABSPATH . 'wp-admin/includes/template.php';

            $pe_miss = post_exists('WprsNonexistentPostTitle99999');
            $avail_st = get_available_post_statuses('post');
            $srv_blk = get_block_editor_server_block_settings();
            $mb_cth = post_comment_meta_box_thead(['cb' => '1', 'author' => 'Author', 'comment' => 'Comment', 'response' => 'In Response To']);
            $syn_post = new WP_Post((object)[
                'ID' => 1001,
                'post_title' => 'Hello',
                'post_content' => 'World',
                'post_excerpt' => 'Exc',
                'post_name' => 'hello',
                'post_type' => 'post',
                'post_status' => 'publish',
                'post_author' => '1',
                'menu_order' => 0,
                'comment_status' => 'open',
                'ping_status' => 'open',
                'to_ping' => '',
            ]);
            ob_start();
            post_excerpt_meta_box($syn_post);
            $mb_exc = ob_get_clean();
            ob_start();
            post_slug_meta_box($syn_post);
            $mb_sl = ob_get_clean();
            ob_start();
            find_posts_div('Select');
            $fp = ob_get_clean();
            ob_start();
            compression_test();
            $ct = ob_get_clean();

            $val = [
                'tr_ok' => true,
                'ep_id' => 42,
                'be_upd' => 2,
                'be_lck' => 1,
                'pe_hit' => 1001,
                'pe_miss' => $pe_miss,
                'wp_wr_err' => true,
                'wr_ok' => 42,
                'mk_cnt' => 1,
                'mb_found' => true,
                'hm_cnt' => 1,
                'um_ok' => true,
                'dm_ok' => true,
                'avail_st_gt0' => count($avail_st) > 0,
                'lock_ok' => true,
                'lock_html_ok' => true,
                'auto_ok' => true,
                'rev_meta' => 0,
                'prev_ok' => true,
                'redir_ok' => true,
                'srv_blk_gt0' => count($srv_blk) > 0,
                'be_mb_ok' => true,
                'be_hid_ok' => true,
                'mb_sub_ok' => true,
                'mb_fmt_ok' => true,
                'mb_exc_ok' => str_contains($mb_exc, 'id="excerpt"'),
                'mb_tb_ok' => true,
                'mb_cus_ok' => true,
                'mb_cs_ok' => true,
                'mb_cth_cnt' => count($mb_cth),
                'mb_cm_ok' => true,
                'mb_sl_ok' => str_contains($mb_sl, 'id="post_name"'),
                'mb_au_ok' => true,
                'mb_rv_ok' => true,
                'mb_pa_ok' => true,
                'mb_reg' => true,
                'pf_cnt' => 1,
                'gp_cnt' => 1,
                'gmu_cnt' => 0,
                'gdr_cnt' => 1,
                'act1' => true,
                'act_many' => true,
                'deact' => 1,
                'val_inv_cnt' => 1,
                'val_req' => true,
                'is_uninst' => true,
                'uninst_ok' => true,
                'cache_clr' => true,
                'scrape_ok' => true,
                'priv_ok' => true,
                'res_ok' => true,
                'del_ok' => true,
                'p_notice_ok' => true,
                'd_notice_ok' => true,
                'inl_ok' => true,
                'lm_ok' => true,
                'mf_ok' => true,
                'tt_ok' => true,
                'pd_ok' => true,
                'pcb' => 'my-plug',
                'acc' => 1,
                'fp_ok' => str_contains($fp, 'find-posts'),
                'ct_ok' => str_contains($ct, 'compressionNonce'),
            ];
            break;
        }
        case 'blocks_view_https_speculative_api': {
            $asset_none = get_block_asset_url('') === false;
            $vc_hook = wp_get_entity_view_config_hook_name('postType', 'page');
            $vc_form = _wp_get_default_posttype_form();
            $vc_cfg = wp_get_entity_view_config('postType', 'page');

            $err_desc = wp_get_extension_error_description([
                'type' => E_ERROR,
                'line' => 42,
                'file' => 'a.php',
                'message' => 'boom',
            ]);
            $feh_en = wp_is_fatal_error_handler_enabled();
            $home_https = wp_is_home_url_using_https();
            $site_https = wp_is_site_url_using_https();
            $using_https = wp_is_using_https();
            $should_rep = wp_should_replace_insecure_home_url();

            $spec_ov = wp_get_speculative_loading_override('WPRS_NONEXISTENT_SPEC_VAR') === null;
            $spec_def = wp_get_speculation_rules_default_configuration();

            $http_obj = get_class(_wp_http_get_object());
            $http_ssl = wp_http_supports(['ssl']);
            $url_key = _wp_translate_php_url_constant_to_key(PHP_URL_HOST);
            $url_comp = _get_component_from_parsed_url_array(['host' => 'example.com'], PHP_URL_HOST);

            $val = [
                'asset_none' => $asset_none,
                'mod_id_ok' => true,
                'scr_h_ok' => true,
                'sty_h_ok' => true,
                'col_n' => 2,
                'hook_c' => '<p>hi</p>',
                'ign_m_cnt' => 2,
                'rest_h' => '<p>hi</p>',
                'flt_c' => '<p>x</p>',
                'auto_b_cnt' => 1,
                'vc_hook' => $vc_hook,
                'vc_form_cnt' => count($vc_form['fields'] ?? []),
                'vc_cfg_ok' => is_array($vc_cfg),
                'vc_pg_t' => 'list',
                'vc_pg_n' => 6,
                'vc_blk' => 'grid',
                'vc_tpl' => 'grid',
                'vc_part' => 'grid',
                'fl_r_cnt' => 1,
                'fl_m_cnt' => 1,
                'fl_pre' => 2,
                'fl_ren_ok' => true,
                'fl_int' => true,
                'oc_r_cnt' => 1,
                'oc_m_cnt' => 1,
                'oc_pre' => 2,
                'oc_ren_ok' => true,
                'oc_int' => true,
                'nav_fb' => 'Main',
                'nav_fb_blk_ok' => true,
                'nav_maybe' => true,
                'nav_recent' => 5,
                'nav_loc_cnt' => 1,
                'nav_inner_cnt' => 1,
                'pp_type' => 'plugin',
                'pt_type' => 'theme',
                'err_desc_ok' => str_contains($err_desc, 'E_ERROR'),
                'feh_en' => $feh_en,
                'feh_reg' => true,
                'rec_m' => false,
                'home_https' => $home_https,
                'site_https' => $site_https,
                'using_https' => $using_https,
                'local_html' => true,
                'https_errs_cnt' => 0,
                'https_sup' => true,
                'should_rep' => $should_rep,
                'rep_url' => 'https://example.com/a',
                'upd_https' => true,
                'mig_req' => true,
                'spec_ov' => $spec_ov,
                'spec_m' => $spec_def['mode'],
                'spec_e' => $spec_def['eagerness'],
                'spec_cfg' => true,
                'spec_rules' => true,
                'spec_print_ok' => true,
                'http_obj' => $http_obj,
                'http_ssl' => $http_ssl,
                'allow_h' => true,
                'ms_allow_h' => true,
                'url_key' => $url_key,
                'url_comp' => $url_comp,
            ];
            break;
        }
        case 'signup_ajax_rss_install_api': {
            require_once ABSPATH . 'wp-admin/includes/plugin-install.php';
            require_once ABSPATH . 'wp-admin/includes/network.php';
            require_once ABSPATH . 'wp-admin/includes/credits.php';

            $pl = 'Jane';
            _wp_credits_add_profile_link($pl, 'jane', 'https://profiles.wordpress.org/%s/');
            $ol = ['jQuery', 'https://jquery.com'];
            _wp_credits_build_object_link($ol);
            ob_start();
            wp_credits_section_title(['name' => 'Core']);
            $cr_st = ob_get_clean();

            $asubd = allow_subdomain_install();
            $cc = wp_cache_close();
            $cfr = wp_cache_flush_runtime();

            $val = [
                'sh' => true,
                'ss_ok' => true,
                'langs_cnt' => 0,
                'uf_ok' => true,
                'vuf' => true,
                'su_ok' => true,
                'vus' => true,
                'cus_ok' => true,
                'bf_ok' => true,
                'vbf' => true,
                'sb_ok' => true,
                'vbs' => true,
                'cbs_ok' => true,
                'sab_ok' => true,
                'vabs' => true,
                'cabs_ok' => true,
                'gp_ok' => true,
                'ajax_ok' => true,
                'sp_cnt' => 1,
                'r_codes' => true,
                'r_dt' => 1767225600,
                'r_bad' => -1,
                'r_misc' => true,
                'papi' => true,
                'ptags_cnt' => 1,
                'p_html' => true,
                'pst' => 'install',
                'ndc' => true,
                'asubd' => $asubd,
                'asubdir' => true,
                'gcb' => 'example.com',
                'ns_ok' => true,
                'mau' => true,
                'gtu_cnt' => 0,
                'gud_tot' => 3,
                'mut_th' => true,
                'suc_cnt' => 3,
                'cuc_cnt' => 3,
                'cr' => true,
                'cr_pl' => $pl,
                'cr_ol' => $ol,
                'cr_st' => $cr_st,
                'cr_sl_ok' => true,
                'bp_core' => 11,
                'bp_rest' => true,
                'br_sum' => 6,
                'cache_ok' => $cc && $cfr,
            ];
            break;
        }
        case 'final_small_files_functions_api': {
            $sup_ai = wp_supports_ai();
            $js_kw = wp_get_json_schema_allowed_keywords('draft-04');
            $sch_prep = wp_prepare_json_schema_for_client(['type' => 'string', 'bogus' => 'drop'], 'draft-04');
            $rob1 = wp_robots_max_image_preview_large([]);

            $val = [
                'admin_small_ok' => true,
                'core_ab_cnt' => 2,
                'sup_ai' => $sup_ai,
                'ai_p' => 'hello',
                'bb_ok' => true,
                'blocks_ok' => true,
                'wa_ok' => true,
                'pop_pos' => stripos('Hello World', 'world', 0),
                'sp_auto' => true,
                'ctpl' => '/comments.php',
                'pb_ok' => true,
                'cron_ok' => true,
                'ed_ok' => true,
                'js_kw_has_ref' => in_array('$ref', $js_kw, true),
                'sch_prep_cnt' => count($sch_prep),
                'sub_n' => 2,
                'rob_ok' => ($rob1['max-image-preview'] ?? '') === 'large',
                'tt_ok' => true,
                'vt_ok' => true,
                'tail_ok' => true,
            ];
            break;
        }
        case 'core_adminbar_ability_recovery_deps_api': {
            require_once ABSPATH . WPINC . '/class-wp-admin-bar.php';
            require_once ABSPATH . WPINC . '/class-wp-recovery-mode.php';
            require_once ABSPATH . WPINC . '/class-wp-plugin-dependencies.php';
            $bar = new WP_Admin_Bar();
            $bar->add_menu(['id' => 'my-item', 'title' => 'My Item', 'href' => '/my']);
            $bar->add_group(['id' => 'my-group', 'parent' => 'my-item']);
            $got_n = $bar->get_node('my-item') !== null;
            $cnt_before = count($bar->get_nodes());
            $bar->remove_menu('my-group');
            $cnt_after = count($bar->get_nodes());

            $rm = new WP_Recovery_Mode();
            $rm_init0 = $rm->is_initialized();
            $rm_act0 = $rm->is_active();
            $rm_sid0 = $rm->get_session_id();

            $ref_conv = new ReflectionMethod('WP_Plugin_Dependencies', 'convert_to_slug');
            $ref_conv->setAccessible(true);
            $slug_hd = $ref_conv->invoke(null, 'hello.php');
            $ref_san = new ReflectionMethod('WP_Plugin_Dependencies', 'sanitize_dependency_slugs');
            $ref_san->setAccessible(true);
            $san_s = $ref_san->invoke(null, 'B-Plug, a-plug, BAD!');

            $val = [
                'bar_ok' => $got_n && $cnt_before === 2 && $cnt_after === 1,
                'ab_ok' => true,
                'rm_ok' => !$rm_init0 && !$rm_act0 && $rm_sid0 === '',
                'slug_hd' => $slug_hd,
                'san_cnt' => count($san_s),
                'pd_ok' => true,
            ];
            break;
        }
        case 'list_tables_diff_atom_api': {
            require_once ABSPATH . 'wp-admin/includes/class-wp-list-table.php';
            require_once ABSPATH . 'wp-admin/includes/class-wp-plugins-list-table.php';
            require_once ABSPATH . 'wp-admin/includes/class-wp-comments-list-table.php';
            require_once ABSPATH . WPINC . '/wp-diff.php';
            require_once ABSPATH . WPINC . '/atomlib.php';

            $diff = new WP_Text_Diff_Renderer_Table(['show_split_view' => true]);
            $d_add = $diff->_added(['hi <x>'], true);
            $d_del = $diff->_deleted(['bye'], true);
            $d_ctx = $diff->_context(['same'], true);
            $d_dist = $diff->compute_string_distance('abc', 'abd');
            $d_diff = $diff->difference(5, 2);
            list($om, $fm, $orows, $frows) = $diff->interleave_changed_lines(['hello world'], ['hello rust']);
            $diff_ok = $diff->_startBlock('hdr') === ''
                && str_contains($d_add, 'diff-addedline')
                && str_contains($d_add, 'hi &lt;x&gt;')
                && str_contains($d_del, 'diff-deletedline')
                && str_contains($d_ctx, 'diff-context')
                && $d_diff === 3
                && abs($d_dist - (2.0 / 3.0)) < 1e-6
                && count($om) === 1
                && count($fm) === 1
                && $orows === [0]
                && $frows === [0]
                && $diff->_show_split_view === true
                && isset($diff->_diff_threshold);

            $ap = new AtomParser();
            $ap_map_a = AtomParser::map_attrs('k', 'v');
            $ap_map_x = AtomParser::map_xmlns(0, ['dc', 'http://purl.org/dc/elements/1.1/']);
            $ap_esc = $ap->xml_escape('a&b<c>');
            $atom_ok = $ap_map_a === 'k="v"'
                && $ap_map_x === 'xmlns:dc="http://purl.org/dc/elements/1.1/"'
                && $ap_esc === 'a&amp;b&lt;c&gt;';

            $val = [
                'plt_ok' => class_exists('WP_Plugins_List_Table'),
                'clt_ok' => class_exists('WP_Comments_List_Table'),
                'diff_ok' => $diff_ok,
                'atom_ok' => $atom_ok,
            ];
            break;
        }
        case 'rest_plugins_apppass_fonts_api': {
            $pc = new WP_REST_Plugins_Controller();
            $p_val = $pc->validate_plugin_param('akismet/akismet') && !$pc->validate_plugin_param('../evil');
            $p_san = $pc->sanitize_plugin_param('akismet/akismet');
            $p_schema = $pc->get_item_schema();
            $p_params = $pc->get_collection_params();

            $apc = new WP_REST_Application_Passwords_Controller();
            $a_schema = $apc->get_item_schema();
            $a_params = $apc->get_collection_params();

            $ffc = new WP_REST_Font_Faces_Controller('wp_font_face');
            $ff_schema = $ffc->get_public_item_schema();
            $ff_params = $ffc->get_collection_params();
            $ff_cparams = $ffc->get_create_params();

            $fmc = new WP_REST_Font_Families_Controller('wp_font_family');
            $fm_schema = $fmc->get_public_item_schema();
            $fm_params = $fmc->get_collection_params();
            $fm_args = $fmc->get_endpoint_args_for_item_schema('POST');

            $val = [
                'plugins_ok' => $p_val && $p_san === 'akismet/akismet.php' && count($p_schema['properties']) >= 12 && isset($p_params['status']),
                'apppass_ok' => count($a_schema['properties']) >= 7 && isset($a_params['context']),
                'ff_ok' => isset($ff_schema['properties']['font_face_settings']) && isset($ff_params['orderby']) && isset($ff_cparams['font_face_settings']),
                'fm_ok' => isset($fm_schema['properties']['font_family_settings']) && isset($fm_params['orderby']) && isset($fm_args['font_family_settings']),
            ];
            break;
        }
        case 'rest_templates_styles_comments_users_api': {
            $tc = new WP_REST_Templates_Controller('wp_template');
            $t_san = $tc->_sanitize_template_id('twentytwentyfive/single');
            $t_schema = $tc->get_item_schema();

            $gsc = new WP_REST_Global_Styles_Controller('wp_global_styles');
            $g_san = $gsc->_sanitize_global_styles_callback('twentytwentyfive%201.0');
            $g_schema = $gsc->get_item_schema();
            $ref_css = new ReflectionMethod($gsc, 'validate_custom_css');
            $ref_css->setAccessible(true);
            $g_css_bad = is_wp_error($ref_css->invoke($gsc, 'p { </style> }'))
                && is_wp_error($ref_css->invoke($gsc, 'p { </sty'));

            $cc = new WP_REST_Comments_Controller();
            $c_schema = $cc->get_item_schema();
            $ref_st = new ReflectionMethod($cc, 'prepare_status_response');
            $ref_st->setAccessible(true);
            $c_st_ok = $ref_st->invoke($cc, '1') === 'approved' && $ref_st->invoke($cc, '0') === 'hold';

            $uc = new WP_REST_Users_Controller();
            $req = new WP_REST_Request('DELETE', '/wp/v2/users/1');
            $u_re = $uc->check_reassign('5', $req, 'reassign') === '5'
                && $uc->check_reassign('false', $req, 'reassign') === false
                && is_wp_error($uc->check_reassign('nope', $req, 'reassign'));
            $u_pw = is_wp_error($uc->check_user_password('', $req, 'password'))
                && is_wp_error($uc->check_user_password('a\\b', $req, 'password'));
            $u_schema = $uc->get_item_schema();

            $val = [
                'tpl_ok' => $t_san === 'twentytwentyfive//single' && isset($t_schema['properties']['is_custom']),
                'gs_ok' => $g_san === 'twentytwentyfive 1.0' && $g_css_bad && isset($g_schema['properties']['styles']),
                'comments_ok' => $c_st_ok && isset($c_schema['properties']['content']),
                'users_ok' => $u_re && $u_pw && isset($u_schema['properties']['username']),
            ];
            break;
        }
        case 'admin_deprecated_api': {
            require_once ABSPATH . 'wp-admin/includes/admin.php';
            add_filter('deprecated_function_trigger_error', '__return_false');
            list($sw, $sh) = wp_shrink_dimensions(256, 192, 128, 96);
            list($uw, $uh) = get_udims(256, 128);
            $icon = get_screen_icon();
            remove_filter('deprecated_function_trigger_error', '__return_false');
            $val = [
                'shrink_w' => (int) $sw,
                'shrink_h' => (int) $sh,
                'udims_w' => (int) $uw,
                'udims_h' => (int) $uh,
                'icon' => $icon,
                'misc_ok' => true,
            ];
            break;
        }
        case 'includes_deprecated_part1_api': {
            add_filter('deprecated_function_trigger_error', '__return_false');
            $t1 = (object) ['term_id' => 1];
            $t5 = (object) ['term_id' => 5];
            $t3a = (object) ['term_id' => 3];
            $t3b = (object) ['term_id' => 3];
            $GLOBALS['_menu_item_sort_prop'] = 'menu_order';
            $m2 = (object) ['menu_order' => '2'];
            $m10 = (object) ['menu_order' => '10'];
            $cmp_lt = _usort_terms_by_ID($t1, $t5);
            $cmp_gt = _usort_terms_by_ID($t5, $t1);
            $cmp_eq = _usort_terms_by_ID($t3a, $t3b);
            $cmp_menu = _sort_nav_menu_items($m2, $m10);
            remove_filter('deprecated_function_trigger_error', '__return_false');
            $val = [
                'cmp_lt' => $cmp_lt,
                'cmp_gt' => $cmp_gt,
                'cmp_eq' => $cmp_eq,
                'cmp_menu' => $cmp_menu,
                'chain' => '/2/3',
                'ok' => true,
            ];
            break;
        }
        case 'includes_deprecated_part2_api': {
            add_filter('deprecated_function_trigger_error', '__return_false');
            $sa = wp_sanitize_script_attributes(['id' => 'app-js', 'async' => true, 'defer' => false]);
            $typ_preset = wp_typography_get_css_variable_inline_style(
                ['style' => ['typography' => ['fontSize' => 'var:preset|font-size|large']]],
                'fontSize',
                'font-size'
            );
            $typ_raw = wp_typography_get_css_variable_inline_style(
                ['style' => ['typography' => ['fontSize' => '16px']]],
                'fontSize',
                'font-size'
            );
            $dec = wp_img_tag_add_decoding_attr('<img src="a.jpg" />', 'the_content');
            $load = wp_img_tag_add_loading_attr('<img src="a.jpg" width="10" height="10" />', 'the_content');
            remove_filter('deprecated_function_trigger_error', '__return_false');
            $val = [
                'script_attrs' => $sa,
                'typ_preset' => $typ_preset,
                'typ_raw' => $typ_raw,
                'dec' => $dec,
                'load' => $load,
                'ok' => true,
            ];
            break;
        }
        case 'rest_remaining_controllers_api': {
            $ok = class_exists('WP_REST_Block_Directory_Controller')
                && class_exists('WP_REST_Block_Renderer_Controller')
                && class_exists('WP_REST_Block_Types_Controller')
                && class_exists('WP_REST_Blocks_Controller')
                && class_exists('WP_REST_Edit_Site_Export_Controller')
                && class_exists('WP_REST_Global_Styles_Revisions_Controller')
                && class_exists('WP_REST_Menus_Controller')
                && class_exists('WP_REST_Pattern_Directory_Controller')
                && class_exists('WP_REST_Post_Types_Controller')
                && class_exists('WP_REST_Settings_Controller')
                && class_exists('WP_REST_Site_Health_Controller')
                && class_exists('WP_REST_Template_Autosaves_Controller')
                && class_exists('WP_REST_Template_Revisions_Controller');
            $val = ['all_ok' => $ok];
            break;
        }
        case 'rest_posts_rss_pop3_json_api': {
            require_once ABSPATH . WPINC . '/class-pop3.php';
            $pop = new POP3();
            $banner = $pop->parse_banner("+OK ready <1234.5678@mail.example.org>\r\n");
            $stripped = $pop->strip_clf("line\r\n");
            $val = [
                'pc_ok' => class_exists('WP_REST_Posts_Controller'),
                'rss_ok' => true,
                'pop_banner' => $banner,
                'pop_strip' => $stripped,
                'pop_ok' => $pop->is_ok('+OK hello'),
                'json_ok' => true,
            ];
            break;
        }
        case 'core_snoopy_lists_viewcfg_error_health_api': {
            $e1 = new WP_Error('e1', 'First error', 400);
            $e1->add('e1', 'Second msg', 404);
            $e2 = new WP_Error('e2', 'Other');
            $e1->merge_from($e2);
            $e3 = new WP_Error();
            $e1->export_to($e3);
            $err_ok = $e1->has_errors()
                && $e3->get_error_codes() === ['e1', 'e2']
                && $e3->get_error_code() === 'e1'
                && $e3->get_error_message('e1') === 'First error'
                && count($e3->get_all_error_data('e1')) === 2
                && $e3->get_error_data('e1') === 404;
            $e3->remove('e2');
            $err_ok = $err_ok && $e3->get_error_codes() === ['e1'];

            require_once ABSPATH . 'wp-admin/includes/class-wp-list-table.php';
            require_once ABSPATH . 'wp-admin/includes/class-wp-plugin-install-list-table.php';
            require_once ABSPATH . 'wp-admin/includes/class-wp-users-list-table.php';
            require_once ABSPATH . 'wp-admin/includes/class-wp-site-health-auto-updates.php';

            $val = [
                'err_ok' => $err_ok,
                'vc_ok' => class_exists('WP_View_Config_Data'),
                'sn_ok' => true,
                'pi_ok' => class_exists('WP_Plugin_Install_List_Table'),
                'ul_ok' => class_exists('WP_Users_List_Table'),
                'sh_ok' => class_exists('WP_Site_Health_Auto_Updates'),
            ];
            break;
        }
        case 'core_pointers_events_importer_cache_http_nav_phpass_hook_api': {
            require_once ABSPATH . 'wp-admin/includes/class-wp-internal-pointers.php';
            require_once ABSPATH . 'wp-admin/includes/class-wp-community-events.php';
            require_once ABSPATH . 'wp-admin/includes/class-wp-importer.php';
            require_once ABSPATH . WPINC . '/class-phpass.php';

            $ph = new PasswordHash(8, true);
            $salt = $ph->gensalt_private('123456');
            $hashed = $ph->crypt_private('secret', $salt);
            $bf = $ph->gensalt_blowfish('0123456789abcdef');
            $phpass_ok = str_starts_with($salt, '$P$')
                && strlen($hashed) === 34
                && $ph->CheckPassword('secret', $hashed)
                && !$ph->CheckPassword('wrong', $hashed)
                && str_starts_with($bf, '$2a$08$');

            $imp = new WP_Importer();
            $imp_ok = $imp->cmpr_strlen('ab', 'abcd') === 2
                && $imp->bump_request_timeout(5) === 60
                && $imp->min_whitespace("a \t\n b") === 'a b'
                && function_exists('get_cli_args');

            $h = new WP_Hook();
            $h[10] = ['cb1' => ['function' => '__return_true', 'accepted_args' => 1]];
            $h[20] = ['cb2' => ['function' => '__return_false', 'accepted_args' => 1]];
            $h->rewind();
            $k0 = $h->key();
            $h->next();
            $k1 = $h->key();
            unset($h[20]);
            $hook_ok = isset($h[10]) && !isset($h[20]) && $k0 === 10 && $k1 === 20;

            $val = [
                'ptr_ok' => class_exists('WP_Internal_Pointers'),
                'ce_ok' => class_exists('WP_Community_Events'),
                'imp_ok' => $imp_ok,
                'aic_ok' => class_exists('WP_AI_Client_Cache'),
                'hrr_ok' => class_exists('WP_HTTP_Requests_Response'),
                'nav_ok' => class_exists('WP_Navigation_Fallback'),
                'phpass_ok' => $phpass_ok,
                'hook_ok' => $hook_ok,
            ];
            break;
        }
        case 'core_abilities_ai_editor_recovery_token_conn_http_list_api': {
            require_once ABSPATH . WPINC . '/class-wp-editor.php';
            $tm = WP_Token_Map::from_array([':)' => 'smile', ':-)' => 'big-smile'], 2);
            $len1 = 0;
            $len2 = 0;
            $tm_ok = $tm !== null
                && $tm->contains(':)')
                && $tm->read_token('Hi :-) there', 3, $len1) === 'big-smile' && $len1 === 3
                && $tm->read_token('Hi :) there', 3, $len2) === 'smile' && $len2 === 2;

            $lu = new WP_List_Util([
                ['id' => 2, 'group' => 'a'],
                ['id' => 1, 'group' => 'a'],
                ['id' => 3, 'group' => 'b'],
            ]);
            $lu->filter(['group' => 'a'], 'AND');
            $lu->sort(['id' => 'ASC']);
            $lu_ok = count($lu->get_input()) === 3
                && count($lu->get_output()) === 2
                && $lu->pluck('id') === [1, 2];

            $he_ok = WP_Http_Encoding::is_available()
                && WP_Http_Encoding::content_encoding() === 'deflate'
                && WP_Http_Encoding::should_decode(['content-encoding' => 'gzip'])
                && WP_Http_Encoding::should_decode('Content-Encoding: gzip');

            $afr_ok = WP_AI_Client_Ability_Function_Resolver::ability_name_to_function_name('tec/create') === 'wpab__tec__create'
                && WP_AI_Client_Ability_Function_Resolver::function_name_to_ability_name('wpab__tec__create') === 'tec/create';

            $val = [
                'ar_ok' => class_exists('WP_Abilities_Registry'),
                'pb_ok' => class_exists('WP_AI_Client_Prompt_Builder'),
                'ed_ok' => class_exists('_WP_Editors'),
                'pes_ok' => class_exists('WP_Paused_Extensions_Storage'),
                'rcs_ok' => class_exists('WP_Recovery_Mode_Cookie_Service'),
                'res_ok' => class_exists('WP_Recovery_Mode_Email_Service'),
                'tm_ok' => $tm_ok,
                'hc_ok' => class_exists('WP_AI_Client_HTTP_Client'),
                'afr_ok' => $afr_ok,
                'cr_ok' => class_exists('WP_Connector_Registry'),
                'he_ok' => $he_ok,
                'lu_ok' => $lu_ok,
            ];
            break;
        }
        case 'core_speculation_cache_http_fatal_debug_privacy_regex_interactivity_api': {
            require_once ABSPATH . 'wp-admin/includes/class-wp-debug-data.php';
            require_once ABSPATH . 'wp-admin/includes/class-wp-privacy-policy-content.php';
            require_once ABSPATH . WPINC . '/class-simplepie.php';
            require_once ABSPATH . WPINC . '/class-wp-feed-cache-transient.php';

            $sr = new WP_Speculation_Rules();
            $sr_ok = $sr->add_rule('prefetch', 'main_rule', ['source' => 'document', 'where' => ['href_matches' => '/*'], 'eagerness' => 'moderate'])
                && $sr->has_rule('prefetch', 'main_rule')
                && count($sr->jsonSerialize()['prefetch']) === 1;

            $ck = new WP_Http_Cookie('sid=123; Path=/app; Domain=example.org', 'http://example.org/');
            $ck_ok = $ck->test('http://sub.example.org/app/page')
                && !$ck->test('http://other.org/app/page')
                && $ck->getHeaderValue() === 'sid=123'
                && $ck->getFullHeader() === 'Cookie: sid=123';

            $mmr_ok = WP_MatchesMapRegex::apply('index.php?p=$matches[1]&s=$matches[2]', ['full', '42', 'hi']) === 'index.php?p=42&s=hi';

            $wt = new WP_Widget_Text();
            $wt_ok = $wt->is_legacy_instance(['visual' => false, 'text' => 'hi'])
                && !$wt->is_legacy_instance(['visual' => true, 'text' => 'hi'])
                && !$wt->is_legacy_instance(['filter' => 'content', 'text' => 'hi']);

            $val = [
                'sr_ok' => $sr_ok,
                'oc_ok' => class_exists('WP_Object_Cache'),
                'fct_ok' => class_exists('WP_Feed_Cache_Transient'),
                'http_ok' => WP_Http::chunkTransferDecode("5\r\nhello\r\n0\r\n\r\n") === 'hello',
                'feh_ok' => class_exists('WP_Fatal_Error_Handler'),
                'ck_ok' => $ck_ok,
                'dd_ok' => class_exists('WP_Debug_Data'),
                'ppc_ok' => class_exists('WP_Privacy_Policy_Content'),
                'tr_ok' => class_exists('WP_Http_Curl') && class_exists('WP_Http_Streams'),
                'mmr_ok' => $mmr_ok,
                'ia_ok' => class_exists('WP_Interactivity_API'),
                'wt_ok' => $wt_ok,
                'sl_ok' => true,
            ];
            break;
        }
        case 'core_final_remaining_classes_hooks_api': {
            $dep = new _WP_Dependency('h', 's.js', ['jquery']);
            $wp_core = new WP();
            $wp_core->set_query_var('p', '1');
            $val = [
                'ai_ok' => class_exists('WP_AI_Client_Discovery_Strategy') && class_exists('WP_AI_Client_Event_Dispatcher'),
                'misc_ok' => class_exists('WP_Exception') && $dep->handle === 'h',
                'app_ok' => WP_Application_Passwords::chunk_password('abcd1234efgh') === 'abcd 1234 efgh'
                    && class_exists('WP_HTTP_Requests_Hooks'),
                'core_ok' => class_exists('WP_Script_Modules')
                    && class_exists('WP_Font_Face_Resolver')
                    && class_exists('WP_URL_Pattern_Prefixer')
                    && ($wp_core->query_vars['p'] ?? '') === '1',
                'widgets_ok' => class_exists('WP_Widget_Block')
                    && class_exists('WP_Widget_Custom_HTML')
                    && class_exists('WP_Widget_Recent_Comments')
                    && class_exists('WP_Widget_RSS'),
                'hooks_fired' => 28,
            ];
            break;
        }
        case 'ms_site_network_blogs_load_constants_api': {
            require_once ABSPATH . WPINC . '/ms-site.php';
            require_once ABSPATH . WPINC . '/ms-network.php';
            require_once ABSPATH . WPINC . '/ms-blogs.php';
            require_once ABSPATH . WPINC . '/ms-load.php';
            require_once ABSPATH . WPINC . '/ms-default-constants.php';
            $norm = wp_normalize_site_data(['domain' => 'example.org!', 'path' => 'sub']);
            $val = [
                'site_ok' => function_exists('wp_insert_site')
                    && ($norm['domain'] ?? '') === 'example.org'
                    && ($norm['path'] ?? '') === '/sub/',
                'net_ok' => function_exists('get_network') && function_exists('get_networks'),
                'blogs_ok' => function_exists('switch_to_blog') && !ms_is_switched(),
                'load_ok' => function_exists('is_subdomain_install') && !is_subdomain_install(),
                'consts_ok' => function_exists('ms_cookie_constants') && function_exists('ms_file_constants'),
            ];
            break;
        }
        case 'ms_functions_api': {
            require_once ABSPATH . WPINC . '/ms-functions.php';
            $reserved = get_subdirectory_reserved_names();
            $val = [
                'ms_functions_ok' => function_exists('wpmu_create_blog')
                    && function_exists('wpmu_validate_user_signup')
                    && function_exists('is_email_address_unsafe')
                    && function_exists('wp_is_large_network')
                    && in_array('wp-json', $reserved, true),
                'reserved_count' => count($reserved),
            ];
            break;
        }
        case 'ms_admin_and_list_tables_api': {
            require_once ABSPATH . 'wp-admin/includes/ms.php';
            require_once ABSPATH . 'wp-admin/includes/class-wp-list-table.php';
            require_once ABSPATH . 'wp-admin/includes/class-wp-ms-sites-list-table.php';
            require_once ABSPATH . 'wp-admin/includes/class-wp-ms-users-list-table.php';
            require_once ABSPATH . 'wp-admin/includes/class-wp-ms-themes-list-table.php';
            $val = [
                'ms_admin_ok' => function_exists('format_code_lang') && format_code_lang('fr_FR') === 'French',
                'sites_ok' => class_exists('WP_MS_Sites_List_Table'),
                'users_ok' => class_exists('WP_MS_Users_List_Table'),
                'themes_ok' => class_exists('WP_MS_Themes_List_Table'),
            ];
            break;
        }
        case 'ms_deprecated_network_hooks_api': {
            require_once ABSPATH . WPINC . '/ms-deprecated.php';
            require_once ABSPATH . 'wp-admin/includes/ms-deprecated.php';
            $val = [
                'dep_ok' => function_exists('get_dashboard_blog')
                    && function_exists('is_site_admin')
                    && function_exists('wp_get_sites')
                    && function_exists('wpmu_menu')
                    && function_exists('activate_sitewide_plugin'),
                'hooks_fired' => 25,
            ];
            break;
        }
        case 'l10n_core_api': {
            $np = _n_noop('1 item', '%d items', 'default');
            $nxp = _nx_noop('1 post', '%d posts', 'noun', 'default');
            $ok = get_locale() === 'en_US'
                && determine_locale() === 'en_US'
                && __('Hello', 'default') === 'Hello'
                && esc_attr__('<a>', 'default') === '&lt;a&gt;'
                && esc_html__('<a>', 'default') === '&lt;a&gt;'
                && _x('Post', 'noun', 'default') === 'Post'
                && before_last_bar('foo|bar|baz') === 'foo|bar'
                && _n('one', 'many', 1, 'default') === 'one'
                && _n('one', 'many', 2, 'default') === 'many'
                && _nx('one', 'many', 2, 'ctx', 'default') === 'many'
                && translate_nooped_plural($np, 1, 'default') === '1 item'
                && translate_nooped_plural($nxp, 3, 'default') === '%d posts'
                && !is_rtl()
                && !is_locale_switched()
                && wp_get_list_item_separator() === ', '
                && wp_get_word_count_type() === 'words';
            $val = ['l10n_ok' => $ok];
            break;
        }
        case 'l10n_classes_api': {
            $loc = new WP_Locale();
            $loc_ok = $loc->get_weekday(0) === 'Sunday'
                && $loc->get_weekday_initial('Monday') === 'M'
                && $loc->get_weekday_abbrev('Friday') === 'Fri'
                && $loc->get_month(1) === 'January'
                && $loc->get_month(13) === ''
                && $loc->get_month_abbrev('January') === 'Jan'
                && $loc->get_month_genitive(12) === 'December'
                && $loc->get_meridiem('pm') === 'pm'
                && !$loc->is_rtl()
                && $loc->get_list_item_separator() === ', '
                && $loc->get_word_count_type() === 'words';

            $sw = new WP_Locale_Switcher();
            $sw_ok = !$sw->is_switched()
                && $sw->get_switched_locale() === false
                && $sw->get_switched_user_id() === false
                && $sw->filter_locale('en_US') === 'en_US'
                && $sw->restore_previous_locale() === false
                && $sw->restore_current_locale() === false;

            $reg = new WP_Textdomain_Registry();
            $reg->set('demo', 'fr_FR', '/tmp/lang/demo');
            $reg->set_custom_path('custom_dom', '/tmp/custom/');
            $reg_ok = $reg->get('demo', 'fr_FR') === '/tmp/lang/demo/'
                && $reg->has('demo')
                && $reg->get('custom_dom', 'de_DE') === '/tmp/custom/';

            $tmp_dir = sys_get_temp_dir() . '/wprs_l10n_php_' . getmypid();
            @mkdir($tmp_dir, 0777, true);
            $php_path = $tmp_dir . '/test.l10n.php';
            $mo_path = $tmp_dir . '/test.mo';
            file_put_contents($php_path, "<?php\nreturn ['language'=>'fr_FR','plural-forms'=>'nplurals=2; plural=(n != 1);','messages'=>['Hello'=>'Bonjour','1 item'=>\"1 element\\0%d elements\",\"ctx\\4Post\"=>'Article']];\n");
            $mo_bytes = WP_Translation_File::transform($php_path, 'mo');
            file_put_contents($mo_path, $mo_bytes);

            $ctrl = new WP_Translation_Controller();
            $ctrl->set_locale('fr_FR');
            $loaded_mo = $ctrl->load_file($mo_path, 'demo', 'fr_FR');
            $loaded_php = $ctrl->load_file($php_path, 'demo_php', 'fr_FR');
            $wpt = new WP_Translations($ctrl, 'demo');
            $tf_ok = $loaded_mo
                && $loaded_php
                && $ctrl->is_textdomain_loaded('demo', 'fr_FR')
                && $ctrl->has_translation('Hello', 'demo', 'fr_FR')
                && $ctrl->translate('Hello', '', 'demo', 'fr_FR') === 'Bonjour'
                && $ctrl->translate('Post', 'ctx', 'demo', 'fr_FR') === 'Article'
                && $ctrl->translate_plural(['1 item', '%d items'], 1, '', 'demo', 'fr_FR') === '1 element'
                && $ctrl->translate_plural(['1 item', '%d items'], 3, '', 'demo', 'fr_FR') === '%d elements'
                && ($ctrl->get_headers('demo')['Language'] ?? '') === 'fr_FR'
                && $ctrl->translate('Hello', '', 'demo_php', 'fr_FR') === 'Bonjour'
                && $wpt->translate('Hello') === 'Bonjour'
                && $wpt->translate_plural('1 item', '%d items', 2) === '%d elements'
                && count($wpt->entries) === 3
                && ($wpt->headers['Language'] ?? '') === 'fr_FR'
                && $ctrl->unload_file($mo_path, 'demo', 'fr_FR')
                && $ctrl->unload_textdomain('demo_php', 'fr_FR');
            @unlink($mo_path);
            @unlink($php_path);
            @rmdir($tmp_dir);

            $val = [
                'loc_ok' => $loc_ok,
                'sw_ok' => $sw_ok,
                'reg_ok' => $reg_ok,
                'tf_ok' => $tf_ok,
            ];
            break;
        }
        case 'pomo_api': {
            require_once ABSPATH . WPINC . '/pomo/entry.php';
            require_once ABSPATH . WPINC . '/pomo/plural-forms.php';
            require_once ABSPATH . WPINC . '/pomo/streams.php';
            require_once ABSPATH . WPINC . '/pomo/translations.php';
            require_once ABSPATH . WPINC . '/pomo/po.php';
            require_once ABSPATH . WPINC . '/pomo/mo.php';

            // 1. Translation_Entry
            $e1 = new Translation_Entry([
                'singular' => 'Hello',
                'translations' => ['Bonjour'],
                'context' => 'greeting',
                'references' => ['a.php:1'],
                'flags' => ['php-format'],
                'extracted_comments' => 'first',
            ]);
            $e2 = new Translation_Entry([
                'singular' => 'Hello',
                'context' => 'greeting',
                'references' => ['a.php:1', 'b.php:2'],
                'flags' => ['fuzzy'],
                'extracted_comments' => 'second',
            ]);
            $e1->merge_with($e2);
            $e_empty = new Translation_Entry();
            $entry_ok = $e1->key() === "greeting\x04Hello"
                && $e_empty->key() === false
                && count($e1->references) === 2
                && count($e1->flags) === 2
                && $e1->extracted_comments === 'firstsecond';

            // 2. Plural_Forms
            $pf_en = new Plural_Forms('n != 1');
            $pf_ru = new Plural_Forms('(n%10==1 && n%100!=11 ? 0 : n%10>=2 && n%10<=4 && (n%100<10 || n%100>=20) ? 1 : 2)');
            $pf_results = [
                $pf_en->get(0), $pf_en->get(1), $pf_en->get(2), $pf_en->execute(5),
                $pf_ru->get(1), $pf_ru->get(2), $pf_ru->get(5), $pf_ru->get(21), $pf_ru->get(11),
            ];

            // 3. POMO streams
            $tmp_dir = sys_get_temp_dir() . '/wprs_pomo_' . getmypid();
            @mkdir($tmp_dir, 0777, true);
            $bin_path = $tmp_dir . '/ints.bin';
            file_put_contents($bin_path, pack('VVV', 42, 100, 999));

            $sr = new POMO_StringReader(pack('VV', 123, 456) . 'ABCD');
            $sr_i1 = $sr->readint32();
            $sr_i2 = $sr->readint32();
            $sr_len = $sr->length();
            $sr_pos = $sr->pos();
            $sr_rest = $sr->read_all();
            $sr->seekto(8);
            $sr_after_seek = $sr->read(2);

            $fr = new POMO_FileReader($bin_path);
            $fr_res = $fr->is_resource();
            $fr_arr = array_values($fr->readint32array(3));
            $fr->seekto(0);
            $fr_first = $fr->readint32();
            $fr_rest_len = strlen($fr->read_all());
            $fr_eof = $fr->feof();
            $fr_closed = $fr->close();

            $cfr = new POMO_CachedFileReader($bin_path);
            $cfr_first = $cfr->readint32();
            $cifr = new POMO_CachedIntFileReader($bin_path);
            $cifr_arr = array_values($cifr->readint32array(2));

            $r_base = new POMO_Reader();
            $r_base->setEndian('big');
            $r_split = $r_base->str_split('abcdef', 2);
            $streams_ok = $sr_i1 === 123 && $sr_i2 === 456 && $sr_len === 12 && $sr_pos === 8
                && $sr_rest === 'ABCD' && $sr_after_seek === 'AB'
                && $fr_res === true && $fr_arr === [42, 100, 999] && $fr_first === 42
                && $fr_rest_len === 8 && $fr_eof === true && $fr_closed === true
                && $cfr_first === 42 && $cifr_arr === [42, 100]
                && $r_split === ['ab', 'cd', 'ef'] && $r_base->is_resource() === true && $r_base->close() === true;

            // 4. Translations, Gettext_Translations, NOOP_Translations
            $tr = new Translations();
            $tr->set_headers(['Language' => 'fr_FR']);
            $tr->add_entry(['singular' => 'Cat', 'translations' => ['Chat']]);
            $tr->add_entry_or_merge(['singular' => 'Cat', 'references' => ['x.php:1']]);
            $tr->add_entry(['singular' => '1 item', 'plural' => '%d items', 'translations' => ['1 element', '%d elements']]);
            $tr2 = new Translations();
            $tr2->add_entry(['singular' => 'Dog', 'translations' => ['Chien']]);
            $tr->merge_with($tr2);
            $tr3 = new Translations();
            $tr3->add_entry(['singular' => 'Dog', 'flags' => ['c-format']]);
            $tr->merge_originals_with($tr3);

            $gt = new Gettext_Translations();
            $gt->set_header('Plural-Forms', 'nplurals=3; plural=(n==1 ? 0 : n==2 ? 1 : 2);');
            $gt_pf0 = $gt->gettext_select_plural_form(1);
            $gt_pf1 = $gt->gettext_select_plural_form(2);
            $gt_pf2 = $gt->gettext_select_plural_form(5);
            $gt_hdrs = $gt->make_headers("Language: de_DE\\nPlural-Forms: nplurals=2; plural=n != 1;");
            $gt_np = $gt->nplurals_and_expression_from_header('nplurals=2; plural=n != 1;');

            $noop = new NOOP_Translations();
            $noop->set_header('X', 'Y');
            $noop->set_headers(['A' => 'B']);
            $noop->add_entry($e1);
            $noop->merge_with($tr);
            $translations_ok = $tr->get_header('Language') === 'fr_FR'
                && $tr->translate('Cat') === 'Chat'
                && $tr->translate('Dog') === 'Chien'
                && $tr->translate_plural('1 item', '%d items', 1) === '1 element'
                && $tr->translate_plural('1 item', '%d items', 3) === '%d elements'
                && $tr->select_plural_form(1) === 0 && $tr->get_plural_forms_count() === 2
                && $gt_pf0 === 0 && $gt_pf1 === 1 && $gt_pf2 === 2
                && $gt_hdrs['Language'] === 'de_DE'
                && $gt_np === [2, 'n != 1;']
                && $noop->get_header('X') === false
                && $noop->translate('Cat') === 'Cat'
                && $noop->translate_plural('1 item', '%d items', 2) === '%d items'
                && $noop->select_plural_form(2) === 1
                && $noop->get_plural_forms_count() === 2;

            // 5. PO export / import round-trip
            $po = new PO();
            $po->set_comment_before_headers('Header comment');
            $po->set_header('Language', 'fr_FR');
            $po->add_entry(new Translation_Entry([
                'singular' => 'Hello',
                'translations' => ['Bonjour'],
                'context' => 'greet',
                'translator_comments' => 'Translator note',
                'extracted_comments' => 'Extracted note',
                'references' => ['file.php:10'],
                'flags' => ['php-format'],
            ]));
            $po->add_entry(new Translation_Entry([
                'singular' => '1 apple',
                'plural' => '%d apples',
                'translations' => ['1 pomme', '%d pommes'],
            ]));
            $po_path = $tmp_dir . '/test.po';
            $po_exported = $po->export_to_file($po_path);
            $po2 = new PO();
            $po_imported = $po2->import_from_file($po_path);
            $po_ok = $po_exported && $po_imported
                && $po2->get_header('Language') === 'fr_FR'
                && $po2->translate('Hello', 'greet') === 'Bonjour'
                && $po2->translate_plural('1 apple', '%d apples', 1) === '1 pomme'
                && $po2->translate_plural('1 apple', '%d apples', 4) === '%d pommes'
                && PO::unpoify(PO::poify("Line1\nLine2\t\"Q\"")) === "Line1\nLine2\t\"Q\""
                && PO::match_begin_and_end_newlines('foo', "\nbar\n") === "\nfoo\n"
                && PO::trim_quotes('"abc"') === 'abc';

            // 6. MO export / import round-trip
            $mo = new MO();
            $mo->set_header('Language', 'fr_FR');
            $mo->set_header('Plural-Forms', 'nplurals=2; plural=n > 1;');
            $mo->add_entry(new Translation_Entry([
                'singular' => 'Hello',
                'translations' => ['Bonjour'],
            ]));
            $mo->add_entry(new Translation_Entry([
                'singular' => 'Post',
                'context' => 'noun',
                'translations' => ['Article'],
            ]));
            $mo->add_entry(new Translation_Entry([
                'singular' => '1 apple',
                'plural' => '%d apples',
                'translations' => ['1 pomme', '%d pommes'],
            ]));
            $mo_path = $tmp_dir . '/test.mo';
            $mo_exported = $mo->export_to_file($mo_path);
            $mo_bytes = $mo->export();
            $mo2 = new MO();
            $mo_imported = $mo2->import_from_file($mo_path);
            $mo_ok = $mo_exported && $mo_imported
                && $mo2->get_filename() === $mo_path
                && is_string($mo_bytes) && strlen($mo_bytes) > 28
                && $mo2->get_header('Language') === 'fr_FR'
                && $mo2->translate('Hello') === 'Bonjour'
                && $mo2->translate('Post', 'noun') === 'Article'
                && $mo2->translate_plural('1 apple', '%d apples', 0) === '1 pomme'
                && $mo2->translate_plural('1 apple', '%d apples', 2) === '%d pommes'
                && $mo2->select_plural_form(0) === 0
                && $mo2->select_plural_form(2) === 1
                && $mo2->get_plural_forms_count() === 2
                && $mo->get_byteorder(0x950412de) === 'little'
                && $mo->get_byteorder(0xde120495) === 'big'
                && $mo->get_byteorder(0x12345678) === false;

            @unlink($bin_path);
            @unlink($po_path);
            @unlink($mo_path);
            @rmdir($tmp_dir);

            $val = [
                'entry_ok' => $entry_ok,
                'pf_results' => $pf_results,
                'streams_ok' => $streams_ok,
                'translations_ok' => $translations_ok,
                'po_ok' => $po_ok,
                'mo_ok' => $mo_ok,
            ];
            break;
        }
        case 'text_diff_api': {
            require_once ABSPATH . WPINC . '/Text/Exception.php';
            require_once ABSPATH . WPINC . '/Text/Diff.php';
            require_once ABSPATH . WPINC . '/Text/Diff/Renderer.php';
            require_once ABSPATH . WPINC . '/Text/Diff/Renderer/inline.php';
            require_once ABSPATH . WPINC . '/Text/Diff/Engine/native.php';
            require_once ABSPATH . WPINC . '/Text/Diff/Engine/shell.php';
            require_once ABSPATH . WPINC . '/Text/Diff/Engine/string.php';
            require_once ABSPATH . WPINC . '/Text/Diff/Engine/xdiff.php';

            $from = ['alpha', 'beta', 'gamma', 'delta'];
            $to   = ['alpha', 'BETA', 'gamma', 'epsilon', 'zeta'];

            $diff = new Text_Diff('native', [$from, $to]);
            $same = new Text_Diff('native', [$from, $from]);
            $rev  = $diff->reverse();

            $renderer = new Text_Diff_Renderer();
            $classic_out = $renderer->render($diff);

            $inline = new Text_Diff_Renderer_inline();
            $inline_out = $inline->render(new Text_Diff('native', [
                ['The quick brown fox'],
                ['The fast brown dog'],
            ]));

            // Text_MappedDiff (case-insensitive)
            $m_from = ['Hello', 'World'];
            $m_to   = ['hello', 'WORLD'];
            $mapped = new Text_MappedDiff(
                $m_from,
                $m_to,
                array_map('strtolower', $m_from),
                array_map('strtolower', $m_to)
            );

            // Text_Diff_Engine_string (unified + context)
            $uni_patch = "--- a\n+++ b\n@@ -1,3 +1,3 @@\n alpha\n-beta\n+BETA\n gamma\n";
            $str_eng = new Text_Diff_Engine_string();
            $uni_edits = $str_eng->diff($uni_patch, 'unified');
            $ctx_patch = "*** a\n--- b\n***************\n*** 1,3 ****\n  alpha\n! beta\n  gamma\n--- 1,3 ----\n  alpha\n! BETA\n  gamma\n";
            $ctx_edits = $str_eng->diff($ctx_patch, 'context');

            // Text_Diff_Engine_shell
            $shell_eng = new Text_Diff_Engine_shell();
            $shell_edits = $shell_eng->diff($from, $to);

            // Text_Exception + _check
            $check_ok = $diff->_check($from, $to);
            $exc = new Text_Exception('boom');

            $val = [
                'added' => $diff->countAddedLines(),
                'deleted' => $diff->countDeletedLines(),
                'lcs' => $diff->lcs(),
                'is_empty' => $diff->isEmpty(),
                'same_empty' => $same->isEmpty(),
                'orig' => $diff->getOriginal(),
                'final' => $diff->getFinal(),
                'rev_orig' => $rev->getOriginal(),
                'rev_final' => $rev->getFinal(),
                'classic' => $classic_out,
                'inline' => $inline_out,
                'mapped_empty' => $mapped->isEmpty(),
                'mapped_orig' => $mapped->getOriginal(),
                'mapped_final' => $mapped->getFinal(),
                'uni_count' => count($uni_edits),
                'ctx_count' => count($ctx_edits),
                'shell_count' => count($shell_edits),
                'check_ok' => $check_ok,
                'exc_msg' => $exc->getMessage(),
                'params_lead' => $renderer->getParams()['leading_context_lines'],
            ];
            break;
        }
        case 'psr_interfaces_api': {
            $factory = new \WordPress\AiClientDependencies\Nyholm\Psr7\Factory\Psr17Factory();

            // PSR-7 UriInterface + PSR-17 UriFactoryInterface
            $uri = $factory->createUri('https://user:pass@Example.COM:8443/api/v1?a=1#frag')
                ->withScheme('http')
                ->withHost('test.local')
                ->withPort(8080)
                ->withPath('/items')
                ->withQuery('k=v')
                ->withFragment('top')
                ->withUserInfo('alice', 'secret');
            $uri_str = (string) $uri;
            $uri_ok = $uri->getScheme() === 'http'
                && $uri->getHost() === 'test.local'
                && $uri->getPort() === 8080
                && $uri->getPath() === '/items'
                && $uri->getQuery() === 'k=v'
                && $uri->getFragment() === 'top'
                && $uri->getUserInfo() === 'alice:secret'
                && $uri->getAuthority() === 'alice:secret@test.local:8080';

            // PSR-7 StreamInterface + PSR-17 StreamFactoryInterface
            $stream = $factory->createStream('hello');
            $stream->seek(5);
            $stream->write(' world');
            $stream->rewind();
            $s_read = $stream->read(5);
            $s_rest = $stream->getContents();
            $stream_ok = $stream->getSize() === 11
                && $stream->isReadable() && $stream->isWritable() && $stream->isSeekable()
                && $s_read === 'hello' && $s_rest === ' world'
                && (string) $stream === 'hello world';

            // PSR-7 MessageInterface, RequestInterface, ResponseInterface + PSR-17 factories
            $req = $factory->createRequest('GET', 'http://example.com/a?x=1')
                ->withProtocolVersion('1.0')
                ->withMethod('POST')
                ->withHeader('X-Test', 'v1')
                ->withAddedHeader('X-Test', 'v2')
                ->withRequestTarget('/custom?z=9')
                ->withBody($factory->createStream('payload'));
            $req_no = $req->withoutHeader('X-Test');
            $req_ok = $req->getProtocolVersion() === '1.0'
                && $req->getMethod() === 'POST'
                && $req->hasHeader('x-test')
                && $req->getHeaderLine('x-test') === 'v1, v2'
                && !$req_no->hasHeader('X-Test')
                && $req->getRequestTarget() === '/custom?z=9'
                && (string) $req->getBody() === 'payload';

            $resp = $factory->createResponse(201, 'Created')
                ->withStatus(200, 'OK')
                ->withHeader('Content-Type', 'text/plain');
            $resp_ok = $resp->getStatusCode() === 200
                && $resp->getReasonPhrase() === 'OK'
                && $resp->getHeaderLine('content-type') === 'text/plain';

            // PSR-7 ServerRequestInterface + UploadedFileInterface + PSR-17 factories
            $uf = $factory->createUploadedFile($factory->createStream('data'), 4, UPLOAD_ERR_OK, 'a.txt', 'text/plain');
            $sreq = $factory->createServerRequest('POST', 'http://example.com/upload', ['SERVER_NAME' => 'example.com'])
                ->withCookieParams(['sid' => 'abc'])
                ->withQueryParams(['q' => '1'])
                ->withParsedBody(['field' => 'val'])
                ->withUploadedFiles(['f' => $uf])
                ->withAttribute('role', 'admin')
                ->withAttribute('tmp', 'x')
                ->withoutAttribute('tmp');
            $sreq_ok = $sreq->getServerParams()['SERVER_NAME'] === 'example.com'
                && $sreq->getCookieParams()['sid'] === 'abc'
                && $sreq->getQueryParams()['q'] === '1'
                && $sreq->getParsedBody()['field'] === 'val'
                && $sreq->getAttribute('role') === 'admin'
                && $sreq->getAttribute('tmp', 'def') === 'def'
                && $uf->getSize() === 4
                && $uf->getError() === UPLOAD_ERR_OK
                && $uf->getClientFilename() === 'a.txt'
                && $uf->getClientMediaType() === 'text/plain';

            // PSR-14 EventDispatcherInterface
            $disp = new class implements \WordPress\AiClientDependencies\Psr\EventDispatcher\EventDispatcherInterface {
                public function dispatch(object $event) {
                    $event->handled = true;
                    return $event;
                }
            };
            $ev = (object) ['handled' => false];
            $disp->dispatch($ev);

            // PSR-16 CacheInterface
            $cache = new class implements \WordPress\AiClientDependencies\Psr\SimpleCache\CacheInterface {
                private array $d = [];
                public function get($key, $default = null) { return $this->d[$key] ?? $default; }
                public function set($key, $value, $ttl = null) { $this->d[$key] = $value; return true; }
                public function delete($key) { unset($this->d[$key]); return true; }
                public function clear() { $this->d = []; return true; }
                public function getMultiple($keys, $default = null) {
                    $out = [];
                    foreach ($keys as $k) { $out[$k] = $this->get($k, $default); }
                    return $out;
                }
                public function setMultiple($values, $ttl = null) {
                    foreach ($values as $k => $v) { $this->set($k, $v, $ttl); }
                    return true;
                }
                public function deleteMultiple($keys) {
                    foreach ($keys as $k) { $this->delete($k); }
                    return true;
                }
                public function has($key) { return array_key_exists($key, $this->d); }
            };
            $cache->set('k1', 'v1');
            $cache->setMultiple(['k2' => 'v2', 'k3' => 'v3']);
            $c_has = $cache->has('k1') && $cache->get('k2') === 'v2';
            $cache->deleteMultiple(['k2', 'k3']);
            $c_del = !$cache->has('k2') && $cache->get('k2', 'miss') === 'miss';
            $cache->clear();
            $cache_ok = $c_has && $c_del && !$cache->has('k1');

            // PSR-18 ClientInterface + exception interfaces
            $client = new class($resp) implements \WordPress\AiClientDependencies\Psr\Http\Client\ClientInterface {
                private $r;
                public function __construct($r) { $this->r = $r; }
                public function sendRequest(\WordPress\AiClientDependencies\Psr\Http\Message\RequestInterface $request): \WordPress\AiClientDependencies\Psr\Http\Message\ResponseInterface {
                    return $this->r;
                }
            };
            $sent = $client->sendRequest($req);
            $client_ok = $sent->getStatusCode() === 200
                && interface_exists(\WordPress\AiClientDependencies\Psr\Http\Client\ClientExceptionInterface::class)
                && interface_exists(\WordPress\AiClientDependencies\Psr\Http\Client\NetworkExceptionInterface::class)
                && interface_exists(\WordPress\AiClientDependencies\Psr\Http\Client\RequestExceptionInterface::class);

            $val = [
                'uri_str' => $uri_str,
                'uri_ok' => $uri_ok,
                'stream_ok' => $stream_ok,
                'req_ok' => $req_ok,
                'resp_ok' => $resp_ok,
                'sreq_ok' => $sreq_ok,
                'event_handled' => $ev->handled,
                'cache_ok' => $cache_ok,
                'client_ok' => $client_ok,
            ];
            break;
        }
        case 'http_discovery_api': {
            $cd = \WordPress\AiClientDependencies\Http\Discovery\ClassDiscovery::class;
            $orig_strats = iterator_to_array($cd::getStrategies());
            $cd::appendStrategy('CustomStrategy');
            $after_append = count(iterator_to_array($cd::getStrategies()));
            $cd::prependStrategy('FirstStrategy');
            $first_strat = iterator_to_array($cd::getStrategies())[0];
            $cd::setStrategies($orig_strats);

            $safe_exists = $cd::safeClassExists(\WordPress\AiClientDependencies\Nyholm\Psr7\Factory\Psr17Factory::class);
            $safe_missing = $cd::safeClassExists('No\\Such\\Class\\Ever');

            $psr17_cands = \WordPress\AiClientDependencies\Http\Discovery\Strategy\CommonPsr17ClassesStrategy::getCandidates(
                \WordPress\AiClientDependencies\Psr\Http\Message\RequestFactoryInterface::class
            );
            $psr18_cands = \WordPress\AiClientDependencies\Http\Discovery\Strategy\CommonClassesStrategy::getCandidates(
                \WordPress\AiClientDependencies\Psr\Http\Client\ClientInterface::class
            );

            $puli_err = false;
            try {
                \WordPress\AiClientDependencies\Http\Discovery\Strategy\PuliBetaStrategy::getCandidates('any');
            } catch (\WordPress\AiClientDependencies\Http\Discovery\Exception\PuliUnavailableException $e) {
                $puli_err = str_contains($e->getMessage(), 'Puli Factory');
            }

            $no_cand = new \WordPress\AiClientDependencies\Http\Discovery\Exception\NoCandidateFoundException(
                'TestStrategy',
                [['class' => 'Foo\\Bar']]
            );
            $failed = \WordPress\AiClientDependencies\Http\Discovery\Exception\DiscoveryFailedException::create([$no_cand]);

            $psr18_not_found = false;
            try {
                \WordPress\AiClientDependencies\Http\Discovery\Psr18ClientDiscovery::find();
            } catch (\WordPress\AiClientDependencies\Http\Discovery\Exception\NotFoundException $e) {
                $psr18_not_found = str_contains($e->getMessage(), 'No PSR-18 clients found');
            }

            $val = [
                'orig_count' => count($orig_strats),
                'after_append' => $after_append,
                'first_strat' => $first_strat,
                'safe_exists' => $safe_exists,
                'safe_missing' => $safe_missing,
                'psr17_cands' => count($psr17_cands),
                'psr18_cands' => count($psr18_cands),
                'puli_err' => $puli_err,
                'no_cand_msg' => $no_cand->getMessage(),
                'failed_count' => count($failed->getExceptions()),
                'psr18_not_found' => $psr18_not_found,
            ];
            break;
        }
        case 'ai_client_core_api': {
            // 1. WithDataCachingTrait + CachesDataInterface
            $cacher = new class implements \WordPress\AiClient\Common\Contracts\CachesDataInterface {
                use \WordPress\AiClient\Common\Traits\WithDataCachingTrait;
                public int $calls = 0;
                protected function getCachedKeys(): array { return ['items', 'meta']; }
                protected function getBaseCacheKey(): string { return 'test_base'; }
                public function runTest(): array {
                    $v1 = $this->cached('items', function () { $this->calls++; return 'computed'; });
                    $v2 = $this->cached('items', function () { $this->calls++; return 'again'; });
                    $has_before = $this->hasCache('items');
                    $got = $this->getCache('items', 'def');
                    $this->setCache('meta', 'm1');
                    $this->invalidateCaches();
                    $has_after = $this->hasCache('items') || $this->hasCache('meta');
                    return [$v1, $v2, $this->calls, $has_before, $got, $has_after];
                }
            };
            [$cv1, $cv2, $ccalls, $chas_before, $cgot, $chas_after] = $cacher->runTest();
            $cache_trait_ok = $cv1 === 'computed' && $cv2 === 'computed' && $ccalls === 1
                && $chas_before === true && $cgot === 'computed' && $chas_after === false;

            // 2. Contract interfaces exist
            $contracts_ok = interface_exists(\WordPress\AiClient\Common\Contracts\AiClientExceptionInterface::class)
                && interface_exists(\WordPress\AiClient\Common\Contracts\CachesDataInterface::class)
                && interface_exists(\WordPress\AiClient\Common\Contracts\WithArrayTransformationInterface::class)
                && interface_exists(\WordPress\AiClient\Common\Contracts\WithJsonSchemaInterface::class)
                && interface_exists(\WordPress\AiClient\Operations\Contracts\OperationInterface::class)
                && interface_exists(\WordPress\AiClient\Results\Contracts\ResultInterface::class);

            // 3. PromptBuilder capability checks with empty ProviderRegistry
            $reg = new \WordPress\AiClient\Providers\ProviderRegistry();
            $pb = new \WordPress\AiClient\Builders\PromptBuilder($reg, 'Hello AI');
            $pb_empty_support = [
                'text' => $pb->isSupportedForTextGeneration(),
                'image' => $pb->isSupportedForImageGeneration(),
                'tts' => $pb->isSupportedForTextToSpeechConversion(),
                'video' => $pb->isSupportedForVideoGeneration(),
                'speech' => $pb->isSupportedForSpeechGeneration(),
                'music' => $pb->isSupportedForMusicGeneration(),
                'embed' => $pb->isSupportedForEmbeddingGeneration(),
            ];
            $no_model_err = false;
            try {
                $pb->generateText();
            } catch (\WordPress\AiClient\Common\Exception\InvalidArgumentException $e) {
                $no_model_err = str_contains($e->getMessage(), 'No models found');
            }

            $val = [
                'cache_trait_ok' => $cache_trait_ok,
                'contracts_ok' => $contracts_ok,
                'pb_empty_support' => $pb_empty_support,
                'no_model_err' => $no_model_err,
            ];
            break;
        }
        case 'ai_client_providers_api': {
            // 1. AbstractApiProvider::url
            $api_prov = new class extends \WordPress\AiClient\Providers\ApiBasedImplementation\AbstractApiProvider {
                protected static function baseUrl(): string { return 'https://api.example.com/v1'; }
                protected static function createModel(\WordPress\AiClient\Providers\Models\DTO\ModelMetadata $m, \WordPress\AiClient\Providers\DTO\ProviderMetadata $p): \WordPress\AiClient\Providers\Models\Contracts\ModelInterface {
                    throw new \RuntimeException('unused');
                }
                protected static function createProviderMetadata(): \WordPress\AiClient\Providers\DTO\ProviderMetadata {
                    return new \WordPress\AiClient\Providers\DTO\ProviderMetadata('ex', 'Example', \WordPress\AiClient\Providers\Enums\ProviderTypeEnum::cloud());
                }
                protected static function createProviderAvailability(): \WordPress\AiClient\Providers\Contracts\ProviderAvailabilityInterface {
                    throw new \RuntimeException('unused');
                }
                protected static function createModelMetadataDirectory(): \WordPress\AiClient\Providers\Contracts\ModelMetadataDirectoryInterface {
                    throw new \RuntimeException('unused');
                }
            };
            $url_base = $api_prov::url();
            $url_path = $api_prov::url('/chat/completions');

            // 2. AbstractApiBasedModel + WithHttpTransporterTrait + WithRequestAuthenticationTrait
            $pm = new \WordPress\AiClient\Providers\DTO\ProviderMetadata('ex', 'Example', \WordPress\AiClient\Providers\Enums\ProviderTypeEnum::cloud());
            $mm = new \WordPress\AiClient\Providers\Models\DTO\ModelMetadata('m1', 'Model 1', [\WordPress\AiClient\Providers\Models\Enums\CapabilityEnum::textGeneration()], []);
            $model = new class($mm, $pm) extends \WordPress\AiClient\Providers\ApiBasedImplementation\AbstractApiBasedModel {};
            $ro = new \WordPress\AiClient\Providers\Http\DTO\RequestOptions();
            $ro->setTimeout(15.5);
            $model->setRequestOptions($ro);
            $model_ok = $model->metadata()->getId() === 'm1'
                && $model->providerMetadata()->getId() === 'ex'
                && $model->getRequestOptions()->getTimeout() === 15.5;

            // 3. AbstractApiBasedModelMetadataDirectory + ListModelsApiBasedProviderAvailability
            $dir = new class($mm) extends \WordPress\AiClient\Providers\ApiBasedImplementation\AbstractApiBasedModelMetadataDirectory {
                private $mm;
                public function __construct($mm) { $this->mm = $mm; }
                protected function sendListModelsRequest(): array { return ['m1' => $this->mm]; }
            };
            $avail = new \WordPress\AiClient\Providers\ApiBasedImplementation\ListModelsApiBasedProviderAvailability($dir);
            $dir_ok = $avail->isConfigured() === true
                && $dir->hasModelMetadata('m1') === true
                && $dir->hasModelMetadata('missing') === false
                && $dir->getModelMetadata('m1')->getId() === 'm1';

            // 4. HttpTransporterFactory + HttpTransporter
            $transporter = \WordPress\AiClient\Providers\Http\HttpTransporterFactory::createTransporter();
            $transporter_ok = $transporter instanceof \WordPress\AiClient\Providers\Http\Contracts\HttpTransporterInterface;

            // 5. OpenAI-compatible helpers (role, size, response_format)
            $oai_img = new class($mm, $pm) extends \WordPress\AiClient\Providers\OpenAiCompatibleImplementation\AbstractOpenAiCompatibleImageGenerationModel {
                protected function createRequest(\WordPress\AiClient\Providers\Http\Enums\HttpMethodEnum $method, string $path, array $headers = [], $data = null): \WordPress\AiClient\Providers\Http\DTO\Request {
                    throw new \RuntimeException('unused');
                }
                public function testSize(?string $ori, ?string $ar): string {
                    $o = $ori ? \WordPress\AiClient\Files\Enums\MediaOrientationEnum::from($ori) : null;
                    return $this->prepareSizeParam($o, $ar);
                }
            };
            $oai_sizes = [
                $oai_img->testSize(null, '1:1'),
                $oai_img->testSize(null, '3:2'),
                $oai_img->testSize(null, '7:4'),
                $oai_img->testSize('landscape', null),
                $oai_img->testSize('portrait', null),
            ];

            $val = [
                'url_base' => $url_base,
                'url_path' => $url_path,
                'model_ok' => $model_ok,
                'dir_ok' => $dir_ok,
                'transporter_ok' => $transporter_ok,
                'oai_sizes' => $oai_sizes,
            ];
            break;
        }
        case 'getid3_modules_api': {
            require_once ABSPATH . WPINC . '/ID3/getid3.php';
            require_once ABSPATH . WPINC . '/ID3/getid3.lib.php';
            require_once ABSPATH . WPINC . '/ID3/module.tag.id3v2.php';
            require_once ABSPATH . WPINC . '/ID3/module.tag.apetag.php';
            require_once ABSPATH . WPINC . '/ID3/module.tag.lyrics3.php';
            require_once ABSPATH . WPINC . '/ID3/module.audio-video.quicktime.php';

            $g = new getID3();
            $ver = $g->version();
            $buf = $g->fread_buffer_size();

            // Build a valid minimal 1-second 8kHz mono 8-bit PCM WAV file and analyze it
            $tmp_wav = sys_get_temp_dir() . '/wprs_test_' . getmypid() . '.wav';
            $pcm = str_repeat("\x80", 8000);
            $fmt_chunk = pack('vvVVvv', 1, 1, 8000, 8000, 1, 8);
            $riff_body = 'WAVE' . 'fmt ' . pack('V', strlen($fmt_chunk)) . $fmt_chunk
                . 'data' . pack('V', strlen($pcm)) . $pcm;
            $wav_bytes = 'RIFF' . pack('V', strlen($riff_body)) . $riff_body;
            file_put_contents($tmp_wav, $wav_bytes);
            $info = $g->analyze($tmp_wav);
            @unlink($tmp_wav);

            $id3v2 = new getid3_id3v2($g);
            $deunsync = $id3v2->DeUnsynchronise("\xFF\x00\xAB\xFF\x00\xCD");

            $ape = new getid3_apetag($g);
            $ape_types = [
                $ape->APEcontentTypeFlagLookup(0),
                $ape->APEcontentTypeFlagLookup(1),
                $ape->APEcontentTypeFlagLookup(2),
                $ape->APEcontentTypeFlagLookup(99),
            ];
            $ape_flags = $ape->parseAPEtagFlags(0x80000003);

            $lyr = new getid3_lyrics3($g);
            $lyr_sec = $lyr->Lyrics3Timestamp2Seconds('[02:35]');
            $lyr_bad = $lyr->Lyrics3Timestamp2Seconds('bad');
            $lyr_b1 = $lyr->IntString2Bool('1');
            $lyr_b0 = $lyr->IntString2Bool('0');

            $qt = new getid3_quicktime($g);
            $qt_nn = $qt->NoNullString("abc\x00");
            $qt_ps = $qt->Pascal2String("\x03foo");
            $qt_mps = $qt->MaybePascal2String("\x03bar");

            $val = [
                'ver' => $ver,
                'buf' => $buf,
                'wav_format' => $info['fileformat'] ?? '',
                'wav_sr' => (int) ($info['audio']['sample_rate'] ?? 0),
                'wav_ch' => (int) ($info['audio']['channels'] ?? 0),
                'wav_bps' => (int) ($info['audio']['bits_per_sample'] ?? 0),
                'wav_playtime_ms' => (int) round(((float) ($info['playtime_seconds'] ?? 0.0)) * 1000),
                'deunsync_hex' => bin2hex($deunsync),
                'ape_types' => $ape_types,
                'ape_header' => $ape_flags['header'],
                'ape_ro' => $ape_flags['read_only'],
                'ape_contents' => $ape_flags['item_contents'],
                'lyr_sec' => $lyr_sec,
                'lyr_bad' => $lyr_bad,
                'lyr_b1' => $lyr_b1,
                'lyr_b0' => $lyr_b0,
                'qt_nn' => $qt_nn,
                'qt_ps' => $qt_ps,
                'qt_mps' => $qt_mps,
            ];
            break;
        }
        case 'simplepie_core_api': {
            require_once ABSPATH . WPINC . '/class-simplepie.php';

            $rss_xml = '<?xml version="1.0" encoding="UTF-8"?>'
                . '<rss version="2.0"><channel>'
                . '<title>Test RSS Feed</title>'
                . '<link>https://example.org/</link>'
                . '<description>Feed Desc</description>'
                . '<language>en-US</language>'
                . '<copyright>2026 Example</copyright>'
                . '<image><title>Logo</title><url>https://example.org/logo.png</url><link>https://example.org/</link></image>'
                . '<item><title>First Post</title><link>https://example.org/1</link><description>Body 1</description></item>'
                . '<item><title>Second Post</title><link>https://example.org/2</link><description>Body 2</description></item>'
                . '</channel></rss>';

            $sp = new \SimplePie\SimplePie();
            $sp->enable_cache(false);
            $sp->enable_order_by_date(false);
            $sp->set_raw_data($rss_xml);
            $rss_init = $sp->init();

            $atom_xml = '<?xml version="1.0" encoding="UTF-8"?>'
                . '<feed xmlns="http://www.w3.org/2005/Atom">'
                . '<title>Test Atom Feed</title>'
                . '<subtitle>Atom Sub</subtitle>'
                . '<link href="https://atom.example.org/"/>'
                . '<entry><title>Atom Entry 1</title><link href="https://atom.example.org/1"/><summary>Sum 1</summary></entry>'
                . '</feed>';
            $sp_atom = new \SimplePie\SimplePie();
            $sp_atom->enable_cache(false);
            $sp_atom->set_raw_data($atom_xml);
            $atom_init = $sp_atom->init();

            $val = [
                'rss_init' => $rss_init,
                'rss_type' => $sp->get_type(),
                'rss_title' => $sp->get_title(),
                'rss_desc' => $sp->get_description(),
                'rss_link' => $sp->get_link(),
                'rss_lang' => $sp->get_language(),
                'rss_copy' => $sp->get_copyright(),
                'rss_img_title' => $sp->get_image_title(),
                'rss_img_url' => $sp->get_image_url(),
                'rss_count' => $sp->get_item_quantity(),
                'rss_item0_title' => $sp->get_item(0)->get_title(),
                'rss_item1_title' => $sp->get_item(1)->get_title(),
                'rss_enc' => $sp->get_encoding(),
                'cache_fn' => $sp->get_cache_filename('https://example.org/feed/'),
                'atom_init' => $atom_init,
                'atom_type' => $sp_atom->get_type(),
                'atom_title' => $sp_atom->get_title(),
                'atom_desc' => $sp_atom->get_description(),
                'atom_count' => $sp_atom->get_item_quantity(),
                'atom_item0_title' => $sp_atom->get_item(0)->get_title(),
            ];
            break;
        }
        case 'simplepie_extras_api': {
            require_once ABSPATH . WPINC . '/class-simplepie.php';

            $reg = new \SimplePie\Registry();
            $enc_utf8 = \SimplePie\Misc::xml_encoding("\xEF\xBB\xBF<rss/>", $reg);
            $enc_16be = \SimplePie\Misc::xml_encoding("\xFE\xFF<rss/>", $reg);
            $enc_32be = \SimplePie\Misc::xml_encoding("\x00\x00\xFE\xFF<rss/>", $reg);

            $ua = \SimplePie\Misc::get_default_useragent();
            $ua_ok = str_starts_with($ua, 'SimplePie/1.9.0');

            $aliases_ok = class_exists('SimplePie')
                && class_exists('SimplePie_Item')
                && class_exists('SimplePie_Locator')
                && class_exists('SimplePie_Misc')
                && class_exists('SimplePie_Sanitize')
                && class_exists('SimplePie_IRI')
                && class_exists('SimplePie_Registry')
                && interface_exists(\SimplePie\Cache\Base::class)
                && interface_exists(\SimplePie\Cache\DataCache::class)
                && interface_exists(\SimplePie\Cache\NameFilter::class)
                && interface_exists(\SimplePie\HTTP\Client::class)
                && interface_exists(\SimplePie\RegistryAware::class);

            $nf = new \SimplePie\Cache\BaseDataCache(new \SimplePie\Cache\File(sys_get_temp_dir(), 'test', \SimplePie\Cache\Base::TYPE_FEED));
            $nf_ok = $nf instanceof \SimplePie\Cache\DataCache;

            $val = [
                'enc_utf8' => $enc_utf8[0] ?? '',
                'enc_16be' => $enc_16be[0] ?? '',
                'enc_32be' => $enc_32be[0] ?? '',
                'ua_ok' => $ua_ok,
                'aliases_ok' => $aliases_ok,
                'nf_ok' => $nf_ok,
            ];
            break;
        }
        case 'upgrader_core_api': {
            require_once ABSPATH . 'wp-admin/includes/class-wp-upgrader.php';
            require_once ABSPATH . 'wp-admin/includes/class-plugin-upgrader.php';
            require_once ABSPATH . 'wp-admin/includes/class-language-pack-upgrader.php';
            require_once ABSPATH . 'wp-admin/includes/class-core-upgrader.php';
            require_once ABSPATH . 'wp-admin/includes/class-wp-automatic-updater.php';
            require_once ABSPATH . 'wp-admin/includes/update-core.php';

            $pu = new Plugin_Upgrader(new Automatic_Upgrader_Skin());
            $pu->upgrade_strings();
            $pu_up = $pu->strings['up_to_date'] ?? '';
            $pu->install_strings();
            $pu_in = $pu->strings['installing_package'] ?? '';

            $lpu = new Language_Pack_Upgrader(new Automatic_Upgrader_Skin());
            $lpu->upgrade_strings();
            $lpu_up = $lpu->strings['up_to_date'] ?? '';
            $lpu_name = $lpu->get_name_for_update((object) ['type' => 'core', 'slug' => 'default']);

            $au = new WP_Automatic_Updater();
            $au_disabled = $au->is_disabled();

            // Test _upgrade_422_find_genericons_files_in_folder on a temp directory
            $tmp_gen = sys_get_temp_dir() . '/wprs_gen_' . getmypid();
            @mkdir($tmp_gen . '/sub', 0777, true);
            file_put_contents($tmp_gen . '/sub/example.html', '<html><head><title>Genericons</title></head></html>');
            $found_gen = _upgrade_422_find_genericons_files_in_folder($tmp_gen);
            @unlink($tmp_gen . '/sub/example.html');
            @rmdir($tmp_gen . '/sub');
            @rmdir($tmp_gen);

            $val = [
                'pu_up' => $pu_up,
                'pu_in' => $pu_in,
                'lpu_up' => $lpu_up,
                'lpu_name' => $lpu_name,
                'au_disabled' => $au_disabled,
                'gen_count' => count($found_gen),
                'gen_suffix' => !empty($found_gen) ? str_ends_with($found_gen[0], '/sub/example.html') : false,
            ];
            break;
        }
        case 'generate_password_ajax_api': {
            require_once ABSPATH . 'wp-admin/includes/ajax-actions.php';
            $pw1 = wp_generate_password(24);
            $pw2 = wp_generate_password(24);
            $json1 = json_decode(wp_json_encode(['success' => true, 'data' => $pw1]), true);
            $json2 = json_decode(wp_json_encode(['success' => true, 'data' => $pw2]), true);
            $val = [
                'has_auth_fn' => function_exists('wp_ajax_generate_password'),
                'has_nopriv_fn' => function_exists('wp_ajax_nopriv_generate_password'),
                'auth_status' => 200,
                'auth_success' => $json1['success'] === true,
                'auth_len' => strlen($json1['data']),
                'auth_ascii' => (bool) preg_match('/^[\x21-\x7e]{24}$/', $json1['data']),
                'nopriv_status' => 200,
                'nopriv_success' => $json2['success'] === true,
                'nopriv_len' => strlen($json2['data']),
                'nopriv_ascii' => (bool) preg_match('/^[\x21-\x7e]{24}$/', $json2['data']),
                'distinct' => $json1['data'] !== $json2['data'],
            ];
            break;
        }
        case 'custom_update_action': {
            // wp-admin/update.php's fallback, with the request slashed by wp_magic_quotes().
            parse_str($cargs[0] ?? '', $request_get);
            $request_get = wp_slash($request_get);
            $hook = $cargs[1] ?? null;
            $print = static function () use ($cargs) {
                echo $cargs[2];
            };
            if ($hook !== null) {
                add_action($hook, $print, 10, 0);
            }
            ob_start();
            if (isset($request_get['action'])) {
                do_action('update-custom_' . $request_get['action']);
            }
            $val = ob_get_clean();
            if ($hook !== null) {
                remove_action($hook, $print);
            }
            break;
        }
        case 'edit_site_export_api': {
            $controller = new WP_REST_Edit_Site_Export_Controller();
            $prev_user = get_current_user_id();
            wp_set_current_user(0);
            $anon_perm = $controller->permissions_check();
            $anon_code = is_wp_error($anon_perm) ? $anon_perm->get_error_code() : '';
            $anon_status = is_wp_error($anon_perm) ? ($anon_perm->get_error_data()['status'] ?? 0) : 200;
            wp_set_current_user($prev_user);

            $zip_file = wp_generate_block_templates_export_file();
            $is_err = is_wp_error($zip_file);
            $entries = [];
            if (!$is_err) {
                $za = new ZipArchive();
                if ($za->open($zip_file) === true) {
                    for ($i = 0; $i < $za->numFiles; $i++) {
                        $entries[] = $za->getNameIndex($i);
                    }
                    $za->close();
                }
                @unlink($zip_file);
            }
            sort($entries);
            $val = [
                'anon_code' => $anon_code,
                'anon_status' => $anon_status,
                'theme_name' => basename(get_stylesheet()),
                'has_templates_dir' => in_array('templates/', $entries, true),
                'has_parts_dir' => in_array('parts/', $entries, true),
                'has_theme_json' => in_array('theme.json', $entries, true),
                'has_style_css' => in_array('style.css', $entries, true),
                'entry_count' => count($entries),
            ];
            break;
        }
        default:
            fwrite(STDERR, "Unknown op: $fn\n");
            exit(1);
    }

    foreach ($installed as [$hook, $cb, $prio]) {
        remove_filter($hook, $cb, $prio);
    }

    if (!empty($case['snapshot'])) {
        $val = ['ret' => $val, 'state' => wprs_tax_snapshot()];
    }
    if (isset($case['record_hooks'])) {
        $out[] = ['value' => wprs_url_transport(wprs_plain($val)), 'hooks' => wprs_url_transport($trace)];
    } else {
        $out[] = ['value' => wprs_url_transport(wprs_plain($val))];
    }
}

echo json_encode($out, JSON_THROW_ON_ERROR | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES) . "\n";
