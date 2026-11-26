<?php
// Case runners for the _WP_Editors oracle. Included by editor-golden.php and, for the cases that
// touch the class statics, by a fresh PHP process per case.
require_once ABSPATH . WPINC . '/class-wp-editor.php';

function ed_in($v) {
    if (!is_array($v)) { return $v; }
    if (isset($v['hex'])) { return hex2bin($v['hex']); }
    $array = [];
    foreach ($v['array'] as [$k, $val]) {
        $array[ed_in($k)] = ed_in($val);
    }
    return $array;
}

function ed_out($v) {
    if (is_string($v)) { return ['hex' => bin2hex($v)]; }
    if (is_array($v)) {
        $out = [];
        foreach ($v as $k => $item) {
            $out[] = [is_string($k) ? ['hex' => bin2hex($k)] : $k, ed_out($item)];
        }
        return ['array' => $out];
    }
    return $v;
}

function ed_base_filters($in): void {
    add_filter('includes_url', static fn($url, $path) => 'https://example.test/wp-includes/' . ltrim($path, '/'), 10, 2);
    if (isset($in['locale'])) {
        $locale = ed_in($in['locale']);
        add_filter('locale', static fn() => $locale);
    }
}

function ed_private_static(string $method) {
    return new ReflectionMethod('_WP_Editors', $method);
}

function ed_run($function, $in) {
    switch ($function) {
        case '_WP_Editors::get_translation':
            $t = ed_private_static('get_translation')->invoke(null);
            return ed_out($t);
        case '_WP_Editors::wp_mce_translation':
            ed_base_filters($in);
            if (!empty($in['extra'])) {
                add_filter('wp_mce_translation', static function ($t, $locale) {
                    $t['Bold'] = 'Fett &amp; <b>';
                    $t['Italic'] = 'Italic';
                    $t['new key'] = "it's &quot;q&quot;";
                    $t['same'] = 'same';
                    return $t;
                }, 10, 2);
            }
            if (!empty($in['rtl'])) {
                $GLOBALS['wp_locale']->text_direction = 'rtl';
            }
            return ed_out(_WP_Editors::wp_mce_translation(ed_in($in['arg']), $in['json_only']));
        case '_WP_Editors::parse_settings':
            add_filter('user_can_richedit', static fn() => $in['richedit']);
            if (!empty($in['hook'])) {
                add_filter('wp_editor_settings', static function ($settings, $id) {
                    $settings['quicktags'] = false;
                    $settings['textarea_rows'] = 9;
                    return $settings;
                }, 10, 2);
            }
            if ($in['ed_size']) {
                wp_set_current_user(1);
                $GLOBALS['_updated_user_settings'] = ['ed_size' => $in['ed_size']];
            }
            $notices = [];
            add_action('deprecated_argument_run', static function ($fn, $msg, $ver) use (&$notices) {
                $notices[] = [ed_out($fn), ed_out($msg), ed_out($ver)];
            }, 10, 3);
            add_filter('deprecated_argument_trigger_error', '__return_false');
            $set = _WP_Editors::parse_settings(ed_in($in['id']), ed_in($in['settings']));
            return ['set' => ed_out($set), 'notices' => $notices];
        case '_WP_Editors::_parse_init':
            return ed_out(ed_private_static('_parse_init')->invoke(null, ed_in($in['init'])));
        case '_WP_Editors::default_settings':
            ed_base_filters($in);
            return ed_out(ed_private_static('default_settings')->invoke(null));
        case '_WP_Editors::get_mce_locale':
            ed_base_filters($in);
            return ed_out(_WP_Editors::get_mce_locale());
        case '_WP_Editors::get_baseurl':
            ed_base_filters($in);
            return ed_out(_WP_Editors::get_baseurl());
    }
    throw new Exception("unknown function $function");
}
