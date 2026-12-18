#!/usr/bin/env python3
"""Writes the cases for UK account numbers checked with Vocalink's modulus rules
(docs/uk-modulus.md), worked out here apart from the PHP, Go and Rust code:

- data/modulus/valacdos.txt and scsubtab.txt: a MADE-UP weight table and substitution table, in
  Vocalink's layout. Every sort code in them starts with 99, which no real rule uses. They are not
  Vocalink's files, which this package never ships (e2e/no_vocalink.py checks that).
- cases/modulus.json: what checks answer with that table as the downloaded copy.
- cases/vocalink_updates.json: what an update does with a given page, files and copy.

This checker was tried against the 34 test cases in Vocalink's specification (version 9.20) with
Vocalink's own files, and answered all of them as the specification says. Run it from anywhere:

    python3 -I e2e/modulus.py
"""

import json
import pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
E2E = ROOT / 'e2e'
PAGE = 'https://www.vocalink.com/tools/modulus-checking/'
SOURCE = 'Vocalink modulus checking'
COPY_DATE = '2027-01-02'

STD = [0, 0, 0, 0, 0, 0, 8, 7, 6, 5, 4, 3, 2, 1]
ALT = [2, 1] * 7
# The made-up table: (first, last, method, weights, exception), one range per kind of rule.
TABLE = [
    ('990000', '990099', 'MOD10', [0, 0, 0, 0, 0, 0, 7, 1, 3, 7, 1, 3, 7, 1], 0),
    ('990100', '990199', 'MOD11', STD, 0),
    ('990200', '990299', 'MOD11', [0, 0, 0, 0, 0, 0, 0, 7, 6, 5, 4, 3, 2, 1], 0),
    ('990200', '990299', 'DBLAL', ALT, 0),
    ('990300', '990399', 'DBLAL', [0, 0, 2, 1, 2, 1, 2, 1, 2, 1, 2, 1, 2, 1], 1),
    ('990400', '990499', 'MOD11', [0, 0, 3, 2, 9, 8, 5, 7, 6, 5, 4, 3, 2, 1], 2),
    ('990400', '990499', 'MOD11', [0, 0, 3, 2, 9, 8, 1, 7, 6, 5, 4, 3, 2, 1], 9),
    ('990500', '990599', 'MOD11', [0, 0, 1, 8, 2, 6, 3, 7, 9, 5, 8, 4, 2, 1], 0),
    ('990500', '990599', 'DBLAL', ALT, 3),
    ('990600', '990699', 'MOD11', [0, 0, 0, 7, 5, 9, 8, 4, 6, 3, 5, 2, 0, 0], 4),
    ('990700', '990799', 'MOD11', [7, 6, 5, 4, 3, 2, 7, 6, 5, 4, 3, 2, 0, 0], 5),
    ('990700', '990799', 'DBLAL', [2, 1, 2, 1, 2, 1, 2, 1, 2, 1, 2, 1, 2, 0], 5),
    ('990800', '990899', 'MOD11', [0, 0, 0, 0, 0, 0, 0, 7, 6, 5, 4, 3, 2, 1], 6),
    ('990800', '990899', 'DBLAL', ALT, 6),
    ('990900', '990999', 'MOD11', [0, 0, 1, 2, 5, 3, 6, 4, 8, 7, 10, 9, 3, 1], 7),
    ('991000', '991099', 'MOD10', [0, 0, 3, 7, 1, 3, 7, 1, 3, 7, 1, 3, 7, 1], 8),
    ('991100', '991199', 'MOD11', [0, 0, 1, 2, 5, 3, 6, 4, 8, 7, 10, 9, 3, 1], 10),
    ('991100', '991199', 'MOD11', [0, 0, 5, 10, 9, 8, 0, 7, 6, 5, 4, 3, 2, 1], 11),
    ('991200', '991299', 'MOD11', [0, 0, 7, 6, 5, 8, 9, 4, 5, 6, 7, 8, 9, -1], 12),
    ('991200', '991299', 'MOD10', [0, 3, 2, 4, 5, 8, 9, 4, 5, 6, 7, 8, 9, -1], 13),
    ('991300', '991399', 'MOD11', STD, 14),
    ('991400', '991400', 'DBLAL', ALT, 0),
]
SUBSTITUTES = [('990701', '990702'), ('990750', '990700')]


