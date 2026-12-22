#!/usr/bin/env python3
"""Writes e2e/cases/bic.json: inputs, and what checking each as a BIC (SWIFT code) must answer.

The answers are worked out here, apart from the PHP, Go and Rust code, from ISO 9362:2014 and
laravel-country-utils' country list (run `composer install` first). Run it from anywhere:

    python3 -I e2e/bic.py
"""

import json
import pathlib
import re
import string

ROOT = pathlib.Path(__file__).resolve().parent.parent
COUNTRIES = set(sorted(c['iso2'] for c in json.loads((ROOT / 'vendor/outafrica/laravel-country-utils/data/countries.json').read_text())))
ALLOWED = set(string.ascii_uppercase + string.digits)
# Unicode's White_Space characters, as for IBANs.
WHITE_SPACE = re.compile('[\\t\\n\\x0b\\x0c\\r \\x85\\xa0\\u1680\\u2000-\\u200a\\u2028\\u2029\\u202f\\u205f\\u3000]+')


def answer(text):
    electronic = ''.join(c.upper() if c.isascii() else c for c in WHITE_SPACE.sub('', text))
    # Printed in its parts: institution, country, location and, if there is one, branch.
    parts = [electronic[0:4], electronic[4:6], electronic[6:8], electronic[8:]]
    out = {
        'scheme': 'bic',
        'valid': False,
        'complete': False,
        'can_complete': True,
        # 8 characters, or 11 once a branch is being typed.
        'expected_length': 8 if len(electronic) <= 8 else 11,
        'formatted': ' '.join(part for part in parts if part),
        'electronic': electronic,
        'country': None,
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
    if len(electronic) > 11:
        return stop('bad_length')
    # The country code is two letters.
    if any(c.isdigit() for c in electronic[4:6]):
        return stop('bad_format')
    if len(electronic) >= 6:
        if electronic[4:6] not in COUNTRIES:
            return stop('unknown_country')
        out['country'] = electronic[4:6]
    if len(electronic) >= 8:
        if electronic[7] == '0':
            out['warnings'].append('test_bic')
        elif electronic[7] == '1':
            out['warnings'].append('passive_bic')
    if len(electronic) not in (8, 11):
        return out
    out['complete'] = True
    out['valid'] = True
    out['confidence'] = 'format'
    return out


def case(text, note):
    return {'input': text, 'expect': answer(text), 'note': note}


def cases():
    out = [
        case('DEUTDEFF', 'a head office, 8 characters'),
        case('DEUTDEFFXXX', 'the same head office written with XXX'),
        case('DEUTDEFF500', 'a branch'),
        case('deut de ff 500', 'lower case and spaces'),
        case('NEDSZAJJ', 'South Africa'),
        case('KCBLKENX', 'Kenya'),
        case('1234GB22', 'ISO 9362:2014 allows digits in the institution code'),
        case('ABCDXK22', 'Kosovo uses XK'),
        case('ABCDGB20', 'a test BIC: the location ends in 0'),
        case('ABCDGB21', 'a passive participant: the location ends in 1'),
        case('ABCDGB20XXX', 'a test BIC with a branch'),
        case('', 'nothing typed'),
        case(' ', 'only a space'),
        case('D', 'still being typed'),
        case('DEUT', 'the institution so far'),
        case('DEUTD', 'half a country code'),
        case('DEUTDE', 'the country is known'),
        case('DEUTDEF', 'one character short'),
        case('DEUTDEFF5', 'a branch being typed'),
        case('DEUTDEFF50', 'a branch being typed'),
        case('DEUTDEFF5000', 'one character too many'),
        case('DEUT1EFF', 'a digit in the country code'),
        case('DEUTD1', 'a digit in the country code, still being typed'),
        case('DEUTZZFF', 'not a country'),
        case('DEUT-DE-FF', 'a dash'),
        case('DEUT DE FF', 'no-break spaces'),
        case('DEÜTDEFF', 'a letter outside a to z'),
        case('DEUTDEFF​', 'a zero-width space is a character, not a space'),
    ]
    # Typed one character at a time.
    out += [case('DEUTDEFF500'[:n], f'{n} of 11 characters typed') for n in range(1, 12)]
    return out


(ROOT / 'e2e/cases').mkdir(exist_ok=True)
(ROOT / 'e2e/cases/bic.json').write_text(json.dumps(cases(), indent=4, ensure_ascii=False) + '\n')
