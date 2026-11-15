<?php
// Harness-only fixture transfer. PHP serialization never enters Rust server paths.
// Invoke with WP-CLI eval-file after loading the disposable reference.
$mode = $args[0];
$root = dirname(__DIR__, 2);
$c = json_decode(file_get_contents($root . '/harness/.local/credentials.json'), true, 512, JSON_THROW_ON_ERROR);
mysqli_report(MYSQLI_REPORT_ERROR | MYSQLI_REPORT_STRICT);
$open = static function (string $database, string $password): mysqli {
    $db = new mysqli('127.0.0.1', $database, $password, $database, 3307);
    $db->set_charset('utf8mb4');
    $db->query('SET SESSION information_schema_stats_expiry = 0');
    // Oracle can contain zero dates. This is test transport, not the product wpdb.
    $db->query("SET SESSION sql_mode = ''");
    return $db;
};
$reference = $open('wprs_reference', $c['reference_password']);
$target = $open('wprs_test', $c['wprs_password']);
$tables = array_map(static fn($r) => $r[0], $reference->query('SHOW TABLES')->fetch_all());
foreach ($tables as $table) {
    if (!preg_match('/^wp_[a-z0-9_]+$/D', $table)) { throw new RuntimeException('Unexpected reference table identifier'); }
}
$structured = static fn(string $table, string $column): bool =>
    ($table === 'wp_options' && $column === 'option_value') ||
    (str_ends_with($table, 'meta') && in_array($column, ['meta_value', 'site_meta_value'], true));