def table_text(rows):
    """Vocalink's layout: fixed-width fields, weights four characters wide, CRLF line ends."""
    lines = []
    for first, last, method, weights, ex in rows:
        line = f'{first} {last} {method}' + ''.join(f'{w:5d}' for w in weights)
        lines.append(line + (f'{ex:3d}' if ex else ''))
    return '\r\n'.join(lines) + '\r\n'


def substitutes_text(rows):
    return ''.join(f'{a} {b}\r\n' for a, b in rows)


def parse_table(text):
    rows = []
    for line in text.replace('\r\n', '\n').split('\n'):
        f = line.split()
        if not f:
            continue
        assert len(f) in (17, 18) and f[2] in ('MOD10', 'MOD11', 'DBLAL'), line
        rows.append((f[0], f[1], f[2], [int(w) for w in f[3:17]], int(f[17]) if len(f) == 18 else 0))
    return rows


def run(rule, sort, account, subs):
    """Whether one rule passes."""
    _, _, method, weights, ex = rule
    weights = list(weights)
    a, b, c, d, e, f, g, h = (int(x) for x in account)
    if ex == 3 and c in (6, 9):
        return True
    if ex == 5:
        sort = subs.get(sort, sort)
    if ex == 8:
        sort = '090126'
    if ex == 9:
        sort = '309634'
    if ex == 7 and g == 9 or ex == 10 and account[:2] in ('09', '99') and g == 9:
        weights[:8] = [0] * 8
    if ex == 2 and a != 0:
        weights = [0, 0, 1, 2, 5, 3, 6, 4, 8, 7, 10, 9, 3, 1] if g != 9 else [0, 0, 0, 0, 0, 0, 0, 0, 8, 7, 10, 9, 3, 1]
    digits = [int(x) for x in sort + account]
    if method == 'DBLAL':
        total = sum(sum(int(x) for x in str(abs(n * w))) for n, w in zip(digits, weights)) + (27 if ex == 1 else 0)
        if ex == 5:
            return h == 0 if total % 10 == 0 else 10 - total % 10 == h
        return total % 10 == 0
    total = sum(n * w for n, w in zip(digits, weights))
    rest = total % (10 if method == 'MOD10' else 11)
    if ex == 4:
        return rest == g * 10 + h
    if ex == 5:
        return g == 0 if rest == 0 else rest != 1 and 11 - rest == g
    return rest == 0


def modulus(sort, account, table, subs):
    """True or False, or None when the rules can't say."""
    rules = [r for r in table if r[0] <= sort <= r[1]][:2]
    if not rules:
        return None
    a, g, h = int(account[0]), account[6], account[7]
    if any(r[4] == 6 for r in rules) and 4 <= a <= 8 and g == h:
        return None
    first = rules[0]
    ok = lambda rule, acc=account: run(rule, sort, acc, subs)
    if first[4] == 14:
        return ok(first) or (h in '019' and ok(first, '0' + account[:7]))
    if len(rules) == 1:
        return ok(first)
    if first[4] in (2, 10, 12):
        return ok(first) or ok(rules[1])
    return ok(first) and ok(rules[1])


def iban(bban):
    check = 98 - int(''.join(str(int(c, 36)) for c in bban + 'GB00')) % 97
    return f'GB{check:02d}{bban}'


def find(sort, want, test=lambda acc: True):
    """The first made-up account number, in a fixed order, that the rules answer `want` for."""
    table, subs = parse_table(table_text(TABLE)), dict(SUBSTITUTES)
    for i in range(200000):
        acc = f'{(i * 7919 + 12345678) % 100000000:08d}'
        if test(acc) and modulus(sort, acc, table, subs) is want:
            return acc
    raise SystemExit(f'no account for {sort} {want}')


