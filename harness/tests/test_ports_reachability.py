import contextlib
import io
from pathlib import Path
import tempfile
import unittest

from ports_reachability import Sources, Symbols, classify, lexical_symbol, summarize


class ReachabilityTest(unittest.TestCase):
    def test_exact_symbol_owner_excludes_arguments_and_trait_impls(self):
        self.assertEqual(lexical_symbol('wprs::server::route::<wprs::vectors::check>'),
                         ('wprs::server::route', False))
        self.assertEqual(lexical_symbol('<wprs::api::Registry<Vec<u8>>>::read'),
                         ('wprs::api::Registry::read', False))
        self.assertEqual(lexical_symbol('_<wprs::api::Registry>::read'),
                         ('wprs::api::Registry::read', True))
        self.assertIsNone(lexical_symbol('<wprs::api::Registry<Vec<u8>> as Trait>::read'))

    def test_classification_and_gate(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / 'Cargo.toml').write_text('')
            src = root / 'src'
            src.mkdir()
            (src / 'main.rs').write_text('#[path = "relocated.rs"]\nmod renamed;\nmod probe;\n')
            (src / 'relocated.rs').write_text(
                'fn shared() {}\nfn dropped() {}\nconst SHARED: bool = true;\n'
                'fn generic<T>(_: T) {}\n#[inline(always)]\nfn inlined() {}\n'
                'struct Registry;\nimpl Registry {\n  fn read(&self) {}\n}\n'
            )
            (src / 'probe.rs').write_text('fn test_only() {}\n')
            target = {'kind': ['bin'], 'name': 'wprs', 'src_path': str(src / 'main.rs')}
            sources = Sources(root, {'packages': [{'targets': [target]}]})
            full = Symbols([
                'wprs::renamed::shared', 'wprs::renamed::dropped', 'wprs::probe::test_only',
                'wprs::renamed::generic::<u8>', 'wprs::renamed::inlined',
                '<wprs::renamed::Registry>::read',
            ], {'wprs'})
            app = Symbols([
                'wprs::renamed::shared', 'wprs::renamed::shared::<wprs::renamed::dropped>',
            ], {'wprs'})
            expectations = {
                'src/relocated.rs::shared': ('item-present', False),
                'src/renamed.rs::dropped': ('item-absent', True),
                'wprs::renamed::Registry::read': ('item-absent', True),
                'crate::probe::test_only': ('module-absent', True),
                'src/probe.rs': ('module-absent', False),
                'wprs::renamed::SHARED': ('not-checked', False),
                'wprs::renamed::generic': ('not-checked', False),
                'wprs::renamed::inlined': ('not-checked', False),
                'src/relocated.rs (shared)': ('unresolvable', False),
                'wprs::renamed::missing': ('unresolvable', False),
            }
            for pointer, expected in expectations.items():
                with self.subTest(pointer=pointer):
                    finding = classify(pointer, sources, full, app)
                    self.assertEqual((finding.status, finding.reject), expected)

            findings = {'function:test.php:example': classify('src/renamed.rs::dropped', sources, full, app)}
            key, = findings
            entries = {key: {'cases': ['example']}}
            with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
                self.assertEqual(summarize(entries, findings, enforce=True), 1)
                entries[key]['unverified'] = 'The app discarded this function.'
                self.assertEqual(summarize(entries, findings, enforce=True), 0)