$object_map = static function ($value) use (&$object_map) {
    if (is_object($value)) {
        $map = get_object_vars($value);
        $name = $map['__PHP_Incomplete_Class_Name'] ?? get_class($value);
        unset($map['__PHP_Incomplete_Class_Name']);
        return ['__php_class' => $name, '__php_properties' => $object_map($map)];
    }
    if (is_array($value)) { foreach ($value as $key => $v) { $value[$key] = $object_map($v); } }
    return $value;
};
$decode_reference = static function (string $value) use ($object_map) {
    if (!is_serialized($value)) { return $value; }
    // allowed_classes=false prevents object construction and wakeup callbacks.
    $decoded = @unserialize(trim($value), ['allowed_classes' => false]);
    if ($decoded === false && trim($value) !== 'b:0;') { throw new RuntimeException('Invalid serialized fixture value'); }
    return $object_map($decoded);
};
$decode_target = static function (string $value) {
    if ($value !== '' && str_contains('{["', $value[0])) {
        try { return json_decode($value, true, 512, JSON_THROW_ON_ERROR); }
        catch (JsonException $e) { /* Not a whole valid JSON document: plain string. */ }
    }
    return $value;
};
$encode_target = static function ($value) use ($decode_target): string {
    if (is_array($value) || is_object($value)) { return json_encode($value, JSON_THROW_ON_ERROR | JSON_UNESCAPED_UNICODE | JSON_PRESERVE_ZERO_FRACTION); }
    if (is_string($value)) {
        return $decode_target($value) !== $value ? json_encode($value, JSON_THROW_ON_ERROR | JSON_UNESCAPED_UNICODE) : $value;
    }
    if ($value === false || $value === null) { return ''; }
    if ($value === true) { return '1'; }
    return (string)$value;
};
if ($mode === 'transfer') {
    // Only the named disposable target database is ever changed.
    $existing = array_map(static fn($r) => $r[0], $target->query('SHOW TABLES')->fetch_all());
    if (array_diff($existing, $tables)) { throw new RuntimeException('Target contains unknown tables; refusing fixture replacement'); }
    foreach ($tables as $table) {
        $ddl = $reference->query("SHOW CREATE TABLE `$table`")->fetch_row()[1];
        $target->query("DROP TABLE IF EXISTS `$table`");
        $target->query($ddl);
        $result = $reference->query("SELECT * FROM `$table`");
        $columns = array_map(static fn($field) => $field->name, $result->fetch_fields());
        foreach ($columns as $col) { if (!preg_match('/^[a-zA-Z0-9_]+$/D', $col)) { throw new RuntimeException('Unexpected column'); } }
        $column_sql = implode(',', array_map(static fn($col) => "`$col`", $columns));
        $statement = $target->prepare("INSERT INTO `$table` ($column_sql) VALUES (" . implode(',', array_fill(0, count($columns), '?')) . ')');
        while ($row = $result->fetch_assoc()) {
            $values = [];
            foreach ($row as $column => $value) { $values[] = $structured($table, $column) ? $encode_target($decode_reference($value)) : $value; }
            $statement->bind_param(str_repeat('s', count($values)), ...$values);
            $statement->execute();
        }
    }
    echo count($tables) . " tables transferred\n";
} elseif ($mode !== 'compare') { throw new RuntimeException('Unknown snapshot command'); }
$diffs = [];
$counts = [];
$target_tables = array_map(static fn($r) => $r[0], $target->query('SHOW TABLES')->fetch_all());
if ($tables !== $target_tables) { $diffs[] = ['kind' => 'table-list']; }
foreach ($tables as $table) {
    $rows = [];
    foreach ([[$reference, $decode_reference], [$target, $decode_target]] as [$db, $decoder]) {
        $set = [];
        foreach ($db->query("SELECT * FROM `$table`")->fetch_all(MYSQLI_ASSOC) as $row) {
            foreach ($row as $column => $value) {
                if ($structured($table, $column)) {
                    $decoded = $decoder($value);
                    // Scalars stay WordPress text on disk; structured values are compared semantically.
                    $row[$column] = is_array($decoded) || is_object($decoded) ? ['structured' => $decoded] : ['scalar' => (string)$decoded];
                }
            }
            $set[] = json_encode($row, JSON_THROW_ON_ERROR | JSON_UNESCAPED_UNICODE | JSON_PRESERVE_ZERO_FRACTION);
        }
        sort($set, SORT_STRING);
        $rows[] = $set;
    }
    $counts[$table] = count($rows[0]);
    if ($rows[0] !== $rows[1]) { $diffs[] = ['kind' => 'rows', 'table' => $table, 'reference_count' => count($rows[0]), 'target_count' => count($rows[1])]; }
    // Compare semantic schema metadata. SHOW CREATE can add redundant column
    // CHARACTER SET clauses when identical DDL is replayed in another database.
    $schemas = [];
    foreach ([$reference, $target] as $db) {
        $columns = $db->query("SELECT COLUMN_NAME,COLUMN_TYPE,IS_NULLABLE,COLUMN_DEFAULT,EXTRA,COLLATION_NAME,CHARACTER_SET_NAME,ORDINAL_POSITION,GENERATION_EXPRESSION FROM information_schema.COLUMNS WHERE TABLE_SCHEMA=DATABASE() AND TABLE_NAME='$table' ORDER BY ORDINAL_POSITION")->fetch_all(MYSQLI_ASSOC);
        $indexes = $db->query("SELECT INDEX_NAME,NON_UNIQUE,SEQ_IN_INDEX,COLUMN_NAME,COLLATION,SUB_PART,NULLABLE,INDEX_TYPE,COMMENT,INDEX_COMMENT,IS_VISIBLE,EXPRESSION FROM information_schema.STATISTICS WHERE TABLE_SCHEMA=DATABASE() AND TABLE_NAME='$table' ORDER BY INDEX_NAME,SEQ_IN_INDEX")->fetch_all(MYSQLI_ASSOC);
        $options = $db->query("SELECT ENGINE,ROW_FORMAT,TABLE_COLLATION,CREATE_OPTIONS,AUTO_INCREMENT FROM information_schema.TABLES WHERE TABLE_SCHEMA=DATABASE() AND TABLE_NAME='$table'")->fetch_all(MYSQLI_ASSOC);
        $schemas[] = [$columns, $indexes, $options];
    }
    if ($schemas[0] !== $schemas[1]) { $diffs[] = ['kind' => 'schema', 'table' => $table]; }
}
file_put_contents($args[1], json_encode(['passed' => !$diffs, 'tables' => count($tables), 'rows' => array_sum($counts), 'row_counts' => $counts, 'differences' => $diffs], JSON_PRETTY_PRINT | JSON_THROW_ON_ERROR) . "\n");
echo count($diffs) . " snapshot differences\n";