def rules_of(sort):
    return [r for r in TABLE if r[0] <= sort <= r[1]]


def passes(sort, n, acc):
    return run(rules_of(sort)[n], sort, acc, dict(SUBSTITUTES))


def check_case(scheme, text, note, today=None):
    """What checking `text` answers with the made-up table as the copy."""
    table, subs = parse_table(table_text(TABLE)), dict(SUBSTITUTES)
    electronic = text.replace(' ', '')
    if scheme == 'gb_account':
        result = modulus(electronic[:6], electronic[6:], table, subs)
        expect = {
            'valid': result is not False,
            'complete': True,
            'can_complete': result is not False,
            'formatted': f'{electronic[:6]} {electronic[6:]}',
            'electronic': electronic,
            'confidence': None if result is False else 'format',
            'reason': 'bad_check_digits' if result is False else None,
            'warnings': ['account_not_checked'] if result is None else [],
            'source': None if result is None else {'name': SOURCE, 'date': COPY_DATE},
            'stale': result is not None and today is not None and today > '2027-02-16',
        }
    else:
        result = modulus(electronic[8:14], electronic[14:], table, subs)
        expect = {
            'valid': result is not False,
            'complete': True,
            'can_complete': result is not False,
            'reason': 'bad_national_check_digits' if result is False else None,
            'warnings': [],
        }
    return {'scheme': scheme, 'input': text, 'today': today or '2027-01-10', 'expect': expect, 'note': note}


