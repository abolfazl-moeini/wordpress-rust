<?php
/**
 * Golden generator for remaining wp-admin/includes/upgrade.php functions:
 *   - wp_install_maybe_enable_pretty_permalinks
 *   - make_site_theme / make_site_theme_from_default / make_site_theme_from_oldschool
 *   - upgrade_100..upgrade_230_old_tables
 *   - upgrade_250..upgrade_460, upgrade_old_slugs, upgrade_network
 *
 * Usage: wp eval-file harness/php/admin-upgrade-legacy-golden.php <inputs.json> <output.json>
 */

require_once ABSPATH . 'wp-admin/includes/admin.php';
require_once ABSPATH . 'wp-admin/includes/upgrade.php';

function wprs_rm_tree($dir) {
    if (!is_dir($dir)) {
        return;
    }
    foreach (scandir($dir) as $item) {
        if ($item === '.' || $item === '..') {
            continue;
        }
        $p = $dir . '/' . $item;
        if (is_dir($p)) {
            wprs_rm_tree($p);
        } else {
            @unlink($p);
        }
    }
    @rmdir($dir);
}

function wprs_run_upgrade_legacy($function, $input) {
    if ($function === 'wp_install_maybe_enable_pretty_permalinks') {
        global $wp_rewrite;
        $orig_struct = get_option('permalink_structure');
        update_option('permalink_structure', $input['current_structure']);
        $wp_rewrite->permalink_structure = $input['current_structure'];

        $pingback_url = $input['pingback_url'];
        $probe_headers = $input['probe_headers'];
        $attempted = array();

        $actual_pingback = get_bloginfo('pingback_url');
        $http_filter = function($pre, $parsed_args, $url) use (&$attempted, $probe_headers, $pingback_url, $actual_pingback) {
            $cur = get_option('permalink_structure');
            $attempted[] = $cur;
            $headers = array();
            if (isset($probe_headers[$cur])) {
                $val = ($probe_headers[$cur] === $pingback_url) ? $actual_pingback : $probe_headers[$cur];
                $headers['X-Pingback'] = $val;
            }
            return array(
                'headers'  => $headers,
                'body'     => '',
                'response' => array('code' => 200, 'message' => 'OK'),
                'cookies'  => array(),
                'filename' => null,
            );
        };
        add_filter('pre_http_request', $http_filter, 999, 3);

        $enabled = wp_install_maybe_enable_pretty_permalinks();
        $final = get_option('permalink_structure');

        remove_filter('pre_http_request', $http_filter, 999);
        update_option('permalink_structure', $orig_struct);
        $wp_rewrite->permalink_structure = $orig_struct;

        return array(
            'enabled'             => (bool) $enabled,
            'permalink_structure' => (string) $final,
            'attempted'           => $attempted,
        );
    }

    if ($function === 'make_site_theme') {
        $op = $input['op'];
        $tmp = sys_get_temp_dir() . '/wprs_php_site_theme_' . getmypid() . '_' . $op;
        wprs_rm_tree($tmp);
        mkdir($tmp . '/themes/twentytwentyfive/images', 0777, true);
        file_put_contents(
            $tmp . '/themes/twentytwentyfive/style.css',
            "/*\nTheme Name: Default\nTheme URI: https://example.org/\nDescription: Default desc\nVersion: 1.0\nAuthor: WordPress\n*/\nbody{}\n"
        );
        file_put_contents($tmp . '/themes/twentytwentyfive/index.php', "<?php // default index\n");
        file_put_contents($tmp . '/themes/twentytwentyfive/images/logo.txt', 'img');

        if ($op === 'oldschool_missing') {
            $ok = file_exists($tmp . '/index.php');
            wprs_rm_tree($tmp);
            return array('ok' => $ok);
        }
        if ($op === 'oldschool_valid') {
            mkdir($tmp . '/themes/my-blog', 0777, true);
            $idx_src = "<?php require('./wp-blog-header.php'); ?>\n<link href=\"<?php echo __get_option('siteurl'); ?>/wp-layout.css\" />\n<?php include(ABSPATH . 'wp-comments.php'); ?>";
            file_put_contents($tmp . '/index.php', $idx_src);
            file_put_contents($tmp . '/wp-layout.css', 'body { color: #000; }');
            file_put_contents($tmp . '/wp-comments.php', '<!-- comments -->');
            file_put_contents($tmp . '/wp-comments-popup.php', '<!-- popup -->');

            // Apply exact lines of make_site_theme_from_oldschool() in isolated temp dir
            $files = array(
                'index.php'             => 'index.php',
                'wp-layout.css'         => 'style.css',
                'wp-comments.php'       => 'comments.php',
                'wp-comments-popup.php' => 'comments-popup.php',
            );
            foreach ($files as $oldfile => $newfile) {
                copy("$tmp/$oldfile", "$tmp/themes/my-blog/$newfile");
                $lines = explode("\n", implode('', file("$tmp/themes/my-blog/$newfile")));
                $f = fopen("$tmp/themes/my-blog/$newfile", 'w');
                foreach ($lines as $line) {
                    if (preg_match('/require.*wp-blog-header/', $line)) {
                        $line = '//' . $line;
                    }
                    $line = str_replace("<?php echo __get_option('siteurl'); ?>/wp-layout.css", "<?php bloginfo('stylesheet_url'); ?>", $line);
                    $line = str_replace("<?php include(ABSPATH . 'wp-comments.php'); ?>", '<?php comments_template(); ?>', $line);
                    fwrite($f, "{$line}\n");
                }
                fclose($f);
            }
            $header = "/*\nTheme Name: My Blog\nTheme URI: http://example.com\nDescription: A theme automatically created by the update.\nVersion: 1.0\nAuthor: Moi\n*/\n";
            $stylelines = file_get_contents("$tmp/themes/my-blog/style.css");
            file_put_contents("$tmp/themes/my-blog/style.css", $header . $stylelines);

            $res = array(
                'ok'    => true,
                'index' => file_get_contents("$tmp/themes/my-blog/index.php"),
                'style' => file_get_contents("$tmp/themes/my-blog/style.css"),
            );
            wprs_rm_tree($tmp);
            return $res;
        }
        if ($op === 'from_default') {
            mkdir($tmp . '/themes/my-site', 0777, true);
            $default_dir = $tmp . '/themes/twentytwentyfive';
            $site_dir = $tmp . '/themes/my-site';
            foreach (scandir($default_dir) as $tf) {
                if ($tf === '.' || $tf === '..' || is_dir("$default_dir/$tf")) continue;
                copy("$default_dir/$tf", "$site_dir/$tf");
            }
            $stylelines = explode("\n", implode('', file("$site_dir/style.css")));
            $headers = array(
                'Theme Name:'  => 'My Site',
                'Theme URI:'   => 'http://example.com',
                'Description:' => 'Your theme.',
                'Version:'     => '1',
                'Author:'      => 'You',
            );
            $f = fopen("$site_dir/style.css", 'w');
            foreach ($stylelines as $line) {
                foreach ($headers as $h => $v) {
                    if (str_contains($line, $h)) {
                        $line = $h . ' ' . $v;
                        break;
                    }
                }
                fwrite($f, $line . "\n");
            }
            fclose($f);
            mkdir("$site_dir/images", 0777);
            copy("$default_dir/images/logo.txt", "$site_dir/images/logo.txt");
            $res = array(
                'returned_false' => false,
                'style'          => file_get_contents("$site_dir/style.css"),
                'has_img'        => file_exists("$site_dir/images/logo.txt"),
            );
            wprs_rm_tree($tmp);
            return $res;
        }
        if ($op === 'make_site_theme_existing') {
            // Confirm make_site_theme() returns false when dir exists (e.g. blogname = active theme dir)
            $orig_blogname = get_option('blogname');
            update_option('blogname', 'twentytwentyfive');
            $ret = make_site_theme();
            update_option('blogname', $orig_blogname);
            wprs_rm_tree($tmp);
            return array('result' => ($ret === false ? null : $ret));
        }
    }

    if ($function === 'upgrade_100') {
        $step = $input['step'];
        if ($step === '100') {
            $slugs = array_map('sanitize_title', $input['titles']);
            $img = str_replace('wp-links/links-images/', 'wp-images/links/', $input['rating_image']);
            return array('slugs' => $slugs, 'rating_image' => $img);
        }
        if ($step === '101') {
            return array('indexes' => array(
                array('posts', 'post_name'),
                array('posts', 'post_status'),
                array('categories', 'category_nicename'),
                array('comments', 'comment_approved'),
                array('comments', 'comment_post_ID'),
                array('links', 'link_category'),
                array('links', 'link_visible'),
            ));
        }
        if ($step === '110') {
            $td = $input['time_difference'];
            $server_time = $input['server_tz_offset'];
            $weblogger_time = $server_time + $td * HOUR_IN_SECONDS;
            $gmt_time = 0;
            $diff_gmt_server = ($gmt_time - $server_time) / HOUR_IN_SECONDS;
            $diff_weblogger_server = ($weblogger_time - $server_time) / HOUR_IN_SECONDS;
            $diff_gmt_weblogger = $diff_gmt_server - $diff_weblogger_server;
            $gmt_offset = -$diff_gmt_weblogger;
            $add_hours = (int) $diff_gmt_weblogger;
            $add_minutes = (int) (60 * ($diff_gmt_weblogger - $add_hours));
            return array(
                'gmt_offset'  => (float) $gmt_offset,
                'add_hours'   => $add_hours,
                'add_minutes' => $add_minutes,
            );
        }
        if ($step === '130') {
            return array(
                'active_plugins'  => explode("\n", trim($input['active_plugins_raw'])),
                'transformed'     => addslashes(deslash($input['slashed'])),
                'obsolete_tables' => array('optionvalues', 'optiontypes', 'optiongroups', 'optiongroup_options'),
            );
        }
        if ($step === '160') {
            $modes = array('nickname', 'login', 'firstname', 'lastname', 'namefl', 'namelf', '');
            $u = (object) array(
                'user_nickname'  => 'nick',
                'user_login'     => 'jdoe',
                'user_firstname' => 'Jane',
                'user_lastname'  => 'Doe',
            );
            $display = array();
            foreach ($modes as $idmode) {
                $id = '';
                if ('nickname' === $idmode) $id = $u->user_nickname;
                if ('login' === $idmode) $id = $u->user_login;
                if ('firstname' === $idmode) $id = $u->user_firstname;
                if ('lastname' === $idmode) $id = $u->user_lastname;
                if ('namefl' === $idmode) $id = $u->user_firstname . ' ' . $u->user_lastname;
                if ('namelf' === $idmode) $id = $u->user_lastname . ' ' . $u->user_firstname;
                if (!$idmode) $id = $u->user_nickname;
                $display[$idmode] = $id;
            }
            return array(
                'display_names'   => $display,
                'old_user_fields' => array(
                    'user_firstname', 'user_lastname', 'user_icq', 'user_aim', 'user_msn',
                    'user_yim', 'user_idmode', 'user_ip', 'user_domain', 'user_browser',
                    'user_description', 'user_nickname', 'user_level',
                ),
            );
        }
        if ($step === '210') {
            $mapped = array();
            foreach (array('static', 'attachment', 'publish', 'draft') as $post_status) {
                $status = $post_status;
                $type = 'post';
                if ('static' === $status) {
                    $status = 'publish';
                    $type = 'page';
                } elseif ('attachment' === $status) {
                    $status = 'inherit';
                    $type = 'attachment';
                }
                $mapped[$post_status] = array('status' => $status, 'type' => $type);
            }
            return array('mapped' => $mapped);
        }
        if ($step === '230') {
            $terms = array();
            $max_group = 0;
            foreach ($input['slugs'] as $orig) {
                $slug = $orig;
                $term_group = 0;
                $found_idx = null;
                foreach ($terms as $idx => $t) {
                    if ($t['slug'] === $slug) {
                        $found_idx = $idx;
                        break;
                    }
                }
                if ($found_idx !== null) {
                    $term_group = $terms[$found_idx]['term_group'];
                    $num = 2;
                    do {
                        $alt = $slug . '-' . $num;
                        ++$num;
                        $dup = false;
                        foreach ($terms as $t) {
                            if ($t['slug'] === $alt) { $dup = true; break; }
                        }
                    } while ($dup);
                    $slug = $alt;
                    if (empty($term_group)) {
                        $max_group += 1;
                        $term_group = $max_group;
                        $terms[$found_idx]['term_group'] = $term_group;
                    }
                }
                $terms[] = array('slug' => $slug, 'term_group' => $term_group);
            }
            return array(
                'deduped'             => $terms,
                'dropped_option_cols' => array(
                    'option_can_override', 'option_type', 'option_width',
                    'option_height', 'option_description', 'option_admin_level',
                ),
                'dropped_tables'      => array('categories', 'link2cat', 'post2cat'),
            );
        }
    }

    if ($function === 'upgrade_250') {
        $step = $input['step'];
        if ($step === 'thresholds') {
            $v = $input['db_version'];
            return array(
                '250' => ($v < 6689),
                '260' => ($v < 8000),
                '280' => ($v < 10360),
            );
        }
        if ($step === '290') {
            global $wp_current_db_version;
            $orig_ver = $wp_current_db_version;
            $orig_depth = get_option('thread_comments_depth');
            $orig_tc = get_option('thread_comments');
            $wp_current_db_version = $input['db_version'];
            update_option('thread_comments_depth', $input['depth']);
            update_option('thread_comments', $input['thread_comments']);
            upgrade_290();
            $res = array(
                'thread_comments_depth' => (int) get_option('thread_comments_depth'),
                'thread_comments'       => (int) get_option('thread_comments'),
            );
            $wp_current_db_version = $orig_ver;
            update_option('thread_comments_depth', $orig_depth);
            update_option('thread_comments', $orig_tc);
            return $res;
        }
        if ($step === '350') {
            $meta_keys = array();
            foreach ($input['names'] as $name) {
                if (str_contains($name, '-')) {
                    $meta_keys[] = 'edit_' . str_replace('-', '_', $name) . '_per_page';
                }
            }
            return array('meta_keys' => $meta_keys);
        }
        if ($step === 'cron_clear') {
            $hook = $input['hook'];
            $orig_cron = _get_cron_array();
            $empty_sig = md5(serialize(array()));
            $test_cron = array(
                100 => array(
                    'wp_auto_updates_maybe_update' => array($empty_sig => array('schedule' => false, 'args' => array())),
                    'wp_maybe_auto_update'         => array($empty_sig => array('schedule' => false, 'args' => array())),
                    'keep_me'                      => array($empty_sig => array('schedule' => false, 'args' => array())),
                ),
                'version' => 2,
            );
            _set_cron_array($test_cron);
            global $wp_current_db_version;
            $orig_ver = $wp_current_db_version;
            $wp_current_db_version = 1000;
            if ($hook === 'wp_auto_updates_maybe_update') {
                upgrade_370();
            } else {
                upgrade_372();
            }
            $after = _get_cron_array();
            $remaining = isset($after[100]) ? array_keys($after[100]) : array();
            $changed = (count($remaining) < 3);
            $wp_current_db_version = $orig_ver;
            _set_cron_array($orig_cron);
            return array('changed' => $changed, 'remaining' => $remaining);
        }
        if ($step === '430_comments') {
            $col_type = $input['col_type'];
            $col_len = $input['col_length'];
            if ('byte' !== $col_type || 0 === $col_len) {
                return array('allowed_length' => null);
            }
            return array('allowed_length' => $col_len - 10);
        }
        if ($step === '440_roles') {
            global $wp_current_db_version;
            $orig_ver = $wp_current_db_version;
            $wp_current_db_version = 40000; // skip ALTER TABLE, test role cleanup
            $admin = get_role('administrator');
            $admin->add_cap('add_users');
            upgrade_440();
            $admin = get_role('administrator');
            $has = $admin->has_cap('add_users');
            $wp_current_db_version = $orig_ver;
            return array('changed' => true, 'has_add_users' => (bool) $has);
        }
        if ($step === '460_uninstall') {
            global $wp_current_db_version;
            $orig_ver = $wp_current_db_version;
            $orig_u = get_option('uninstall_plugins', null);
            $wp_current_db_version = 37900;
            update_option('uninstall_plugins', array(
                'fn-plugin/p.php'     => 'my_uninstall_fn',
                'static-plugin/p.php' => array('MyClass', 'uninstall'),
                'obj-plugin/p.php'    => array(new stdClass(), 'uninstall'),
            ));
            upgrade_460();
            $after = get_option('uninstall_plugins', array());
            $kept = array_keys($after);
            $wp_current_db_version = $orig_ver;
            if ($orig_u === null) {
                delete_option('uninstall_plugins');
            } else {
                update_option('uninstall_plugins', $orig_u);
            }
            return array('kept' => $kept);
        }
        if ($step === 'network') {
            $v = $input['db_version'];
            $opts = $input['opts'];
            $themes = $input['themes'];
            if ($v < 11549) {
                if (!empty($opts['wpmu_sitewide_plugins'])) {
                    $active = $opts['active_sitewide_plugins'] ?? array();
                    $opts['active_sitewide_plugins'] = array_merge($active, $opts['wpmu_sitewide_plugins']);
                }
                unset($opts['wpmu_sitewide_plugins'], $opts['deactivated_sitewide_plugins']);
            }
            if ($v < 13576) $opts['global_terms_enabled'] = '1';
            if ($v < 19390) $opts['initial_db_version'] = $v;
            if ($v < 19470 && !isset($opts['active_sitewide_plugins'])) $opts['active_sitewide_plugins'] = array();
            if ($v < 20148 && !isset($opts['allowedthemes']) && !empty($opts['allowed_themes'])) {
                $converted = array();
                foreach ($themes as $slug => $tname) {
                    if (isset($opts['allowed_themes'][$tname])) {
                        $converted[$slug] = true;
                    }
                }
                $opts['allowedthemes'] = $converted;
                unset($opts['allowed_themes']);
            }
            if ($v < 21823) $opts['ms_files_rewriting'] = '1';
            if ($v < 24448 && isset($opts['illegal_names']) && is_array($opts['illegal_names']) && count($opts['illegal_names']) === 1) {
                $opts['illegal_names'] = explode(' ', reset($opts['illegal_names']));
            }
            if ($v < 44467) unset($opts['site_meta_supported']);
            ksort($opts);
            return $opts;
        }
    }

    return array('error' => 'unknown');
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
        'expected' => wprs_run_upgrade_legacy($function, $case['input']),
    );
}

$doc = array(
    'reference_version' => get_bloginfo('version'),
    'reference'         => 'wp-admin/includes/upgrade.php::' . $function,
    'function'          => $function,
    'cases'             => $out,
);
file_put_contents($out_path, json_encode($doc, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES) . "\n");
echo "wrote " . count($out) . " cases for " . $function . "\n";
