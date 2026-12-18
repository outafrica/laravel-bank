#!/usr/bin/env python3
"""Builds the monthly bank data from the sources approved in docs/data-sources.md.

    python3 -I data-build/build.py --out DIR [--previous DIR] [--date YYYY-MM-DD] [--from DIR]

--out       where to write the data: banks/<country>.json, bics/<country>.json and manifest.json.
--previous  last month's data, unpacked. A source that fails, fails its checks or shrinks by more
            than 10% keeps last month's data and date there.
--date      the data's date, today in UTC by default.
--from      read each source from DIR instead of its publisher (for tests): <source>.<ext> as listed
            in SOURCES, and gleif-api.json for GLEIF's records.

docs/data-file.md describes what it writes. Only the standard library is used, so the build needs
nothing installed. Run it with -I, so nothing in the working folder is imported.
"""

import argparse
import csv
import datetime
import hashlib
import html
import io
import json
import pathlib
import re
import sys
import time
import urllib.parse
import urllib.request
# Parsed only through parse_xml, which refuses a DOCTYPE first, as defusedxml would. The build
# runs with the standard library alone.
import xml.etree.ElementTree as ET  # nosemgrep: python.lang.security.use-defused-xml.use-defused-xml
import zipfile

USER_AGENT = 'laravel-bank-data-build (+https://github.com/outafrica/laravel-bank)'
FORMAT = 2
SHRINK_LIMIT = 0.10


# Reading the sources ---------------------------------------------------------------------------

def fetch(url):
    """Downloads over https only: links come from publishers' pages, and urllib would also open
    file:// and ftp:// addresses."""
    if urllib.parse.urlsplit(url).scheme != 'https' or not url.startswith('https://'):
        raise ValueError(f'only https:// addresses are downloaded, not {url!r}')
    request = urllib.request.Request(url, headers={'User-Agent': USER_AGENT, 'Accept': '*/*'})
    # The scheme is checked above.
    with urllib.request.urlopen(request, timeout=120) as response:  # nosemgrep: python.lang.security.audit.dynamic-urllib-use-detected.dynamic-urllib-use-detected
        return response.read()


def parse_xml(data):
    """Parses XML from a publisher's file, refusing any DOCTYPE. Spreadsheets never have one, and a
    DOCTYPE is how entity expansion and external entities get in."""
    if b'\x00' in data or data.startswith((b'\xfe\xff', b'\xff\xfe')):
        raise ValueError('the file is not UTF-8, so its DOCTYPE cannot be checked')
    if re.search(rb'<!DOCTYPE|<!ENTITY', data, re.IGNORECASE):
        raise ValueError('the file has a DOCTYPE, which a spreadsheet never needs')
    return ET.fromstring(data)


def link_on_page(page_url, pattern):
    """The first link on a page that matches a pattern, as a full URL. Some publishers change their
    files' addresses every release."""
    page = fetch(page_url).decode('utf-8', 'replace')
    match = re.search(pattern, page)
    if not match:
        raise ValueError(f'no link matching {pattern} on {page_url}')
    return urllib.parse.urljoin(page_url, html.unescape(match.group(0).strip('"')))


SPREADSHEET = '{http://schemas.openxmlformats.org/spreadsheetml/2006/main}'


def xlsx_rows(data):
    """The first sheet of an .xlsx file, as a list of {column letter: text}."""
    book = zipfile.ZipFile(io.BytesIO(data))
    shared = []
    if 'xl/sharedStrings.xml' in book.namelist():
        for item in parse_xml(book.read('xl/sharedStrings.xml')).iter(SPREADSHEET + 'si'):
            shared.append(''.join(t.text or '' for t in item.iter(SPREADSHEET + 't')))
    rows = []
    for row in parse_xml(book.read('xl/worksheets/sheet1.xml')).iter(SPREADSHEET + 'row'):
        cells = {}
        for cell in row.iter(SPREADSHEET + 'c'):
            column = re.match(r'[A-Z]+', cell.get('r')).group()
            value, inline = cell.find(SPREADSHEET + 'v'), cell.find(SPREADSHEET + 'is')
            if cell.get('t') == 's' and value is not None:
                cells[column] = shared[int(value.text)]
            elif inline is not None:
                cells[column] = ''.join(t.text or '' for t in inline.iter(SPREADSHEET + 't'))
            else:
                cells[column] = value.text if value is not None and value.text else ''
        rows.append(cells)
    return rows


