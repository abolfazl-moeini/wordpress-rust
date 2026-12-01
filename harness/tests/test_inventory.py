"""The static inventory must stop at the boundary of a hook's first argument."""
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest


PHP = shutil.which('php')
PARSER = Path(__file__).resolve().parents[1] / 'php/inventory.php'


@unittest.skipUnless(PHP, 'PHP is needed to tokenize the reference source')
class InventoryTest(unittest.TestCase):
    def test_hooks_keep_only_the_first_argument(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            reference = root / 'wordpress'
            reference.mkdir()
            (root / 'REFERENCE_VERSION').write_text('{"version":"test"}')
            (reference / 'fixture.php').write_text(r'''<?php
do_action( "saved_{$taxonomy}", $id, [$nested, $args] );
do_action( "saved_{$taxonomy}", $another_id );
do_action( "old_${taxonomy}", $id );
apply_filters( "field_{$object->fields[$index]}", $value );
do_action( 'prefix_' . $names[$position($a, $b)], $other_arg );
apply_filters /* inline comment */ ( /* first arg */ 'plain', $value );
do_action( "double", $value );
$callback = do_action(...);
$obj->do_action('method');
Fixture::apply_filters('static');
function do_action($hook, ...$args) {}
class Fixture { public function apply_filters($arg) {} }
''')
            output = root / 'inventory.json'
            subprocess.run([PHP, PARSER, reference, output], check=True, capture_output=True)
            data = json.loads(output.read_text())
        self.assertEqual(data['static_parser_sha256'], hashlib.sha256(PARSER.read_bytes()).hexdigest())
        self.assertEqual({symbol['name'] for symbol in data['symbols'] if symbol['kind'] == 'hook'}, {
            'dynamic: "saved_{$taxonomy}"',
            'dynamic: "old_${taxonomy}"',
            'dynamic: "field_{$object->fields[$index]}"',
            "dynamic: 'prefix_' . $names[$position($a, $b)]",
            'plain',
            'double',
        })
