<?php
// Static source inventory: tokenize PHP; never evaluate the files being indexed.
$reference = $argv[1];
$pin = json_decode(file_get_contents(dirname($reference) . '/REFERENCE_VERSION'), true, 512, JSON_THROW_ON_ERROR);
$symbols = [];
$add = static function (string $kind, string $name, string $source) use (&$symbols): void {
    $id = $kind . ':' . $source . ':' . $name;
    $symbols[$id] = ['id' => $id, 'kind' => $kind, 'name' => $name, 'source' => $source];
};
$files = [];
foreach (new RecursiveIteratorIterator(new RecursiveDirectoryIterator($reference, FilesystemIterator::SKIP_DOTS)) as $file) {
    $relative = substr($file->getPathname(), strlen($reference) + 1);
    if (!str_starts_with($relative, 'wp-content/') && $file->getExtension() === 'php') { $files[$relative] = $file->getPathname(); }
}
ksort($files);
$source_hooks = ['do_action', 'do_action_ref_array', 'do_action_deprecated', 'apply_filters', 'apply_filters_ref_array', 'apply_filters_deprecated'];
// Keep trivia inside dynamic expressions, but ignore it when recognizing literals.
$trivia = static fn ($token) => is_array($token)
    && in_array($token[0], [T_WHITESPACE, T_COMMENT, T_DOC_COMMENT], true);
