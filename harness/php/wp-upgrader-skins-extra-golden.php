<?php
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-admin/includes/misc.php';
require_once ABSPATH . 'wp-admin/includes/file.php';
require_once ABSPATH . 'wp-admin/includes/plugin.php';
require_once ABSPATH . 'wp-admin/includes/class-wp-upgrader-skin.php';
require_once ABSPATH . 'wp-admin/includes/class-bulk-upgrader-skin.php';
require_once ABSPATH . 'wp-admin/includes/class-bulk-plugin-upgrader-skin.php';
require_once ABSPATH . 'wp-admin/includes/class-bulk-theme-upgrader-skin.php';
require_once ABSPATH . 'wp-admin/includes/class-file-upload-upgrader.php';
require_once ABSPATH . 'wp-admin/includes/class-plugin-installer-skin.php';
require_once ABSPATH . 'wp-admin/includes/class-theme-installer-skin.php';

function wprs_usx_wire($value) {
    if (is_string($value)) {
        return ['hex' => bin2hex($value)];
    }
    if (is_array($value)) {
        $entries = [];
        foreach ($value as $key => $item) {
            $entries[] = [wprs_usx_wire($key), wprs_usx_wire($item)];
        }
        return ['array' => $entries];
    }
    return $value;
}

function wprs_usx_make_error($list) {
    $e = new WP_Error();
    foreach ($list as $item) {
        $e->add($item[0], $item[1], $item[2] ?? '');
    }
    return $e;
}

function wprs_usx_make_msg($v) {
    if (is_array($v) && array_key_exists('wp_error', $v)) {
        return wprs_usx_make_error($v['wp_error']);
    }
    return $v;
}

function wprs_usx_norm($html) {
    $html = preg_replace('/_wpnonce=[0-9a-f]+/', '_wpnonce=NONCE', $html);
    $html = str_replace(PHP_VERSION, '8.3.0', $html);
    return $html;
}

$GLOBALS['wprs_usx_capturing'] = false;
$GLOBALS['wprs_usx_buf'] = '';
ob_start(function ($chunk) {
    if (!empty($GLOBALS['wprs_usx_capturing'])) {
        $GLOBALS['wprs_usx_buf'] .= $chunk;
        return '';
    }
    return $chunk;
}, 0, PHP_OUTPUT_HANDLER_FLUSHABLE);

function wprs_usx_capture(callable $fn) {
    $GLOBALS['wprs_usx_buf'] = '';
    $GLOBALS['wprs_usx_capturing'] = true;
    $fn();
    @ob_flush();
    $GLOBALS['wprs_usx_capturing'] = false;
    return $GLOBALS['wprs_usx_buf'];
}

class Wprs_Usx_Die_Exception extends Exception {}

class Wprs_Usx_Mock_Upgrader {
    public $strings = [];
    public $result = [];
    public $update_current = 1;
    public $update_count = 1;
    public $pinfo = '';
    public $tinfo = null;
    public $new_plugin_data = [];
    public $new_theme_data = [];
    public function plugin_info() { return $this->pinfo; }
    public function theme_info() { return $this->tinfo; }
}

class Wprs_Usx_Mock_Theme {
    public $headers = [];
    public $template = '';
    public $block = false;
    public $dir = '';
    public function __construct($headers, $template, $block, $dir = '') {
        $this->headers = $headers;
        $this->template = $template;
        $this->block = $block;
        $this->dir = $dir;
    }
    public function display($header, $markup = true, $translate = true) {
        return $this->headers[$header] ?? '';
    }
    public function get_template() { return $this->template; }
    public function is_block_theme() { return $this->block; }
    public function get_stylesheet_directory() { return $this->dir; }
    public function errors() { return false; }
}

wp_set_current_user(1);

add_filter('admin_url', function ($url, $path) {
    return 'http://127.0.0.1:8889/wp-admin/' . ltrim((string) $path, '/');
}, 9999, 2);

add_filter('wp_die_handler', function () {
    return function ($message) {
        throw new Wprs_Usx_Die_Exception((string) $message);
    };
}, 9999);

$input = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);

