#!/usr/bin/env python3
"""Writes the test data releases in e2e/data/ and the cases that use them:

- e2e/data/releases/<tag>/: data releases as GitHub serves them, signed with test keys;
- e2e/data/releases.json: each release as GitHub's API lists it;
- e2e/cases/updates.json: which release an update must take, or refuse;
- e2e/cases/lookups.json: what checks must answer with a release's data in use.

The answers are worked out here, apart from the PHP, Go and Rust code, as docs/data-file.md says.
It needs OpenSSL. Run it from anywhere:

    python3 -I e2e/data.py

The test keys' private halves stay out of the repository: they live in e2e/data/keys/, which git
ignores. Without them, as in CI, this checks that the releases are what it would write and that
their signatures verify with the public halves in e2e/data/keys.json, and writes nothing but the
cases. To change the releases without the private keys, delete e2e/data/keys.json and
e2e/data/releases/ and run it: it makes new keys.
"""

import base64
import datetime
import gzip
import hashlib
import io
import json
import pathlib
import subprocess
import sys
import tarfile
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
DATA = ROOT / 'e2e/data'
KEYS = DATA / 'keys'
STALE_DAYS = 45


def dump(value):
    return (json.dumps(value, ensure_ascii=False, sort_keys=True, indent=1) + '\n').encode()


def sha256(data):
    return hashlib.sha256(data).hexdigest()


# Without the private keys, check the releases instead of writing them.
CHECKING = not (KEYS / 'monthly.pem').exists() and (DATA / 'keys.json').exists()
PUBLIC = {}


def key(name):
    path = KEYS / f'{name}.pem'
    if CHECKING:
        return PUBLIC[name]
    if not path.exists():
        KEYS.mkdir(parents=True, exist_ok=True)
        subprocess.run(['openssl', 'genpkey', '-algorithm', 'ed25519', '-out', str(path)], check=True)
    der = subprocess.run(['openssl', 'pkey', '-in', str(path), '-pubout', '-outform', 'DER'], check=True,
                         capture_output=True).stdout
    PUBLIC[name] = base64.b64encode(der[-32:]).decode()
    return PUBLIC[name]


def put(path, data, signer=None):
    """Writes a file, or when checking, fails unless the file there is the same. A signature is
    checked instead with the signer's public key."""
    if not CHECKING:
        path.write_bytes(sign(signer, data) if signer else data)
        return
    if signer:
        with tempfile.TemporaryDirectory() as folder:
            message = pathlib.Path(folder) / 'message'
            message.write_bytes(data)
            result = subprocess.run([sys.executable, '-I', str(ROOT / 'data-build/verify.py'), '--key', PUBLIC[signer],
                                     '--file', str(message), '--signature', str(path)], capture_output=True)
        if result.returncode != 0:
            raise SystemExit(f'{path} is not a good signature by the test {signer} key')
    elif not path.exists() or path.read_bytes() != data:
        raise SystemExit(f'{path} is not what e2e/data.py writes')


def sign(name, data):
    # OpenSSL signs Ed25519 only from a file it can read twice, not from a pipe.
    with tempfile.TemporaryDirectory() as folder:
        message = pathlib.Path(folder) / 'message'
        message.write_bytes(data)
        out = subprocess.run(['openssl', 'pkeyutl', '-sign', '-inkey', str(KEYS / f'{name}.pem'), '-rawin', '-in', str(message)],
                             check=True, capture_output=True).stdout
    assert len(out) == 64
    return out


def tar(files):
    """The same files always give the same archive. Like data.yml's tar, the names start with ./
    and each folder has an entry of its own."""
    out = io.BytesIO()
    folders = {'.'} | {'./' + path.rsplit('/', 1)[0] for path in files if '/' in path}
    entries = [(name, None) for name in folders] + [('./' + path, data) for path, data in files.items()]
    with tarfile.open(fileobj=out, mode='w', format=tarfile.USTAR_FORMAT) as archive:
        for name, data in sorted(entries):
            info = tarfile.TarInfo(name)
            info.mtime = 0
            if data is None:
                info.type, info.mode = tarfile.DIRTYPE, 0o755
                archive.addfile(info)
            else:
                info.size, info.mode = len(data), 0o644
                archive.addfile(info, io.BytesIO(data))
    return out.getvalue()


