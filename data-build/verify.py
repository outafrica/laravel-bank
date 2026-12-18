#!/usr/bin/env python3
"""Checks an Ed25519 signature the way apps will, with OpenSSL, so the data workflow can refuse to
publish a file that doesn't verify against the key pinned in data-build/keys.json.

    python3 -I data-build/verify.py --key monthly --file manifest.json --signature manifest.json.sig

--key is a name in keys.json, or a public key itself: its 32 raw bytes in base64.
"""

import argparse
import base64
import json
import pathlib
import subprocess
import sys
import tempfile

KEYS = pathlib.Path(__file__).resolve().parent / 'keys.json'
# An Ed25519 public key in the form OpenSSL reads (SubjectPublicKeyInfo), before its 32 bytes.
SPKI_PREFIX = bytes.fromhex('302a300506032b6570032100')


def public_key(name_or_key):
    keys = json.loads(KEYS.read_text())
    key = keys.get(name_or_key, name_or_key) if name_or_key in keys else name_or_key
    if not key:
        raise SystemExit(f'no {name_or_key} key in {KEYS.name} yet')
    raw = base64.b64decode(key, validate=True)
    if len(raw) != 32:
        raise SystemExit('an Ed25519 public key has 32 bytes')
    return raw


def verify(raw_key, file, signature):
    with tempfile.TemporaryDirectory() as folder:
        pem = pathlib.Path(folder) / 'key.pem'
        der = SPKI_PREFIX + raw_key
        pem.write_text('-----BEGIN PUBLIC KEY-----\n' + base64.b64encode(der).decode() + '\n-----END PUBLIC KEY-----\n')
        result = subprocess.run(['openssl', 'pkeyutl', '-verify', '-pubin', '-inkey', str(pem), '-rawin',
                                 '-in', str(file), '-sigfile', str(signature)], capture_output=True)
        return result.returncode == 0


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--key', required=True)
    parser.add_argument('--file', required=True)
    parser.add_argument('--signature', required=True)
    args = parser.parse_args()
    if not verify(public_key(args.key), args.file, args.signature):
        print(f'{args.signature} is not a good signature of {args.file} by the {args.key} key', file=sys.stderr)
        return 1
    print(f'{args.file}: good signature by the {args.key} key')
    return 0


if __name__ == '__main__':
    sys.exit(main())
