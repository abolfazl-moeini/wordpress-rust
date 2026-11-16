<?php
// Load only the real function declarations: no WordPress bootstrap/database.
// A fresh process per case permits independent constant definitions.
require $argv[1];
$constants = json_decode(stream_get_contents(STDIN), true, 512, JSON_THROW_ON_ERROR);
foreach ($constants as $name => $value) { define($name, $value); }
echo json_encode((bool) is_multisite(), JSON_THROW_ON_ERROR);
