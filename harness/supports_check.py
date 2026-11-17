"""Read-only colour, border and element-style block-support parity probes.
Run after preparing the smoke fixture: ./harness/.local/venv/bin/python harness/supports_check.py
Dynamic blocks rendered with get_block_wrapper_attributes and blocks carrying
style.elements are compared exactly against the pinned PHP renderer: markup,
enqueued styles and the generated block-supports stylesheet.
"""
import difflib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import runner


def block(name, attrs=None, inner=None):
    opener = f'<!-- wp:{name}' + (' ' + json.dumps(attrs) if attrs else '')
    if inner is None:
        return opener + ' /-->'
    return opener + ' -->' + inner + f'<!-- /wp:{name} -->'


SUPPORTS = [
    {'textColor': 'accent-3'},
    {'backgroundColor': 'base'},
    {'textColor': 'contrast', 'backgroundColor': 'accent-1'},
    {'gradient': 'vivid-cyan-blue-to-vivid-purple'},
    {'style': {'color': {'text': '#ff0000'}}},
    {'style': {'color': {'background': '#00ff00', 'text': '#111'}}},
    {'style': {'color': {'gradient': 'linear-gradient(135deg,rgb(6,147,227) 0%,rgb(155,81,224) 100%)'}}},
    {'textColor': 'accent-2', 'style': {'color': {'text': '#123456'}}},
    {'borderColor': 'accent-4', 'style': {'border': {'width': '2px'}}},
    {'style': {'border': {'color': '#abcdef', 'width': '3px', 'style': 'dashed', 'radius': '8px'}}},
    {'style': {'border': {'radius': 4, 'width': 1}}},
    {'style': {'border': {'radius': {'topLeft': '1px', 'bottomRight': '2em'}}}},
    {'style': {'border': {'top': {'color': 'var:preset|color|accent-5', 'width': '1px', 'style': 'solid'}, 'bottom': {'color': '#000'}}}},
    {'style': {'elements': {'link': {'color': {'text': 'var:preset|color|accent-3'}}}}},
    {'style': {'elements': {'link': {'color': {'text': '#ff00ff'}, ':hover': {'color': {'text': 'var:preset|color|contrast'}}}}}},
    {'style': {'elements': {'heading': {'color': {'text': '#333', 'background': 'var:preset|color|base'}}, 'h2': {'color': {'text': 'red'}}}}},
    {'style': {'elements': {'button': {'color': {'text': '#fff', 'background': '#000'}}}}},
    {'textColor': 'base', 'backgroundColor': 'contrast', 'className': 'custom', 'style': {'elements': {'link': {'color': {'text': 'var:preset|color|base'}}}, 'spacing': {'padding': {'top': '1rem'}}, 'typography': {'fontStyle': 'italic'}}},
    {'fontSize': 'small', 'textColor': 'accent-6', 'style': {'border': {'width': '1px', 'color': 'var:preset|color|contrast'}}},
    {'style': {'elements': {'link': {'typography': {'textDecoration': 'none'}}}}},
    {'style': {'color': {'text': 'var:preset|color|accent-1'}}},
    {'style': {'typography': {'fontSize': '2.5rem'}}},
    {'style': {'typography': {'fontSize': '12px', 'lineHeight': '1.5', 'letterSpacing': '2px'}}},
    {'style': {'typography': {'fontSize': 'clamp(1rem, 2vw, 3rem)', 'textTransform': 'uppercase'}}},
    {'style': {'typography': {'fontFamily': 'var:preset|font-family|manrope', 'fontWeight': '700', 'textDecoration': 'underline'}}},
    {'fontFamily': 'fira-code', 'style': {'typography': {'fontStyle': 'italic', 'textAlign': 'center'}}},
    {'style': {'spacing': {'padding': {'top': 'var:preset|spacing|30', 'left': '2px'}, 'margin': {'bottom': '1em'}}}},
    {'style': {'spacing': {'padding': '10px', 'margin': 'var:preset|spacing|20'}}},
    {'style': {'dimensions': {'minHeight': '100px'}, 'shadow': 'var:preset|shadow|natural'}},
    {'style': {'shadow': '6px 6px 9px rgba(0, 0, 0, 0.2)'}},
]
BLOCKS = [
    ('core/latest-posts', {}),
    ('core/post-title', {}),
    ('core/post-date', {}),
    ('core/site-title', {}),
    ('core/site-tagline', {}),
    ('core/post-author-name', {}),
    ('core/query-title', {}),
    ('core/post-terms', {'term': 'category'}),
    ('core/post-excerpt', {}),
    ('core/post-comments-count', {}),
]
EXTRA = [
    block('core/group', {'style': {'elements': {'link': {'color': {'text': 'var:preset|color|accent-4'}}}}},
          '<div class="wp-block-group">' + block('core/post-title', {'isLink': True}) + '</div>'),
    block('core/paragraph', {'style': {'elements': {'link': {'color': {'text': '#0000ff'}}}}},
          '<p class="has-link-color">A <a href="#">link</a></p>'),
    block('core/post-title', {'level': 3, 'isLink': True, 'textColor': 'accent-3', 'style': {'elements': {'link': {'color': {'text': 'var:preset|color|accent-1'}}}}})
    + block('core/post-date', {'style': {'elements': {'link': {'color': {'text': '#010101'}}}}}),
    block('core/query-title', {'type': 'search', 'backgroundColor': 'accent-2', 'style': {'border': {'radius': '3px'}}}),
]
EXTRA += [
    block('core/paragraph', {'style': {'typography': {'fontSize': '2.5rem'}}},
          '<p style="font-size:2.5rem">Fluid paragraph</p>'),
    block('core/paragraph', {'style': {'typography': {'fontSize': '13px'}}},
          '<p style="font-size: 13px;">Small paragraph</p>'),
    block('core/heading', {'level': 3, 'style': {'typography': {'fontSize': '48px'}, 'elements': {'link': {'color': {'text': 'var:preset|color|accent-2'}}}}},
          '<h3 class="wp-block-heading has-link-color" style="font-size:48px">Heading <a href="#">link</a></h3>'),
    block('core/post-title', {'style': {'typography': {'fontSize': 32}}}),
]
SEARCH = [
    {},
    {'textColor': 'base', 'backgroundColor': 'contrast'},
    {'gradient': 'vivid-cyan-blue-to-vivid-purple', 'buttonPosition': 'button-inside'},
    {'style': {'color': {'text': '#fff', 'background': '#123'}}, 'buttonPosition': 'no-button'},
    {'style': {'color': {'gradient': 'linear-gradient(90deg,#000 0%,#fff 100%)'}}},
    {'borderColor': 'accent-3', 'style': {'border': {'width': '2px', 'radius': '8px'}}},
    {'borderColor': 'accent-3', 'buttonPosition': 'button-inside', 'style': {'border': {'width': '2px', 'radius': '8px'}}},
    {'buttonPosition': 'button-inside', 'style': {'border': {'radius': {'topLeft': '4px', 'bottomRight': '0px'}, 'color': '#abc'}}},
    {'style': {'border': {'radius': 6, 'top': {'color': 'var:preset|color|accent-1', 'width': '1px'}}}},
    {'width': 75, 'widthUnit': '%', 'buttonUseIcon': True},
    {'width': 300, 'widthUnit': 'px', 'buttonPosition': 'button-inside', 'buttonUseIcon': False},
    {'fontSize': 'small', 'fontFamily': 'manrope', 'showLabel': True},
    {'style': {'typography': {'fontSize': '2rem', 'fontWeight': '700', 'lineHeight': '1.2', 'textTransform': 'uppercase', 'textDecoration': 'underline', 'letterSpacing': '1px', 'fontStyle': 'italic'}}},
    {'showLabel': False, 'style': {'typography': {'textDecoration': 'line-through', 'fontFamily': 'serif'}}},
    {'textColor': 'accent-2', 'fontSize': 'large', 'borderColor': 'contrast', 'buttonPosition': 'no-button', 'style': {'border': {'width': '1px', 'style': 'dashed'}, 'spacing': {'margin': {'top': '1rem'}}}},
]
EXTRA += [block('core/search', attrs) for attrs in SEARCH]