def write_gzip(path, raw):
    """Keeps the archive already there if it holds the same bytes, since gzip's output can differ
    between zlib versions."""
    if path.exists() and gzip.decompress(path.read_bytes()) == raw:
        return
    path.write_bytes(gzip.compress(raw, mtime=0))


SOURCES = {
    'bundesbank': {'country': 'DE', 'name': 'Deutsche Bundesbank, Bankleitzahlendatei'},
    'banxico': {'country': 'MX', 'name': 'Banco de México, listado de instituciones financieras'},
    'gleif': {'country': None, 'name': 'GLEIF, BIC-to-LEI relationship files'},
}

COMMERZBANK = {'bic': 'COBADEFFXXX', 'city': 'Köln', 'name': 'Commerzbank'}
POSTBANK = {'bic': 'PBNKDEFFXXX', 'city': 'Berlin', 'name': 'Postbank Ndl der Deutsche Bank'}
ING = {'bic': 'INGDDEFFXXX', 'city': 'Frankfurt am Main', 'name': 'ING-DiBa'}


def contents(date, german, dates):
    """The files of one release: the German and Mexican bank lists and the German BICs."""
    files = {
        'banks/DE.json': dump({'banks': german, 'code_at': {'iban': [4, 8]}, 'country': 'DE', 'date': dates['bundesbank'], 'source': 'bundesbank'}),
        'banks/MX.json': dump({'banks': {'002': {'name': 'BANAMEX'}, '012': {'name': 'BBVA MEXICO'}}, 'code_at': {'mx_clabe': [0, 3]},
                               'country': 'MX', 'date': dates['banxico'], 'source': 'banxico'}),
        'bics/DE.json': dump({'bics': {'COBADEFFXXX': {'address': 'Kaiserstraße 16', 'city': 'Frankfurt am Main', 'country': 'DE',
                                                       'lei': '851WYGNLUQLFZBSYGB56', 'name': 'COMMERZBANK Aktiengesellschaft'}},
                              'country': 'DE', 'date': dates['gleif'], 'source': 'gleif'}),
    }
    sources = [{'id': source_id, 'country': spec['country'], 'name': spec['name'], 'url': f'https://example.org/{source_id}',
                'licence': 'test', 'notice': 'test data', 'date': dates[source_id], 'records': 1, 'sha256': '0' * 64}
               for source_id, spec in sorted(SOURCES.items())]
    return files, {'date': date, 'files': {p: sha256(d) for p, d in sorted(files.items())}, 'format': 2, 'sources': sources}


A_DATES = {'bundesbank': '2026-12-18', 'banxico': '2026-12-18', 'gleif': '2026-11-27'}
B_DATES = {'bundesbank': '2027-01-02', 'banxico': '2027-01-02', 'gleif': '2026-12-27'}
C_DATES = {'bundesbank': '2027-02-02', 'banxico': '2027-02-02', 'gleif': '2027-01-27'}
A_BANKS = {'37040044': COMMERZBANK, '10010010': POSTBANK}
B_BANKS = A_BANKS | {'50010517': ING}


