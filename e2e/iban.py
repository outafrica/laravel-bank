#!/usr/bin/env python3
"""Writes e2e/cases/iban.json: inputs, and what checking each as an IBAN must answer.

The answers are worked out here, apart from the PHP, Go and Rust code, from the layouts in
data/iban.json and the rules of ISO 13616 and ISO 7064 (MOD 97-10). Run it from anywhere:

    python3 -I e2e/iban.py
"""

import json
import pathlib
import re
import string

ROOT = pathlib.Path(__file__).resolve().parent.parent
LAYOUTS = json.loads((ROOT / 'data/iban.json').read_text())
COUNTRIES = set(json.loads((ROOT / 'data/countries.json').read_text()))
ALLOWED = set(string.ascii_uppercase + string.digits)
# Unicode's White_Space characters, such as the no-break space that copying from a page brings.
# Python's own str.split() also splits on \x1c to \x1f, which aren't White_Space.
WHITE_SPACE = re.compile('[\t\n\x0b\x0c\r \x85\xa0\u1680\u2000-\u200a\u2028\u2029\u202f\u205f\u3000]+')


def kinds(bban):
    """'a4 n6' becomes 'aaaannnnnn'."""
    return ''.join(part[0] * int(part[1:]) for part in bban.split())


def fits(kind, char):
    return {'n': char.isdigit(), 'a': char.isalpha(), 'c': True}[kind]


def remainder(iban):
    """The IBAN moved and read as a number, modulo 97."""
    moved = iban[4:] + iban[:4]
    return int(''.join(str(int(c, 36)) for c in moved)) % 97


def answer(text):
    # Only the English letters a to z become capitals: any other letter is never part of an IBAN.
    electronic = ''.join(c.upper() if c.isascii() else c for c in WHITE_SPACE.sub('', text))
    out = {
        'scheme': 'iban',
        'valid': False,
        'complete': False,
        'can_complete': True,
        'expected_length': None,
        'formatted': ' '.join(electronic[i:i + 4] for i in range(0, len(electronic), 4)),
        'electronic': electronic,
        'country': None,
        'confidence': None,
        'reason': None,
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
    if any(c.isdigit() for c in electronic[:2]):
        return stop('bad_format')
    if len(electronic) < 2:
        return out
    country = electronic[:2]
    if country not in COUNTRIES:
        return stop('unknown_country')
    out['country'] = country
    if country not in LAYOUTS:
        return stop('unsupported_country')
    layout = LAYOUTS[country]
    out['expected_length'] = layout['length']
    if len(electronic) > layout['length']:
        return stop('bad_length')
    pattern = 'nn' + kinds(layout['bban'])
    if any(not fits(kind, char) for kind, char in zip(pattern, electronic[2:])):
        return stop('bad_format')
    if len(electronic) < layout['length']:
        return out
    out['complete'] = True
    # Check digits run from 02 to 98, so 00, 01 and 99 are wrong even where the remainder is 1.
    if not 2 <= int(electronic[2:4]) <= 98 or remainder(electronic) != 1:
        return stop('bad_check_digits')
    out['valid'] = True
    out['confidence'] = 'format'
    return out


def example(country):
    """A made-up IBAN that fits the country's layout, with the right check digits."""
    digits, letters, mixed = iter('1234567890' * 9), iter(string.ascii_uppercase * 9), iter('A1B2C3D4E5F6' * 9)
    bban = ''.join(next({'n': digits, 'a': letters, 'c': mixed}[k]) for k in kinds(LAYOUTS[country]['bban']))
    check = 98 - remainder(country + '00' + bban)
    return f'{country}{check:02d}{bban}'


def case(text, note):
    return {'input': text, 'expect': answer(text), 'note': note}


def cases():
    out = [
        case('GB82 WEST 1234 5698 7654 32', 'a widely published example'),
        case('DE89 3704 0044 0532 0130 00', 'a widely published example'),
        case('gb82 west 1234 5698 7654 32', 'lower case is read as capitals'),
        case('', 'nothing typed'),
        case('   ', 'only spaces'),
        case('G', 'one letter so far'),
        case('1', 'a country code never starts with a digit'),
        case('GB82-WEST', 'a dash is never part of an IBAN'),
        case('GBAB', 'check digits are digits'),
        case('ZZ12', 'not a country'),
        case('US12 3456', 'a country without IBANs'),
        case('KE12', 'Kenya has no IBANs'),
        case('GB82\u00a0WEST\u00a01234\u00a05698\u00a07654\u00a032', 'no-break spaces, as copying from a page brings'),
        case('GB82\tWEST\n1234', 'tabs and new lines are spaces too'),
        case('GB82 W\u00cbST', 'a letter outside a to z'),
        case('gb82 we\u00dft', 'a letter outside a to z, which some languages would make two capitals'),
        case('GB82\u200bWEST', 'a zero-width space is a character, not a space'),
        case('\uff27\uff22', 'full-width letters'),
        case('GB82\x1fWEST', 'a control character that some languages count as a space'),
        case('GB01 WEST 1234 5698 7654 32', 'check digits 01 leave the same remainder as the right ones, 98, but are never valid'),
    ]
    for country in sorted(LAYOUTS):
        iban = example(country)
        wrong = f'{iban[:2]}{(int(iban[2:4]) - 2 + 1) % 97 + 2:02d}{iban[4:]}'
        out.append(case(iban, f'{country}: fits the layout, right check digits'))
        out.append(case(wrong, f'{country}: wrong check digits'))
        out.append(case(iban + '0', f'{country}: one character too many'))
        out.append(case(iban[:-1], f'{country}: one character short, still being typed'))
        out.append(case(iban[:4], f'{country}: country and check digits so far'))
        pattern = 'nn' + kinds(LAYOUTS[country]['bban'])
        for kind, wrong_char in (('n', 'A'), ('a', '1')):
            if kind in pattern[2:]:
                place = 4 + pattern[2:].index(kind)
                out.append(case(iban[:place] + wrong_char + iban[place + 1:], f'{country}: a "{wrong_char}" where the layout has {"a digit" if kind == "n" else "a letter"}'))
    return out


(ROOT / 'e2e/cases').mkdir(exist_ok=True)
(ROOT / 'e2e/cases/iban.json').write_text(json.dumps(cases(), indent=4) + '\n')
