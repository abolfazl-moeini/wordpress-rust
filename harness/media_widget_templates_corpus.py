"""Golden inputs for the media/text/custom HTML widget control templates."""
import random

NAME = 'WP_Widget_Media::render_control_template_scripts'
COUNTS = {NAME: 96}
GOLDENS = {NAME: ('wp-includes/widgets/class-wp-widget-media.php', 96)}


def hx(text):
    return {'hex': text.encode('utf-8').hex()}


KEYS = [['p', 'a', 'div'], ['script', 'style', 'p'], ['iframe', 'form', 'input'], ['script', 'iframe', 'form', 'input', 'style'], []]


def arr_list(items):
    return {'array': [[i, hx(v)] for i, v in enumerate(items)]}


def programs_for(name):
    rng = random.Random(f'media-widget-templates:{name}:v1')
    out = []
    for cls in ['media_image', 'media_gallery', 'text', 'custom_html']:
        for dismissed in ['', 'text_widget_custom_html', 'text_widget_paste_html', 'text_widget_custom_html,text_widget_paste_html', 'other,text_widget_paste_html']:
            for flags in range(2 if cls != 'text' else 2):
                out.append({'cls': cls, 'dismissed': hx(dismissed), 'customize': bool(flags & 1), 'unfiltered': False, 'allowed': arr_list(rng.choice(KEYS))})
    while len(out) < COUNTS[name]:
        out.append({'cls': rng.choice(['media_image', 'media_gallery', 'text', 'custom_html']), 'dismissed': hx(rng.choice(['', 'text_widget_custom_html', 'x,text_widget_paste_html'])),
                    'customize': rng.random() < 0.5, 'unfiltered': rng.random() < 0.5, 'allowed': arr_list(rng.choice(KEYS))})
    return out