def group(attrs, style=''):
    tag = '<div class="wp-block-group"' + (f' style="{style}"' if style else '') + '>'
    return block('core/group', attrs, tag + block('core/post-title') + '</div>')


BACKGROUNDS = [
    group({'style': {'background': {'backgroundImage': {'url': 'http://127.0.0.1:8081/wp-content/uploads/bg.jpg', 'id': 5, 'source': 'file', 'title': 'bg'}}}}),
    group({'style': {'background': {'backgroundImage': {'url': 'http://127.0.0.1:8081/bg.png'}, 'backgroundSize': 'contain'}}}, 'padding-top:1rem'),
    group({'style': {'background': {'backgroundImage': {'url': 'https://example.com/a b.png'}, 'backgroundSize': 'contain', 'backgroundPosition': '0% 100%', 'backgroundRepeat': 'no-repeat', 'backgroundAttachment': 'fixed'}}}, 'margin:0;'),
    group({'style': {'background': {'gradient': 'linear-gradient(135deg,rgb(6,147,227) 0%,rgb(155,81,224) 100%)'}}}),
    group({'style': {'background': {'gradient': 'var:preset|gradient|vivid-cyan-blue-to-vivid-purple', 'backgroundImage': {'url': 'http://127.0.0.1:8081/x.png'}}}}),
    group({'style': {'background': {'backgroundSize': 'auto'}}}),
    group({'style': {'background': {'backgroundImage': {'url': 'javascript:alert(1)'}}}}),
    block('core/quote', {'style': {'background': {'gradient': 'radial-gradient(#fff,#000)'}}}, '<blockquote class="wp-block-quote"><!-- wp:paragraph --><p>Q</p><!-- /wp:paragraph --></blockquote>'),
]
EXTRA += BACKGROUNDS
EXTRA += [
    group({'style': {'position': {'type': 'sticky', 'top': '0px'}}}),
    group({'style': {'position': {'type': 'sticky', 'top': 0}}}) + group({'style': {'position': {'type': 'sticky', 'top': '20px'}}}),
    group({'style': {'position': {'type': 'fixed', 'top': '1rem', 'left': '0'}}}),
    group({'style': {'position': {'type': 'sticky'}, 'elements': {'link': {'color': {'text': '#f00'}}}}}),
    group({'style': {'position': {'type': ''}}}),
]
PATHS = ['/', '/?p=1', '/?s=Harness']


