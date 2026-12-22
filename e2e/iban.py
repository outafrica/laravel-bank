#!/usr/bin/env python3
"""Writes e2e/cases/iban.json: inputs, and what checking each as an IBAN must answer.

The answers are worked out here, apart from the PHP, Go and Rust code, from the layouts in
data/iban.json, the rules of ISO 13616 and ISO 7064 (MOD 97-10), and each country's own check digits
(see NATIONAL below). Run it from anywhere:

    python3 -I e2e/iban.py
"""

import itertools
import json
import pathlib
import random
import re
import string

ROOT = pathlib.Path(__file__).resolve().parent.parent
LAYOUTS = json.loads((ROOT / 'data/iban.json').read_text())
COUNTRIES = set(sorted(c['iso2'] for c in json.loads((ROOT / 'vendor/outafrica/laravel-country-utils/data/countries.json').read_text())))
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


# Each country's own check digits inside the BBAN. Each rule takes the BBAN and says whether they
# are right. CHECK_PLACES says where in the BBAN the check digits are, so cases can be made.
FR_LETTERS = dict(zip(string.ascii_uppercase, '12345678912345678923456789'))
IT_ODD = (1, 0, 5, 7, 9, 13, 15, 17, 19, 21, 2, 4, 18, 20, 11, 3, 6, 8, 12, 14, 16, 10, 22, 25, 24, 23)


def base36(text):
    return int(''.join(str(int(c, 36)) for c in text))


def weighted(digits, weights, mod):
    return sum(int(c) * w for c, w in zip(digits, weights)) % mod


def luhn(digits):
    total = 0
    for i, c in enumerate(reversed(digits)):
        d = int(c) * (2 if i % 2 == 0 else 1)
        total += d // 10 + d % 10
    return (10 - total % 10) % 10


def spain(digits):
    n = 11 - weighted(digits, [1, 2, 4, 8, 5, 10, 9, 7, 3, 6], 11)
    return {11: 0, 10: 1}.get(n, n)


NATIONAL = {
    'belgium': lambda b: int(b[10:12]) == (int(b[:10]) % 97 or 97),
    'mod97': lambda b: int(b[-2:]) == 98 - base36(b[:-2]) * 100 % 97,
    'mod97_97': lambda b: int(b[-2:]) == 97 - base36(b[:-2]) * 100 % 97,
    'france': lambda b: int(b[21:23]) == 97 - (89 * int(b[0:5]) + 15 * int(b[5:10])
                                               + 3 * int(''.join(FR_LETTERS.get(c, c) for c in b[10:21]))) % 97,
    'spain': lambda b: b[8:10] == f'{spain("00" + b[0:8])}{spain(b[10:20])}',
    # Digits count as themselves and letters from A as 0, at odd places through IT_ODD.
    'italy': lambda b: b[0] == string.ascii_uppercase[sum(
        (IT_ODD[n] if i % 2 == 0 else n) for i, n in enumerate(int(c) if c.isdigit() else ord(c) - 65 for c in b[1:23])) % 26],
    'norway': lambda b: 11 - weighted(b[:10], [5, 4, 3, 2, 7, 6, 5, 4, 3, 2], 11) in (int(b[10]), 11 if b[10] == '0' else -1),
    'poland': lambda b: int(b[7]) == (10 - weighted(b[:7], [3, 9, 7, 1, 3, 9, 7], 10)) % 10,
    'czech': lambda b: weighted(b[4:10], [10, 5, 8, 4, 2, 1], 11) == 0 and weighted(b[10:20], [6, 3, 7, 9, 10, 5, 8, 4, 2, 1], 11) == 0,
    'estonia': lambda b: int(b[15]) == (10 - sum(int(c) * w for c, w in zip(reversed(b[2:15]), [7, 3, 1] * 5)) % 10) % 10,
    'finland': lambda b: int(b[13]) == luhn(b[:13]),
    'iceland': lambda b: int(b[20]) == (11 - weighted(b[12:20], [3, 2, 7, 6, 5, 4, 3, 2], 11)) % 11,
}
CHECK_PLACES = {
    'belgium': [10, 11], 'mod97': [-2, -1], 'mod97_97': [-2, -1], 'france': [21, 22], 'spain': [8, 9],
    'italy': [0], 'norway': [10], 'poland': [7], 'czech': [9, 19], 'estonia': [15], 'finland': [13],
    'iceland': [20],
}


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
    out['complete'] = len(electronic) == layout['length']
    # Check digits run from 02 to 98, so 00, 01 and 99 are wrong even where the remainder is 1.
    # That is known as soon as both are typed.
    if len(electronic) >= 4 and not 2 <= int(electronic[2:4]) <= 98:
        return stop('bad_check_digits')
    if not out['complete']:
        return out
    if remainder(electronic) != 1:
        return stop('bad_check_digits')
    rule = layout.get('national')
    if rule and not NATIONAL[rule](electronic[4:]):
        return stop('bad_national_check_digits')
    out['valid'] = True
    out['confidence'] = 'format'
    return out


