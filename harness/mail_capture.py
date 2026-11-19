"""Captured wp_mail messages: the reference's PHPMailer capture and the target's
`log` transport, each a JSON-lines file in this instance's scratch directory.

Comparison rules are in NORMALISE.md ("Captured mail"): only Date, Message-ID
and MIME boundary strings are replaced, after their shape is checked.
"""
import base64
import email.utils
import json
import re

import instance

REFERENCE = instance.DIR / 'mail-reference.jsonl'
TARGET = instance.DIR / 'mail-target.jsonl'
BOUNDARY = re.compile(rb'b[123]=_([A-Za-z0-9]+)')
MESSAGE_ID = re.compile(rb'^<([A-Za-z0-9]+)@([^<>\s]+)>$')


def reset():
    for path in (REFERENCE, TARGET):
        path.write_bytes(b'')


def read(path):
    if not path.exists():
        return []
    messages = []
    for line in path.read_text().splitlines():
        if not line.strip():
            continue
        entry = json.loads(line)
        if 'message_base64' in entry:
            entry['message'] = base64.b64decode(entry.pop('message_base64'))
        else:
            entry['message'] = entry['message'].encode()
        messages.append(entry)
    return messages


def split(message):
    """(headers [(name, value)], body) with folded header lines kept intact."""
    head, sep, body = message.partition(b'\r\n\r\n')
    if not sep:
        return None, message
    headers = []
    for line in head.split(b'\r\n'):
        if line[:1] in (b' ', b'\t') and headers:
            name, value = headers[-1]
            headers[-1] = (name, value + b'\r\n' + line)
        else:
            name, _, value = line.partition(b':')
            headers.append((name, value[1:] if value.startswith(b' ') else value))
    return headers, body


def normalise(entry, errors, label):
    headers, body = split(entry['message'])
    if headers is None:
        errors.append({'field': 'mail-structure', 'side': label})
        return entry
    out = []
    for name, value in headers:
        lower = name.lower()
        if lower == b'date':
            try:
                stamp = email.utils.parsedate_to_datetime(value.decode()).timestamp()
            except (TypeError, ValueError):
                errors.append({'field': 'mail-date', 'side': label, 'value': value.decode(errors='replace')})
                stamp = None
            entry.setdefault('date', stamp)
            value = b'<date>'
        elif lower == b'message-id':
            if not MESSAGE_ID.match(value):
                errors.append({'field': 'mail-message-id', 'side': label, 'value': value.decode(errors='replace')})
            value = b'<message-id>'
        out.append((name, BOUNDARY.sub(b'<boundary>', value)))
    body = BOUNDARY.sub(b'<boundary>', body)
    return {**entry, 'headers': out, 'body': body}


def text(value):
    return value.decode('utf-8', errors='backslashreplace')


def count():
    """Messages the reference captured since the last reset."""
    return len(read(REFERENCE))


def compare(substitute=None):
    """Errors between the two captures. `substitute(side, entry)` may rewrite a
    proven random value (e.g. a reset key) before comparison."""
    errors = []
    reference, target = read(REFERENCE), read(TARGET)
    if len(reference) != len(target):
        errors.append({'field': 'mail-count', 'reference': len(reference), 'wprs': len(target),
                       'reference_subjects': [subject(m) for m in reference],
                       'wprs_subjects': [subject(m) for m in target]})
        return errors
    for index, (left, right) in enumerate(zip(reference, target)):
        if substitute:
            left, right = substitute('reference', left, errors), substitute('wprs', right, errors)
        left, right = normalise(left, errors, 'reference'), normalise(right, errors, 'wprs')
        if left.get('date') is not None and right.get('date') is not None and abs(left['date'] - right['date']) > 5:
            errors.append({'mail': index, 'field': 'mail-date-skew'})
        for field in ('from', 'to'):
            if left[field] != right[field]:
                errors.append({'mail': index, 'field': f'mail-{field}', 'reference': left[field], 'wprs': right[field]})
        if left['headers'] != right['headers']:
            errors.append({'mail': index, 'field': 'mail-headers',
                           'reference': [[text(n), text(v)] for n, v in left['headers']],
                           'wprs': [[text(n), text(v)] for n, v in right['headers']]})
        if left['body'] != right['body']:
            errors.append({'mail': index, 'field': 'mail-body', 'reference': text(left['body']), 'wprs': text(right['body'])})
    return errors


def subject(entry):
    headers, _ = split(entry['message'])
    for name, value in headers or []:
        if name.lower() == b'subject':
            return text(value)
    return None
