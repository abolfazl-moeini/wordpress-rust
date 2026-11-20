"""Focused live-clock alignments recorded in harness/NORMALISE.md."""
import re

OPML_DATE = re.compile(r'<dateCreated>([^<]*) GMT</dateCreated>')


def align_live_clock(path, reference, actual):
    """wp-links-opml.php prints gmdate() as its dateCreated (NORMALISE.md):
    when each body has exactly one, both parse and they lie within five
    seconds, the wprs value is aligned to the reference. Nothing else moves."""
    if not path.startswith('/wp-links-opml.php'):
        return actual
    ref_body, act_body = reference.get('body'), actual.get('body')
    if not isinstance(ref_body, str) or not isinstance(act_body, str):
        return actual
    ref, act = OPML_DATE.findall(ref_body), OPML_DATE.findall(act_body)
    if len(ref) != 1 or len(act) != 1:
        return actual
    from datetime import datetime
    try:
        stamps = [datetime.strptime(v, '%a, %d %b %Y %H:%M:%S') for v in (ref[0], act[0])]
    except ValueError:
        return actual
    if abs((stamps[0] - stamps[1]).total_seconds()) > 5:
        return actual
    return {**actual, 'body': OPML_DATE.sub(lambda m: f'<dateCreated>{ref[0]} GMT</dateCreated>', act_body)}
