"""Offline differential suites for PclZip add, extract, delete, merge, and duplicate operations."""

SCRIPT = 'harness/php/pclzip-ops-golden.php'
SRC = 'wp-admin/includes/class-pclzip.php'

MTIME = 1700000000  # 2023-11-14 22:13:20 UTC

SAMPLE_FILES = [
    {'name': 'a.txt', 'content': 'hello world', 'mtime': MTIME},
    {'name': 'sub/b.txt', 'content': 'second file content', 'mtime': MTIME},
    {'name': 'sub/c.log', 'content': 'third log entry', 'mtime': MTIME},
]

PROGRAMS = {
    'PclZip::privAddFileUsingTempFile': [
        {'name': 'temp.txt', 'content': 'hello temp file compression!' * 5, 'mtime': MTIME},
        {'name': 'missing.txt', 'missing': True},
    ],
    'PclZip::privAddFile': [
        {'type': 'virtual_file', 'name': 'v.txt', 'stored': 'v.txt', 'content': 'virtual data', 'mtime': MTIME, 'no_comp': True},
        {'type': 'file', 'name': 'real.txt', 'stored': 'real.txt', 'content': 'real file data', 'mtime': MTIME, 'no_comp': True},
        {'type': 'file', 'name': 'tf.txt', 'stored': 'tf.txt', 'content': 'temp file compressed', 'mtime': MTIME, 'temp_on': True},
        {'type': 'folder', 'name': 'mydir', 'stored': 'mydir', 'mtime': MTIME},
        {'type': 'virtual_file', 'name': '', 'stored': '', 'content': ''},
    ],
    'PclZip::privAddFileList': [
        {'files': [{'name': 'x.txt', 'content': 'xxx', 'mtime': MTIME}, {'name': 'y.txt', 'content': 'yyy', 'mtime': MTIME}], 'no_comp': True},
        {'missing_real': 'does_not_exist.txt'},
    ],
    'PclZip::privAddList': [
        {'files': [{'name': 'p1.txt', 'content': 'one', 'mtime': MTIME}, {'name': 'p2.txt', 'content': 'two', 'mtime': MTIME}], 'comment': 'addlist', 'no_comp': True},
    ],
    'PclZip::privAdd': [
        {'initial': [{'name': 'a.txt', 'content': 'first', 'mtime': MTIME}], 'initial_comment': 'init', 'add': [{'name': 'b.txt', 'content': 'second', 'mtime': MTIME}], 'add_comment': '+more'},
        {'initial': None, 'add': [{'name': 'fresh.txt', 'content': 'brand new', 'mtime': MTIME}], 'comment': 'newzip'},
    ],
    'PclZip::add': [
        {'initial': [{'name': 'a.txt', 'content': 'one', 'mtime': MTIME}], 'add': [{'name': 'b.txt', 'content': 'two', 'mtime': MTIME}], 'prepend_comment': 'pre:'},
        {'initial': None, 'add': [{'name': 'only.txt', 'content': 'solo', 'mtime': MTIME}], 'comment': 'solo'},
        {'invalid_filelist': 42},
    ],
    'PclZip::privExtractFileUsingTempFile': [
        {'name': 'big.txt', 'content': 'deflated temp extraction payload ' * 8, 'mtime': MTIME},
    ],
    'PclZip::privExtractFileInOutput': [
        {'name': 'out_stored.txt', 'content': 'direct output stored', 'mtime': MTIME, 'no_comp': True},
        {'name': 'out_deflated.txt', 'content': 'direct output deflated payload ' * 4, 'mtime': MTIME, 'no_comp': False},
    ],
    'PclZip::privExtractFileAsString': [
        {'name': 'str_stored.txt', 'content': 'string stored', 'mtime': MTIME, 'no_comp': True},
        {'name': 'str_deflated.txt', 'content': 'string deflated payload ' * 4, 'mtime': MTIME, 'no_comp': False},
    ],
    'PclZip::privExtractFile': [
        {'name': 'sub/doc.txt', 'content': 'extracted body', 'mtime': MTIME, 'no_comp': True},
        {'name': 'sub/doc.txt', 'content': 'deflated body ' * 4, 'mtime': MTIME, 'no_comp': False, 'remove_all': True},
        {'name': 'sub/doc.txt', 'content': 'strip prefix', 'mtime': MTIME, 'no_comp': True, 'remove_path': 'sub/'},
        {'name': 'sub/doc.txt', 'content': 'newer test', 'mtime': MTIME, 'no_comp': True, 'pre_existing_newer': True, 'replace_newer': False},
        {'name': 'sub/doc.txt', 'content': 'newer replace', 'mtime': MTIME, 'no_comp': True, 'pre_existing_newer': True, 'replace_newer': True},
        {'name': 'sub/doc.txt', 'content': 'dir conflict', 'mtime': MTIME, 'no_comp': True, 'pre_existing_dir': True},
    ],
    'PclZip::privExtractByRule': [
        {'files': SAMPLE_FILES, 'mode': 'all'},
        {'files': SAMPLE_FILES, 'mode': 'by_name', 'names': ['a.txt']},
        {'files': SAMPLE_FILES, 'mode': 'by_name', 'names': ['sub/']},
        {'files': SAMPLE_FILES, 'mode': 'by_preg', 'preg': '/\\.log$/'},
        {'files': SAMPLE_FILES, 'mode': 'by_index', 'index': '0,2'},
        {'files': SAMPLE_FILES, 'mode': 'as_string'},
        {'files': SAMPLE_FILES, 'mode': 'in_output', 'names': ['a.txt']},
    ],
    'PclZip::extract': [
        {'files': SAMPLE_FILES, 'args': 'all_to_dir'},
        {'files': SAMPLE_FILES, 'args': 'as_string_by_name', 'name': 'sub/b.txt'},
        {'files': SAMPLE_FILES, 'args': 'in_output_by_index', 'index': '0'},
        {'files': SAMPLE_FILES, 'args': 'remove_all_path'},
        {'files': SAMPLE_FILES, 'args': 'historic_path'},
        {'missing': True},
    ],
    'PclZip::extractByIndex': [
        {'files': SAMPLE_FILES, 'index': 1, 'as_string': True},
        {'files': SAMPLE_FILES, 'index': '0,2', 'as_string': False},
        {'files': SAMPLE_FILES, 'index': '2,0', 'as_string': True},
        {'missing': True},
    ],
    'PclZip::privDeleteByRule': [
        {'files': SAMPLE_FILES, 'mode': 'by_name', 'names': ['sub/b.txt']},
        {'files': SAMPLE_FILES, 'mode': 'by_preg', 'preg': '/^sub\\//'},
        {'files': SAMPLE_FILES, 'mode': 'by_index', 'index': '0'},
        {'files': SAMPLE_FILES, 'mode': 'all'},
    ],
    'PclZip::delete': [
        {'files': SAMPLE_FILES, 'mode': 'by_name', 'names': ['a.txt']},
        {'files': SAMPLE_FILES, 'mode': 'by_index', 'index': '1-2'},
        {'files': SAMPLE_FILES, 'mode': 'all'},
        {'missing': True},
    ],
    'PclZip::deleteByIndex': [
        {'files': SAMPLE_FILES, 'index': 1},
        {'files': SAMPLE_FILES, 'index': '0,2'},
        {'files': SAMPLE_FILES, 'index': '0-2'},
    ],
    'PclZip::privDuplicate': [
        {'src_exists': True, 'files': [{'name': 'd.txt', 'content': 'dup content', 'mtime': MTIME}]},
        {'src_exists': False},
    ],
    'PclZip::duplicate': [
        {'kind': 'path', 'files': [{'name': 'd1.txt', 'content': 'by path', 'mtime': MTIME}]},
        {'kind': 'object', 'files': [{'name': 'd2.txt', 'content': 'by obj', 'mtime': MTIME}]},
        {'kind': 'missing_path'},
        {'kind': 'invalid_type'},
    ],
    'PclZip::privMerge': [
        {'base': [{'name': 'a.txt', 'content': 'aaa', 'mtime': MTIME}], 'base_comment': 'c1', 'add': [{'name': 'b.txt', 'content': 'bbb', 'mtime': MTIME}], 'add_comment': 'c2'},
        {'base': None, 'add': [{'name': 'only.txt', 'content': 'zzz', 'mtime': MTIME}], 'add_comment': 'c2'},
        {'base': [{'name': 'a.txt', 'content': 'aaa', 'mtime': MTIME}], 'base_comment': 'c1', 'add': None},
    ],
    'PclZip::merge': [
        {'kind': 'path', 'base': [{'name': 'a.txt', 'content': 'aaa', 'mtime': MTIME}], 'add': [{'name': 'b.txt', 'content': 'bbb', 'mtime': MTIME}]},
        {'kind': 'object', 'base': [{'name': 'a.txt', 'content': 'aaa', 'mtime': MTIME}], 'add': [{'name': 'c.txt', 'content': 'ccc', 'mtime': MTIME}]},
        {'kind': 'invalid_type', 'base': [{'name': 'a.txt', 'content': 'aaa', 'mtime': MTIME}]},
    ],
}

GOLDENS = {name: (SRC, len(progs)) for name, progs in PROGRAMS.items()}


def programs_for(function):
    return PROGRAMS[function]