def release(tag, files, manifest, signer='monthly', key_change=None, tar_files=None):
    folder = DATA / 'releases' / tag
    folder.mkdir(parents=True, exist_ok=True)
    manifest_bytes = dump(manifest)
    put(folder / 'manifest.json', manifest_bytes)
    put(folder / 'manifest.json.sig', manifest_bytes, signer)
    archive = tar_files if tar_files is not None else files | {'manifest.json': manifest_bytes}
    if CHECKING:
        if gzip.decompress((folder / 'bank-data.tar.gz').read_bytes()) != tar(archive):
            raise SystemExit(f'{folder}/bank-data.tar.gz is not what e2e/data.py writes')
    else:
        write_gzip(folder / 'bank-data.tar.gz', tar(archive))
    assets = ['bank-data.tar.gz', 'manifest.json', 'manifest.json.sig']
    if key_change:
        change = dump(key_change)
        put(folder / 'key-change.json', change)
        put(folder / 'key-change.json.sig', change, 'offline')
        assets += ['key-change.json', 'key-change.json.sig']
    return {'tag_name': tag, 'draft': False, 'prerelease': False, 'assets': [{'name': name} for name in sorted(assets)]}


def main():
    if CHECKING:
        PUBLIC.update(json.loads((DATA / 'keys.json').read_text()))
    keys = {'monthly': key('monthly'), 'offline': key('offline'), 'next': key('next')}
    put(DATA / 'keys.json', dump(keys))

    releases = {}
    a_files, a = contents('2026-12-20', A_BANKS, A_DATES)
    releases['data-2026.12.20'] = release('data-2026.12.20', a_files, a)
    b_files, b = contents('2027-01-03', B_BANKS, B_DATES)
    releases['data-2027.01.03'] = release('data-2027.01.03', b_files, b)
    # A key change: the offline key retires the monthly key for the next one.
    c_files, c = contents('2027-02-03', B_BANKS, C_DATES)
    releases['data-2027.02.03'] = release('data-2027.02.03', c_files, c, signer='next', key_change={
        'date': '2027-02-01', 'format': 1, 'new': keys['next'], 'retires': keys['monthly']})

    # Releases an update must refuse.
    bad_files, bad = contents('2027-01-10', B_BANKS, B_DATES)
    tampered = bad_files | {'banks/DE.json': bad_files['banks/DE.json'].replace(b'Commerzbank', b'Commerzbonk')}
    releases['data-2027.01.10'] = release('data-2027.01.10', bad_files, bad, tar_files=tampered | {'manifest.json': dump(bad)})
    bad_files, bad = contents('2027-01-11', B_BANKS, B_DATES)
    releases['data-2027.01.11'] = release('data-2027.01.11', bad_files, bad, signer='next')
    bad_files, bad = contents('2027-01-13', B_BANKS, B_DATES)
    releases['data-2027.01.12'] = release('data-2027.01.12', bad_files, bad)
    bad_files, bad = contents('2027-01-14', B_BANKS, B_DATES)
    releases['data-2027.01.14'] = release('data-2027.01.14', bad_files, bad,
                                          tar_files=bad_files | {'manifest.json': dump(bad), 'banks/XX.json': b'{}\n'})
    bad_files, bad = contents('2027-01-15', B_BANKS, B_DATES)
    releases['data-2027.01.15'] = release('data-2027.01.15', bad_files, bad | {'format': 1})
    bad_files, bad = contents('2027-01-16', B_BANKS, B_DATES)
    releases['data-2027.01.16'] = release('data-2027.01.16', bad_files, bad,
                                          tar_files={p: d for p, d in bad_files.items() if p != 'bics/DE.json'} | {'manifest.json': dump(bad)})
    bad_files, bad = contents('2027-01-17', B_BANKS, B_DATES)
    releases['data-2027.01.17'] = release('data-2027.01.17', bad_files, bad, tar_files=bad_files | {'manifest.json': dump(bad | {'date': '2027-01-18'})})
    old_files, old = contents('2026-12-01', A_BANKS, A_DATES)
    releases['data-2026.12.01'] = release('data-2026.12.01', old_files, old)
    put(DATA / 'releases.json', dump(releases))

    (ROOT / 'e2e/cases/updates.json').write_bytes(dump(updates()))
    (ROOT / 'e2e/cases/lookups.json').write_bytes(dump(lookups({'data-2026.12.20': a_files, 'data-2027.01.03': b_files,
                                                                'data-2027.02.03': c_files}, {'data-2026.12.20': a, 'data-2027.01.03': b, 'data-2027.02.03': c})))