foreach ($files as $relative => $file) {
    $tokens = token_get_all(file_get_contents($file));
    $depth = 0; $classes = []; $pending_class = null; $namespace = '';
    foreach ($tokens as $i => $token) {
        if (is_string($token)) {
            if ($token === '{') { $depth++; if ($pending_class !== null) { $classes[] = ['name' => $pending_class, 'depth' => $depth]; $pending_class = null; } }
            if ($token === '}') { if ($classes && end($classes)['depth'] === $depth) { array_pop($classes); } $depth--; }
            continue;
        }
        if (in_array($token[0], [T_CURLY_OPEN, T_DOLLAR_OPEN_CURLY_BRACES], true)) { $depth++; }
        if ($token[0] === T_NAMESPACE) {
            $namespace = '';
            for ($j = $i + 1; $j < count($tokens) && !in_array($tokens[$j], [';', '{'], true); $j++) {
                if (is_array($tokens[$j]) && in_array($tokens[$j][0], [T_STRING, T_NAME_QUALIFIED, T_NS_SEPARATOR], true)) { $namespace .= $tokens[$j][1]; }
            }
        }
        if (in_array($token[0], [T_CLASS, T_INTERFACE, T_TRAIT, T_ENUM], true)) {
            // Foo::class is not a declaration.
            $previous = $i - 1;
            while ($previous >= 0 && is_array($tokens[$previous]) && $tokens[$previous][0] === T_WHITESPACE) { $previous--; }
            if ($previous >= 0 && is_array($tokens[$previous]) && $tokens[$previous][0] === T_DOUBLE_COLON) { continue; }
            $name = null;
            for ($j = $i + 1; $j < count($tokens); $j++) {
                if (is_array($tokens[$j]) && in_array($tokens[$j][0], [T_WHITESPACE, T_COMMENT, T_DOC_COMMENT], true)) { continue; }
                if (is_array($tokens[$j]) && $tokens[$j][0] === T_STRING) { $name = $tokens[$j][1]; }
                break;
            }
            $pending_class = $name ? ($namespace ? $namespace . '\\' : '') . $name : 'anonymous@' . $token[2];
            if ($name) { $add('class', $pending_class, $relative); }
        }
        if ($token[0] === T_FUNCTION) {
            for ($j = $i + 1; $j < count($tokens); $j++) {
                $next = $tokens[$j];
                if ($next === '&' || (is_array($next) && in_array($next[0], [T_WHITESPACE, T_COMMENT, T_DOC_COMMENT, T_AMPERSAND_NOT_FOLLOWED_BY_VAR_OR_VARARG, T_AMPERSAND_FOLLOWED_BY_VAR_OR_VARARG], true))) { continue; }
                if (is_array($next) && $next[0] === T_STRING) {
                    $class = $classes ? end($classes) : null;
                    $method = $class && $class['depth'] === $depth;
                    $name = $method ? $class['name'] . '::' . $next[1] : ($namespace ? $namespace . '\\' : '') . $next[1];
                    $add($method ? 'method' : 'function', $name, $relative);
                }
                break;
            }
        }
        if ($token[0] === T_STRING && in_array(strtolower($token[1]), $source_hooks, true)) {
            // Only global dispatch calls name hooks. Method calls use a WP_Hook
            // instance whose arguments are values, and declarations name parameters.
            $previous = $i - 1;
            while ($previous >= 0 && is_array($tokens[$previous]) && in_array($tokens[$previous][0], [
                T_WHITESPACE, T_COMMENT, T_DOC_COMMENT, T_AMPERSAND_NOT_FOLLOWED_BY_VAR_OR_VARARG,
                T_AMPERSAND_FOLLOWED_BY_VAR_OR_VARARG,
            ], true)) {
                $previous--;
            }
            if ($previous >= 0 && is_array($tokens[$previous]) && in_array($tokens[$previous][0], [
                T_FUNCTION, T_OBJECT_OPERATOR, T_NULLSAFE_OBJECT_OPERATOR, T_DOUBLE_COLON,
            ], true)) {
                continue;
            }
            $j = $i + 1;
            while (isset($tokens[$j]) && $trivia($tokens[$j])) { $j++; }
            if (($tokens[$j] ?? null) !== '(') { continue; }
            $argument = []; $level = 0;
            for ($j++; $j < count($tokens); $j++) {
                $part = $tokens[$j];
                if (is_string($part) && $part === ',' && $level === 0) { break; }
                if (is_string($part) && $part === ')' && $level === 0) { break; }
                // PHP tokenizes interpolation openings as arrays, but their
                // closing braces as strings. Count both sides of each pair.
                if (in_array($part, ['(', '[', '{'], true)
                    || (is_array($part) && in_array($part[0], [T_CURLY_OPEN, T_DOLLAR_OPEN_CURLY_BRACES, T_ATTRIBUTE], true))) {
                    $level++;
                }
                if (in_array($part, [')', ']', '}'], true)) { $level--; }
                $argument[] = $part;
            }
            $significant = array_values(array_filter($argument, static fn ($part) => !$trivia($part)));
            if (!$significant || (count($significant) === 1 && is_array($significant[0]) && $significant[0][0] === T_ELLIPSIS)) {
                continue;
            }
            $first = $significant[0];
            if (count($significant) === 1 && is_array($first) && $first[0] === T_CONSTANT_ENCAPSED_STRING) {
                $literal = ltrim($first[1], 'bB');
                $contents = substr($literal, 1, -1);
                $name = $literal[0] === "'"
                    ? strtr($contents, ["\\'" => "'", "\\\\" => "\\"])
                    : stripcslashes($contents);
            } else {
                $expression = implode('', array_map(static fn ($part) => is_array($part) ? $part[1] : $part, $argument));
                $name = 'dynamic: ' . preg_replace('/\s+/', ' ', trim($expression));
            }
            $add('hook', $name, $relative);
        }
    }
    if (preg_match('~^wp-admin/(?:(?:network|user)/)?[^/]+\.php$~D', $relative)) {
        $add('admin-entry', $relative, $relative);
    }
}
foreach (glob($reference . '/wp-includes/blocks/*/block.json') as $file) {
    $block = json_decode(file_get_contents($file), true, 512, JSON_THROW_ON_ERROR);
    $add('block', $block['name'], substr($file, strlen($reference) + 1));
}
ksort($symbols);
$inventory = [
    'reference_version' => $pin['version'],
    'static_parser_sha256' => hash_file('sha256', __FILE__),
    'symbols' => array_values($symbols),
];
file_put_contents($argv[2], json_encode($inventory, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR) . "\n");
echo count($symbols) . " static symbols inventoried\n";