def clean(text):
    return re.sub(r'\s+', ' ', text or '').strip()


def bic(text):
    """A BIC as 8 or 11 capitals, or None. Some lists print it with spaces, such as GEBA BE BB."""
    text = re.sub(r'\s+', '', text or '').upper()
    return text if re.fullmatch(r'[A-Z0-9]{4}[A-Z]{2}[A-Z0-9]{2}([A-Z0-9]{3})?', text) else None


def dmy(text):
    """A date written 18.12.2026 or 18/12/2026, as 2026-12-18."""
    match = re.search(r'(\d{2})[./](\d{2})[./](\d{4})', text or '')
    return f'{match[3]}-{match[2]}-{match[1]}' if match else None


def bank(name, bic_=None, city=None):
    return {key: value for key, value in (('name', clean(name)), ('bic', bic_), ('city', clean(city) or None)) if value}


# Each source returns (date of its data or None, {bank code: bank}).

def bundesbank(data):
    # One row per bank code and branch. Merkmal 1 marks the row of the bank itself.
    rows = csv.DictReader(io.StringIO(data.decode('latin-1')), delimiter=';')
    return None, {r['Bankleitzahl']: bank(r['Bezeichnung'], bic(r['BIC']), r['Ort'])
                  for r in rows if r['Merkmal'] == '1'}


def oenb(data):
    # A few lines about the terms, a line with the date, then the table.
    text = data.decode('latin-1')
    date = dmy(re.search(r'Abfrage vom ([\d.]+)', text)[1])
    table = text[text.index('Kennzeichen;'):]
    banks = {}
    for r in csv.DictReader(io.StringIO(table), delimiter=';'):
        if r['Kennzeichen'] == 'Hauptanstalt' and r['Bankleitzahl']:
            banks[r['Bankleitzahl'].zfill(5)] = bank(r['Bankenname'], bic(r['SWIFT-Code']), r['Ort'])
    return date, banks


# Names the NBB gives codes that belong to no bank, in its four languages.
PLACEHOLDERS = {'', '-', 'NAV', 'VRIJ', 'LIBRE', 'ONBESCHIKBAAR', 'INDISPONIBLE', 'NICHT VERFÜGBAR', 'UNAVAILABLE'}


def nbb(data):
    # A version line, a header line, then one row per bank code. The name is in Dutch, French,
    # German or English, whichever the NBB has.
    rows = xlsx_rows(data)
    date = dmy(rows[0].get('A', ''))
    banks = {}
    for r in rows[2:]:
        code = r.get('A', '').strip()
        name = next((r[c] for c in 'CDEF' if clean(r.get(c))), '')
        if re.fullmatch(r'\d{3}', code) and clean(name).upper() not in PLACEHOLDERS:
            banks[code] = bank(name, bic(r.get('B')))
    return date, banks


def bde(data):
    # A date line, a header line, then one row per entity and type, closed ones too: a closed
    # entity has a FECHA BAJA.
    rows = xlsx_rows(data)
    date = dmy(rows[0].get('A', ''))
    banks = {}
    for r in rows[2:]:
        code = r.get('A', '').strip()
        if re.fullmatch(r'\d{4}', code) and not clean(r.get('S')) and code not in banks:
            banks[code] = bank(r.get('B'), city=r.get('K'))
    return date, banks


def banxico(data):
    # An HTML table of 5-digit institution codes. A CLABE starts with the last three digits.
    banks = {}
    for code, name in re.findall(r'<td>\s*(\d{5})\s*</td>\s*<td>([^<]+)</td>', data.decode('latin-1')):
        banks.setdefault(code[2:], bank(html.unescape(name)))
    return None, banks