def example(country, shift=0):
    """A made-up IBAN that fits the country's layout, with the right check digits, national ones too."""
    digits = iter(('1234567890' * 9)[shift:])
    letters, mixed = iter(string.ascii_uppercase * 9), iter('A1B2C3D4E5F6' * 9)
    bban = [next({'n': digits, 'a': letters, 'c': mixed}[k]) for k in kinds(LAYOUTS[country]['bban'])]
    rule = LAYOUTS[country].get('national')
    if rule:
        places = CHECK_PLACES[rule]
        choices = string.ascii_uppercase if rule == 'italy' else string.digits
        for values in itertools.product(choices, repeat=len(places)):
            for place, value in zip(places, values):
                bban[place] = value
            if NATIONAL[rule](''.join(bban)):
                break
        else:
            # No check digit fits these digits, as can happen in Norway, so start the digits elsewhere.
            return example(country, shift + 1)
    bban = ''.join(bban)
    check = 98 - remainder(country + '00' + bban)
    return f'{country}{check:02d}{bban}'


def with_check_digits(iban):
    """The IBAN with its own check digits worked out again, after a change to its BBAN."""
    return f'{iban[:2]}{98 - remainder(iban[:2] + "00" + iban[4:]):02d}{iban[4:]}'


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
        case('GB00', 'check digits 00 are never valid, known as soon as they are typed'),
        case('GB99 W', 'check digits 99 are never valid, known as soon as they are typed'),
        case('GB0', 'one check digit typed: 01 to 09 are still possible'),
    ]
    # Typed one character at a time.
    for iban in ('GB82WEST12345698765432', example('DE'), example('FR'), example('BR'), example('MT'), example('NO')):
        out += [case(iban[:n], f'{iban[:2]}: {n} of {len(iban)} characters typed') for n in range(1, len(iban) + 1)]
    for country in sorted(LAYOUTS):
        iban = example(country)
        wrong = f'{iban[:2]}{(int(iban[2:4]) - 2 + 1) % 97 + 2:02d}{iban[4:]}'
        out.append(case(iban, f'{country}: fits the layout, right check digits'))
        out.append(case(wrong, f'{country}: wrong check digits'))
        out.append(case(iban + '0', f'{country}: one character too many'))
        out.append(case(iban[:-1], f'{country}: one character short, still being typed'))
        out.append(case(iban[:4], f'{country}: country and check digits so far'))
        rule = LAYOUTS[country].get('national')
        if rule:
            place = 4 + CHECK_PLACES[rule][0] % len(kinds(LAYOUTS[country]['bban']))
            old = iban[place]
            new = 'A' if old == 'Z' else chr(ord(old) + 1) if old.isalpha() else str((int(old) + 1) % 10)
            changed = with_check_digits(iban[:place] + new + iban[place + 1:])
            out.append(case(changed, f'{country}: right IBAN check digits, wrong national ones ({rule})'))
            # Random accounts, with letters where the layout allows them. Each has the right IBAN
            # check digits; about half also have the right national ones.
            randoms = random.Random(country)
            pool = {'n': string.digits, 'a': string.ascii_uppercase, 'c': string.digits + string.ascii_uppercase}
            for _ in range(8):
                bban = [randoms.choice(pool[k]) for k in kinds(LAYOUTS[country]['bban'])]
                if randoms.random() < 0.5:
                    choices = string.ascii_uppercase if rule == 'italy' else string.digits
                    for values in itertools.product(choices, repeat=len(CHECK_PLACES[rule])):
                        for place_, value in zip(CHECK_PLACES[rule], values):
                            bban[place_] = value
                        if NATIONAL[rule](''.join(bban)):
                            break
                out.append(case(with_check_digits(country + '00' + ''.join(bban)), f'{country}: a random account ({rule})'))
        pattern = 'nn' + kinds(LAYOUTS[country]['bban'])
        for kind, wrong_char in (('n', 'A'), ('a', '1')):
            if kind in pattern[2:]:
                place = 4 + pattern[2:].index(kind)
                out.append(case(iban[:place] + wrong_char + iban[place + 1:], f'{country}: a "{wrong_char}" where the layout has {"a digit" if kind == "n" else "a letter"}'))
    return out


(ROOT / 'e2e/cases').mkdir(exist_ok=True)
(ROOT / 'e2e/cases/iban.json').write_text(json.dumps(cases(), indent=4) + '\n')
