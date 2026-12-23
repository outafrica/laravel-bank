#!/usr/bin/env python3
"""Writes e2e/cases/requirements.json and e2e/cases/collections.json: for each country, the fields a
form needs to send money there from abroad, or to collect money from an account there, and the check
that each field goes through.

The answers are worked out here, apart from the PHP, Go and Rust code, from data/requirements.json,
data/iban.json and laravel-country-utils' country list (run `composer install` first). Run it from anywhere:

    python3 -I e2e/requirements.py
"""

import json
import pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
REQUIREMENTS = json.loads((ROOT / 'data/requirements.json').read_text())
IBAN = json.loads((ROOT / 'data/iban.json').read_text())
COUNTRIES = sorted(c['iso2'] for c in json.loads((ROOT / 'vendor/outafrica/laravel-country-utils/data/countries.json').read_text()))


def field(name, scheme, required):
    return {'field': name, 'scheme': scheme, 'required': required}


def international(country):
    # Country codes come from a list the app shows, so only a missing shift is forgiven.
    code = country.upper() if country.isascii() else country
    if code not in COUNTRIES:
        return None
    # A territory that uses another country's IBANs, such as Jersey's GB IBANs, needs an IBAN too.
    if code in IBAN or code in REQUIREMENTS['iban_territories']:
        # Within SEPA the IBAN alone is enough to send money; elsewhere banks also want the BIC.
        return [field('iban', 'iban', True), field('bic', 'bic', code not in REQUIREMENTS['sepa'])]
    national = REQUIREMENTS['national'].get(code, [])
    fields = [field('bic', 'bic', True)]
    fields += [field(f['field'], f['scheme'], f['required']) for f in national if f['field'] != 'account_number']
    # Where the national number is the account number, such as Mexico's CLABE, it takes its place.
    account = next((f for f in national if f['field'] == 'account_number'), None)
    fields.append(field('account_number', account['scheme'], True) if account else field('account_number', None, True))
    return fields


def collection(country):
    code = country.upper() if country.isascii() else country
    if code not in COUNTRIES:
        return None
    # Every debit names the account's holder, whatever the rail.
    holder = field('account_holder', None, True)
    # Countries whose debits ask for national details, such as the UK's sort code, even where IBANs exist.
    if code in REQUIREMENTS['collection']:
        fields = []
        for f in REQUIREMENTS['collection'][code]:
            entry = field(f['field'], f['scheme'], f['required'])
            if 'values' in f:
                entry['values'] = f['values']
            fields.append(entry)
        return [holder] + fields
    if code in IBAN or code in REQUIREMENTS['iban_territories']:
        return [holder, field('iban', 'iban', True)]
    return None


ODD = [
    ('ZZ', 'no such country'),
    ('', 'empty'),
    ('KEN', 'three letters'),
    (' KE', 'a space'),
    ('K', 'one letter'),
    ('ＫＥ', 'full-width letters'),
]

cases = [{'country': code, 'expect': international(code)} for code in COUNTRIES]
cases += [
    {'country': 'ke', 'expect': international('ke'), 'note': 'lower case'},
    {'country': 'je', 'expect': international('je'), 'note': 'lower case, a territory with GB IBANs'},
    {'country': 'ZZ', 'expect': None, 'note': 'no such country'},
    {'country': '', 'expect': None, 'note': 'empty'},
    {'country': 'KEN', 'expect': None, 'note': 'three letters'},
    {'country': ' KE', 'expect': None, 'note': 'a space'},
    {'country': 'K', 'expect': None, 'note': 'one letter'},
    {'country': 'ＫＥ', 'expect': None, 'note': 'full-width letters'},
]
(ROOT / 'e2e/cases/requirements.json').write_text(json.dumps(cases, indent=1, ensure_ascii=False) + '\n')

collections = [{'country': code, 'expect': collection(code)} for code in COUNTRIES]
collections += [
    {'country': 'us', 'expect': collection('us'), 'note': 'lower case'},
    {'country': 'je', 'expect': collection('je'), 'note': 'lower case, a territory whose debits use UK sort codes'},
    {'country': 'nc', 'expect': collection('nc'), 'note': 'lower case, a territory with FR IBANs outside SEPA'},
]
collections += [{'country': code, 'expect': None, 'note': note} for code, note in ODD]
(ROOT / 'e2e/cases/collections.json').write_text(json.dumps(collections, indent=1, ensure_ascii=False) + '\n')
