"""wptexturize inputs; results come from the pinned PHP function."""
import random

FUNCTION = 'wptexturize'
SOURCE = 'wp-includes/formatting.php'
COUNT = 2048

WORDS = ["don't", "'tis", "'twas", "rock 'n' roll", "'90s", "the '80s", "it's", "Joe's", "1'", '6"', "5'10\"",
         '"quoted"', "'single'", '"9"', "'9'", "'99'", '"99"', "'99\"", 'a--b', 'a -- b', 'a---b', '-', ' - ',
         'xn--', 'pre-war', '...', '``x\'\'', ' (tm)', '2x4', '0x10', '1.5x2', '10x', 'x2', 'a & b', '&amp;', '&#038;',
         '&nbsp;"x"', ' "x"', '&lt;"', '("a")', "['a']", '{"b"}', '"a" and "b"', '"unclosed', "o'clock", "'cause",
         "'em", '"', "'", "''", '""', '9\'s', "rock'n'roll", '"Hello," she said.', "'Hello,' he said.", '&#8220;',
         '"a\'b"', '<!--oq-->', '<!--apos-->']
HTML = ['<p>', '</p>', '<pre>', '</pre>', '<code>', '</code>', '<kbd>', '</kbd>', '<a href="x\'y">', '</a>',
        '<!-- "c" -->', '<!--', '<img alt="it\'s">', '<style>a{content:"x"}</style>', '<script>"s"</script>',
        '<tt>', '</tt>', '<br/>', '<pre class="x">', '</ pre>', '<<', '<x', '<b>&</b>']
SHORT = ['[code]', '[/code]', '[caption]"c"[/caption]', '[[code]]', '[gallery ids="1"]', '[unknown]"u"[/unknown]',
         '[code lang="x"]"q"[/code]', '[/', '[audio src="x"/]']
SEP = [' ', ' ', '', '\n', '\t', ' ', '&nbsp;', ', ', '. ', ' - ']


def programs():
    rng = random.Random(20261119)
    out = []
    for i in range(COUNT):
        parts = []
        for _ in range(1 + rng.randrange(8)):
            r = rng.random()
            parts.append(rng.choice(WORDS) if r < .6 else rng.choice(HTML) if r < .85 else rng.choice(SHORT))
            parts.append(rng.choice(SEP))
        text = ''.join(parts)
        if i % 50 == 0:
            text = rng.choice(['', '0', ' ', 'plain'])
        out.append({'hex': text.encode('utf-8').hex()})
    return out
