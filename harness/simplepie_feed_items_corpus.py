"""Single-feed item lookup, slicing, dates, and enclosures."""

SOURCE = 'wp-includes/SimplePie/src/SimplePie.php'
FUNCTION = 'SimplePie\\SimplePie::get_items'
GOLDEN_SCRIPT = 'harness/php/simplepie-feed-items-golden.php'
RSS = '''<rss version="2.0"><channel><title>Fixture</title>
<item><guid isPermaLink="false">old</guid><pubDate>Tue, 14 Nov 2023 22:13:20 GMT</pubDate></item>
<item><guid isPermaLink="false">new</guid><pubDate>Wed, 15 Nov 2023 22:13:20 GMT</pubDate>
<enclosure url="https://example.test/audio.mp3" type="audio/mpeg" length="1024"/></item>
<item><guid isPermaLink="false">undated</guid></item>
</channel></rss>'''
ATOM = '''<feed xmlns="http://www.w3.org/2005/Atom">
<entry><id>one</id><updated>2023-11-14T22:13:20Z</updated></entry>
<entry><id>two</id><updated>2023-11-15T22:13:20Z</updated>
<link rel="enclosure" href="https://example.test/video.mp4" type="video/mp4" length="2048"/></entry>
</feed>'''
PROGRAMS = [
    {'xml': xml, 'order': order, 'start': start, 'end': end, 'key': key, 'max': limit}
    for xml, order, start, end, key, limit in (
        (RSS, True, 0, 0, 0, 0), (RSS, False, 0, 0, 1, 9),
        (RSS, True, -2, 1, -1, -1), (RSS, False, -10, -1, 4, 2),
        (RSS, False, 20, 0, 0, 1), (ATOM, True, 0, 1, 0, 1),
        (ATOM, False, 1, 0, 1, 0), ('<rss version="2.0"><channel/></rss>', True, 0, 0, 0, 0),
    )
]
GOLDENS = {FUNCTION: (SOURCE, len(PROGRAMS))}


def programs_for(function):
    return PROGRAMS
