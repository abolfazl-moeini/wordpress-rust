"""Comments block family against the pinned PHP oracle (theme-blocks-check.php)."""
import json
import os
import subprocess

PATHS = ['/?p=5', '/?p=5&cpage=1', '/?p=5&cpage=2', '/?p=5&replytocom=3', '/?p=5&replytocom=6',
         '/?p=1', '/?p=6', '/?p=11', '/?page_id=12', '/?p=999999999', '/', '/?cat=2']

BLOCKS = [
    '<!-- wp:pattern {"slug":"twentytwentyfive/comments"} /-->',
    '<!-- wp:comments-title /-->',
    '<!-- wp:comments-title {"showPostTitle":false} /-->',
    '<!-- wp:comments-title {"showCommentsCount":false,"level":4} /-->',
    '<!-- wp:comments-title {"showCommentsCount":false,"showPostTitle":false} /-->',
    '<!-- wp:comments --><div class="wp-block-comments"><!-- wp:comment-template --><!-- wp:comment-author-name /--><!-- wp:comment-content /--><!-- /wp:comment-template --></div><!-- /wp:comments -->',
    '<!-- wp:comment-template --><!-- wp:avatar {"size":50} /--><!-- wp:comment-date {"format":"Y-m-d"} /--><!-- wp:comment-reply-link /--><!-- wp:comment-edit-link /--><!-- /wp:comment-template -->',
    '<!-- wp:comment-template {"fontSize":"small"} --><!-- wp:avatar {"isLink":true,"linkTarget":"_blank"} /--><!-- wp:comment-author-name {"isLink":false} /--><!-- wp:comment-date {"isLink":false} /--><!-- /wp:comment-template -->',
    '<!-- wp:comments-pagination {"paginationArrow":"arrow"} --><!-- wp:comments-pagination-previous /--><!-- wp:comments-pagination-numbers /--><!-- wp:comments-pagination-next {"label":"More"} /--><!-- /wp:comments-pagination -->',
    '<!-- wp:comments-pagination {"paginationArrow":"chevron","layout":{"type":"flex","justifyContent":"space-between"}} --><!-- wp:comments-pagination-previous {"label":"Back"} /--><!-- wp:comments-pagination-next /--><!-- /wp:comments-pagination -->',
    '<!-- wp:post-comments-form /-->',
    '<!-- wp:post-comments-form {"fontSize":"small"} /-->',
]


def cases(native, root, local, binary, config, selected):
    suite = 'theme:comment-blocks'
    if selected is not None and selected != suite:
        return []
    # A per-process input file: harness/.local is shared between checkouts.
    inputs = local / f'comment-block-inputs-{os.getpid()}.json'
    inputs.write_text(json.dumps(PATHS))
    differences = []
    try:
        for block in BLOCKS:
            expected = json.loads(native.wp('eval-file', str(root / 'harness/php/theme-blocks-check.php'), str(inputs), block))
            result = subprocess.run([str(binary), 'query-check', '--block', block, '--config', str(config), str(inputs)],
                                    text=True, capture_output=True, timeout=60)
            if result.returncode:
                raise RuntimeError('Comment block probe failed: ' + result.stderr)
            actual = json.loads(result.stdout)
            if len(actual) != len(expected):
                differences.append({'block': block, 'count': [len(expected), len(actual)]})
            differences.extend({'block': block, 'reference': want, 'wprs': got}
                               for want, got in zip(expected, actual) if want != got)
    finally:
        inputs.unlink(missing_ok=True)
    return [{'id': suite, 'kind': 'theme', 'passed': not differences,
             'programs': len(PATHS) * len(BLOCKS), 'differences': differences}]
