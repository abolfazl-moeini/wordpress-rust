import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import instance


class InstancePortTests(unittest.TestCase):
    def test_main_smoke_keeps_legacy_ports(self):
        with patch.object(instance, 'LEGACY', True):
            self.assertEqual((8081, 8080), instance.ports())

    def test_port_pairs_are_persistent_and_isolated(self):
        with tempfile.TemporaryDirectory() as directory:
            shared = Path(directory)
            with patch.multiple(instance, SHARED=shared, LEGACY=False), patch.object(instance, '_free', return_value=True):
                with patch.object(instance, 'DIR', shared / 'instances/first'):
                    first = instance.ports()
                    self.assertEqual(first, instance.ports())
                with patch.object(instance, 'DIR', shared / 'instances/second'):
                    second = instance.ports()
                    self.assertEqual(second, instance.ports())
                self.assertFalse(set(first) & set(second))

    def test_busy_ports_are_skipped(self):
        with tempfile.TemporaryDirectory() as directory:
            shared = Path(directory)
            with patch.multiple(instance, SHARED=shared, DIR=shared / 'instances/test', LEGACY=False):
                with patch.object(instance, '_free', side_effect=lambda port: port > instance.FIRST_INSTANCE_PORT + 1):
                    self.assertEqual((instance.FIRST_INSTANCE_PORT + 2, instance.FIRST_INSTANCE_PORT + 3), instance.ports())


if __name__ == '__main__':
    unittest.main()
