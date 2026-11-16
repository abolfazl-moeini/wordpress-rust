"""Live block-template resolution evidence against the pinned PHP oracle."""
import json
import subprocess


def cases(native, root, local, binary, config, selected):
    suite = 'theme:templates'
    if selected is not None and selected != suite:
        return []
    corpus = json.loads((local / 'corpus.json').read_text())
    names = {'home', 'post-published', 'post-second', 'post-third', 'post-private',
             'post-draft', 'post-future', 'post-password', 'post-page', 'category',
             'tag', 'author', 'date', 'search', 'page-two', '404', 'canonical', 'malformed'}
    paths = [row['path'] for row in corpus['cases'] if row['id'].removeprefix('http:') in names]
    inputs = local / 'theme-inputs.json'
    inputs.write_text(json.dumps(paths))
    expected = json.loads(native.wp('eval-file', str(root / 'harness/php/theme-check.php'), str(inputs)))
    result = subprocess.run([str(binary), 'query-check', '--templates', '--config', str(config), str(inputs)],
                            text=True, capture_output=True, timeout=60)
    if result.returncode:
        raise RuntimeError('Theme probe failed: ' + result.stderr)
    actual = json.loads(result.stdout)
    differences = [{'reference': want, 'wprs': got} for want, got in zip(expected, actual) if want != got]
    return [{'id': suite, 'kind': 'theme',
             'passed': len(actual) == len(expected) == len(names) and not differences,
             'programs': len(expected), 'differences': differences}]