def main():
    markups = [block(name, {**base, **attrs}) for name, base in BLOCKS for attrs in SUPPORTS] + EXTRA
    count = 0
    with tempfile.TemporaryDirectory(prefix='supports-probes-', dir=runner.LOCAL) as scratch:
        inputs = Path(scratch) / 'paths.json'
        for markup in markups:
            for path in PATHS:
                inputs.write_text(json.dumps([path]))
                expected = json.loads(runner.native.wp('eval-file', str(runner.ROOT / 'harness/php/theme-blocks-check.php'), str(inputs), markup))
                result = subprocess.run([str(runner.BINARY), 'query-check', '--block', markup, '--config', str(runner.target_config()), str(inputs)], text=True, capture_output=True)
                if result.returncode != 0:
                    print(markup, path)
                    print(result.stdout[-4000:], result.stderr[-4000:])
                    return 1
                actual = json.loads(result.stdout)
                if expected != actual:
                    print(markup, path)
                    print('\n'.join(difflib.unified_diff(json.dumps(expected, indent=2, ensure_ascii=False).splitlines(), json.dumps(actual, indent=2, ensure_ascii=False).splitlines(), fromfile='reference', tofile='wprs'))[:12000])
                    return 1
                count += 1
    print(f'Block-support probes: {count}/{count} pass (exact markup, styles and generated CSS)')
    return 0


if __name__ == '__main__':
    sys.exit(main())