# Where each list's bank code sits, as [offset, length] in the electronic form of each scheme the
# country uses: for Germany, characters 5 to 12 of the IBAN.
SOURCES = {
    'bundesbank': {
        'code_at': {'iban': [4, 8]},
        'country': 'DE', 'code': r'\d{8}', 'minimum': 2000, 'ext': 'csv', 'read': bundesbank,
        'page': 'https://www.bundesbank.de/de/aufgaben/unbarer-zahlungsverkehr/serviceangebot/bankleitzahlen/download-bankleitzahlen-602592',
        'link': r'"[^"]*blz-aktuell-csv-data\.csv"',
        'name': 'Deutsche Bundesbank, Bankleitzahlendatei',
        'licence': 'Deutsche Bundesbank terms of use, section 4.1',
        'notice': 'Quelle: Deutsche Bundesbank. The non-binding copy the Bundesbank publishes online; values unchanged, format changed.',
    },
    'oenb': {
        'code_at': {'iban': [4, 5]},
        'country': 'AT', 'code': r'\d{5}', 'minimum': 300, 'ext': 'csv', 'read': oenb,
        'url': 'https://www.oenb.at/docroot/downloads_observ/sepa-zv-vz_gesamt.csv',
        'name': 'Oesterreichische Nationalbank, SEPA-Zahlungsverkehrs-Verzeichnis',
        'licence': 'CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/)',
        'notice': 'Quelle: OeNB, under CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/). Changed: other columns and branches left out, format changed.',
    },
    'nbb': {
        'code_at': {'iban': [4, 3]},
        'country': 'BE', 'code': r'\d{3}', 'minimum': 50, 'ext': 'xlsx', 'read': nbb,
        'url': 'https://www.nbb.be/doc/be/be/protocol/full_list_current.xlsx',
        'name': 'National Bank of Belgium, bank identification codes',
        'licence': 'NBB copyright and use information',
        'notice': 'Source: National Bank of Belgium. Values unchanged, format changed. This information is also available free of charge on the NBB\'s website, www.nbb.be.',
    },
    'bde': {
        'code_at': {'iban': [4, 4]},
        'country': 'ES', 'code': r'\d{4}', 'minimum': 100, 'ext': 'xlsx', 'read': bde,
        'page': 'https://www.bde.es/wbe/es/punto-informacion/contenidos/registros/registros-entidades/informacion-otros-registros.html',
        'link': r'"[^"]*Registro_EntCredito\.xlsx"',
        'name': 'Banco de España, Registro de Entidades de Crédito',
        'licence': 'Banco de España aviso legal',
        'notice': 'Fuente: Banco de España. Values unchanged, format changed. This information is also available free of charge from www.bde.es.',
    },
    'banxico': {
        'code_at': {'mx_clabe': [0, 3]},
        'country': 'MX', 'code': r'\d{3}', 'minimum': 40, 'ext': 'html', 'read': banxico,
        'url': 'https://www.banxico.org.mx/cep-scl/listaInstituciones.do',
        'name': 'Banco de México, listado de instituciones financieras',
        'licence': 'Banco de México usage policy',
        'notice': 'Fuente: Banco de México, https://www.banxico.org.mx/cep-scl/listaInstituciones.do',
    },
}

GLEIF = {
    'page': 'https://www.gleif.org/en/lei-data/lei-mapping/download-bic-to-lei-relationship-files',
    'link': r'https://mapping\.gleif\.org/api/v2/bic-lei/[0-9a-f-]+/download',
    'api': 'https://api.gleif.org/api/v1/lei-records',
    'name': 'GLEIF BIC-to-LEI relationship file, and GLEIF LEI records',
    'licence': 'BIC/LEI Mapping Table License Agreement 1.0; LEI records under CC0 1.0',
    'minimum': 10000,
    # SWIFT's notice, word for word, as the licence requires on every copy.
    'notice': ('SWIFT © and database rights {month}. All rights reserved. This Mapping Table has been developed by SWIFT. '
               'Any use of the Mapping Table, in whole or in part, is subject to the BIC/LEI Mapping Table License Agreement '
               'as published with the Mapping Table available on GLEIF\'s website. The Mapping Table is updated monthly. '
               'For the latest BIC information and updates, always refer to www.swift.com/bic . '
               'Names and addresses: GLEIF LEI records, CC0 1.0.'),
}


