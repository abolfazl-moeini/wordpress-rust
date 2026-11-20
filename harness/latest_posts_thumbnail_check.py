"""core/latest-posts featured-image parity probes against the pinned PHP renderer.
Run after preparing the smoke fixture:
  ./harness/.local/venv/bin/python harness/latest_posts_thumbnail_check.py
The fixture has no published post with a thumbnail, so this script inserts
`_thumbnail_id` rows into both databases (published attachment, private
attachment, missing post, a non-attachment post), compares the renderers
exactly and deletes the rows again, even on failure."""
import difflib
import json
from pathlib import Path
import subprocess
import tempfile
import instance
import runner

THUMBNAILS = {5: 28, 6: 34, 7: 999999999, 13: 1, 1: 29}


def block(attrs):
    return '<!-- wp:latest-posts ' + json.dumps(attrs) + ' /-->'


BLOCKS = [
    block({'displayFeaturedImage': True, 'postsToShow': -1}),
    block({'displayFeaturedImage': True, 'addLinkToFeaturedImage': True, 'postsToShow': -1}),
    block({'displayFeaturedImage': True, 'featuredImageAlign': 'left', 'featuredImageSizeSlug': 'medium', 'postsToShow': -1}),
    block({'displayFeaturedImage': True, 'featuredImageAlign': 'center', 'featuredImageSizeSlug': 'full', 'addLinkToFeaturedImage': True, 'postsToShow': -1}),
    block({'displayFeaturedImage': True, 'featuredImageSizeWidth': 120, 'featuredImageSizeHeight': 80, 'displayAuthor': True, 'displayPostDate': True, 'postsToShow': -1}),
    block({'displayFeaturedImage': True, 'featuredImageSizeWidth': '50%', 'postsToShow': -1}),
    block({'displayFeaturedImage': True, 'featuredImageSizeSlug': 'thumbnail', 'displayPostContent': True, 'postsToShow': 3}),
    block({'displayFeaturedImage': False, 'featuredImageSizeWidth': 120, 'postsToShow': -1}),
]
PATHS = ['/', '/?p=1', '/?page_id=2', '/?s=Harness']


def sql_for(database, statement):
    runner.native.sql(statement.replace('{db}', f'`{database}`'))


def main():
    databases = (instance.REFERENCE_DB, instance.TARGET_DB)
    count = 0
    try:
        for database in databases:
            sql_for(database, f"DELETE FROM {{db}}.wp_postmeta WHERE meta_key = '_thumbnail_id' AND post_id IN ({','.join(map(str, THUMBNAILS))})")
            for post, thumbnail in THUMBNAILS.items():
                sql_for(database, f"INSERT INTO {{db}}.wp_postmeta (post_id, meta_key, meta_value) VALUES ({post}, '_thumbnail_id', '{thumbnail}')")
        with tempfile.TemporaryDirectory(prefix='latest-posts-thumbnails-', dir=runner.LOCAL) as scratch:
            inputs = Path(scratch) / 'paths.json'
            for markup in BLOCKS:
                for path in PATHS:
                    inputs.write_text(json.dumps([path]))
                    expected = json.loads(runner.native.wp('eval-file', str(runner.ROOT / 'harness/php/theme-blocks-check.php'), str(inputs), markup))
                    actual = json.loads(subprocess.check_output([str(runner.BINARY), 'query-check', '--block', markup, '--config', str(runner.target_config()), str(inputs)], text=True))
                    if expected != actual:
                        print(markup, path)
                        print('\n'.join(difflib.unified_diff(json.dumps(expected, indent=2, ensure_ascii=False).splitlines(), json.dumps(actual, indent=2, ensure_ascii=False).splitlines(), fromfile='reference', tofile='wprs'))[:12000])
                        return 1
                    if markup == BLOCKS[0] and path == '/':
                        assert 'wp-block-latest-posts__featured-image' in expected[0]['html'], 'probe does not reach the featured image'
                    count += 1
    finally:
        for database in databases:
            sql_for(database, f"DELETE FROM {{db}}.wp_postmeta WHERE meta_key = '_thumbnail_id' AND post_id IN ({','.join(map(str, THUMBNAILS))})")
    print(f'Latest-posts thumbnail probes: {count}/{count} pass (exact markup)')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
