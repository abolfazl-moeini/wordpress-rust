"""Pure helpers of wp-includes/theme.php; results always come from the pinned PHP."""
import random

SOURCE = 'wp-includes/theme.php'
SCRIPT = 'harness/php/theme-pure-golden.php'
COUNTS = {
    '_wp_customize_changeset_filter_insert_post_data': 256,
}
GOLDENS = {name: (SOURCE, count) for name, count in COUNTS.items()}

POST_TYPES = ['customize_changeset'] * 8 + ['post', 'page', '', None, 'Customize_Changeset', 0, True, ['customize_changeset']]
NAMES = ['', '0', 'x', 'my-changeset', None, 0, False, 'unset', ' ', 'a b', '0.0']


def programs_for(function):
    rng = random.Random(f'theme-{function}')
    out = []
    while len(out) < COUNTS[function]:
        post = {}
        supplied = {}
        for target in (post, supplied):
            kind = rng.choice(POST_TYPES)
            if rng.random() < 0.9:
                target['post_type'] = kind
            name = rng.choice(NAMES)
            if name != 'unset':
                target['post_name'] = name
            if rng.random() < 0.3:
                target['post_title'] = rng.choice(['t', '', None])
        out.append({'post': post, 'supplied': supplied})
    return out