def updates():
    """`held`: the releases updated to first, in turn, from an empty directory. `offered`: the
    releases the listing then has. `expect`: whether the update takes one, and the data's date after."""
    def case(note, held, offered, updated, date, error=False):
        return {'note': note, 'held': held, 'offered': offered, 'expect': {'updated': updated, 'date': date, 'error': error}}
    return [
        case('the first update takes the newest release', [], ['data-2026.12.01', 'data-2026.12.20'], True, '2026-12-20'),
        case('a newer release replaces the data', ['data-2026.12.20'], ['data-2026.12.20', 'data-2027.01.03'], True, '2027-01-03'),
        case('nothing newer: nothing changes', ['data-2027.01.03'], ['data-2026.12.20', 'data-2027.01.03'], False, '2027-01-03'),
        case('an older release is not taken', ['data-2026.12.20'], ['data-2026.12.01'], False, '2026-12-20'),
        case('a file that does not match its SHA-256', ['data-2026.12.20'], ['data-2027.01.10'], False, '2026-12-20', True),
        case('a manifest signed by a key not trusted', ['data-2026.12.20'], ['data-2027.01.11'], False, '2026-12-20', True),
        case('a manifest whose date is not the tag', ['data-2026.12.20'], ['data-2027.01.12'], False, '2026-12-20', True),
        case('an archive with a file the manifest does not list', ['data-2026.12.20'], ['data-2027.01.14'], False, '2026-12-20', True),
        case('a manifest of format 1', ['data-2026.12.20'], ['data-2027.01.15'], False, '2026-12-20', True),
        case('an archive missing a file the manifest lists', ['data-2026.12.20'], ['data-2027.01.16'], False, '2026-12-20', True),
        case('an archive whose manifest is not the one signed', ['data-2026.12.20'], ['data-2027.01.17'], False, '2026-12-20', True),
        case('a key change signed by the offline key', ['data-2027.01.03'], ['data-2027.02.03'], True, '2027-02-03'),
        case('after a key change, the data held still loads', ['data-2027.01.03', 'data-2027.02.03'], ['data-2027.02.03'], False, '2027-02-03'),
        case('no data release at all', [], [], False, None, True),
    ]


def iban(country, bban):
    digits = ''.join(str(int(c, 36)) for c in bban + country + '00')
    return f'{country}{98 - int(digits) % 97:02d}{bban}'


def clabe(first17):
    check = (10 - sum(int(d) * w % 10 for d, w in zip(first17, [3, 7, 1] * 6)) % 10) % 10
    return first17 + str(check)


