"""SimplePie sanitizer wrapper and regex callback."""

SOURCE = 'wp-includes/SimplePie/src/Sanitize.php'
FUNCTION = 'SimplePie\\Sanitize::preprocess'
GOLDEN_SCRIPT = 'harness/php/simplepie-sanitize-helpers-golden.php'
PROGRAMS = [
    {'html': html, 'type': kind, 'encode': encode, 'captures': captures}
    for html, kind, encode, captures in (
        ('<body>Hi</body>', 2, False, ['<h>Hi</h>', 'h', '', 'Hi', 'Hi']),
        ('<HTML><BODY x="a">Hi</BODY></HTML>', 4, True,
         ['<b title="&">bold</b>', 'b', ' title="&"', 'bold', 'bold']),
        ('<body-other>left</body-other>', 0, False, ['<SCRIPT>x</SCRIPT>', 'SCRIPT', '', 'x', 'x']),
        ('<htmlian>text</htmlian>', 5, True, ['<script>x</script>', 'script', '', 'x', 'x']),
        ('<BODy\n style="x">x</body>', 6, True, ['<img src="a">', 'img', ' src="a"']),
        ('', 4, False, ['<br/>']),
        ('Hello & café', 2, True, ['<x>a</x>', 'x', '', 'a', None]),
        ('<body>"<>hi</body>', 2, False, ['<font>one</font>', 'font', '', 'one', 'two']),
    )
]
GOLDENS = {FUNCTION: (SOURCE, len(PROGRAMS))}


def programs_for(function):
    return PROGRAMS
