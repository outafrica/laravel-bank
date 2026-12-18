# The monthly data file

Each month, [`data.yml`](../.github/workflows/data.yml) builds the bank data from the sources approved in [data-sources.md](data-sources.md). It waits for approval at the `release` environment, then signs the data and publishes it as a GitHub release tagged `data-YYYY.MM.DD`. Packagist and the Go proxy ignore these tags, because they aren't versions. They are never marked as the latest release.

## What a release holds

| File | What it is |
|---|---|
| `bank-data.tar.gz` | The data: `manifest.json`, `bics.json` and `banks/<country>.json`. The same data always gives the same archive. |
| `manifest.json` | The same manifest, alone, so it can be checked before the archive is opened. |
| `manifest.json.sig` | An Ed25519 signature of `manifest.json` by the monthly key. Apps check this one. |
| `manifest.sigstore.json` | A Sigstore bundle for `manifest.json` and the archive, made by GitHub Actions, for anyone who wants to audit how the data was built. |
| `key-change.json`, `key-change.json.sig` | Only after a key change: see below. |

### `manifest.json`

```json
{
 "date": "2026-12-18",
 "files": {"banks/DE.json": "<sha256>", "bics.json": "<sha256>"},
 "format": 1,
 "sources": [
  {
   "id": "bundesbank", "country": "DE", "name": "Deutsche Bundesbank, Bankleitzahlendatei",
   "url": "https://…", "licence": "…", "notice": "Quelle: Deutsche Bundesbank. …",
   "date": "2026-12-18", "records": 3506, "sha256": "<sha256 of the file as downloaded>"
  }
 ]
}
```

- `date` is when the data was built. Apps refuse data older than what they already hold, so an old signed file can't be sent again in place of a new one.
- `files` lists the SHA-256 of every other file in the archive. With the signature on the manifest, this covers them all.
- Each source has its own `date`: the date its publisher gives the data, or the day it was fetched.
- `notice` is what the source's terms ask every copy to carry. Apps that show or pass on the data should keep it.
- A source that failed, failed its checks or shrank by more than 10% keeps last month's data. Its entry then has `kept_previous`, which gives the reason.

### `banks/<country>.json`

```json
{"banks": {"37040044": {"bic": "COBADEFFXXX", "city": "Köln", "name": "Commerzbank"}}, "country": "DE", "date": "2026-12-18", "source": "bundesbank"}
```

The keys are the bank codes as they appear in the country's IBANs or national numbers:

| Country | Code |
|---|---|
| DE | 8 digits |
| AT | 5 digits |
| BE | 3 digits |
| ES | 4 digits |
| MX | 3 digits: the first three of a CLABE |

`bic` and `city` appear only when the source has them. Values are as the publisher gives them; only the format is ours.

### `bics.json`

```json
{"bics": {"COBADEFFXXX": {"address": "…", "city": "…", "country": "DE", "lei": "…", "name": "…"}}, "date": "2026-11-27", "source": "gleif"}
```

This file holds every BIC in GLEIF's BIC-to-LEI file whose LEI is active, with its bank's legal name and address from GLEIF's LEI records.

## Checking it

1. Check `manifest.json.sig` against the monthly public key pinned in the package (`data-build/keys.json`).
2. Check that the manifest's `date` is newer than the data already held.
3. Check every file against its SHA-256 in `files`.

The keys are 32-byte Ed25519 public keys in base64. PHP's sodium, Go's `crypto/ed25519` and Rust's `ed25519-dalek` read them as they are. With OpenSSL: `python3 -I data-build/verify.py --key monthly --file manifest.json --signature manifest.json.sig`.

## The keys

There are two keys, both created and held by the maintainer:

- **The monthly key** signs every release. Its private half is the `BANK_DATA_SIGNING_KEY` secret of the `release` environment, so only an approved run can use it.
- **The offline key** never goes near GitHub. It signs only a key change.

Both public halves are pinned in `data-build/keys.json`, and the packages copy them from there.

### Setting them up

Run this on your own machine, in a folder outside any repository:

```sh
openssl genpkey -algorithm ed25519 -out monthly.pem
openssl genpkey -algorithm ed25519 -out offline.pem
openssl pkey -in monthly.pem -pubout -outform DER | tail -c 32 | base64   # monthly public key
openssl pkey -in offline.pem -pubout -outform DER | tail -c 32 | base64   # offline public key
```

1. Put the two public keys in `data-build/keys.json`.
2. Add the whole of `monthly.pem` as the `BANK_DATA_SIGNING_KEY` secret of the `release` environment. Give that environment a required reviewer.
3. Keep `offline.pem` offline, for example on a USB stick in a safe, with a second copy somewhere else. Delete `monthly.pem` from your machine once it is stored as the secret, or keep it offline too.

### Changing the monthly key

Change it if it leaks, or as a precaution. Make a new monthly key, then write `data-build/key-change.json`:

```json
{"date": "2027-03-01", "format": 1, "new": "<new monthly public key>", "retires": "<old monthly public key>"}
```

Sign it with the offline key and commit both files:

```sh
openssl pkeyutl -sign -inkey offline.pem -rawin -in data-build/key-change.json -out data-build/key-change.json.sig
```

Then put the new key in `keys.json` and in the `BANK_DATA_SIGNING_KEY` secret. Every later release carries the key change. When an app finds that a release doesn't verify with the key it trusts, it checks the key change against the offline key it has pinned. If the change is good and newer than any it has seen, it trusts the new key from then on.
