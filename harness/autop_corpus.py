"""wpautop, shortcode_unautop and capital_P_dangit inputs; results from pinned PHP."""
import random

SOURCE = 'wp-includes/formatting.php'
PIECES = ['Hello', 'world', '\n', '\n\n', '\r\n', '\r\n\r\n', ' ', '<br>', '<br />', '<br/><br/>', '<p>', '</p>',
          '<div>', '</div>', '<div class="x">', '<pre>a\n\nb</pre>', '<pre class="c">x</pre>', '<blockquote>',
          '</blockquote>', '<blockquote cite="a>b">', '<ul><li>a</li>\n<li>b</li></ul>', '<li>x', '<hr>', '<hr />',
          '<table><tr><td>c</td></tr></table>', '<select><option>a</option>\n<option>b</option></select>',
          '<object><param name="a"/>\n<embed src="x"></object>', '<audio>\n<source src="a">\n</audio>',
          '[audio]\n<source>[/audio]', '<figure><img src="i"/>\n<figcaption>c</figcaption></figure>',
          '<script>a\nb</script>', '<style>\n.x{}\n</style>', '<svg>\n<g/></svg>', '<!-- c\nd -->', '<![CDATA[x\ny]]>',
          '<span>inline</span>', '<a href="x\ny">l</a>', '[caption]c[/caption]', '[gallery]', '[embed]u[/embed]',
          '[unknown]', '&nbsp;', ' ', '<h2>T</h2>', '<address>a</address>', '<form>f</form>', 'Wordpress',
          ' Wordpress', '(Wordpress)', '>Wordpress', '&#8216;Wordpress', '&#8220;Wordpress', '<p>[gallery]</p>',
          '<p> [caption id="1"]x[/caption] </p>', '<p>[audio src="x" /]</p>', '<p>&nbsp;[video]v[/video] </p>',
          '<p>[gallery-x]</p>', '<p>[embed]</p>']


def text(rng):
    return ''.join(rng.choice(PIECES) for _ in range(rng.randrange(1, 10)))


def programs(function):
    rng = random.Random({'wpautop': 1, 'shortcode_unautop': 2, 'capital_P_dangit': 3}[function] + 20261120)
    count = COUNTS[function]
    out = []
    for i in range(count):
        t = text(rng) if i % 40 else rng.choice(['', ' ', '\n', 'x'])
        item = {'hex': t.encode().hex()}
        if function == 'wpautop':
            item['br'] = i % 5 != 0
        out.append(item)
    return out


COUNTS = {'wpautop': 2048, 'shortcode_unautop': 512, 'capital_P_dangit': 256}
FUNCTIONS = {name: ('wp-includes/shortcodes.php' if name == 'shortcode_unautop' else SOURCE, count) for name, count in COUNTS.items()}
