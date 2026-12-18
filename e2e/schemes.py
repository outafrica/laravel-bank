#!/usr/bin/env python3
"""Writes e2e/cases/<scheme>.json for each national scheme in data/schemes.json: inputs, and what
checking each must answer.

The answers are worked out here, apart from the PHP, Go and Rust code, from data/schemes.json and
each scheme's published check (see CHECKS). Run it from anywhere:

    python3 -I e2e/schemes.py
"""

import json
import pathlib
import re
import string

ROOT = pathlib.Path(__file__).resolve().parent.parent
SCHEMES = json.loads((ROOT / 'data/schemes.json').read_text())
ALLOWED = set(string.ascii_uppercase + string.digits)
# Unicode's White_Space characters, as for IBANs, and hyphens, which national numbers are often
# written with, such as a UK sort code 20-00-00.
SEPARATORS = re.compile('[\\t\\n\\x0b\\x0c\\r \\x85\\xa0\\u1680\\u2000-\\u200a\\u2028\\u2029\\u202f\\u205f\\u3000-]+')


def weighted(digits, weights):
    return sum(int(d) * w for d, w in zip(digits, weights))


CHECKS = {
    # ABA routing numbers: 3, 7 and 1 times the digits in turn add up to a multiple of 10.
    'aba': lambda n: weighted(n, [3, 7, 1] * 3) % 10 == 0,
    # CLABE: the last digit makes the units of 3, 7 and 1 times the digits add up to a multiple of 10.
    'clabe': lambda n: int(n[17]) == (10 - sum(int(d) * w % 10 for d, w in zip(n[:17], [3, 7, 1] * 6)) % 10) % 10,
    # CBU: two blocks, each ending in a check digit over the weights 7, 1, 3, 9 (block one) and 3, 9, 7, 1.
    # UK account numbers: Vocalink's modulus rules, which apps fetch themselves (docs/uk-modulus.md).
    # Without a copy, as here, the account can't be checked; e2e/modulus.py has the cases with one.
    'uk_modulus': lambda n: True,
    'cbu': lambda n: int(n[7]) == (10 - weighted(n[:7], [7, 1, 3, 9, 7, 1, 3]) % 10) % 10
    and int(n[21]) == (10 - weighted(n[8:21], [3, 9, 7, 1] * 4) % 10) % 10,
}


def places(layout):
    """'a4 0 c6' becomes ['a', 'a', 'a', 'a', '0', 'c', ...]: a kind of character, or the one
    character that must be there."""
    out = []
    for part in layout.split():
        out += [part[0]] * int(part[1:]) if part[0] in 'nac' else [part]
    return out


def fits(place, char):
    return {'n': char.isdigit(), 'a': char.isalpha(), 'c': True}.get(place, char == place)


def grouped(text, groups, separator):
    parts, i, n = [], 0, 0
    while i < len(text):
        size = groups[min(n, len(groups) - 1)]
        parts.append(text[i:i + size])
        i, n = i + size, n + 1
    return separator.join(parts)


def answer(scheme, text):
    spec = SCHEMES[scheme]
    layout = places(spec['layout'])
    electronic = ''.join(c.upper() if c.isascii() else c for c in SEPARATORS.sub('', text))
    out = {
        'scheme': scheme,
        'valid': False,
        'complete': False,
        'can_complete': True,
        'expected_length': len(layout),
        'formatted': grouped(electronic, spec['groups'], spec['separator']),
        'electronic': electronic,
        'country': spec['country'],
        'confidence': None,
        'reason': None,
        'warnings': [],
    }

    def stop(reason):
        out['can_complete'] = False
        out['reason'] = reason
        return out

    if electronic == '':
        out['reason'] = 'empty'
        return out
    if any(c not in ALLOWED for c in electronic):
        return stop('bad_characters')
    if len(electronic) > len(layout):
        return stop('bad_length')
    if any(not fits(place, char) for place, char in zip(layout, electronic)):
        return stop('bad_format')
    if len(electronic) < len(layout):
        return out
    out['complete'] = True
    if 'check' in spec and not CHECKS[spec['check']](electronic):
        return stop('bad_check_digits')
    out['valid'] = True
    out['confidence'] = 'format'
    if spec.get('check') == 'uk_modulus':
        out['warnings'] = ['account_not_checked']
    return out