def check_cases():
    c = []
    add = lambda sort, acc, note, **kw: c.append(check_case('gb_account', f'{sort} {acc}', note, **kw))
    add('990000', find('990000', True), 'MOD10 passes')
    add('990000', find('990000', False), 'MOD10 fails')
    add('990100', find('990100', True), 'MOD11 passes')
    add('990150', find('990150', False), 'MOD11 fails, inside the range')
    add('990299', find('990299', True), 'two rules, both pass, the end of the range')
    add('990200', find('990200', False, lambda a: passes('990200', 0, a) and not passes('990200', 1, a)), 'two rules, the second fails')
    add('990200', find('990200', False, lambda a: not passes('990200', 0, a) and passes('990200', 1, a)), 'two rules, the first fails')
    add('990300', find('990300', True), 'exception 1: 27 added')
    add('990300', find('990300', False), 'exception 1 fails')
    add('990400', find('990400', True, lambda a: a[0] != '0' and a[6] != '9' and passes('990400', 0, a)), 'exception 2: a not 0, g not 9, first rule passes')
    add('990400', find('990400', True, lambda a: a[0] != '0' and a[6] == '9'), 'exception 2: a not 0, g is 9')
    add('990400', find('990400', True, lambda a: a[0] == '0'), 'exception 2: a is 0, the table\'s weights')
    add('990400', find('990400', True, lambda a: not passes('990400', 0, a)), 'exception 2 fails, exception 9 passes with 309634')
    add('990400', find('990400', False), 'exceptions 2 and 9 both fail')
    add('990500', find('990500', True, lambda a: a[2] in '69' and not run(rules_of('990500')[1][:4] + (0,), '990500', a, {})), 'exception 3: c is 6 or 9, the second rule is skipped')
    add('990500', find('990500', False, lambda a: a[2] not in '69' and passes('990500', 0, a)), 'exception 3: c not 6 or 9, the second rule fails')
    add('990500', find('990500', True, lambda a: a[2] not in '69'), 'exception 3: c not 6 or 9, both pass')
    add('990600', find('990600', True), 'exception 4: the remainder is gh')
    add('990600', find('990600', False), 'exception 4 fails')
    add('990700', find('990700', True), 'exception 5 passes')
    add('990700', find('990700', True, lambda a: a[6] == '0'), 'exception 5: g is 0 and the remainder 0')
    add('990701', find('990701', True), 'exception 5 with the sort code\'s substitute')
    add('990750', find('990750', True), 'exception 5 with another substitute')
    add('990700', find('990700', False, lambda a: passes('990700', 0, a) and not passes('990700', 1, a)), 'exception 5: the first check digit right, the second wrong')
    add('990700', find('990700', False, lambda a: not passes('990700', 0, a) and passes('990700', 1, a)), 'exception 5: the first check digit wrong, the second right')
    add('990800', find('990800', None), 'exception 6: a foreign currency account, not checked')
    add('990800', find('990800', True), 'exception 6, a sterling account that passes')
    add('990800', find('990800', False), 'exception 6, a sterling account that fails')
    add('990900', find('990900', True, lambda a: a[6] == '9' and not run(rules_of('990900')[0][:4] + (0,), '990900', a, {})), 'exception 7: g is 9, u to b not weighted')
    add('990900', find('990900', False), 'exception 7 fails')
    add('991000', find('991000', True, lambda a: not run(rules_of('991000')[0][:4] + (0,), '991000', a, {})), 'exception 8: checked as 090126')
    add('991000', find('991000', False), 'exception 8 fails')
    add('991100', find('991100', True, lambda a: passes('991100', 0, a) and not passes('991100', 1, a)), 'exception 10 passes, 11 fails')
    add('991100', find('991100', True, lambda a: not passes('991100', 0, a) and passes('991100', 1, a)), 'exception 10 fails, 11 passes')
    add('991100', find('991100', True, lambda a: a[:2] in ('09', '99') and a[6] == '9' and passes('991100', 0, a)), 'exception 10: ab is 09 or 99 and g is 9')
    add('991100', find('991100', False), 'exceptions 10 and 11 both fail')
    add('991200', find('991200', True, lambda a: passes('991200', 0, a) and not passes('991200', 1, a)), 'exception 12 passes, 13 fails, with a weight of -1')
    add('991200', find('991200', True, lambda a: not passes('991200', 0, a) and passes('991200', 1, a)), 'exception 12 fails, 13 passes')
    add('991200', find('991200', False), 'exceptions 12 and 13 both fail')
    add('991300', find('991300', True, lambda a: passes('991300', 0, a)), 'exception 14 passes as it is')
    add('991300', find('991300', True, lambda a: not passes('991300', 0, a)), 'exception 14: h dropped and a 0 put in front')
    add('991300', find('991300', False, lambda a: a[7] in '019'), 'exception 14 fails both ways')
    add('991300', find('991300', False, lambda a: a[7] not in '019' and passes('991300', 0, '0' + a[:7])), 'exception 14: h isn\'t 0, 1 or 9, so no second try')
    add('991400', find('991400', True), 'a range of one sort code')
    add('991401', '12345678', 'a sort code in no range: not checked')
    add('123456', '98765432', 'another sort code in no range')
    add('990000', find('990000', True), 'an old copy: stale, and still used', today='2027-02-17')
    add('990000', find('990000', False), 'an old copy still fails an account', today='2027-02-17')
    add('990000', find('990000', True), 'the copy is 45 days old: not yet stale', today='2027-02-16')
    c.append(check_case('gb_account', f'990000{find("990000", True)}', 'without the space'))
    for want, note in ((True, 'passes'), (False, 'fails'), (None, 'can\'t be checked')):
        sort = '990800' if want is None else '990100'
        acc = find(sort, want)
        c.append(check_case('iban', iban('NWBK' + sort + acc), f'a GB IBAN whose account {note}'))
    return c