def gleif_records(leis, source_dir):
    """Name and legal address for each LEI, from GLEIF's API in pages of 200."""
    if source_dir:
        return json.loads((source_dir / 'gleif-api.json').read_text())
    records, leis = {}, sorted(leis)
    for start in range(0, len(leis), 200):
        query = urllib.parse.urlencode({'filter[lei]': ','.join(leis[start:start + 200]), 'page[size]': 200})
        for item in json.loads(fetch(f'{GLEIF["api"]}?{query}'))['data']:
            entity = item['attributes']['entity']
            address = entity['legalAddress']
            records[item['id']] = {'name': entity['legalName']['name'], 'address': ', '.join(address['addressLines'][:1]),
                                   'city': address['city'], 'country': address['country'], 'status': entity['status']}
        time.sleep(1.1)  # GLEIF's API allows 60 requests a minute
    return records


def bics(source_dir):
    """Every BIC in the BIC-to-LEI file, with its bank's name and address from the LEI records."""
    if source_dir:
        raw = (source_dir / 'gleif.zip').read_bytes()
    else:
        raw = fetch(link_on_page(GLEIF['page'], GLEIF['link']))
    archive = zipfile.ZipFile(io.BytesIO(raw))
    name = next(n for n in archive.namelist() if n.endswith('.csv'))
    stamp = re.search(r'(\d{4})(\d{2})(\d{2})', name)
    date = f'{stamp[1]}-{stamp[2]}-{stamp[3]}'
    pairs = [(r['BIC'], r['LEI']) for r in csv.DictReader(io.StringIO(archive.read(name).decode('utf-8-sig')))]
    records = gleif_records({lei for _, lei in pairs}, source_dir)
    out = {}
    for code, lei in pairs:
        record = records.get(lei)
        if bic(code) and record and record['status'] == 'ACTIVE':
            out[bic(code)] = {key: clean(record[key]) for key in ('name', 'address', 'city', 'country') if clean(record[key])} | {'lei': lei}
    return raw, date, out


# Writing ---------------------------------------------------------------------------------------

def dump(value):
    """The same data always gives the same bytes."""
    return (json.dumps(value, ensure_ascii=False, sort_keys=True, indent=1) + '\n').encode()


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def check(name, spec, banks):
    """Why a source's data looks wrong, or None."""
    if len(banks) < spec['minimum']:
        return f'only {len(banks)} banks, at least {spec["minimum"]} expected'
    wrong = [code for code in banks if not re.fullmatch(spec['code'], code)]
    if wrong:
        return f'bank codes that are not {spec["code"]}: {wrong[:3]}'
    nameless = [code for code, entry in banks.items() if not entry.get('name')]
    if nameless:
        return f'banks without a name: {nameless[:3]}'
    return None


def bic_files(directory, source_date):
    """One file per country, by the country code inside each BIC, so an app reads only the country
    it checks."""
    by_country = {}
    for bic, entry in directory.items():
        by_country.setdefault(bic[4:6], {})[bic] = entry
    return {f'bics/{country}.json': dump({'source': 'gleif', 'date': source_date, 'country': country, 'bics': bics})
            for country, bics in by_country.items()}


def split_previous_bics(previous):
    """Last month's BIC files, whether last month's data had them per country (format 2) or in one
    bics.json (format 1)."""
    if previous and (previous / 'bics').is_dir():
        return {f'bics/{path.name}': path.read_bytes() for path in sorted((previous / 'bics').glob('*.json'))}
    if previous and (previous / 'bics.json').exists():
        old = json.loads((previous / 'bics.json').read_text())
        return bic_files(old['bics'], old['date'])
    return {}


