<?php
global $wpdb;
$mode = $args[0];
$path = $args[1];
if (strpos($wpdb->dbname, 'wprs_reference') !== 0 || $wpdb->prefix !== 'wp_') {
    throw new RuntimeException('REST write checkpoints require the disposable reference database');
}
$tables = $wpdb->get_col('SHOW TABLES');
foreach ($tables as $table) {
    if (!preg_match('/^wp_[a-z0-9_]+$/D', $table)) {
        throw new RuntimeException('Unexpected fixture table identifier');
    }
}
if ($mode === 'save') {
    $saved = [];
    foreach ($tables as $table) {
        $next = $wpdb->get_var($wpdb->prepare('SELECT AUTO_INCREMENT FROM information_schema.TABLES WHERE TABLE_SCHEMA=DATABASE() AND TABLE_NAME=%s', $table));
        $saved[$table] = ['rows' => $wpdb->get_results("SELECT * FROM `$table`", ARRAY_A), 'next' => $next];
    }
    $file = fopen($path, 'x');
    if (!$file || !chmod($path, 0600)) {
        throw new RuntimeException('Could not create private fixture checkpoint');
    }
    fwrite($file, json_encode($saved, JSON_THROW_ON_ERROR));
    fclose($file);
} elseif ($mode === 'restore') {
    $saved = json_decode(file_get_contents($path), true, 512, JSON_THROW_ON_ERROR);
    if (array_keys($saved) !== $tables) {
        throw new RuntimeException('Fixture checkpoint table list differs');
    }
    $wpdb->query('START TRANSACTION');
    try {
        foreach ($saved as $table => $data) {
            if ($wpdb->query("DELETE FROM `$table`") === false) {
                throw new RuntimeException('Fixture restore delete failed');
            }
            foreach ($data['rows'] as $row) {
                if ($wpdb->insert($table, $row) === false) {
                    throw new RuntimeException('Fixture restore insert failed');
                }
            }
        }
        $wpdb->query('COMMIT');
    } catch (Throwable $error) {
        $wpdb->query('ROLLBACK');
        throw $error;
    }
    foreach ($saved as $table => $data) {
        if ($data['next'] !== null) {
            $next = (int)$data['next'];
            if ($wpdb->query("ALTER TABLE `$table` AUTO_INCREMENT=$next") === false) {
                throw new RuntimeException('Fixture sequence restore failed');
            }
        }
    }
    unlink($path);
} else {
    throw new RuntimeException('Unknown REST checkpoint operation');
}