def update_cases():
    a = table_text(TABLE)
    b = table_text(TABLE + [('991500', '991599', 'MOD10', [0, 0, 0, 0, 0, 0, 7, 1, 3, 7, 1, 3, 7, 1], 0)])
    shrunk = table_text(TABLE[:19])
    s = substitutes_text(SUBSTITUTES)
    texts = {
        'a': a, 'b': b, 's': s, 'shrunk': shrunk,
        'nine_tenths': table_text(TABLE[:20]),
        'a_lf': a.replace('\r\n', '\n'),
        'bad_method': a + '991600 991699 MOD12' + '    1' * 14 + '\r\n',
        'bad_exception': a + '991600 991699 MOD10' + '    1' * 14 + ' 15\r\n',
        'backwards': a + '991699 991600 MOD10' + '    1' * 14 + '\r\n',
        'short_line': a + '991600 991699 MOD10' + '    1' * 13 + '\r\n',
        'empty': '\r\n',
        'bad_subs': s + '99070 990702\r\n',
        'no_subs': '',
    }
    w, sc = 'https://www.vocalink.com/media/abc123/valacdos.txt', 'https://www.vocalink.com/media/def456/scsubtab.txt'

    def page(*links):
        return '<html><body><h1>Modulus checking</h1>' + ''.join(f'<a href="{x}">file</a>' for x in links) + '</body></html>'

    ok_page = page('/media/abc123/valacdos.txt', '/media/def456/scsubtab.txt', '/media/x/validating-account-numbers.pdf')
    files = {w: 'a', sc: 's'}

    def case(note, before=None, page_body=ok_page, responses=None, expect=None):
        return {
            'note': note,
            'today': '2027-01-10',
            'before': before,
            'responses': {PAGE: page_body, **({k: {'text': v} if v else None for k, v in (responses or files).items()})},
            'expect': expect,
        }

    old = {'date': '2026-12-01', 'valacdos': 'a', 'scsubtab': 's'}
    fresh = lambda t, updated=True: {'error': False, 'updated': updated, 'date': '2027-01-10', 'valacdos': t, 'scsubtab': 's'}
    kept = {'error': True, 'updated': False, 'date': '2026-12-01', 'valacdos': 'a', 'scsubtab': 's'}
    none = {'error': True, 'updated': False, 'date': None, 'valacdos': None, 'scsubtab': None}
    return {'page': PAGE, 'texts': texts, 'cases': [
        case('the first download', expect=fresh('a')),
        case('the same files again: not updated, but the date moves on', before=old, expect=fresh('a', False)),
        case('a newer table', before=old, responses={w: 'b', sc: 's'}, expect=fresh('b')),
        case('lines ending in \\n alone', responses={w: 'a_lf', sc: 's'}, expect=fresh('a_lf')),
        case('full links, and names in capitals', page_body=page('https://www.vocalink.com/media/abc123/VALACDOS.TXT', 'https://www.vocalink.com/media/def456/SCSUBTAB.txt'),
             responses={'https://www.vocalink.com/media/abc123/VALACDOS.TXT': 'a', 'https://www.vocalink.com/media/def456/SCSUBTAB.txt': 's'}, expect=fresh('a')),
        case('the same link twice counts once', page_body=page('/media/abc123/valacdos.txt', '/media/abc123/valacdos.txt', '/media/def456/scsubtab.txt'), expect=fresh('a')),
        case('an empty substitution table', responses={w: 'a', sc: 'no_subs'}, expect={**fresh('a'), 'scsubtab': 'no_subs'}),
        case('at least 90% of the lines', before=old, responses={w: 'nine_tenths', sc: 's'}, expect=None),
        case('the page can\'t be fetched', before=old, page_body=None, expect=kept),
        case('the page can\'t be fetched, and there is no copy', page_body=None, expect=none),
        case('no link to the weight table', before=old, page_body=page('/media/def456/scsubtab.txt'), expect=kept),
        case('no link to the substitution table', before=old, page_body=page('/media/abc123/valacdos.txt'), expect=kept),
        case('two different links to the weight table', before=old, page_body=page('/media/abc123/valacdos.txt', '/media/zzz/valacdos.txt', '/media/def456/scsubtab.txt'), expect=kept),
        case('a link to another site', before=old, page_body=page('https://example.com/valacdos.txt', '/media/def456/scsubtab.txt'),
             responses={'https://example.com/valacdos.txt': 'a', sc: 's'}, expect=kept),
        case('a link to a site whose name starts the same', before=old, page_body=page('https://www.vocalink.com.example.com/valacdos.txt', '/media/def456/scsubtab.txt'),
             responses={'https://www.vocalink.com.example.com/valacdos.txt': 'a', sc: 's'}, expect=kept),
        case('a link without https', before=old, page_body=page('http://www.vocalink.com/media/abc123/valacdos.txt', '/media/def456/scsubtab.txt'),
             responses={'http://www.vocalink.com/media/abc123/valacdos.txt': 'a', sc: 's'}, expect=kept),
        case('a link with a character outside visible ASCII', before=old, page_body=page('/media/abc\u00e9/valacdos.txt', '/media/def456/scsubtab.txt'),
             responses={'https://www.vocalink.com/media/abc\u00e9/valacdos.txt': 'a', sc: 's'}, expect=kept),
        case('a link with a space', before=old, page_body=page('/media/abc 123/valacdos.txt', '/media/def456/scsubtab.txt'),
             responses={'https://www.vocalink.com/media/abc 123/valacdos.txt': 'a', sc: 's'}, expect=kept),
        case('a link with an entity', page_body=page('/media/abc123/valacdos.txt?a=1&amp;b=2', '/media/def456/scsubtab.txt'),
             responses={'https://www.vocalink.com/media/abc123/valacdos.txt?a=1&b=2': 'a', sc: 's'}, expect=fresh('a')),
        case('a relative link', before=old, page_body=page('media/abc123/valacdos.txt', '/media/def456/scsubtab.txt'), expect=kept),
        case('the weight table can\'t be fetched', before=old, responses={w: None, sc: 's'}, expect=kept),
        case('the substitution table can\'t be fetched', before=old, responses={w: 'b', sc: None}, expect=kept),
        case('a method that doesn\'t exist', before=old, responses={w: 'bad_method', sc: 's'}, expect=kept),
        case('an exception that doesn\'t exist', before=old, responses={w: 'bad_exception', sc: 's'}, expect=kept),
        case('a range that ends before it starts', before=old, responses={w: 'backwards', sc: 's'}, expect=kept),
        case('a line with 13 weights', before=old, responses={w: 'short_line', sc: 's'}, expect=kept),
        case('an empty weight table', before=old, responses={w: 'empty', sc: 's'}, expect=kept),
        case('a substitution that isn\'t 6 digits', before=old, responses={w: 'a', sc: 'bad_subs'}, expect=kept),
        case('a table with fewer than 90% of the lines', before=old, responses={w: 'shrunk', sc: 's'}, expect=kept),
        case('a copy that doesn\'t parse doesn\'t stop the update', before={**old, 'valacdos': 'bad_method'}, expect=fresh('a')),
    ]}


def fix_expectations(data):
    # 'at least 90%': 20 of the 22 lines in a is 90.9%, so it is taken.
    for c in data['cases']:
        if c['expect'] is None:
            c['expect'] = {'error': False, 'updated': True, 'date': '2027-01-10', 'valacdos': 'nine_tenths', 'scsubtab': 's'}
    assert len(parse_table(data['texts']['nine_tenths'])) >= 0.9 * len(parse_table(data['texts']['a']))
    assert len(parse_table(data['texts']['shrunk'])) < 0.9 * len(parse_table(data['texts']['a']))
    return data


def write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(text.encode())


assert all(r[0].startswith('99') and r[1].startswith('99') for r in TABLE)
assert all(a.startswith('99') and b.startswith('99') for a, b in SUBSTITUTES)
write(E2E / 'data/modulus/valacdos.txt', table_text(TABLE))
write(E2E / 'data/modulus/scsubtab.txt', substitutes_text(SUBSTITUTES))
write(E2E / 'cases/modulus.json', json.dumps({'date': COPY_DATE, 'cases': check_cases()}, indent=4) + '\n')
write(E2E / 'cases/vocalink_updates.json', json.dumps(fix_expectations(update_cases()), indent=4) + '\n')
