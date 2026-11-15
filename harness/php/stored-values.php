<?php
// Harness implementation of SPEC §5.3 JSON storage; not a WordPress port.
// PHP provides the scalar casts and json_encode/json_decode oracle.
function wprs_decode_stored(string $value) {
    if ($value !== '' && str_contains('{["', $value[0])) {
        try { return json_decode($value, true, 512, JSON_THROW_ON_ERROR); }
        catch (JsonException $e) { /* Not a whole valid JSON document: plain string. */ }
    }
    return $value;
}
function wprs_encode_stored($value): string {
    if (is_array($value) || is_object($value)) { return json_encode($value, JSON_THROW_ON_ERROR | JSON_UNESCAPED_UNICODE | JSON_PRESERVE_ZERO_FRACTION); }
    if (is_string($value)) {
        return wprs_decode_stored($value) !== $value ? json_encode($value, JSON_THROW_ON_ERROR | JSON_UNESCAPED_UNICODE) : $value;
    }
    if ($value === false || $value === null) { return ''; }
    if ($value === true) { return '1'; }
    return (string)$value;
}
