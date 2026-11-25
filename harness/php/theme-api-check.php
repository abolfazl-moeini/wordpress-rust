<?php
// theme.php oracle, compared with `wprs theme-api-check`. Each program sets the
// theme options, refreshes the template globals, and replays its calls. File
// system paths are normalised to the notional ABSPATH '/' that wprs uses.
$input = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$suite = $input['suite'];
$programs = $input['programs'];
add_filter('doing_it_wrong_trigger_error', '__return_false');
remove_all_filters('site_url');
remove_all_filters('home_url');
function wprs_theme_norm($value) {
    if (is_string($value)) {
        return str_replace(untrailingslashit(WP_CONTENT_DIR), '/wp-content', $value);
    }
    if (is_array($value)) { return array_map('wprs_theme_norm', $value); }
    return $value;
}
function wprs_theme_supports_program(array $program): array {
    $GLOBALS['_wp_theme_features'] = [];
    $results = [];
    foreach ($program['ops'] as $c) {
        switch ($c['op']) {
            case 'add':
                $r = add_theme_support($c['feature'], ...$c['args']);
                $r = false === $r ? false : null;
                break;
            case 'remove': $r = remove_theme_support($c['feature']); break;
            case 'current': $r = current_theme_supports($c['feature'], ...$c['args']); break;
            case 'get': $r = get_theme_support($c['feature'], ...$c['args']); break;
            case 'dump': $r = $GLOBALS['_wp_theme_features']; break;
            default: $r = '__skip__';
        }
        $results[] = $r;
    }
    return $results;
}
function wprs_theme_plain($value) {
    if ($value instanceof WP_Theme) { return ['theme', $value->get_stylesheet()]; }
    if ($value instanceof WP_Error) { return ['error', $value->get_error_code(), $value->get_error_message()]; }
    if (is_object($value)) { return '<callable>'; }
    if (is_array($value)) { return array_map('wprs_theme_plain', $value); }
    return $value;
}
function wprs_theme_features_program(array $program): array {
    $GLOBALS['_wp_registered_theme_features'] = null;
    $results = [];
    foreach ($program['ops'] as $c) {
        switch ($c['op']) {
            case 'initial': create_initial_theme_features(); $r = null; break;
            case 'register': $r = register_theme_feature($c['feature'], $c['args']); break;
            case 'get': $r = get_registered_theme_feature($c['feature']); break;
            case 'all': $r = get_registered_theme_features(); break;
            default: $r = '__skip__';
        }
        $results[] = wprs_theme_plain($r);
    }
    return $results;
}
function wprs_theme_mods_program(array $program): array {
    $GLOBALS['_wp_theme_features'] = [];
    $slug = get_option('stylesheet');
    delete_option("theme_mods_$slug");
    delete_option('mods_' . wp_get_theme()->get('Name'));
    $results = [];
    foreach ($program['ops'] as $c) {
        switch ($c['op']) {
            case 'add_support': add_theme_support($c['feature'], ...$c['args']); $r = null; break;
            case 'set': $r = set_theme_mod($c['name'], $c['value']); break;
            case 'remove': $r = remove_theme_mod($c['name']); break;
            case 'remove_all': $r = remove_theme_mods(); break;
            case 'get': $r = get_theme_mod($c['name'], $c['default']); break;
            case 'mods': $r = get_theme_mods(); break;
            case 'get_header_textcolor': $r = get_header_textcolor(); break;
            case 'display_header_text': $r = display_header_text(); break;
            case 'has_header_image': $r = has_header_image(); break;
            case 'get_header_image': $r = get_header_image(); break;
            case 'is_random_header_image': $r = is_random_header_image($c['type']); break;
            case 'get_background_image': $r = get_background_image(); break;
            case 'get_background_color': $r = get_background_color(); break;
            case 'get_random_header_image': $r = get_random_header_image(); break;
            case 'header_textcolor': ob_start(); header_textcolor(); $r = ob_get_clean(); break;
            case 'header_image': ob_start(); header_image(); $r = ob_get_clean(); break;
            case 'background_image': ob_start(); background_image(); $r = ob_get_clean(); break;
            case 'background_color': ob_start(); background_color(); $r = ob_get_clean(); break;
            default: $r = '__skip__';
        }
        $results[] = wprs_theme_plain($r);
    }
    return $results;
}
function wprs_theme_object_program(array $program): array {
    $t = wp_get_theme($program['slug']);
    $results = [];
    foreach ($program['ops'] as $c) {
        switch ($c['op']) {
            case 'errors': $r = $t->errors(); break;
            case 'exists': $r = $t->exists(); break;
            case 'parent': $r = $t->parent(); break;
            case 'get_stylesheet': $r = $t->get_stylesheet(); break;
            case 'get_template': $r = $t->get_template(); break;
            case 'get_theme_root': $r = $t->get_theme_root(); break;
            case 'get_theme_root_uri': $r = $t->get_theme_root_uri(); break;
            case 'get_stylesheet_directory': $r = $t->get_stylesheet_directory(); break;
            case 'get_template_directory': $r = $t->get_template_directory(); break;
            case 'get_stylesheet_directory_uri': $r = $t->get_stylesheet_directory_uri(); break;
            case 'get_template_directory_uri': $r = $t->get_template_directory_uri(); break;
            case 'is_block_theme': $r = $t->is_block_theme(); break;
            case 'get_block_template_folders': $r = $t->get_block_template_folders(); break;
            case 'is_allowed': $r = $t->is_allowed(); break;
            case 'to_string': $r = (string) $t; break;
            case 'core_default_theme': $r = WP_Theme::get_core_default_theme(); break;
            case 'get': $r = $t->get($c['header']); break;
            case 'display': $r = $t->display($c['header'], $c['markup']); break;
            case 'offset_get': $r = $t->offsetGet($c['key']); break;
            case 'offset_exists': $r = $t->offsetExists($c['key']); break;
            case 'magic_get': $r = $t->__get($c['key']); break;
            case 'isset': $r = $t->__isset($c['key']); break;
            case 'get_screenshot': $r = $t->get_screenshot($c['uri']); break;
            case 'get_file_path': $r = $t->get_file_path($c['file']); break;
            case 'cache_delete': $t->cache_delete(); $r = null; break;
            case 'offset_set': $t->offsetSet('Name', 'x'); $r = null; break;
            case 'offset_unset': $t->offsetUnset('Name'); $r = null; break;
            case 'load_textdomain': $r = $t->load_textdomain(); break;
            case 'network_disable_theme': WP_Theme::network_disable_theme(['twentytwentyfive']); $r = null; break;
            case 'network_enable_theme': WP_Theme::network_enable_theme(['twentytwentyfive']); $r = null; break;
            default: $r = '__skip__';
        }
        $results[] = wprs_theme_norm(wprs_theme_plain($r));
    }
    return $results;
}
function wprs_theme_active_program(array $program): array {
    foreach ($program['setup'] as $name => $value) { update_option($name, $value); }
    wp_set_template_globals();
    $results = [];
    foreach ($program['ops'] as $c) {
        switch ($c['op']) {
            case 'wp_is_block_theme': $r = wp_is_block_theme(); break;
            case 'validate_current_theme': $r = wp_get_theme()->exists() ? validate_current_theme() : '__skip__'; break;
            case 'validate_theme_requirements': $r = validate_theme_requirements($c['slug']); break;
            case 'wp_get_themes': $r = array_keys(wp_get_themes(['errors' => $c['errors']])); break;
            case 'wp_get_themes_sorted':
                $themes = wp_get_themes(['errors' => $c['errors']]);
                WP_Theme::sort_by_name($themes);
                $r = array_keys($themes);
                break;
            case 'register_theme_directory': $r = register_theme_directory($c['dir']); break;
            case 'wp_theme_get_element_class_name': $r = wp_theme_get_element_class_name($c['element']); break;
            case 'wp_clean_themes_cache':
                set_site_transient('update_themes', 'x', 100);
                wp_clean_themes_cache($c['clear']);
                $r = get_site_transient('update_themes');
                break;
            default: $r = '__skip__';
        }
        $results[] = wprs_theme_norm(wprs_theme_plain($r));
    }
    return $results;
}
class Wprs_Wpdb_Probe extends wpdb {
    public function probe_table_charset($table) { return $this->get_table_charset($table); }
}
function wprs_general_program(array $program): array {
    $results = [];
    foreach ($program['ops'] as $c) {
        switch ($c['op']) {
            case 'helper':
                ob_start();
                switch ($c['fn']) {
                    case '__checked_selected_helper': $r = __checked_selected_helper($c['helper'], $c['current'], $c['display'], $c['type']); break;
                    case 'wp_readonly': $r = wp_readonly($c['helper'], $c['current'], $c['display']); break;
                    case 'checked': $r = checked($c['helper'], $c['current'], $c['display']); break;
                    case 'selected': $r = selected($c['helper'], $c['current'], $c['display']); break;
                    default: $r = disabled($c['helper'], $c['current'], $c['display']);
                }
                $echo = ob_get_clean();
                $r = [$r, $echo];
                break;
            case 'jit':
                _custom_header_background_just_in_time();
                $r = [get_theme_support('custom-header'), get_theme_support('custom-background'), has_action('wp_head', '_custom_background_cb')];
                remove_action('wp_head', '_custom_background_cb');
                break;
            case 'theme_files':
                $theme = wp_get_theme($c['stylesheet']);
                $r = [$theme->get_post_templates(), $theme->get_page_templates(null, $c['post_type'])];
                break;
            case 'loader':
                $hooks = ['wp_default_scripts', 'wp_default_styles', 'print_scripts_array', 'print_styles_array', 'script_loader_src',
                          'script_loader_tag', 'style_loader_src', 'style_loader_tag', 'wp_script_attributes', 'wp_inline_script_attributes'];
                $saved_hooks = [];
                foreach ($hooks as $h) { $saved_hooks[$h] = $GLOBALS['wp_filter'][$h] ?? null; unset($GLOBALS['wp_filter'][$h]); }
                $saved_globals = [$GLOBALS['wp_scripts'] ?? null, $GLOBALS['wp_styles'] ?? null];
                $GLOBALS['wp_scripts'] = new WP_Scripts();
                $GLOBALS['wp_styles'] = new WP_Styles();
                foreach (['wp_scripts' => ['/wp-admin/js/', '/wp-includes/js/'], 'wp_styles' => ['/wp-admin/', '/wp-includes/css/']] as $g => $dirs) {
                    $GLOBALS[$g]->base_url = 'http://base.test';
                    $GLOBALS[$g]->content_url = 'http://base.test/wp-content';
                    $GLOBALS[$g]->default_version = '7.1.4';
                    $GLOBALS[$g]->default_dirs = $dirs;
                }
                foreach ($c['register'] as $reg) {
                    $d = 'script' === $reg[0] ? $GLOBALS['wp_scripts'] : $GLOBALS['wp_styles'];
                    $d->add($reg[1], $reg[2], $reg[3], $reg[4]);
                    if ($reg[5]) { $d->enqueue($reg[1]); }
                }
                $saved_actions = $GLOBALS['wp_actions']['wp_print_styles'] ?? null;
                $rows = [];
                foreach ($c['steps'] as $s) {
                    ob_start();
                    $v = null;
                    switch ($s[0]) {
                        case 'datepicker': wp_localize_jquery_ui_datepicker(); break;
                        case 'jit': wp_just_in_time_script_localization(); break;
                        case 'classic': wp_enqueue_classic_theme_styles(); break;
                        case 'format': wp_enqueue_editor_format_library_assets(); break;
                        case 'directory': wp_enqueue_editor_block_directory_assets(); break;
                        case 'should': $v = wp_should_load_block_editor_scripts_and_styles(); break;
                        case 'code_editor':
                            $saved_user = get_current_user_id();
                            wp_set_current_user($s[2]);
                            $v = wp_enqueue_code_editor($s[1]);
                            wp_set_current_user($saved_user);
                            break;
                        case 'thickbox':
                            if ($s[1]) {
                                $GLOBALS['current_screen'] = new class() { public function in_admin($admin = null) { return empty($admin) || 'network' === $admin; } };
                            }
                            add_thickbox();
                            unset($GLOBALS['current_screen']);
                            $v = has_action('admin_head', '_thickbox_path_admin_subfolder');
                            remove_action('admin_head', '_thickbox_path_admin_subfolder');
                            break;
                        case 'admin_css':
                            if ($s[3]) { $GLOBALS['wp_actions']['wp_print_styles'] = 1; } else { unset($GLOBALS['wp_actions']['wp_print_styles']); }
                            wp_admin_css($s[1], $s[2]);
                            break;
                    }
                    $rows[] = [$v, ob_get_clean()];
                }
                if (null === $saved_actions) { unset($GLOBALS['wp_actions']['wp_print_styles']); } else { $GLOBALS['wp_actions']['wp_print_styles'] = $saved_actions; }
                $state = [];
                foreach (['scripts' => $GLOBALS['wp_scripts'], 'styles' => $GLOBALS['wp_styles']] as $k => $d) {
                    $reg = [];
                    foreach ($d->registered as $h => $o) { $reg[] = [$h, $o->src, $o->deps, $o->ver, $o->args, $o->extra]; }
                    $state[$k] = [$reg, array_values($d->queue), $d->done];
                }
                $GLOBALS['wp_scripts'] = $saved_globals[0];
                $GLOBALS['wp_styles'] = $saved_globals[1];
                foreach ($saved_hooks as $h => $v) { if (null === $v) { unset($GLOBALS['wp_filter'][$h]); } else { $GLOBALS['wp_filter'][$h] = $v; } }
                $r = ['rows' => $rows, 'state' => $state];
                break;
            case 'vars':
                // vars.php's request block, run from the pinned file for this $_SERVER.
                static $vars_code = null;
                if (null === $vars_code) {
                    $file = file_get_contents(ABSPATH . WPINC . '/vars.php');
                    $from = strpos($file, '// On which page are we?');
                    $head = substr($file, 0, strpos($file, 'function wp_is_mobile'));
                    $to = strrpos($head, '/**');
                    $vars_code = 'global $pagenow, $is_lynx, $is_gecko, $is_winIE, $is_macIE, $is_opera, $is_NS4, $is_safari, $is_chrome, $is_iphone, $is_IE, $is_edge, $is_apache, $is_IIS, $is_iis7, $is_nginx, $is_caddy; '
                        . substr($file, $from, $to - $from);
                }
                $saved_server = $_SERVER;
                $saved_cookie = $_COOKIE;
                foreach (['PHP_SELF' => 'php_self', 'HTTP_USER_AGENT' => 'ua', 'SERVER_SOFTWARE' => 'software', 'HTTP_SEC_CH_UA_MOBILE' => 'mobile_hint'] as $k => $f) {
                    if (null === $c[$f]) { unset($_SERVER[$k]); } else { $_SERVER[$k] = $c[$f]; }
                }
                $_COOKIE = $c['cookies'];
                if ($c['area']) {
                    $GLOBALS['current_screen'] = new class($c['area']) {
                        public $area;
                        public function __construct($area) { $this->area = $area; }
                        public function in_admin($admin = null) { return empty($admin) ? true : ($admin === $this->area); }
                    };
                } else {
                    unset($GLOBALS['current_screen']);
                }
                $saved_user = get_current_user_id();
                wp_set_current_user($c['user']);
                unset($GLOBALS['_updated_user_settings'], $GLOBALS['wp_rich_edit']);
                (static function () use ($vars_code) { eval($vars_code); })();
                $globals = [];
                foreach (['pagenow', 'is_lynx', 'is_gecko', 'is_winIE', 'is_macIE', 'is_opera', 'is_NS4', 'is_safari', 'is_chrome', 'is_iphone', 'is_IE', 'is_edge', 'is_apache', 'is_IIS', 'is_iis7', 'is_nginx', 'is_caddy'] as $g) {
                    $globals[$g] = $GLOBALS[$g];
                }
                unset($GLOBALS['current_screen']);
                $mobile = wp_is_mobile();
                $rich = user_can_richedit();
                unset($GLOBALS['wp_rich_edit']);
                $editor = wp_default_editor();
                ob_start();
                wp_meta();
                $meta = ob_get_clean();
                $saved_filter = $GLOBALS['wp_filter']['wp_default_scripts'] ?? null;
                unset($GLOBALS['wp_filter']['wp_default_scripts']);
                $saved_scripts = $GLOBALS['wp_scripts'] ?? null;
                $GLOBALS['wp_scripts'] = new WP_Scripts();
                $GLOBALS['wp_scripts']->add('customize-loader', '/wp-includes/js/customize-loader.js');
                if (null !== $c['loader_data']) { $GLOBALS['wp_scripts']->add_data('customize-loader', 'data', $c['loader_data']); }
                _wp_customize_loader_settings();
                $loader = $GLOBALS['wp_scripts']->get_data('customize-loader', 'data');
                $GLOBALS['wp_scripts'] = $saved_scripts;
                if (null !== $saved_filter) { $GLOBALS['wp_filter']['wp_default_scripts'] = $saved_filter; }
                wp_set_current_user($saved_user);
                $_SERVER = $saved_server;
                $_COOKIE = $saved_cookie;
                unset($GLOBALS['_updated_user_settings'], $GLOBALS['wp_rich_edit']);
                $r = [$globals, $mobile, $rich, $editor, $meta, $loader];
                break;
            case 'default_supports':
                // Start from no support: the boot already ran it once.
                foreach (['post-thumbnails', 'responsive-embeds', 'editor-styles', 'html5', 'automatic-feed-links'] as $f) {
                    remove_theme_support($f);
                }
                _add_default_theme_supports();
                $r = [];
                foreach (['post-thumbnails', 'responsive-embeds', 'editor-styles', 'html5', 'automatic-feed-links'] as $f) {
                    $r[$f] = get_theme_support($f);
                }
                foreach (['should_load_separate_core_block_assets', 'should_load_block_assets_on_demand'] as $h) {
                    $r[$h] = has_filter($h, '__return_true');
                }
                break;
            case 'cattpl':
                $plain = static function ($v) use (&$plain) {
                    if (is_wp_error($v)) { return ['error', $v->get_error_code()]; }
                    if (is_object($v)) { return ['object', $plain(get_object_vars($v))]; }
                    if (is_array($v)) { $o = []; foreach ($v as $k => $x) { $o[$k] = $plain($x); } return $o; }
                    if (is_float($v)) { return ['float', $v]; }
                    return $v;
                };
                $obj = static function ($v) {
                    return is_array($v) ? (object) $v : $v;
                };
                $objs = static function ($v) use ($obj) {
                    return is_array($v) ? array_map($obj, $v) : $v;
                };
                $rows = [];
                foreach ($c['steps'] as $s) {
                    ob_start();
                    switch ($s[0]) {
                        case 'link': $v = get_category_link($s[1]); break;
                        case 'tag_link': $v = get_tag_link($s[1]); break;
                        case 'parents': $v = get_category_parents($s[1], $s[2], $s[3], $s[4]); break;
                        case 'term_parents': $v = get_term_parents_list($s[1], $s[2], $s[3]); break;
                        case 'get_category': $v = get_the_category($s[1]); break;
                        case 'by_id': $v = get_the_category_by_ID($s[1]); break;
                        case 'cat_list': $v = get_the_category_list($s[1], $s[2], $s[3]); break;
                        case 'the_category': $v = the_category($s[1], $s[2], $s[3]); break;
                        case 'in_category': $v = in_category($s[1], $s[2]); break;
                        case 'cat_desc': $v = category_description($s[1]); break;
                        case 'tag_desc': $v = tag_description($s[1]); break;
                        case 'term_desc': $v = term_description($s[1]); break;
                        case 'terms': $v = get_the_terms($s[1], $s[2]); break;
                        case 'term_list': $v = get_the_term_list($s[1], $s[2], $s[3], $s[4], $s[5]); break;
                        case 'tags': $v = get_the_tags($s[1]); break;
                        case 'tag_list': $v = get_the_tag_list($s[1], $s[2], $s[3], $s[4]); break;
                        case 'the_terms': $v = the_terms($s[1], $s[2], $s[3], $s[4], $s[5]); break;
                        case 'has_category': $v = has_category($s[1], $s[2]); break;
                        case 'has_tag': $v = has_tag($s[1], $s[2]); break;
                        case 'has_term': $v = has_term($s[1], $s[2], $s[3]); break;
                        case 'scale': $v = default_topic_count_scale($s[1]); break;
                        case 'name_sort': $v = _wp_object_name_sort_cb($obj($s[1]), $obj($s[2])); break;
                        case 'count_sort': $v = _wp_object_count_sort_cb($obj($s[1]), $obj($s[2])); break;
                        case 'cloud': $v = wp_generate_tag_cloud($objs($s[1]), $s[2]); break;
                        case 'walk': $v = walk_category_tree($objs($s[1]), $s[2], $s[3]); break;
                        case 'walk_dropdown': $v = walk_category_dropdown_tree($objs($s[1]), $s[2], $s[3]); break;
                        case 'paged_walk':
                            $w = 'list' === $s[5] ? new Walker_Category() : new Walker_CategoryDropdown();
                            $v = [$w->paged_walk($objs($s[1]), $s[2], $s[3], $s[4], $s[6]), $w->max_pages, $w->get_number_of_root_elements($objs($s[1]))];
                            break;
                    }
                    $rows[] = [$plain($v), ob_get_clean()];
                }
                $r = $rows;
                break;
            case 'wpdb':
                global $wpdb;
                $db = new Wprs_Wpdb_Probe(DB_USER, DB_PASSWORD, DB_NAME, DB_HOST);
                $db->field_types = $wpdb->field_types;
                $db->suppress_errors(true);
                $db->show_errors = false;
                $dec = static function ($v) use (&$dec) {
                    if (is_array($v) && 1 === count($v) && isset($v['hex'])) { return hex2bin($v['hex']); }
                    return is_array($v) ? array_map($dec, $v) : $v;
                };
                $plain = static function ($v) use (&$plain) {
                    if (is_string($v) && !mb_check_encoding($v, 'UTF-8')) { return ['hex', bin2hex($v)]; }
                    if (is_wp_error($v)) { return ['error', $v->get_error_code()]; }
                    if (is_object($v)) { return ['object', $plain((array) $v)]; }
                    if (is_array($v)) { $o = []; foreach ($v as $k => $x) { $o[$k] = $plain($x); } return $o; }
                    return $v;
                };
                $rows = [];
                foreach ($c['steps'] as $s) {
                    $s = $dec($s);
                    switch ($s[0]) {
                        case 'query': $v = $db->query($s[1]); break;
                        case 'insert': $v = $db->insert($s[1], $s[2], $s[3]); break;
                        case 'replace': $v = $db->replace($s[1], $s[2], $s[3]); break;
                        case 'update': $v = $db->update($s[1], $s[2], $s[3], $s[4], $s[5]); break;
                        case 'delete': $v = $db->delete($s[1], $s[2], $s[3]); break;
                        case 'get_var': $v = $db->get_var($s[1], $s[2], $s[3]); break;
                        case 'get_row': $v = $db->get_row($s[1], $s[2], $s[3]); break;
                        case 'get_col': $v = $db->get_col($s[1], $s[2]); break;
                        case 'get_results': $v = $db->get_results($s[1], $s[2]); break;
                        case 'table_charset': $v = $db->probe_table_charset($s[1]); break;
                        case 'col_charset': $v = $db->get_col_charset($s[1], $s[2]); break;
                        case 'col_length': $v = $db->get_col_length($s[1], $s[2]); break;
                        case 'strip_col': $v = $db->strip_invalid_text_for_column($s[1], $s[2], $s[3]); break;
                    }
                    $rows[] = [$plain($v), $plain($db->last_query), $plain(str_replace(DB_NAME, 'DB', $db->last_error)), (int) $db->insert_id, (int) $db->rows_affected, (int) $db->num_rows];
                }
                $db->close();
                $r = $rows;
                break;
            case 'cron':
                $plain = static function ($v) {
                    if (is_wp_error($v)) { return ['error', $v->get_error_code(), $v->get_error_message()]; }
                    if (is_object($v)) { return ['object', (array) $v]; }
                    return $v;
                };
                $filters = [];
                $rows = [];
                foreach ($c['steps'] as $s) {
                    switch ($s[0]) {
                        case 'set_cron': update_option('cron', $s[1], true); $v = null; break;
                        case 'single': $v = wp_schedule_single_event($s[1], $s[2], $s[3], $s[4]); break;
                        case 'event': $v = wp_schedule_event($s[1], $s[2], $s[3], $s[4], $s[5]); break;
                        case 'reschedule': $v = wp_reschedule_event($s[1], $s[2], $s[3], $s[4], $s[5]); break;
                        case 'unschedule': $v = wp_unschedule_event($s[1], $s[2], $s[3], $s[4]); break;
                        case 'clear': $v = wp_clear_scheduled_hook($s[1], $s[2], $s[3]); break;
                        case 'unschedule_hook': $v = wp_unschedule_hook($s[1], $s[2]); break;
                        case 'get_event': $v = wp_get_scheduled_event($s[1], $s[2], $s[3]); break;
                        case 'next': $v = wp_next_scheduled($s[1], $s[2]); break;
                        case 'get_schedule': $v = wp_get_schedule($s[1], $s[2]); break;
                        case 'ready': $v = wp_get_ready_cron_jobs(); break;
                        case 'schedules': $v = wp_get_schedules(); break;
                        case 'get_array': $v = _get_cron_array(); break;
                        case 'dump': $v = get_option('cron'); break;
                        case 'filter':
                            $value = 'wp_error' === $s[2] ? new WP_Error('x', 'y') : $s[2];
                            remove_all_filters($s[1]);
                            if (null !== $s[2]) { add_filter($s[1], static fn() => $value); }
                            $filters[] = $s[1];
                            $v = null;
                            break;
                    }
                    $rows[] = $plain($v);
                }
                foreach ($filters as $h) { remove_all_filters($h); }
                $r = $rows;
                break;
            case 'modules':
                $saved_scripts = $GLOBALS['wp_scripts'] ?? null;
                $saved_default = $GLOBALS['wp_filter']['wp_default_scripts'] ?? null;
                unset($GLOBALS['wp_filter']['wp_default_scripts']);
                $GLOBALS['wp_scripts'] = null;
                $data_hooks = [];
                $m = new WP_Script_Modules();
                $rows = [];
                foreach ($c['steps'] as $s) {
                    ob_start();
                    $v = null;
                    switch ($s[0]) {
                        case 'register': $m->register($s[1], $s[2], $s[3], $s[4], $s[5]); break;
                        case 'enqueue': $m->enqueue($s[1], $s[2], $s[3], $s[4], $s[5]); break;
                        case 'dequeue': $m->dequeue($s[1]); break;
                        case 'deregister': $m->deregister($s[1]); break;
                        case 'set_fetchpriority': $v = $m->set_fetchpriority($s[1], $s[2]); break;
                        case 'set_in_footer': $v = $m->set_in_footer($s[1], $s[2]); break;
                        case 'set_translations': $v = $m->set_translations($s[1], $s[2]); break;
                        case 'get_queue': $v = $m->get_queue(); break;
                        case 'get_registered': $v = $m->get_registered($s[1]); break;
                        case 'data':
                            $value = $s[2];
                            $data_hooks[] = "script_module_data_{$s[1]}";
                            remove_all_filters("script_module_data_{$s[1]}");
                            add_filter("script_module_data_{$s[1]}", static fn() => $value);
                            break;
                        case 'classic':
                            if (!($GLOBALS['wp_scripts'] instanceof WP_Scripts)) { $GLOBALS['wp_scripts'] = new WP_Scripts(); }
                            $GLOBALS['wp_scripts']->add($s[1], '/x.js', $s[2]);
                            $GLOBALS['wp_scripts']->add_data($s[1], 'module_dependencies', $s[3]);
                            if ($s[4]) { $GLOBALS['wp_scripts']->enqueue($s[1]); }
                            break;
                        case 'print':
                            switch ($s[1]) {
                                case 'import_map': $m->print_import_map(); break;
                                case 'head': $m->print_head_enqueued_script_modules(); break;
                                case 'enqueued': $m->print_enqueued_script_modules(); break;
                                case 'preloads': $m->print_script_module_preloads(); break;
                                case 'data': $m->print_script_module_data(); break;
                                case 'a11y': $m->print_a11y_script_module_html(); break;
                                default: $m->print_script_module_translations();
                            }
                            break;
                    }
                    $rows[] = [wprs_theme_plain($v), ob_get_clean()];
                }
                foreach ($data_hooks as $h) { remove_all_filters($h); }
                $GLOBALS['wp_scripts'] = $saved_scripts;
                if (null !== $saved_default) { $GLOBALS['wp_filter']['wp_default_scripts'] = $saved_default; }
                $r = ['rows' => $rows];
                break;
            case 'deps':
                $hooks = ['wp_default_scripts', 'wp_default_styles', 'print_scripts_array', 'print_styles_array', 'script_loader_src',
                          'script_loader_tag', 'style_loader_src', 'style_loader_tag', 'wp_script_attributes', 'wp_inline_script_attributes'];
                $saved_hooks = [];
                foreach ($hooks as $h) { $saved_hooks[$h] = $GLOBALS['wp_filter'][$h] ?? null; unset($GLOBALS['wp_filter'][$h]); }
                $d = 'scripts' === $c['kind'] ? new WP_Scripts() : new WP_Styles();
                // _print_scripts() and _print_styles() read the globals.
                $saved_globals = [$GLOBALS['wp_scripts'] ?? null, $GLOBALS['wp_styles'] ?? null];
                $GLOBALS['scripts' === $c['kind'] ? 'wp_scripts' : 'wp_styles'] = $d;
                $d->base_url = 'http://base.test';
                $d->content_url = 'http://base.test/wp-content';
                $d->default_version = '7.1.4';
                $d->default_dirs = 'scripts' === $c['kind'] ? ['/wp-admin/js/', '/wp-includes/js/'] : ['/wp-admin/', '/wp-includes/css/'];
                $rows = [];
                foreach ($c['steps'] as $s) {
                    ob_start();
                    switch ($s[0]) {
                        case 'add': $v = $d->add($s[1], $s[2], $s[3], $s[4], $s[5]); break;
                        case 'enqueue': $d->enqueue($s[1]); $v = null; break;
                        case 'dequeue': $d->dequeue($s[1]); $v = null; break;
                        case 'remove': $d->remove($s[1]); $v = null; break;
                        case 'add_data': $v = $d->add_data($s[1], $s[2], $s[3]); break;
                        case 'get_data': $v = $d->get_data($s[1], $s[2]); break;
                        case 'localize': $v = @$d->localize($s[1], $s[2], $s[3]); break;
                        case 'add_inline_script': $v = $d->add_inline_script($s[1], $s[2], $s[3]); break;
                        case 'add_inline_style': $v = $d->add_inline_style($s[1], $s[2]); break;
                        case 'set_translations': $v = $d->set_translations($s[1], $s[2]); break;
                        case 'query': $v = $d->query($s[1], $s[2]); $v = is_object($v) ? true : $v; break;
                        case 'do_items': $v = $d->do_items($s[1], $s[2]); break;
                        case 'do_head_items': $v = $d->do_head_items(); break;
                        case 'do_footer_items': $v = $d->do_footer_items(); break;
                        case 'print_extra_script': $v = $d->print_extra_script($s[1], $s[2]); break;
                        case 'get_inline_script_data': $v = $d->get_inline_script_data($s[1], $s[2]); break;
                        case 'get_inline_script_tag': $v = $d->get_inline_script_tag($s[1], $s[2]); break;
                        case 'print_inline_style': $v = $d->print_inline_style($s[1], $s[2]); break;
                        case 'get_etag': $v = $d->get_etag($s[1]); break;
                        case 'all_deps': $v = $d->all_deps($s[1], $s[2], $s[3]); break;
                        case 'reset': $d->reset(); $v = null; break;
                        case 'print_concat': if ('scripts' === $c['kind']) { _print_scripts(); } else { _print_styles(); } $v = null; break;
                        case 'set': $d->{$s[1]} = $s[2]; $v = null; break;
                    }
                    $rows[] = [wprs_theme_plain($v), ob_get_clean()];
                }
                $state = ['queue' => array_values($d->queue), 'to_do' => array_values($d->to_do), 'done' => $d->done, 'groups' => $d->groups,
                          'args' => $d->args, 'concat' => $d->concat, 'concat_version' => $d->concat_version, 'print_code' => $d->print_code,
                          'print_html' => $d->print_html];
                if ('scripts' === $c['kind']) { $state['in_footer'] = array_values($d->in_footer); $state['ext_handles'] = $d->ext_handles; $state['ext_version'] = $d->ext_version; }
                $GLOBALS['wp_scripts'] = $saved_globals[0];
                $GLOBALS['wp_styles'] = $saved_globals[1];
                foreach ($saved_hooks as $h => $v) { if (null === $v) { unset($GLOBALS['wp_filter'][$h]); } else { $GLOBALS['wp_filter'][$h] = $v; } }
                $r = ['rows' => $rows, 'state' => $state];
                break;
            case 'code_editor': $r = wp_get_code_editor_settings($c['args']); break;
            case 'script_tag':
                switch ($c['fn']) {
                    case 'wp_get_script_tag': $r = wp_get_script_tag($c['attrs']); break;
                    case 'wp_print_script_tag': ob_start(); wp_print_script_tag($c['attrs']); $r = ob_get_clean(); break;
                    case 'wp_get_inline_script_tag': $r = wp_get_inline_script_tag($c['data'], $c['attrs']); break;
                    default: ob_start(); wp_print_inline_script_tag($c['data'], $c['attrs']); $r = ob_get_clean();
                }
                break;
            case 'polyfill': $r = wp_get_script_polyfill(wp_scripts(), $c['tests']); break;
            case 'admin_colors':
                switch ($c['step']) {
                    case 'reset': unset($GLOBALS['_wp_admin_css_colors']); $r = null; break;
                    case 'add': wp_admin_css_color($c['key'], $c['name'], $c['url'], $c['colors'], $c['icons']); $r = null; break;
                    case 'register': register_admin_color_schemes(); $r = null; break;
                    default: $r = isset($GLOBALS['_wp_admin_css_colors']) ? json_decode(json_encode($GLOBALS['_wp_admin_css_colors']), true) : null;
                }
                break;
            case 'style_loader_src': $r = wp_style_loader_src($c['src'], $c['handle']); break;
            case 'tooltip':
                switch ($c['fn']) {
                    case 'wp_get_tooltip': $r = wp_get_tooltip($c['content'], $c['args']); break;
                    case 'wp_get_toggletip': $r = wp_get_toggletip($c['content'], $c['args']); break;
                    default: $r = wp_get_tooltip_helper($c['content'], $c['args']);
                }
                break;
            case 'week_mod': $r = calendar_week_mod($c['num']); break;
            case 'allowed_tags': $r = allowed_tags(); break;
            case 'strict_referrer': ob_start(); wp_strict_cross_origin_referrer(); $r = ob_get_clean(); break;
            case 'calendar_cache':
                wp_cache_set('get_calendar', 'cached', 'calendar');
                $before = wp_cache_get('get_calendar', 'calendar');
                delete_get_calendar_cache();
                $r = [$before, wp_cache_get('get_calendar', 'calendar')];
                break;
            case 'part':
                $seen = [];
                $hooks = ['get_header', 'get_footer', 'get_sidebar', 'get_template_part', 'get_template_part_' . $c['slug']];
                $cb = [];
                foreach ($hooks as $hook) {
                    $cb[$hook] = static function (...$args) use ($hook, &$seen) { $seen[] = [$hook, $args]; };
                    add_action($hook, $cb[$hook], 10, 4);
                }
                ob_start();
                if ('get_template_part' === $c['fn']) { $ret = get_template_part($c['slug'], $c['name'], $c['args']); }
                else { $ret = ($c['fn'])($c['name'], $c['args']); }
                $echo = ob_get_clean();
                foreach ($hooks as $hook) { remove_action($hook, $cb[$hook], 10); }
                $r = [false === $ret ? false : null, $echo, $seen];
                break;
            case 'preload':
            case 'hints':
                remove_all_filters('wp_preload_resources');
                remove_all_filters('wp_resource_hints');
                if ('preload' === $c['op']) {
                    add_filter('wp_preload_resources', static fn() => $c['resources']);
                } else {
                    add_filter('wp_resource_hints', static function ($urls, $relation) use ($c) {
                        return array_merge($urls, $c['hints'][$relation] ?? array());
                    }, 10, 2);
                }
                ob_start();
                if ('preload' === $c['op']) { wp_preload_resources(); } else { wp_resource_hints(); }
                $r = ob_get_clean();
                remove_all_filters('wp_preload_resources');
                remove_all_filters('wp_resource_hints');
                break;
            default: $r = '__skip__';
        }
        $results[] = wprs_theme_plain($r);
    }
    return $results;
}
$out = [];
if (in_array($suite, ['general-template:funcs', 'general-template:deps', 'general-template:modules', 'theme-api:cron', 'theme-api:wpdb', 'theme-api:category-template', 'theme-api:vars', 'theme-api:theme-files', 'general-template:loader'], true)) {
    foreach ($programs as $program) { $out[] = wprs_general_program($program); }
    echo json_encode($out, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES | JSON_PRESERVE_ZERO_FRACTION);
    return;
}
if ('theme-api:active' === $suite) {
    $saved = [get_option('template'), get_option('stylesheet')];
    foreach ($programs as $program) { $out[] = wprs_theme_active_program($program); }
    update_option('template', $saved[0]);
    update_option('stylesheet', $saved[1]);
    wp_set_template_globals();
    echo json_encode($out, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES | JSON_PRESERVE_ZERO_FRACTION);
    return;
}
function wprs_theme_allowed_program(array $program): array {
    foreach (['allowedthemes', 'allowed_themes'] as $name) {
        if (array_key_exists($name, $program['setup'])) { update_option($name, $program['setup'][$name]); } else { delete_option($name); }
    }
    $results = [];
    foreach ($program['ops'] as $c) {
        switch ($c['op']) {
            case 'get_allowed_on_network': $r = WP_Theme::get_allowed_on_network(); break;
            case 'get_allowed_on_site': $r = WP_Theme::get_allowed_on_site(); break;
            default: $r = WP_Theme::get_allowed();
        }
        $results[] = wprs_theme_norm(wprs_theme_plain($r));
    }
    return $results;
}
if (str_starts_with($suite, 'theme-api:allowed')) {
    $saved = [get_option('allowedthemes'), get_option('allowed_themes')];
    foreach ($programs as $program) { $out[] = wprs_theme_allowed_program($program); }
    foreach (['allowedthemes', 'allowed_themes'] as $i => $name) {
        if (false === $saved[$i]) { delete_option($name); } else { update_option($name, $saved[$i]); }
    }
    echo json_encode($out, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES | JSON_PRESERVE_ZERO_FRACTION);
    return;
}
if ('theme-api:theme' === $suite) {
    foreach ($programs as $program) { $out[] = wprs_theme_object_program($program); }
    echo json_encode($out, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES | JSON_PRESERVE_ZERO_FRACTION);
    return;
}
function wprs_theme_header_program(array $program): array {
    $GLOBALS['_wp_theme_features'] = [];
    $GLOBALS['_wp_default_headers'] = [];
    $GLOBALS['editor_styles'] = [];
    $slug = get_option('stylesheet');
    delete_option("theme_mods_$slug");
    delete_option('mods_' . wp_get_theme()->get('Name'));
    $results = [];
    foreach ($program['ops'] as $c) {
        switch ($c['op']) {
            case 'add_support': add_theme_support($c['feature'], ...$c['args']); $r = null; break;
            case 'set': $r = set_theme_mod($c['name'], $c['value']); break;
            case 'register_default_headers': register_default_headers($c['headers']); $r = null; break;
            case 'unregister_default_headers': $r = unregister_default_headers($c['header']); break;
            case 'get_custom_header': $r = (array) get_custom_header(); break;
            case 'has_custom_header': $r = has_custom_header(); break;
            case 'has_header_video': $r = has_header_video(); break;
            case 'get_header_video_url': $r = get_header_video_url(); break;
            case 'the_header_video_url': ob_start(); the_header_video_url(); $r = ob_get_clean(); break;
            case 'is_header_video_active': $r = is_header_video_active(); break;
            case 'get_header_video_settings': $r = get_header_video_settings(); break;
            case 'get_header_image_tag': $r = get_header_image_tag($c['attr']); break;
            case 'the_header_image_tag': ob_start(); the_header_image_tag($c['attr']); $r = ob_get_clean(); break;
            case 'get_custom_header_markup': $r = get_custom_header_markup(); break;
            case 'get_uploaded_header_images': $r = get_uploaded_header_images(); break;
            case 'get_header_image': $r = get_header_image(); break;
            case 'add_editor_style': add_editor_style($c['sheet']); $r = null; break;
            case 'remove_editor_styles': $r = remove_editor_styles(); break;
            case 'get_editor_stylesheets': $r = get_editor_stylesheets(); break;
            case 'the_custom_header_markup':
                // A video header enqueues wp-custom-header, which wprs reports as Unsupported.
                if (is_header_video_active() && (has_header_video() || is_customize_preview())) { $r = '__skip__'; break; }
                ob_start(); the_custom_header_markup(); $r = ob_get_clean(); break;
            case 'require_if_theme_supports': $r = require_if_theme_supports('x-never-supported', '/dev/null'); break;
            case 'get_theme_starter_content': $r = get_theme_starter_content(); break;
            case 'wp_get_custom_css': $r = wp_get_custom_css($c['stylesheet']); break;
            case 'wp_get_custom_css_post': $p = wp_get_custom_css_post($c['stylesheet']); $r = $p ? [$p->ID, $p->post_status] : null; break;
            case 'wp_custom_css_cb': ob_start(); wp_custom_css_cb(); $r = ob_get_clean(); break;
            case '_custom_background_cb': ob_start(); _custom_background_cb(); $r = ob_get_clean(); break;
            case '_custom_logo_header_styles': ob_start(); _custom_logo_header_styles(); $r = ob_get_clean(); break;
            default: $r = '__skip__';
        }
        $results[] = wprs_theme_plain($r);
    }
    return $results;
}
if ('theme-api:header' === $suite || 'theme-api:custom-css' === $suite) {
    $features = $GLOBALS['_wp_theme_features'];
    foreach ($programs as $program) { $out[] = wprs_theme_header_program($program); }
    $GLOBALS['_wp_theme_features'] = $features;
    $GLOBALS['_wp_default_headers'] = [];
    echo json_encode($out, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES | JSON_PRESERVE_ZERO_FRACTION);
    return;
}
if ('theme-api:mods' === $suite) {
    $features = $GLOBALS['_wp_theme_features'];
    foreach ($programs as $program) { $out[] = wprs_theme_mods_program($program); }
    $GLOBALS['_wp_theme_features'] = $features;
    echo json_encode($out, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES | JSON_PRESERVE_ZERO_FRACTION);
    return;
}
if ('theme-api:features' === $suite) {
    $registered = $GLOBALS['_wp_registered_theme_features'];
    foreach ($programs as $program) { $out[] = wprs_theme_features_program($program); }
    $GLOBALS['_wp_registered_theme_features'] = $registered;
    echo json_encode($out, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES | JSON_PRESERVE_ZERO_FRACTION);
    return;
}
if ('theme-api:supports' === $suite) {
    $features = $GLOBALS['_wp_theme_features'];
    foreach ($programs as $program) { $out[] = wprs_theme_supports_program($program); }
    $GLOBALS['_wp_theme_features'] = $features;
    echo json_encode($out, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES | JSON_PRESERVE_ZERO_FRACTION);
    return;
}
$saved = [];
foreach (['template', 'stylesheet', 'siteurl', 'home', 'stylesheet_root', 'template_root'] as $name) {
    $saved[$name] = get_option($name);
}
foreach ($programs as $program) {
    foreach ($program['setup'] as $name => $value) { update_option($name, $value); }
    wp_set_template_globals();
    $results = [];
    foreach ($program['calls'] as $c) {
        switch ($c['fn']) {
            case 'get_stylesheet': $r = get_stylesheet(); break;
            case 'get_template': $r = get_template(); break;
            case 'get_stylesheet_directory': $r = get_stylesheet_directory(); break;
            case 'get_template_directory': $r = get_template_directory(); break;
            case 'get_stylesheet_directory_uri': $r = get_stylesheet_directory_uri(); break;
            case 'get_template_directory_uri': $r = get_template_directory_uri(); break;
            case 'get_stylesheet_uri': $r = get_stylesheet_uri(); break;
            case 'get_locale_stylesheet_uri': $r = get_locale_stylesheet_uri(); break;
            case 'locale_stylesheet': ob_start(); locale_stylesheet(); $r = ob_get_clean(); break;
            case 'get_theme_roots': $r = get_theme_roots(); break;
            case 'get_theme_root': $r = get_theme_root($c['name']); break;
            case 'get_theme_root_uri': $r = get_theme_root_uri($c['name'], $c['root']); break;
            case 'get_raw_theme_root': $r = get_raw_theme_root($c['name'], $c['skip']); break;
            case 'is_child_theme': $r = is_child_theme(); break;
            default: $r = '__skip__';
        }
        $results[] = wprs_theme_norm($r);
    }
    $out[] = $results;
}
foreach ($saved as $name => $value) {
    if (false === $value) { delete_option($name); } else { update_option($name, $value); }
}
wp_set_template_globals();
echo json_encode($out, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES | JSON_PRESERVE_ZERO_FRACTION);
