<?php
// Test interpreter calls pinned plugin.php / WP_Hook, never a reimplementation.
$programs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$version = get_bloginfo('version');
$output = [];
foreach ($programs as $i => $program) {
    $saved = [$GLOBALS['wp_filter'], $GLOBALS['wp_actions'], $GLOBALS['wp_filters'], $GLOBALS['wp_current_filter']];
    $GLOBALS['wp_filter'] = [];
    $GLOBALS['wp_actions'] = [];
    $GLOBALS['wp_filters'] = [];
    $GLOBALS['wp_current_filter'] = [];
    try {
        $callbacks = [];
        $calls = [];
        $invocations = [];
        $run = null;
        foreach ($program['callbacks'] as $definition) {
            $id = $definition['id'];
            $callbacks[$id] = static function (...$arguments) use ($id, $definition, &$run, &$calls, &$invocations) {
                $current = current_filter();
                $priority = isset($GLOBALS['wp_filter'][$current]) ? $GLOBALS['wp_filter'][$current]->current_priority() : false;
                $calls[] = ['callback' => $id, 'args' => $arguments, 'current' => $current,
                    'doing' => doing_filter(), 'actions' => did_action($current),
                    'filters' => did_filter($current), 'priority' => $priority];
                $invocations[$id] = ($invocations[$id] ?? 0) + 1;
                if (empty($definition['once']) || $invocations[$id] === 1) {
                    foreach ($definition['ops'] ?? [] as $operation) { $run($operation); }
                }
                if (array_key_exists('return', $definition)) { return $definition['return']; }
                $value = $arguments[0] ?? null;
                return isset($definition['append']) ? (string)$value . $definition['append'] : $value;
            };
        }
        $run = static function ($operation) use (&$callbacks, &$run) {
            $hook = $operation['hook'] ?? 'subject';
            $priority = $operation['priority'] ?? 10;
            return match ($operation['op']) {
                'add' => add_filter($hook, $callbacks[$operation['callback']], $priority, $operation['accepted_args'] ?? 1),
                'remove' => remove_filter($hook, $callbacks[$operation['callback']], $priority),
                'remove_all' => remove_all_filters($hook, $operation['priority'] ?? false),
                'has' => has_filter($hook, isset($operation['callback']) ? $callbacks[$operation['callback']] : false, $operation['priority'] ?? false),
                'filter' => apply_filters($hook, $operation['value'], ...($operation['args'] ?? [])),
                'action' => do_action($hook, ...($operation['args'] ?? [])),
                'current' => current_filter(),
                'doing' => doing_filter($operation['hook'] ?? null),
                'did_action' => did_action($hook),
                'did_filter' => did_filter($hook),
                default => throw new RuntimeException('Unknown hook test operation'),
            };
        };
        $results = [];
        foreach ($program['ops'] as $operation) { $results[] = $run($operation); }
        $counts = [];
        foreach (['subject', 'inner', 'all', 'missing'] as $hook) {
            $counts[$hook] = ['actions' => did_action($hook), 'filters' => did_filter($hook)];
        }
        $output[] = ['id' => sprintf('hooks:%04d', $i), 'input' => $program,
            'expected' => ['results' => $results, 'calls' => $calls, 'counts' => $counts,
                'current' => current_filter(), 'doing' => doing_filter()]];
    } finally {
        [$GLOBALS['wp_filter'], $GLOBALS['wp_actions'], $GLOBALS['wp_filters'], $GLOBALS['wp_current_filter']] = $saved;
    }
}
file_put_contents($args[1], wp_json_encode(['reference_version' => $version,
    'source' => 'wp-includes/plugin.php; wp-includes/class-wp-hook.php', 'cases' => $output],
    JSON_PRETTY_PRINT | JSON_PRESERVE_ZERO_FRACTION | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES) . "\n");
echo count($output) . " hook oracle programs generated\n";
