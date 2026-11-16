<?php
// One complete case per line keeps generated diffs compact. JSON values and
// scalar types are unchanged; this is formatting only, with no case filtering.
function wprs_write_golden(string $path, array $document): void {
    $flags = JSON_THROW_ON_ERROR | JSON_PRESERVE_ZERO_FRACTION | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES;
    $cases = $document['cases'];
    unset($document['cases']);
    $header = substr(json_encode($document, $flags), 0, -1);
    $lines = array_map(static fn($case) => json_encode($case, $flags, 4096), $cases);
    file_put_contents($path, $header . ",\n\"cases\":[\n" . implode(",\n", $lines) . "\n]}\n");
}

function wprs_url_transport($value) {
    if (is_float($value) && !is_finite($value)) { return ['float' => is_nan($value) ? 'NAN' : ($value < 0 ? '-INF' : 'INF')]; }
    if (is_string($value)) { return ['bytes' => bin2hex($value)]; }
    if (is_array($value)) {
        $result = [];
        foreach ($value as $key => $item) { $result[] = [wprs_url_transport($key), wprs_url_transport($item)]; }
        return ['array' => $result];
    }
    return $value;
}
