#!/usr/bin/env python3
"""Fails if this repository, or a data release given on the command line, holds Vocalink's modulus
checking files, which the package never passes on (docs/data-sources.md). The only files with their
names are the made-up tables in e2e/data/modulus, whose sort codes all start with 99, which no real
rule uses.

    python3 -I e2e/no_vocalink.py [bank-data.tar.gz ...]
"""

import pathlib
import subprocess
import sys
import tarfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
NAMES = ('valacdos', 'scsubtab')
MADE_UP = {'e2e/data/modulus/valacdos.txt', 'e2e/data/modulus/scsubtab.txt'}

wrong = []
files = subprocess.run(['git', '-C', str(ROOT), 'ls-files'], capture_output=True, text=True, check=True).stdout.split('\n')
for name in files:
    if any(n in name.lower() for n in NAMES) and name not in MADE_UP:
        wrong.append(f'{name}: has the name of a Vocalink file')
for name in MADE_UP:
    for line in (ROOT / name).read_text().split('\n'):
        if line.strip() and not all(code.startswith('99') for code in line.split()[:2]):
            wrong.append(f'{name}: a sort code outside the made-up 99 range: {line.strip()[:13]}')
for archive in sys.argv[1:]:
    with tarfile.open(archive) as tar:
        wrong += [f'{archive}: {m.name}' for m in tar.getmembers() if any(n in m.name.lower() for n in NAMES)]

if wrong:
    sys.exit('Vocalink\'s files must never be passed on:\n' + '\n'.join(wrong))
print('No Vocalink files.')
