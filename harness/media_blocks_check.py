"""Cover and media-text featured-image parity probes (state suite).
The smoke fixture has no published post whose thumbnail has a file, so this
suite saves a checkpoint, gives two fixture attachments a file and image
metadata and posts 5, 6 and page 12 featured images
(harness/php/media-blocks-state.php), transfers that state, compares the
renderers exactly and restores the checkpoint, even on failure."""
import json
import theme_check

SUITE = 'media_blocks_check'
PATHS = ['/', '/?p=5', '/?p=6', '/?page_id=12', '/?p=999999999']
# The cover and media-text blocks of theme:media-blocks.
BLOCKS = [block for block in theme_check.MEDIA_BLOCKS if 'wp:cover' in block or 'wp:media-text' in block]
# Dynamic galleries over post 16's attached images (private: the
# administrator sees it).
GALLERY_CASE = SUITE + ':gallery-dynamic'
GALLERY_PATHS = ['/?p=16', '/?p=5']


def cases(native, root, local, binary, config, selected, fetch):
    if selected is not None and selected not in (SUITE, GALLERY_CASE):
        return []
    pristine = local / 'media-blocks-fixture-checkpoint.json'
    state = local / 'media-blocks-state-check.json'
    checkpoint_php = str(root / 'harness/php/rest-write-state.php')
    snapshot_php = str(root / 'harness/php/snapshot.php')

    def transfer():
        native.wp('eval-file', snapshot_php, 'transfer', str(state))
        if not json.loads(state.read_text())['passed']:
            raise RuntimeError('Media-blocks fixture transfer differs')

    native.wp('eval-file', checkpoint_php, 'save', str(pristine))
    try:
        native.wp('eval-file', str(root / 'harness/php/media-blocks-state.php'))
        transfer()
        probe = local / 'media-blocks-probe-paths.json'
        probe.write_text(json.dumps(['/?p=5']))
        try:
            reached = native.wp('eval-file', str(root / 'harness/php/theme-blocks-check.php'), str(probe), BLOCKS[0])
        finally:
            probe.unlink(missing_ok=True)
        if 'wp-block-cover__image-background' not in reached:
            raise RuntimeError('Media-blocks probe does not reach the featured image')
        probe.write_text(json.dumps(['/?p=16']))
        try:
            reached = native.wp('eval-file', str(root / 'harness/php/theme-blocks-check.php'), str(probe),
                                theme_check.GALLERY_DYNAMIC_BLOCKS[0], '1')
        finally:
            probe.unlink(missing_ok=True)
        if reached.count('wp-image-') != 2:
            raise RuntimeError('Media-blocks probe does not reach the attached gallery images')
        results = []
        if selected != GALLERY_CASE:
            results.append(theme_check._probe_blocks(native, root, local, binary, config, SUITE, PATHS, [(0, block) for block in BLOCKS]))
        results.append(theme_check._probe_blocks(native, root, local, binary, config, GALLERY_CASE, GALLERY_PATHS,
                                                 [(1, block) for block in theme_check.GALLERY_DYNAMIC_BLOCKS]))
        return results
    finally:
        try:
            native.wp('eval-file', checkpoint_php, 'restore', str(pristine))
        finally:
            transfer()
