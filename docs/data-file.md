# The monthly data file

Each month, [`data.yml`](../.github/workflows/data.yml) builds the bank data from the sources approved in [data-sources.md](data-sources.md). It waits for approval at the `release` environment, then signs the data and publishes it as a GitHub release tagged `data-YYYY.MM.DD`. Packagist and the Go proxy ignore these tags, because they aren't versions. They are never marked as the latest release.

## What a release holds

| File | What it is |
|---|---|
| `bank-data.tar.gz` | The data: `manifest.json`, `banks/<country>.json` and `bics/<country>.json`. The same data always gives the same archive. |
| `manifest.json` | The same manifest, alone, so it can be checked before the archive is opened. |
| `manifest.json.sig` | An Ed25519 signature of `manifest.json` by the monthly key. Apps check this one. |
| `manifest.sigstore.json` | A Sigstore bundle for `manifest.json` and the archive, made by GitHub Actions, for anyone who wants to audit how the data was built. |
| `key-change.json`, `key-change.json.sig` | Only after a key change: see below. |

### `manifest.json`

```json
{
 "date": "2026-12-18",
 "files": {"banks/DE.json": "<sha256>", "bics/DE.json": "<sha256>"},
 "format": 2,
 "sources": [
  {
   "id": "bundesbank", "country": "DE", "name": "Deutsche Bundesbank, Bankleitzahlendatei",
   "url": "https://…", "licence": "…", "notice": "Quelle: Deutsche Bundesbank. …",
   "date": "2026-12-18", "records": 3506, "sha256": "<sha256 of the file as downloaded>"
  }
 ]
}
```

- `format` is 2. Format 1 (December 2026 only) had every BIC in one `bics.json`; apps read only format 2.
- `date` is when the data was built. Apps refuse data older than what they already hold, so an old signed file can't be sent again in place of a new one.
- `files` lists the SHA-256 of every other file in the archive. With the signature on the manifest, this covers them all.
- Each source has its own `date`: the date its publisher gives the data, or the day it was fetched.
- `notice` is what the source's terms ask every copy to carry. Apps that show or pass on the data should keep it.
- A source that failed, failed its checks or shrank by more than 10% keeps last month's data. Its entry then has `kept_previous`, which gives the reason.

### `banks/<country>.json`

```json
{"banks": {"37040044": {"bic": "COBADEFFXXX", "city": "Köln", "name": "Commerzbank"}}, "code_at": {"iban": [4, 8]}, "country": "DE", "date": "2026-12-18", "source": "bundesbank"}
```

`code_at` says where the bank code sits in each scheme's electronic form, as `[offset, length]`: in a German IBAN, characters 5 to 12. So a country added to the data needs no new version of the packages.

The keys are the bank codes as they appear in the country's IBANs or national numbers:

| Country | Code |
|---|---|
| DE | 8 digits |
| AT | 5 digits |
| BE | 3 digits |
| ES | 4 digits |
| MX | 3 digits: the first three of a CLABE |

`bic` and `city` appear only when the source has them. Values are as the publisher gives them; only the format is ours.

### `bics/<country>.json`

```json
{"bics": {"COBADEFFXXX": {"address": "…", "city": "…", "country": "DE", "lei": "…", "name": "…"}}, "country": "DE", "date": "2026-11-27", "source": "gleif"}
```

Every BIC in GLEIF's BIC-to-LEI file whose LEI is active, with its bank's legal name and address from GLEIF's LEI records, in one file per country: the country code inside the BIC (its 5th and 6th characters). The keys are 11-character BICs.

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

## In the packages

PHP, Go and Rust load and update the data the same way, and give the same answers from it. The cases in `e2e/cases/lookups.json` and the signed test releases in `e2e/data/` hold all three to that.

### Where the data comes from

- **Shipped:** each code release carries the newest approved data. PHP has it unpacked in `data/bank/`; Go and Rust embed `bank-data.tar.gz` and `manifest.json.sig` from `go/bankdata/` and `rust/bankdata/`. In the repository these are empty, so a check made from the repository uses no data.
- **Refreshed:** a directory the app gives (`bank.path` in PHP, `storage/app/bank` by default; `UseDataDir` in Go; `data::use_dir` in Rust), which the update fills.
- The newer of the two by the manifest's `date` is used. A refreshed directory that is missing, unreadable or doesn't verify is passed over for the shipped data.
- A manifest is used only if its signature is good and its `format` is 2. A file is used only if it is listed in the manifest's `files` and its SHA-256 matches. Each file is read the first time a check needs it.

### Updating

The update (`php artisan bank:update`, `bank.Update` in Go, `data::update` in Rust with the `update` feature) does this, and on any failure leaves the data it holds as it was:

1. List the repository's releases (`GET https://api.github.com/repos/outafrica/laravel-bank/releases?per_page=30`) and take the newest by tag of those tagged `data-YYYY.MM.DD` that are not drafts or prereleases.
2. Stop, with nothing changed, if that date is not newer than the data in use.
3. Download `manifest.json` and `manifest.json.sig` from `https://github.com/outafrica/laravel-bank/releases/download/<tag>/`, and `key-change.json` and its `.sig` too if the release has them.
4. Check the signature with the monthly key in use. If that fails and there is a key change: check its signature with the pinned offline key, check that it `retires` the monthly key in use, and check the manifest with its `new` key, which is trusted from then on.
5. Check that the manifest's `format` is 2 and its `date` is the tag's date.
6. Download `bank-data.tar.gz` (at most 64 MiB, and 512 MiB unpacked). Its names start with `./`, which is dropped, and folders have entries of their own, which are skipped. Take its regular files; refuse the archive if it has any other kind of entry, or a name that is absolute or has `..`. `manifest.json` must be the same bytes as the one checked, every other file must be in `files` with a matching SHA-256, and every file in `files` must be there.
7. Write the files to a new folder in the directory, then rename it to `data-YYYY.MM.DD`, then point the file `current` at it, by writing a temporary file and renaming it over `current`. Remove older `data-*` folders except the one before.

### In answers

- **Bank lists** (`banks/<country>.json`): once the bank code at `code_at` has been typed for a scheme the file covers, the code is looked up.
  - Found: `bank` gets the list's `name`, `bic` and `city`, and `source` gets the source's `name` from the manifest and the file's `date`.
  - A finished, valid number gets `confidence: bank` when found. When not found, it gets `confidence: format`, the warning `bank_not_listed` and the `source`, but is still valid: the bank may be newer than the list.
  - Nothing is looked up once `can_complete` is false.
- **BICs** (`bics/<country>.json`, by the BIC's 5th and 6th characters): a valid BIC is looked up by its 11-character form (`XXX` added to an 8-character BIC). Found: `confidence: bank`, and `bank` gets `name`, `bic`, `address` and `city`, with the `source`. Not found: `confidence: format` and no warning, since GLEIF's file lists only BICs with an LEI.
- **Stale:** `stale` is true when the `source` date is more than 45 days before today (UTC).
