<?php
require_once __DIR__ . '/golden-output.php';
// Test oracle only. Replays operation programs on the pinned WP_Interactivity_API (a fresh
// instance per case) and its wrapper functions.
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];
$GLOBALS['wprs_ia_notices'] = [];
add_action('doing_it_wrong_run', static function ($fn, $msg, $ver) {
    $GLOBALS['wprs_ia_notices'][] = [['hex' => bin2hex($fn)], ['hex' => bin2hex($msg)], ['hex' => bin2hex($ver)]];
}, 10, 3);
add_filter('doing_it_wrong_trigger_error', '__return_false');

function ia_in($v) {
    if (!is_array($v)) { return $v; }
    if (isset($v['hex'])) { return hex2bin($v['hex']); }
    if (isset($v['closure'])) {
        $c = $v['closure'];
        $api = $GLOBALS['wprs_ia_api'];
        if (!empty($c['throws'])) { return static function () { throw new Exception('x'); }; }
        if (isset($c['call'])) {
            $ns = isset($c['ns']) ? ia_in($c['ns']) : null;
            return match ($c['call']) {
                'get_context' => static fn() => $api->get_context($ns),
                'state' => static fn() => $api->state($ns),
                'get_element' => static fn() => $api->get_element(),
            };
        }
        $ret = ia_in($c['returns'] ?? null);
        return static fn() => $ret;
    }
    $array = [];
    foreach ($v['array'] as [$k, $val]) { $array[ia_in($k)] = ia_in($val); }
    return $array;
}

function ia_out($v) {
    if (is_string($v)) { return ['hex' => bin2hex($v)]; }
    if ($v instanceof Closure) { return ['closure' => true]; }
    if (is_array($v)) {
        $out = [];
        foreach ($v as $k => $item) { $out[] = [is_string($k) ? ['hex' => bin2hex($k)] : $k, ia_out($item)]; }
        return ['array' => $out];
    }
    return $v;
}

function ia_prop($api, $name) {
    return (new ReflectionProperty(WP_Interactivity_API::class, $name))->getValue($api);
}

function ia_run($in) {
    $GLOBALS['wprs_ia_notices'] = [];
    $api = new WP_Interactivity_API();
    $GLOBALS['wprs_ia_api'] = $api;
    $results = [];
    foreach ($in['ops'] as $op) {
        switch ($op['op']) {
            case 'state': $results[] = ia_out($api->state(ia_in($op['ns']), ia_in($op['state']))); break;
            case 'config': $results[] = ia_out($api->config(ia_in($op['ns']), ia_in($op['config']))); break;
            case 'process': $results[] = ia_out($api->process_directives(ia_in($op['html']))); break;
            case 'router_data': $results[] = ia_out($api->filter_script_module_interactivity_router_data(ia_in($op['data']))); break;
            case 'module_data': $results[] = ia_out($api->filter_script_module_interactivity_data(ia_in($op['data']))); break;
            case 'get_context': $results[] = ia_out($api->get_context(ia_in($op['ns']))); break;
            case 'get_element': $results[] = ia_out($api->get_element()); break;
            case 'client_nav': $api->add_client_navigation_support_to_script_module(ia_in($op['id'])); $results[] = null; break;
            case 'attrs': $results[] = ia_out($api->add_load_on_client_navigation_attribute_to_script_modules(ia_in($op['attributes']))); break;
            case 'data_wp_context': $results[] = ia_out(wp_interactivity_data_wp_context(ia_in($op['context']), ia_in($op['ns']))); break;
            case 'router_markup': ob_start(); $api->print_router_markup(); $results[] = ia_out(ob_get_clean()); break;
            case 'router_styles': $results[] = ia_out((new ReflectionMethod($api, 'get_router_animation_styles'))->invoke($api)); break;
            case 'dump':
                $results[] = ['state' => ia_out(ia_prop($api, 'state_data')), 'config' => ia_out(ia_prop($api, 'config_data')), 'derived' => ia_out(ia_prop($api, 'derived_state_closures'))];
                break;
            case 'add_hooks':
                $api->add_hooks();
                $found = [];
                foreach (['script_module_data_@wordpress/interactivity', 'script_module_data_@wordpress/interactivity-router', 'wp_script_attributes'] as $hook) {
                    foreach ($GLOBALS['wp_filter'][$hook]->callbacks ?? [] as $priority => $cbs) {
                        foreach ($cbs as $cb) {
                            if (is_array($cb['function']) && $cb['function'][0] === $api) { $found[] = [ia_out($hook), ia_out($cb['function'][1]), $priority]; }
                        }
                    }
                    remove_all_filters($hook);
                }
                $results[] = $found;
                break;
            case 'private':
                $m = new ReflectionMethod(WP_Interactivity_API::class, $op['name']);
                $args = array_map('ia_in', $op['args']);
                $results[] = ia_out($m->isStatic() ? $m->invoke(null, ...$args) : $m->invoke($api, ...$args));
                break;
            case 'static':
                $m = new ReflectionMethod(WP_Interactivity_API::class, $op['name']);
                $args = array_map('ia_in', $op['args']);
                $results[] = ia_out($m->invoke(null, ...$args));
                break;
        }
    }
    return ['results' => $results, 'notices' => $GLOBALS['wprs_ia_notices']];
}

$output = [];
foreach ($inputs['cases'] as $case) {
    $output[] = ['id' => $case['id'], 'input' => $case['input'], 'expected' => ia_run($case['input'])];
}
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'function' => $function,
    'reference' => 'wp-includes/interactivity-api/class-wp-interactivity-api.php::' . $function,
    'cases' => $output,
]);
echo count($output) . " {$function} cases written\n";