def made_up(scheme):
    """A made-up number that fits the layout, with the right check digits if the scheme has any."""
    spec = SCHEMES[scheme]
    digits, letters = iter('3141592653589793238462643383' * 2), iter('BANK' + string.ascii_uppercase)
    number = [next(digits) if p in 'nc' else next(letters) if p == 'a' else p for p in places(spec['layout'])]
    if 'check' in spec:
        # The check digits are the last digit, and for a CBU the eighth too.
        for place in [7, len(number) - 1] if spec['check'] == 'cbu' else [len(number) - 1]:
            for d in string.digits:
                number[place] = d
                if spec['check'] not in ('cbu', 'uk_modulus') and CHECKS[spec['check']](''.join(number)):
                    break
                if spec['check'] == 'cbu':
                    block = ''.join(number)
                    if place == 7 and int(block[7]) == (10 - weighted(block[:7], [7, 1, 3, 9, 7, 1, 3]) % 10) % 10:
                        break
                    if place == 21 and CHECKS['cbu'](block):
                        break
    return ''.join(number)


# Numbers that banks and central banks publish, so the checks are tried on real ones too.
PUBLISHED = {
    'us_aba': [('021000021', "JPMorgan Chase, New York"), ('011000015', 'Federal Reserve Bank of Boston'),
               ('026009593', 'Bank of America')],
    'mx_clabe': [('032180000118359719', 'the example on Wikipedia\'s CLABE page')],
    'ar_cbu': [('2850590940090418135201', 'the example in python-stdnum')],
    'in_ifsc': [('SBIN0000300', 'State Bank of India, Mumbai main branch')],
    'au_bsb': [('062-000', 'Commonwealth Bank of Australia')],
    'gb_sort_code': [('20-00-00', 'Barclays')],
    'gb_account': [('200000 12345678', 'a Barclays sort code and a made-up account number')],
    'za_branch': [('250655', 'First National Bank, universal branch code')],
}


def case(scheme, text, note):
    return {'input': text, 'expect': answer(scheme, text), 'note': note}


def cases(scheme):
    spec = SCHEMES[scheme]
    number = made_up(scheme)
    layout = places(spec['layout'])
    out = [case(scheme, text, note) for text, note in PUBLISHED.get(scheme, [])]
    out += [
        case(scheme, number, 'made up, fits the layout'),
        case(scheme, number[:2] + ' - ' + number[2:4] + '\u00a0' + number[4:], 'with a space, a hyphen and a no-break space'),
        case(scheme, number.lower(), 'lower case'),
        case(scheme, number + '1', 'one character too many'),
        case(scheme, number[:-1], 'one character short, still being typed'),
        case(scheme, number[:1], 'the first character'),
        case(scheme, '', 'nothing typed'),
        case(scheme, ' - ', 'only separators'),
        case(scheme, number[:2] + '.' + number[2:], 'a full stop'),
        case(scheme, number[:2] + 'é' + number[2:], 'a letter outside a to z'),
    ]
    # Typed one character at a time.
    out += [case(scheme, number[:n], f'{n} of {len(number)} characters typed') for n in range(1, len(number) + 1)]
    for kind, wrong in (('n', 'A'), ('a', '1')):
        if kind in layout:
            i = layout.index(kind)
            out.append(case(scheme, number[:i] + wrong + number[i + 1:], f'a "{wrong}" where the layout has {"a digit" if kind == "n" else "a letter"}'))
    fixed = [i for i, p in enumerate(layout) if p not in 'nac']
    if fixed:
        i = fixed[0]
        other = '1' if layout[i] != '1' else '2'
        out.append(case(scheme, number[:i] + other + number[i + 1:], f'not the "{layout[i]}" the layout needs'))
    if 'check' in spec and spec['check'] != 'uk_modulus':
        last = number[-1]
        out.append(case(scheme, number[:-1] + str((int(last) + 1) % 10), 'wrong check digit'))
    return out


(ROOT / 'e2e/cases').mkdir(exist_ok=True)
for name in SCHEMES:
    (ROOT / f'e2e/cases/{name}.json').write_text(json.dumps(cases(name), indent=4, ensure_ascii=False) + '\n')
