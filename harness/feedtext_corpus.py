"""ent2ncr, convert_chars, wp_trim_words and convert_smilies inputs; results from pinned PHP."""
import random

SOURCE = 'wp-includes/formatting.php'
COUNTS = {'ent2ncr': 512, 'convert_chars': 512, 'wp_trim_words': 1024, 'convert_smilies': 1024}
FUNCTIONS = {name: (SOURCE, count) for name, count in COUNTS.items()}
ENTS = ['&quot;', '&amp;', '&lt;', '&gt;', '|', '&nbsp;', '&copy;', '&eacute;', '&hellip;', '&mdash;', '&hearts;',
        '&bogus;', '&amp', '&#38;', '&#x26;', '&AMP;', '&Eacute;', '&brkbar;', '&die;', '&hibar;']
TEXT = ['a', 'b c', ' ', '\n', '\t', 'café', 'R&D', 'a & b', '&x', '&#1', '<p>', '</p>', '<b>x</b>', 'word',
        '<script>x y</script>', '<!-- c -->', '“q”', '  ', '\r\n']
SMILES = [':)', ':-)', ';)', ':D', ':P', ':mrgreen:', ':!:', ':?:', '8-)', '8O', ':???:', ':|', ':x', ':o',
          ':smile:', ':cry:', ':)x', 'x:)', '(:)', ':-?', ':roll:', ':twisted:']
SEP = [' ', '\n', '\t', '&nbsp;', ' ', '', 'x', '<b>', '</b>', '<code>', '</code>', '<pre>', '</pre>',
       '<textarea>', '</textarea>', '<a title=":)">', '</a>']


def programs(function):
    rng = random.Random(20261121 + list(COUNTS).index(function))
    out = []
    for i in range(COUNTS[function]):
        if function == 'convert_smilies':
            t = ''.join(rng.choice(SMILES) + rng.choice(SEP) for _ in range(rng.randrange(1, 8)))
        else:
            t = ''.join(rng.choice(ENTS if rng.random() < .4 else TEXT) for _ in range(rng.randrange(0, 12)))
        item = {'hex': t.encode().hex()}
        if function == 'wp_trim_words':
            item['num'] = rng.choice([0, 1, 2, 3, 5, 55, -1])
            item['more'] = rng.choice([None, '', ' [&hellip;]', '...'])
        out.append(item)
    return out
