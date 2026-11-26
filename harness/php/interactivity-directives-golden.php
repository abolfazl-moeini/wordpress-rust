<?php
require_once __DIR__ . '/golden-output.php';
// Test oracle only. Replays operation programs on the pinned WP_Interactivity_API_Directives_Processor.
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];
$GLOBALS['wprs_id_notices'] = [];
add_action('doing_it_wrong_run', static function ($fn, $msg, $ver) { $GLOBALS['wprs_id_notices'][] = [['hex' => bin2hex($fn)], ['hex' => bin2hex($msg)], ['hex' => bin2hex($ver)]]; }, 10, 3);
add_filter('doing_it_wrong_trigger_error', '__return_false');

function id_h($s) { return ['hex' => bin2hex((string) $s)]; }

function id_run($in) {
    $GLOBALS['wprs_id_notices'] = [];
    $p = new WP_Interactivity_API_Directives_Processor(hex2bin($in['html']['hex']));
    $results = [];
    foreach ($in['ops'] as $op) {
        switch ($op['op']) {
            case 'next_tag':
                $q = ['tag_closers' => $op['closers'] ? 'visit' : 'skip'];
                if (isset($op['tag'])) { $q['tag_name'] = $op['tag']; }
                $results[] = $p->next_tag($q); break;
            case 'tag': $t = $p->get_tag(); $results[] = null === $t ? null : id_h($t); break;
            case 'is_closer': $results[] = $p->is_tag_closer(); break;
            case 'content': $c = $p->get_content_between_balanced_template_tags(); $results[] = null === $c ? null : id_h($c); break;
            case 'set_content': $results[] = $p->set_content_between_balanced_tags(hex2bin($op['text']['hex'])); break;
            case 'append': $results[] = $p->append_content_after_template_tag_closer(hex2bin($op['text']['hex'])); break;
            case 'skip': $results[] = $p->skip_to_tag_closer(); break;
            case 'balanced': $results[] = $p->next_balanced_tag_closer_tag(); break;
            case 'has_closer': $results[] = $p->has_and_visits_its_closer_tag(); break;
            case 'html': $results[] = id_h($p->get_updated_html()); break;
        }
    }
    $results[] = id_h($p->get_updated_html());
    return ['results' => $results, 'notices' => $GLOBALS['wprs_id_notices']];
}

$output = [];
foreach ($inputs['cases'] as $case) {
    $output[] = ['id' => $case['id'], 'input' => $case['input'], 'expected' => id_run($case['input'])];
}
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'function' => $function,
    'reference' => 'wp-includes/interactivity-api/class-wp-interactivity-api-directives-processor.php::' . $function,
    'cases' => $output,
]);
echo count($output) . " {$function} cases written\n";
