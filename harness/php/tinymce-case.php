<?php
// Case runners for the TinyMCE script oracle; run in a fresh PHP process per case.
require_once ABSPATH . WPINC . '/class-wp-editor.php';

function tc_in($v) {
    if (!is_array($v)) { return $v; }
    if (isset($v['hex'])) { return hex2bin($v['hex']); }
    $array = [];
    foreach ($v['array'] as [$k, $val]) { $array[tc_in($k)] = tc_in($val); }
    return $array;
}

function tc_out($v) {
    if (is_string($v)) { return ['hex' => bin2hex($v)]; }
    if (is_array($v)) {
        $out = [];
        foreach ($v as $k => $item) { $out[] = [is_string($k) ? ['hex' => bin2hex($k)] : $k, tc_out($item)]; }
        return ['array' => $out];
    }
    return $v;
}

function tc_filters($in): void {
    add_filter('includes_url', static fn($url, $path) => 'https://example.test/wp-includes/' . ltrim($path, '/'), 10, 2);
    if (isset($in['locale'])) { $l = tc_in($in['locale']); add_filter('locale', static fn() => $l); }
    foreach ($in['hooks'] ?? [] as $h) {
        switch ($h) {
            case 'plugins': add_filter('tiny_mce_plugins', static fn($p) => array_merge($p, ['extra', 'charmap'])); break;
            case 'captions': add_filter('disable_captions', '__return_true'); break;
            case 'buttons':
                add_filter('mce_buttons', static fn($b) => array_merge($b, ['mybtn']));
                add_filter('mce_buttons_2', static fn($b) => array_slice($b, 1));
                add_filter('mce_buttons_3', static fn($b) => ['x', 'y']);
                add_filter('mce_buttons_4', static fn($b) => ['z']);
                break;
            case 'external': add_filter('mce_external_plugins', static fn($p) => ['p' => 'https://x.test/p.js']); break;
            case 'settings': add_filter('wp_editor_settings', static fn($s) => ['tinymce' => ['toolbar1' => 'a,b', 'custom' => '{x:1}', 'flag' => true, 'empty' => '']]); break;
            case 'before_init':
                add_filter('tiny_mce_before_init', static function ($s) { unset($s['classic_block_editor']); $s['init_cb'] = 'function(){}'; $s['num'] = 5; return $s; });
                break;
        }
    }
}

function tc_dump_registered(WP_Scripts $s): array {
    $out = [];
    foreach ($s->registered as $h => $d) {
        $out[] = [tc_out($h), tc_out($d->src), tc_out($d->deps), tc_out($d->ver)];
    }
    return $out;
}

function tc_run($function, $in) {
    tc_filters($in);
    switch ($function) {
        case 'wp_register_tinymce_scripts':
            $GLOBALS['concatenate_scripts'] = $in['concat'];
            $GLOBALS['compress_scripts'] = $in['compress'];
            $s = new WP_Scripts();
            $s->registered = [];
            wp_register_tinymce_scripts($s, $in['force']);
            return ['registered' => tc_dump_registered($s), 'version' => tc_out($GLOBALS['tinymce_version'])];
        case 'wp_register_development_scripts':
            $s = new WP_Scripts();
            $s->registered = [];
            if ($in['react']) { $s->add('react', '/react.js', ['wp-polyfill'], '18'); }
            wp_register_development_scripts($s);
            return ['registered' => tc_dump_registered($s)];
        case 'wp_tinymce_inline_scripts':
            global $wp_scripts;
            $wp_scripts = new WP_Scripts();
            $wp_scripts->registered = [];
            if ($in['library']) { $wp_scripts->add('wp-block-library', '/lib.js', [], '1'); }
            wp_tinymce_inline_scripts();
            return ['before' => tc_out($wp_scripts->get_data('wp-block-library', 'before'))];
        case '_WP_Editors::wp_fullscreen_html':
            $n = [];
            add_action('deprecated_function_run', static function ($fn, $r, $v) use (&$n) { $n[] = [tc_out($fn), tc_out((string) $r), tc_out($v)]; }, 10, 3);
            add_filter('deprecated_function_trigger_error', '__return_false');
            _WP_Editors::wp_fullscreen_html();
            return $n;
        default:
            // Printing helpers: a sequence of calls in one process (the class keeps statics).
            add_filter('user_can_richedit', static fn() => $in['richedit']);
            if (!empty($in['rtl'])) { $GLOBALS['wp_locale']->text_direction = 'rtl'; }
            // wp_print_scripts( array( 'wp-tinymce' ) ) prints nothing for a source-less handle.
            wp_deregister_script('wp-tinymce-root');
            wp_deregister_script('wp-tinymce');
            wp_register_script('wp-tinymce', false);
            $results = [];
            foreach ($in['calls'] as $call) {
                ob_start();
                switch ($call) {
                    case 'link': _WP_Editors::wp_link_dialog(); break;
                    case 'tinymce': _WP_Editors::print_tinymce_scripts(); break;
                    case 'default': _WP_Editors::print_default_editor_scripts(); break;
                }
                $o = ob_get_clean();
                $o = preg_replace('/(id="_ajax_linking_nonce" name="_ajax_linking_nonce" value=")[0-9a-f]+(")/', '$1{NONCE}$2', $o);
                $results[] = tc_out($o);
            }
            return $results;
    }
}
