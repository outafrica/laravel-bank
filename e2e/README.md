# Cases all three languages share

The PHP, Go and Rust tests each read these files, so the three give the same answers. The answers are described in [docs/answers.md](../docs/answers.md).

- `codes.json`: the answer's fields, and every confidence, reason and warning code. Each language's tests check that it knows exactly these.
- `cases/<scheme>.json`: inputs and what the check must answer, one file per scheme, such as `cases/iban.json`.
- `iban.py` writes `cases/iban.json`. It works the answers out in Python from `data/iban.json`, apart from the PHP, Go and Rust code. Run `python3 -I e2e/iban.py` after changing either, and look at what changed.
- `schemes.py` writes `cases/<scheme>.json` for each scheme in `data/schemes.json`, with numbers that banks publish.
- `bic.py` writes `cases/bic.json` the same way, from ISO 9362 and laravel-country-utils' country list, which `composer install` brings.
- `requirements.py` writes `cases/requirements.json` and `cases/collections.json`: the fields a payment to each country needs, and the fields to collect from an account there.
- `modulus.py` writes a made-up copy of Vocalink's UK modulus rules in `data/modulus/` (every sort code starts with 99), and the cases that use it: `cases/modulus.json` (UK accounts and GB IBANs checked with it) and `cases/vocalink_updates.json` (what fetching Vocalink's files does). See [UK account numbers](../docs/uk-modulus.md). `no_vocalink.py` checks that no real Vocalink file is in the repository or a data release.
- `data.py` writes signed test data releases in `data/releases/`, with test keys in `data/keys/`, and the cases that use them: `cases/updates.json` (which release an update takes or refuses) and `cases/lookups.json` (what checks answer from a release's data). It needs OpenSSL.

## A case

```json
{
    "input": "GB82 WEST 1234 5698 7654 32",
    "expect": { "valid": true, "country": "GB", "electronic": "GB82WEST12345698765432" },
    "note": "SWIFT's example IBAN for the United Kingdom"
}
```

- `input`: what the user typed, as text.
- `expect`: the fields of the answer that must match, written as in [docs/answers.md](../docs/answers.md). Fields left out aren't checked, so a case names only what it is about.
- `note`: optional. Where the case comes from or why it is there.

Every expected value must come from outside this package, such as a registry's published example or a worked example in a scheme's specification, so none of the three languages checks itself.
