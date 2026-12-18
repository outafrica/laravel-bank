#!/usr/bin/env python3
"""Tests for the data build, on tiny made-up copies of each source. Needs OpenSSL for the signature
tests. Run from anywhere:

    python3 -I data-build/test_build.py
"""

import base64
import importlib.util
import io
import json
import pathlib
import subprocess
import tempfile
import unittest
import zipfile

HERE = pathlib.Path(__file__).resolve().parent


def load(name):
    spec = importlib.util.spec_from_file_location(name, HERE / f'{name}.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


build = load('build')
verify = load('verify')


def xlsx(rows):
    """A minimal .xlsx with one sheet, the cells written inline."""
    def cell(ref, text):
        return f'<c r="{ref}" t="inlineStr"><is><t>{text}</t></is></c>'
    sheet = ''.join(
        f'<row r="{n}">' + ''.join(cell(f'{chr(65 + i)}{n}', v) for i, v in enumerate(row)) + '</row>'
        for n, row in enumerate(rows, 1))
    out = io.BytesIO()
    with zipfile.ZipFile(out, 'w') as book:
        book.writestr('xl/worksheets/sheet1.xml', '<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">'
                      f'<sheetData>{sheet}</sheetData></worksheet>')
    return out.getvalue()


def write_sources(folder, extra_german_banks=0):
    folder.mkdir(parents=True, exist_ok=True)
    head = 'Bankleitzahl;Merkmal;Bezeichnung;PLZ;Ort;Kurzbezeichnung;PAN;BIC;Prüfzifferberechnungsmethode;Datensatznummer;Änderungskennzeichen;Bankleitzahllöschung;Nachfolge-Bankleitzahl\r\n'
    rows = ['"10000000";"1";"Bundesbank";"10591";"Berlin";"BBk Berlin";"20100";"MARKDEF1100";"09";"011380";"M";"0";"00000000"',
            '"10000000";"2";"Bundesbank Filiale";"10591";"Berlin";"BBk";"20100";"";"09";"011381";"M";"0";"00000000"',
            '"37040044";"1";"Commerzbank";"50447";"Köln";"Commerzbank Köln";"37040";"COBADEFFXXX";"13";"040001";"U";"0";"00000000"']
    rows += [f'"{50000000 + n}";"1";"Bank {n}";"10000";"Berlin";"B";"1";"";"00";"1";"U";"0";"00000000"' for n in range(extra_german_banks)]
    (folder / 'bundesbank.csv').write_bytes((head + '\r\n'.join(rows) + '\r\n').encode('latin-1'))
    (folder / 'oenb.csv').write_bytes((
        'Es wird darauf hingewiesen ...\r\n\r\nSEPA-Verzeichnis-Abfrage vom 17.12.2026\r\n'
        'Kennzeichen;Identnummer;Bankleitzahl;Institutsart;Sektor;Firmenbuchnummer;Bankenname;Straße;PLZ;Ort;Postadresse / Straße;Postadresse / PLZ;Postadresse / Ort;Postfach;Bundesland;Telefon;Fax;E-Mail;SWIFT-Code;Homepage;Gründungsdatum;LEI\r\n'
        'Hauptanstalt;30937;34000;KI;Raiffeisen;1;Raiffeisenlandesbank Oberösterreich;Europaplatz 1a;4020;Linz;;;;;OÖ;;;;RZOOAT2LXXX;;;\r\n'
        'Zweigstelle;30938;34000;KI;Raiffeisen;1;Filiale;Gasse 1;4020;Linz;;;;;OÖ;;;;;;;\r\n').encode('latin-1'))
    (folder / 'nbb.xlsx').write_bytes(xlsx([
        ['version 11/12/2026'],
        ['T_Identification_Number', 'Biccode', 'T_Institutions_Dutch', 'T_Institutions_French', 'T_Institutions_German', 'T_Institutions_English'],
        ['001', 'GEBA BE BB', 'BNP Paribas Fortis', '', '', ''],
        ['138', '', 'Onbeschikbaar', '', '', ''],
        ['175', '', '', 'Systèmes Technologiques', '', '']]))
    (folder / 'bde.xlsx').write_bytes(xlsx([
        ['FECHA: 17/12/2026'],
        ['CÓDIGO BE', 'NOMBRE', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J', 'POBLACIÓN', 'L', 'M', 'N', 'O', 'P', 'Q', 'R', 'FECHA BAJA'],
        ['0001', 'BANCO CERRADO, S.A.', '', '', '', '', '', '', '', '', 'IBIZA', '', '', '', '', '', '', '', '19/08/1988'],
        ['2100', 'CAIXABANK, S.A.', '', '', '', '', '', '', '', '', 'VALENCIA', '', '', '', '', '', '', '', ''],
        ['2100', 'CAIXABANK, S.A. (otra)', '', '', '', '', '', '', '', '', 'BARCELONA', '', '', '', '', '', '', '', '']]))
    (folder / 'banxico.html').write_bytes(b'<table><tr><td>40012</td><td>BBVA MEXICO</td></tr>\n<tr><td>40002</td><td>BANAMEX &amp; CO</td></tr></table>')
    out = io.BytesIO()
    with zipfile.ZipFile(out, 'w') as archive:
        archive.writestr('lei-bic-20261127T000000.csv', 'LEI,BIC\r\n01ERPZV3DOLNXY2MLB90,LBTCUS44XXX\r\n029200067A7K6CH0H586,CSCYNGLAXXX\r\n5493000000000000GONE,GONEXX22XXX\r\n')
    (folder / 'gleif.zip').write_bytes(out.getvalue())
    (folder / 'gleif-api.json').write_text(json.dumps({
        '01ERPZV3DOLNXY2MLB90': {'name': 'Libertyville Bank & Trust Company', 'address': '507 N Milwaukee Ave', 'city': 'Libertyville', 'country': 'US', 'status': 'ACTIVE'},
        '029200067A7K6CH0H586': {'name': 'CENTRAL SECURITIES CLEARING SYSTEM PLC', 'address': '2/4 CUSTOMS STREET', 'city': 'LAGOS', 'country': 'NG', 'status': 'ACTIVE'},
        '5493000000000000GONE': {'name': 'Gone Bank', 'address': '', 'city': 'X', 'country': 'XX', 'status': 'INACTIVE'}}))


class DataBuild(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.root = pathlib.Path(self.temp.name)
        self.minimums = {name: spec['minimum'] for name, spec in build.SOURCES.items()} | {'gleif': build.GLEIF['minimum']}
        for spec in build.SOURCES.values():
            spec['minimum'] = 1
        build.GLEIF['minimum'] = 1

    def tearDown(self):
        for name, minimum in self.minimums.items():
            (build.GLEIF if name == 'gleif' else build.SOURCES[name])['minimum'] = minimum
        self.temp.cleanup()

    def run_build(self, out, date='2026-12-18', previous=None, sources=None):
        sources = sources or self.root / 'sources'
        if not sources.exists():
            write_sources(sources)
        return build.build(self.root / out, previous and self.root / previous, date, sources)

    def json(self, path):
        return json.loads((self.root / path).read_text())

    def test_each_source_is_read_as_its_publisher_writes_it(self):
        (self.root / 'a').mkdir()
        self.run_build('a')
        self.assertEqual(self.json('a/banks/DE.json')['banks'], {
            '10000000': {'name': 'Bundesbank', 'bic': 'MARKDEF1100', 'city': 'Berlin'},
            '37040044': {'name': 'Commerzbank', 'bic': 'COBADEFFXXX', 'city': 'Köln'}})
        self.assertEqual(self.json('a/banks/AT.json')['banks'], {'34000': {'name': 'Raiffeisenlandesbank Oberösterreich', 'bic': 'RZOOAT2LXXX', 'city': 'Linz'}})
        self.assertEqual(self.json('a/banks/AT.json')['date'], '2026-12-17')
        self.assertEqual(self.json('a/banks/AT.json')['code_at'], {'iban': [4, 5]})
        self.assertEqual(self.json('a/banks/MX.json')['code_at'], {'mx_clabe': [0, 3]})
        # A code the NBB marks unavailable belongs to no bank; one without a BIC still does.
        self.assertEqual(self.json('a/banks/BE.json')['banks'], {'001': {'name': 'BNP Paribas Fortis', 'bic': 'GEBABEBB'},
                                                                  '175': {'name': 'Systèmes Technologiques'}})
        # Closed entities are left out, and the first row of an entity wins.
        self.assertEqual(self.json('a/banks/ES.json')['banks'], {'2100': {'name': 'CAIXABANK, S.A.', 'city': 'VALENCIA'}})
        # A CLABE has the last three digits of Banxico's code.
        self.assertEqual(self.json('a/banks/MX.json')['banks'], {'012': {'name': 'BBVA MEXICO'}, '002': {'name': 'BANAMEX & CO'}})
        # One file per country, by the BIC's own country code; an LEI that has lapsed is left out.
        self.assertEqual(sorted(p.name for p in (self.root / 'a/bics').iterdir()), ['NG.json', 'US.json'])
        self.assertEqual(list(self.json('a/bics/NG.json')['bics']), ['CSCYNGLAXXX'])
        self.assertEqual(self.json('a/bics/US.json')['date'], '2026-11-27')
        self.assertEqual(self.json('a/manifest.json')['format'], 2)

    def test_the_manifest_lists_every_file_and_source(self):
        (self.root / 'a').mkdir()
        self.run_build('a')
        manifest = self.json('a/manifest.json')
        self.assertEqual(manifest['date'], '2026-12-18')
        for path, digest in manifest['files'].items():
            self.assertEqual(build.sha256((self.root / 'a' / path).read_bytes()), digest)
        self.assertEqual([s['id'] for s in manifest['sources']], ['banxico', 'bde', 'bundesbank', 'gleif', 'nbb', 'oenb'])
        gleif = next(s for s in manifest['sources'] if s['id'] == 'gleif')
        self.assertIn('SWIFT © and database rights November 2026. All rights reserved.', gleif['notice'])

    def test_the_same_sources_give_the_same_bytes(self):
        for out in ('a', 'b'):
            (self.root / out).mkdir()
            self.run_build(out)
        for path in self.json('a/manifest.json')['files']:
            self.assertEqual((self.root / 'a' / path).read_bytes(), (self.root / 'b' / path).read_bytes())

    def test_a_source_that_shrinks_by_more_than_a_tenth_keeps_last_months_data(self):
        write_sources(self.root / 'big', extra_german_banks=30)
        (self.root / 'old').mkdir()
        self.run_build('old', date='2026-11-18', sources=self.root / 'big')
        (self.root / 'new').mkdir()
        report = self.run_build('new', previous='old')
        self.assertIn('bundesbank: kept the data of 2026-11-18, it shrank from 32 to 2 banks', report)
        self.assertEqual((self.root / 'new/banks/DE.json').read_bytes(), (self.root / 'old/banks/DE.json').read_bytes())
        source = next(s for s in self.json('new/manifest.json')['sources'] if s['id'] == 'bundesbank')
        self.assertEqual(source['date'], '2026-11-18')
        self.assertIn('kept_previous', source)

    def test_a_source_that_fails_keeps_last_months_data_or_is_left_out(self):
        (self.root / 'old').mkdir()
        self.run_build('old', date='2026-11-18')
        (self.root / 'sources/nbb.xlsx').write_bytes(b'not a spreadsheet')
        (self.root / 'new').mkdir()
        report = self.run_build('new', previous='old')
        self.assertTrue(any(line.startswith('nbb: kept the data of 2026-12-11, it failed') for line in report), report)
        (self.root / 'first').mkdir()
        report = self.run_build('first')
        self.assertTrue(any(line.startswith('nbb: left out') for line in report), report)
        self.assertNotIn('banks/BE.json', self.json('first/manifest.json')['files'])

    def test_bics_that_fail_keep_last_months_split_by_country_even_from_format_1(self):
        (self.root / 'old').mkdir()
        self.run_build('old', date='2026-11-18')
        (self.root / 'sources/gleif.zip').write_bytes(b'not a zip')
        (self.root / 'new').mkdir()
        report = self.run_build('new', previous='old')
        self.assertTrue(any(line.startswith('gleif: kept the data of 2026-11-27') for line in report), report)
        self.assertEqual(self.json('new/bics/NG.json'), self.json('old/bics/NG.json'))
        # Last month's data of format 1 had every BIC in one bics.json.
        (self.root / 'v1').mkdir()
        (self.root / 'v1/manifest.json').write_text(json.dumps({'date': '2026-11-18', 'format': 1, 'files': {},
                                                               'sources': [self.json('old/manifest.json')['sources'][3]]}))
        (self.root / 'v1/bics.json').write_text(json.dumps({'source': 'gleif', 'date': '2026-11-27',
                                                           'bics': {'CSCYNGLAXXX': {'name': 'A bank'}}}))
        (self.root / 'from1').mkdir()
        self.run_build('from1', previous='v1')
        self.assertEqual(self.json('from1/bics/NG.json')['bics'], {'CSCYNGLAXXX': {'name': 'A bank'}})
        self.assertIn('bics/NG.json', self.json('from1/manifest.json')['files'])

    def test_the_data_must_be_newer_than_last_months(self):
        (self.root / 'old').mkdir()
        self.run_build('old', date='2026-12-18')
        (self.root / 'new').mkdir()
        with self.assertRaises(SystemExit):
            self.run_build('new', date='2026-12-18', previous='old')


class UntrustedInput(unittest.TestCase):
    def test_a_spreadsheet_with_a_doctype_is_refused(self):
        bomb = ('<?xml version="1.0"?><!DOCTYPE lol [<!ENTITY a "aaaaaaaaaa">'
                '<!ENTITY b "&a;&a;&a;&a;&a;&a;&a;&a;&a;&a;">]>'
                '<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>'
                '<row r="1"><c r="A1" t="inlineStr"><is><t>&b;</t></is></c></row></sheetData></worksheet>')
        out = io.BytesIO()
        with zipfile.ZipFile(out, 'w') as book:
            book.writestr('xl/worksheets/sheet1.xml', bomb)
        with self.assertRaisesRegex(ValueError, 'DOCTYPE'):
            build.xlsx_rows(out.getvalue())
        utf16 = io.BytesIO()
        with zipfile.ZipFile(utf16, 'w') as book:
            book.writestr('xl/worksheets/sheet1.xml', bomb.replace('1.0"?>', '1.0" encoding="UTF-16"?>').encode('utf-16'))
        with self.assertRaisesRegex(ValueError, 'DOCTYPE'):
            build.xlsx_rows(utf16.getvalue())

    def test_a_spreadsheet_without_one_is_read(self):
        self.assertEqual(build.xlsx_rows(xlsx([['a', 'b']])), [{'A': 'a', 'B': 'b'}])

    def test_only_https_is_downloaded(self):
        for url in ('file:///etc/passwd', 'http://example.com/a.csv', 'ftp://example.com/a', 'HTTPS:/x'):
            with self.subTest(url=url), self.assertRaisesRegex(ValueError, 'https'):
                build.fetch(url)


class Signatures(unittest.TestCase):
    def test_a_signature_verifies_only_with_its_key_and_its_file(self):
        with tempfile.TemporaryDirectory() as folder:
            folder = pathlib.Path(folder)
            keys = []
            for name in ('a', 'b'):
                subprocess.run(['openssl', 'genpkey', '-algorithm', 'ed25519', '-out', folder / f'{name}.pem'], check=True)
                der = subprocess.run(['openssl', 'pkey', '-in', folder / f'{name}.pem', '-pubout', '-outform', 'DER'],
                                     check=True, capture_output=True).stdout
                keys.append(verify.public_key(base64.b64encode(der[-32:]).decode()))
            (folder / 'manifest.json').write_text('{"date": "2026-12-18"}\n')
            subprocess.run(['openssl', 'pkeyutl', '-sign', '-inkey', folder / 'a.pem', '-rawin', '-in', folder / 'manifest.json',
                            '-out', folder / 'manifest.json.sig'], check=True)
            self.assertTrue(verify.verify(keys[0], folder / 'manifest.json', folder / 'manifest.json.sig'))
            self.assertFalse(verify.verify(keys[1], folder / 'manifest.json', folder / 'manifest.json.sig'))
            (folder / 'manifest.json').write_text('{"date": "2026-12-19"}\n')
            self.assertFalse(verify.verify(keys[0], folder / 'manifest.json', folder / 'manifest.json.sig'))

    def test_the_pinned_keys_are_32_bytes_once_set(self):
        for name, key in json.loads(verify.KEYS.read_text()).items():
            if key is not None:
                self.assertEqual(len(base64.b64decode(key)), 32, name)


if __name__ == '__main__':
    unittest.main()