def build(out, previous, date, source_dir):
    previous_manifest = json.loads((previous / 'manifest.json').read_text()) if previous else {'sources': []}
    previous_sources = {s['id']: s for s in previous_manifest['sources']}
    files, sources, report = {}, [], []

    def keep_previous(source_id, path, why):
        old = previous_sources.get(source_id)
        if not old or not (previous / path).exists():
            report.append(f'{source_id}: left out, {why}, and there is no previous data')
            return
        files[path] = (previous / path).read_bytes()
        sources.append(old | {'kept_previous': why})
        report.append(f'{source_id}: kept the data of {old["date"]}, {why}')

    def shrank(source_id, count):
        old = previous_sources.get(source_id)
        return old and count < old['records'] * (1 - SHRINK_LIMIT)

    for source_id, spec in SOURCES.items():
        path = f'banks/{spec["country"]}.json'
        try:
            if source_dir:
                url, raw = f'file:{source_id}.{spec["ext"]}', (source_dir / f'{source_id}.{spec["ext"]}').read_bytes()
            else:
                url = spec.get('url') or link_on_page(spec['page'], spec['link'])
                raw = fetch(url)
            source_date, banks = spec['read'](raw)
        except Exception as error:  # noqa: BLE001 - any failure keeps last month's data
            keep_previous(source_id, path, f'it failed: {type(error).__name__}: {error}')
            continue
        why = check(source_id, spec, banks) or (shrank(source_id, len(banks)) and
                                                 f'it shrank from {previous_sources[source_id]["records"]} to {len(banks)} banks')
        if why:
            keep_previous(source_id, path, why)
            continue
        source_date = source_date or date
        files[path] = dump({'country': spec['country'], 'source': source_id, 'date': source_date,
                            'code_at': spec['code_at'], 'banks': banks})
        sources.append({'id': source_id, 'country': spec['country'], 'name': spec['name'], 'url': url,
                        'licence': spec['licence'], 'notice': spec['notice'], 'date': source_date,
                        'records': len(banks), 'sha256': sha256(raw)})
        report.append(f'{source_id}: {len(banks)} banks of {source_date}')

    try:
        raw, source_date, directory = bics(source_dir)
        if len(directory) < GLEIF['minimum']:
            raise ValueError(f'only {len(directory)} BICs')
        if shrank('gleif', len(directory)):
            raise ValueError(f'it shrank from {previous_sources["gleif"]["records"]} to {len(directory)} BICs')
        files.update(bic_files(directory, source_date))
        month = datetime.date.fromisoformat(source_date).strftime('%B %Y')
        sources.append({'id': 'gleif', 'country': None, 'name': GLEIF['name'], 'url': GLEIF['page'],
                        'licence': GLEIF['licence'], 'notice': GLEIF['notice'].format(month=month),
                        'date': source_date, 'records': len(directory), 'sha256': sha256(raw)})
        report.append(f'gleif: {len(directory)} BICs of {source_date}')
    except Exception as error:  # noqa: BLE001
        why = f'it failed: {type(error).__name__}: {error}'
        old = previous_sources.get('gleif')
        kept = split_previous_bics(previous) if old else {}
        if not kept:
            report.append(f'gleif: left out, {why}, and there is no previous data')
        else:
            files.update(kept)
            sources.append(old | {'kept_previous': why})
            report.append(f'gleif: kept the data of {old["date"]}, {why}')

    if previous_manifest.get('date', '') >= date:
        raise SystemExit(f'the data must be newer than the previous data, of {previous_manifest["date"]}')
    for path, data in files.items():
        (out / path).parent.mkdir(parents=True, exist_ok=True)
        (out / path).write_bytes(data)
    manifest = {'format': FORMAT, 'date': date, 'sources': sorted(sources, key=lambda s: s['id']),
                'files': {path: sha256(data) for path, data in sorted(files.items())}}
    (out / 'manifest.json').write_bytes(dump(manifest))
    return report


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--out', type=pathlib.Path, required=True)
    parser.add_argument('--previous', type=pathlib.Path)
    parser.add_argument('--date', default=datetime.datetime.now(datetime.timezone.utc).date().isoformat())
    parser.add_argument('--from', dest='source_dir', type=pathlib.Path)
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    for line in build(args.out, args.previous, args.date, args.source_dir):
        print(line)


if __name__ == '__main__':
    sys.exit(main())