def lookups(files, manifests):
    def source(tag, path):
        data = json.loads(files[tag][path])
        name = next(s['name'] for s in manifests[tag]['sources'] if s['id'] == data['source'])
        return {'name': name, 'date': data['date']}

    def stale(date, today):
        return datetime.date.fromisoformat(today) - datetime.date.fromisoformat(date) > datetime.timedelta(days=STALE_DAYS)

    def bank(entry, address=None):
        return {'name': entry['name'], 'bic': entry.get('bic'), 'branch': None, 'address': address, 'city': entry.get('city')}

    commerzbank = iban('DE', '370400440532013000')
    ing = iban('DE', '500105170648489890')
    banamex = clabe('00218000011835971')
    cases = []

    def add(note, tag, today, scheme, text, **expect):
        cases.append({'note': note, 'data': tag, 'today': today, 'scheme': scheme, 'input': text, 'expect': expect})

    a, de, mx, bic = 'data-2026.12.20', 'banks/DE.json', 'banks/MX.json', 'bics/DE.json'
    add('a listed bank', a, '2026-12-20', 'iban', commerzbank, valid=True, confidence='bank',
        bank=bank(COMMERZBANK), source=source(a, de), stale=False, warnings=[])
    add('the bank shows once its code is typed', a, '2026-12-20', 'iban', commerzbank[:4] + ' ' + commerzbank[4:8] + ' ' + commerzbank[8:12],
        valid=False, complete=False, confidence=None, bank=bank(COMMERZBANK), source=source(a, de), stale=False, warnings=[])
    add('not yet the whole bank code', a, '2026-12-20', 'iban', commerzbank[:11],
        valid=False, confidence=None, bank=None, source=None, warnings=[])
    add('a bank not in the list is still valid', a, '2026-12-20', 'iban', ing, valid=True, confidence='format',
        bank=None, source=source(a, de), stale=False, warnings=['bank_not_listed'])
    add('the next month lists it', 'data-2027.01.03', '2027-01-03', 'iban', ing, valid=True, confidence='bank',
        bank=bank(ING), source=source('data-2027.01.03', de), stale=False, warnings=[])
    add('a list older than 45 days is stale', a, '2027-02-10', 'iban', commerzbank, valid=True, confidence='bank',
        bank=bank(COMMERZBANK), source=source(a, de), stale=stale('2026-12-18', '2027-02-10'), warnings=[])
    add('45 days old is not yet stale', a, '2027-02-01', 'iban', commerzbank, valid=True, confidence='bank',
        source=source(a, de), stale=stale('2026-12-18', '2027-02-01'))
    add('wrong check digits: nothing looked up', a, '2026-12-20', 'iban', commerzbank[:2] + '00' + commerzbank[4:],
        valid=False, confidence=None, bank=None, source=None, warnings=[])
    add('a country without a list', a, '2026-12-20', 'iban', 'GB82WEST12345698765432', valid=True, confidence='format',
        bank=None, source=None, stale=False, warnings=[])
    add('data after a key change', 'data-2027.02.03', '2027-02-03', 'iban', commerzbank, valid=True, confidence='bank',
        bank=bank(COMMERZBANK), source=source('data-2027.02.03', de), stale=False)
    add('a listed CLABE bank', a, '2026-12-20', 'mx_clabe', banamex, valid=True, confidence='bank',
        bank=bank({'name': 'BANAMEX'}), source=source(a, mx), stale=False, warnings=[])
    add('a CLABE bank not in the list', a, '2026-12-20', 'mx_clabe', '032180000118359719', valid=True, confidence='format',
        bank=None, source=source(a, mx), warnings=['bank_not_listed'])
    add('a scheme without a list', a, '2026-12-20', 'us_aba', '011000015', valid=True, confidence='format', bank=None, source=None)
    gleif = json.loads(files[a][bic])['bics']['COBADEFFXXX']
    add('a listed BIC', a, '2026-12-20', 'bic', 'COBADEFFXXX', valid=True, confidence='bank',
        bank={'name': gleif['name'], 'bic': 'COBADEFFXXX', 'branch': None, 'address': gleif['address'], 'city': gleif['city']},
        source=source(a, bic), stale=False, warnings=[])
    add('an 8-character BIC is looked up with XXX', a, '2026-12-20', 'bic', 'COBADEFF', valid=True, confidence='bank',
        bank={'name': gleif['name'], 'bic': 'COBADEFFXXX', 'branch': None, 'address': gleif['address'], 'city': gleif['city']},
        source=source(a, bic))
    add('a BIC GLEIF does not list: no warning', a, '2026-12-20', 'bic', 'DEUTDEFF', valid=True, confidence='format',
        bank=None, source=None, warnings=[])
    add('a BIC from a country without a file', a, '2026-12-20', 'bic', 'BARCGB22', valid=True, confidence='format', bank=None, source=None)
    add('a BIC being typed is not looked up', a, '2026-12-20', 'bic', 'COBADE', valid=False, confidence=None, bank=None, source=None)
    return cases


if __name__ == '__main__':
    main()