foreach ($input['cases'] as &$case) {
    $spec = $case['input'];
    $bulk = new Bulk_Upgrader_Skin();
    $bp = new Bulk_Plugin_Upgrader_Skin();
    $bt = new Bulk_Theme_Upgrader_Skin();
    $pi = new Plugin_Installer_Skin();
    $ti = new Theme_Installer_Skin();
    $expected = [];

    foreach ($spec['ops'] as $op) {
        $fn = $op[0];
        $res = null;

        if ('bulk_construct' === $fn) {
            $bulk = new Bulk_Upgrader_Skin($op[1]);
            $u = new Wprs_Usx_Mock_Upgrader();
            $u->update_current = (int) $op[2];
            $u->update_count = (int) $op[3];
            $bulk->set_upgrader($u);
            $u->strings['skin_before_update_header'] = 'Updating Item %1$s (%2$d/%3$d)';
            $res = $bulk->options['url'];
        } elseif ('bulk_header_footer' === $fn) {
            $res = wprs_usx_capture(function () use ($bulk) { $bulk->header(); $bulk->footer(); });
        } elseif ('bulk_bulk_header' === $fn) {
            $res = wprs_usx_capture(function () use ($bulk) { $bulk->bulk_header(); });
        } elseif ('bulk_bulk_footer' === $fn) {
            $res = wprs_usx_capture(function () use ($bulk) { $bulk->bulk_footer(); });
        } elseif ('bulk_before' === $fn) {
            $res = wprs_usx_capture(function () use ($bulk, $op) { $bulk->before($op[1]); });
        } elseif ('bulk_feedback' === $fn) {
            $res = wprs_usx_capture(function () use ($bulk, $op) { $bulk->feedback($op[1], ...($op[2] ?? [])); });
        } elseif ('bulk_error' === $fn) {
            $res = wprs_usx_capture(function () use ($bulk, $op) { $bulk->error(wprs_usx_make_msg($op[1])); });
        } elseif ('bulk_after' === $fn) {
            $bulk->set_result(wprs_usx_make_msg($op[2]));
            $res = wprs_usx_capture(function () use ($bulk, $op) { $bulk->after($op[1]); });
        } elseif ('bulk_reset' === $fn) {
            $bulk->reset();
            $res = (!$bulk->in_loop && false === $bulk->error);
        } elseif ('bulk_flush' === $fn) {
            wprs_usx_capture(function () use ($bulk) { $bulk->flush_output(); });
        } elseif ('bp_init' === $fn) {
            $bp = new Bulk_Plugin_Upgrader_Skin($op[1]);
            $u = new Wprs_Usx_Mock_Upgrader();
            $u->update_current = (int) $op[3];
            $u->update_count = (int) $op[4];
            $bp->set_upgrader($u);
            $bp->plugin_info = ['Title' => $op[2]];
            $res = $u->strings['skin_before_update_header'];
        } elseif ('bp_before' === $fn) {
            $res = wprs_usx_capture(function () use ($bp) { $bp->before(); });
        } elseif ('bp_after' === $fn) {
            $bp->set_result(wprs_usx_make_msg($op[1]));
            $res = wprs_usx_capture(function () use ($bp) { $bp->after(); });
        } elseif ('bp_bulk_footer' === $fn) {
            $can_act = (bool) $op[1];
            $with_filter = (bool) $op[2];
            $cap_cb = function ($allcaps) use ($can_act) {
                $allcaps['activate_plugins'] = $can_act;
                return $allcaps;
            };
            add_filter('user_has_cap', $cap_cb, 9999);
            $act_cb = function ($actions) {
                $actions['extra'] = '<a href="#extra">Extra</a>';
                return $actions;
            };
            if ($with_filter) {
                add_filter('update_bulk_plugins_complete_actions', $act_cb, 10);
            }
            $res = wprs_usx_capture(function () use ($bp) { $bp->bulk_footer(); });
            remove_filter('user_has_cap', $cap_cb, 9999);
            if ($with_filter) {
                remove_filter('update_bulk_plugins_complete_actions', $act_cb, 10);
            }
        } elseif ('bt_init' === $fn) {
            $bt = new Bulk_Theme_Upgrader_Skin($op[1]);
            $u = new Wprs_Usx_Mock_Upgrader();
            $u->update_current = (int) $op[3];
            $u->update_count = (int) $op[4];
            $bt->set_upgrader($u);
            $bt->theme_info = new Wprs_Usx_Mock_Theme(['Name' => $op[2]], 'tt5', true);
            $res = $u->strings['skin_before_update_header'];
        } elseif ('bt_before' === $fn) {
            $res = wprs_usx_capture(function () use ($bt) { $bt->before(); });
        } elseif ('bt_after' === $fn) {
            $bt->set_result(wprs_usx_make_msg($op[1]));
            $res = wprs_usx_capture(function () use ($bt) { $bt->after(); });
        } elseif ('bt_bulk_footer' === $fn) {
            $can_sw = (bool) $op[1];
            $can_edit = (bool) $op[2];
            $with_filter = (bool) $op[3];
            $cap_cb = function ($allcaps) use ($can_sw, $can_edit) {
                $allcaps['switch_themes'] = $can_sw;
                $allcaps['edit_theme_options'] = $can_edit;
                return $allcaps;
            };
            add_filter('user_has_cap', $cap_cb, 9999);
            $act_cb = function ($actions) {
                $actions['extra'] = '<a href="#extra-theme">Extra Theme</a>';
                return $actions;
            };
            if ($with_filter) {
                add_filter('update_bulk_theme_complete_actions', $act_cb, 10);
            }
            $res = wprs_usx_capture(function () use ($bt) { $bt->bulk_footer(); });
            remove_filter('user_has_cap', $cap_cb, 9999);
            if ($with_filter) {
                remove_filter('update_bulk_theme_complete_actions', $act_cb, 10);
            }
        } elseif ('fuu_empty' === $fn) {
            $_FILES = [];
            $_GET = [];
            try {
                new File_Upload_Upgrader('pluginzip', 'package');
                $res = 'OK';
            } catch (Wprs_Usx_Die_Exception $e) {
                $res = 'DIE:' . $e->getMessage();
            }
        } elseif ('fuu_missing_id' === $fn) {
            $_FILES = [];
            $_GET = ['package' => '99999999'];
            try {
                new File_Upload_Upgrader('pluginzip', 'package');
                $res = 'OK';
            } catch (Wprs_Usx_Die_Exception $e) {
                $res = 'DIE:' . $e->getMessage();
            }
            $_GET = [];
        } elseif ('fuu_existing_id' === $fn) {
            $uploads = wp_upload_dir();
            $file_path = $uploads['basedir'] . '/' . $op[2];
            $att_id = wp_insert_attachment([
                'post_title' => $op[1],
                'post_content' => '',
                'post_mime_type' => 'application/zip',
                'post_status' => 'private',
            ], $file_path);
            $_FILES = [];
            $_GET = ['package' => (string) $att_id];
            try {
                $fuu = new File_Upload_Upgrader('pluginzip', 'package');
                $norm_pkg = str_replace($uploads['basedir'], '<UPLOADS>', $fuu->package);
                $cleaned = $fuu->cleanup();
                $deleted = null === get_post($att_id);
                $res = 'OK|' . $fuu->filename . '|' . $norm_pkg . '|' . ($cleaned ? 'true' : 'false') . '|' . ($deleted ? 'true' : 'false');
            } catch (Wprs_Usx_Die_Exception $e) {
                wp_delete_attachment($att_id, true);
                $res = 'DIE:' . $e->getMessage();
            }
            $_GET = [];
        } elseif ('fuu_backcompat_missing' === $fn) {
            $_FILES = [];
            $_GET = ['package' => $op[1]];
            try {
                new File_Upload_Upgrader('pluginzip', 'package');
                $res = 'OK';
            } catch (Wprs_Usx_Die_Exception $e) {
                $res = 'DIE:' . $e->getMessage();
            }
            $_GET = [];
        } elseif ('fuu_backcompat_file' === $fn) {
            $uploads = wp_upload_dir();
            wp_mkdir_p($uploads['basedir']);
            $target = $uploads['basedir'] . '/' . $op[2];
            file_put_contents($target, 'zip-placeholder');
            $_FILES = [];
            $_GET = ['package' => $op[1]];
            try {
                $fuu = new File_Upload_Upgrader('pluginzip', 'package');
                $norm_pkg = str_replace($uploads['basedir'], '<UPLOADS>', $fuu->package);
                $cleaned = $fuu->cleanup();
                $exists_after = file_exists($target);
                @unlink($target);
                $res = 'OK|' . $fuu->id . '|' . $fuu->filename . '|' . $norm_pkg . '|' . ($cleaned ? 'true' : 'false') . '|' . ($exists_after ? 'true' : 'false');
            } catch (Wprs_Usx_Die_Exception $e) {
                @unlink($target);
                $res = 'DIE:' . $e->getMessage();
            }
            $_GET = [];
        } elseif ('fuu_upload_error' === $fn) {
            $_GET = [];
            $_FILES = [
                'pluginzip' => [
                    'name' => 'bad.zip',
                    'type' => 'application/zip',
                    'tmp_name' => '/nonexistent/tmp.zip',
                    'error' => 0,
                    'size' => 10,
                ],
            ];
            try {
                new File_Upload_Upgrader('pluginzip', 'package');
                $res = 'OK';
            } catch (Wprs_Usx_Die_Exception $e) {
                $res = 'DIE:' . $e->getMessage();
            }
            $_FILES = [];
        } elseif ('pi_construct' === $fn) {
            $args_in = $op[1];
            if (null !== $op[2]) {
                $args_in['api'] = (object) $op[2];
            }
            $pi = new Plugin_Installer_Skin($args_in);
            $u = new Wprs_Usx_Mock_Upgrader();
            $u->strings['process_success_specific'] = 'Successfully installed the plugin <strong>%1$s %2$s</strong>.';
            $pi->set_upgrader($u);
            $res = $pi->type . '|' . $pi->url . '|' . $pi->overwrite;
        } elseif ('pi_before' === $fn) {
            $pi->before();
            $res = $pi->upgrader->strings['process_success'] ?? '';
        } elseif ('pi_hide' === $fn) {
            $res = $pi->hide_process_failed(wprs_usx_make_error($op[1]));
        } elseif ('pi_after' === $fn) {
            $pi->upgrader->pinfo = $op[2];
            $pi->set_result(wprs_usx_make_msg($op[1]));
            $_GET = ['from' => $op[3]];
            $with_filter = (bool) $op[4];
            $act_cb = function ($actions) {
                $actions['extra'] = '<a href="#pi">Extra PI</a>';
                return $actions;
            };
            if ($with_filter) {
                add_filter('install_plugin_complete_actions', $act_cb, 10);
            }
            $res = wprs_usx_norm(wprs_usx_capture(function () use ($pi) { $pi->after(); }));
            if ($with_filter) {
                remove_filter('install_plugin_complete_actions', $act_cb, 10);
            }
            $_GET = [];
        } elseif ('pi_overwrite' === $fn) {
            $folder = $op[1];
            $current = $op[2];
            $uploaded = $op[3];
            $with_filters = (bool) $op[4];
            $pi->upgrader->new_plugin_data = $uploaded;
            $err = new WP_Error('folder_exists', 'Destination folder already exists.', WP_PLUGIN_DIR . '/' . $folder);
            $pi->set_result($err);
            // Seed wp_cache for get_plugins()
            $old_plugins_cache = wp_cache_get('plugins', 'plugins');
            wp_cache_set('plugins', ['' => [$folder . 'demo.php' => $current]], 'plugins');
            $cmp_cb = function ($t) { return $t . '<!-- cmp -->'; };
            $act_cb = function ($a) { $a['extra'] = '<a href="#ow">Extra OW</a>'; return $a; };
            if ($with_filters) {
                add_filter('install_plugin_overwrite_comparison', $cmp_cb, 10);
                add_filter('install_plugin_overwrite_actions', $act_cb, 10);
            }
            $res = wprs_usx_norm(wprs_usx_capture(function () use ($pi) { $pi->after(); }));
            if ($with_filters) {
                remove_filter('install_plugin_overwrite_comparison', $cmp_cb, 10);
                remove_filter('install_plugin_overwrite_actions', $act_cb, 10);
            }
            if (false === $old_plugins_cache) {
                wp_cache_delete('plugins', 'plugins');
            } else {
                wp_cache_set('plugins', $old_plugins_cache, 'plugins');
            }
        } elseif ('ti_construct' === $fn) {
            $args_in = $op[1];
            if (null !== $op[2]) {
                $args_in['api'] = (object) $op[2];
            }
            $ti = new Theme_Installer_Skin($args_in);
            $u = new Wprs_Usx_Mock_Upgrader();
            $u->strings['process_success_specific'] = 'Successfully installed the theme <strong>%1$s %2$s</strong>.';
            $u->strings['current_theme_has_errors'] = 'The installed theme has the following error: %s.';
            $ti->set_upgrader($u);
            $res = $ti->type . '|' . $ti->url . '|' . $ti->overwrite;
        } elseif ('ti_before' === $fn) {
            $ti->before();
            $res = $ti->upgrader->strings['process_success'] ?? '';
        } elseif ('ti_hide' === $fn) {
            $res = $ti->hide_process_failed(wprs_usx_make_error($op[1]));
        } elseif ('ti_after' === $fn) {
            $ti->upgrader->result = ['destination_name' => $op[2]];
            $ti->upgrader->tinfo = null !== $op[3]
                ? new Wprs_Usx_Mock_Theme(['Name' => $op[3]], $op[4], (bool) $op[5])
                : false;
            $ti->set_result(wprs_usx_make_msg($op[1]));
            $tpl_cb = function () use ($op) { return $op[6]; };
            add_filter('pre_option_template', $tpl_cb, 9999);
            $with_filter = (bool) $op[7];
            $act_cb = function ($actions) {
                $actions['extra'] = '<a href="#ti">Extra TI</a>';
                return $actions;
            };
            if ($with_filter) {
                add_filter('install_theme_complete_actions', $act_cb, 10);
            }
            $res = wprs_usx_norm(wprs_usx_capture(function () use ($ti) { $ti->after(); }));
            remove_filter('pre_option_template', $tpl_cb, 9999);
            if ($with_filter) {
                remove_filter('install_theme_complete_actions', $act_cb, 10);
            }
        } elseif ('ti_overwrite' === $fn) {
            $slug = $op[1];
            $current_headers = $op[2];
            $uploaded = $op[3];
            $with_filters = (bool) $op[4];
            $real_theme = wp_get_theme($slug);
            $theme_dir = wp_normalize_path($real_theme->get_stylesheet_directory());
            // Temporarily patch the theme's headers in reflection so version/author/etc match deterministically
            $ti->upgrader->new_theme_data = $uploaded;
            $err = new WP_Error('folder_exists', 'Destination folder already exists.', $theme_dir . '/');
            $ti->set_result($err);

            // Override real theme's headers via reflection on wp_get_themes() or theme cache!
            // Instead, create a temporary theme directory inside a temporary theme_root or override headers!
            // Even cleaner: wp_get_theme reads from style.css cached in WP_Theme object; we can use a temporary
            // theme root registered via register_theme_directory() with a synthetic style.css!
            $tmp_root = WP_CONTENT_DIR . '/themes-wprs-usx-' . getmypid();
            $tmp_theme_dir = $tmp_root . '/' . $slug;
            wp_mkdir_p($tmp_theme_dir);
            $style = "/*\n";
            foreach ([
                'Name' => 'Theme Name',
                'Version' => 'Version',
                'Author' => 'Author',
                'RequiresWP' => 'Requires at least',
                'RequiresPHP' => 'Requires PHP',
                'Template' => 'Template',
            ] as $k => $hdr) {
                if (!empty($current_headers[$k])) {
                    $style .= $hdr . ': ' . $current_headers[$k] . "\n";
                }
            }
            $style .= "*/\n";
            file_put_contents($tmp_theme_dir . '/style.css', $style);
            file_put_contents($tmp_theme_dir . '/index.php', "<?php\n");

            $old_dirs = $GLOBALS['wp_theme_directories'];
            $GLOBALS['wp_theme_directories'] = [$tmp_root];
            wp_clean_themes_cache();
            $ti->set_result(new WP_Error('folder_exists', 'Destination folder already exists.', wp_normalize_path($tmp_theme_dir) . '/'));

            $cmp_cb = function ($t) { return $t . '<!-- tcmp -->'; };
            $act_cb = function ($a) { $a['extra'] = '<a href="#tow">Extra TOW</a>'; return $a; };
            if ($with_filters) {
                add_filter('install_theme_overwrite_comparison', $cmp_cb, 10);
                add_filter('install_theme_overwrite_actions', $act_cb, 10);
            }
            $res = wprs_usx_norm(wprs_usx_capture(function () use ($ti) { $ti->after(); }));
            if ($with_filters) {
                remove_filter('install_theme_overwrite_comparison', $cmp_cb, 10);
                remove_filter('install_theme_overwrite_actions', $act_cb, 10);
            }

            $GLOBALS['wp_theme_directories'] = $old_dirs;
            wp_clean_themes_cache();
            @unlink($tmp_theme_dir . '/style.css');
            @unlink($tmp_theme_dir . '/index.php');
            @rmdir($tmp_theme_dir);
            @rmdir($tmp_root);
        }

        $expected[] = wprs_usx_wire($res);
    }

    $case['expected'] = $expected;
}
unset($case);

$src_map = [
    'Bulk_Upgrader_Skin::__construct' => 'wp-admin/includes/class-bulk-upgrader-skin.php',
    'File_Upload_Upgrader::__construct' => 'wp-admin/includes/class-file-upload-upgrader.php',
    'Plugin_Installer_Skin::__construct' => 'wp-admin/includes/class-plugin-installer-skin.php',
    'Theme_Installer_Skin::__construct' => 'wp-admin/includes/class-theme-installer-skin.php',
];

wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'reference' => $src_map[$input['function']] . '::' . $input['function'],
    'function' => $input['function'],
    'cases' => $input['cases'],
]);
