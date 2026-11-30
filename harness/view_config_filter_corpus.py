"""Differential cases for the WP_View_Config_Data dynamic filter."""

GOLDEN_SCRIPT = 'harness/php/view-config-filter-golden.php'
FUNCTION = 'WP_View_Config_Data::apply_filters'
SOURCE = 'wp-includes/class-wp-view-config-data.php'

BASE = {
    'default_view': {'type': 'table', 'perPage': 20},
    'form': {'layout': {'type': 'panel'}, 'fields': ['title']},
    'ignored': 'internal',
}
PROGRAMS = [
    {'kind': 'postType', 'name': 'CUSTOM_TYPE', 'config': BASE, 'filters': []},
    {
        'kind': 'postType', 'name': 'CUSTOM_TYPE', 'config': BASE,
        'all_patch': {'form': {'layout': {'type': 'regular'}}},
        'filters': [],
    },
    {
        'kind': 'postType', 'name': 'CUSTOM_TYPE', 'config': BASE,
        'filters': [
            {'priority': 20, 'patch': {'default_view': {'perPage': 50}}, 'return_false': True},
            {'priority': 10, 'patch': {'default_view': {'type': 'grid'}}},
        ],
    },
    {
        'kind': 'taxonomy', 'name': 'Genre', 'config': BASE,
        'all_patch': {'default_view': {'type': 'list'}},
        'filters': [
            {'priority': 10, 'patch': {'default_view': {'perPage': 7}}},
            {'priority': 10, 'patch': {'default_view': {'perPage': 12}}},
        ],
    },
]
GOLDENS = {FUNCTION: (SOURCE, len(PROGRAMS))}


def programs_for(function):
    assert function == FUNCTION
    return PROGRAMS
