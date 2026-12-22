# Assurance case

This page argues why Laravel Bank meets its security requirements. It covers what the package must guarantee, what it trusts, how the design meets each requirement, and which common weaknesses it counters, with the evidence for each claim.

## Claim

Whatever an app passes in, and whatever an attacker places on the network or in a downloaded file, the package answers correctly or refuses, in each of the three languages alike. It never runs code, writes outside its data folder, uses unbounded memory, or crashes the app because of that input, and it never uses bank data that the maintainer didn't sign.

## Security requirements

1. **Untrusted input can't harm the app.** Bank details typed by visitors never run code, read files, use unbounded time or memory, or crash the app with an unexpected error.
2. **Only signed data is used.** The bank data an app uses was signed with the maintainer's key, is complete, and is never older than the data the app already held.
3. **Downloads can't harm the app.** A damaged, oversized or hostile download, whether the data file or Vocalink's files, is refused without writing outside the data folder or leaving the app with half-written data.
4. **Answers never claim more than was checked.** `valid` means well formed; how far a bank was confirmed is in `confidence`, and what couldn't be checked is a warning.
5. **The same answer everywhere.** PHP, Rust and Go agree, so details one app accepts aren't refused by another.
6. **The package can be trusted as shipped.** Releases are signed, and the dependencies are checked.

## Trust boundaries

| Trusted | Not trusted |
| --- | --- |
| The app's code and its config | Everything a visitor types: IBANs, BICs, national numbers, scheme names |
| The package's code and its shipped files (`data/`) | Every download: GitHub's release list, the data archive, Vocalink's page and files |
| The two public keys pinned in `data/keys.json` | The network between the app and GitHub or Vocalink |
| The app's own Vocalink copy (`BANK_VOCALINK_PATH`), which the app chose | The contents of the data folder, beyond what was verified when it was written |

## How the design meets each requirement

**1. Untrusted input can't harm the app**

- The package never runs, includes or opens anything named by its input. A country or bank code is looked up in data already in memory or in a file whose name is built from two checked capital letters, so `../` or a null byte can't reach a file.
- Input that isn't UTF-8 is refused with `bad_characters`. Spaces are removed and letters capitalised once; every check then works on that text with anchored patterns that end at `\z`, or with plain character checks.
- No pattern has nested repetition. Go's `regexp` runs in linear time, and the Rust library uses no regular expressions.
- Fuzz tests in all three languages feed every check random and damaged input, built from the shared cases, and check that each answer keeps its promises: a valid answer is complete and has a confidence, an answer that can't complete gives a reason, and the formatted and electronic forms check the same.

**2. Only signed data is used**

- The data's manifest is signed with Ed25519. Apps check the signature against the monthly key pinned in the package, and every file against its SHA-256 in the manifest, before using anything. PHP compares hashes with `hash_equals`.
- A new monthly key is accepted only with a key change signed by the offline key, which never touches GitHub, and only if it retires the key the app holds. [docs/data-file.md](data-file.md) has the details.
- A manifest dated on or before the data in use is refused, so an attacker can't roll an app back to old data.
- The signing key is a secret of the `release` environment, which needs the maintainer's approval, so only an approved run of the data workflow can sign.

**3. Downloads can't harm the app**

- Downloads start from fixed HTTPS addresses: GitHub's release list and downloads, and `https://www.vocalink.com/`. A Vocalink link found on its page must be on that site and hold only visible ASCII, or the update fails. Redirects are followed, so the data's safety rests on its signature, and Vocalink's on its TLS connection and its strict parsing.
- Every download has a size limit: 64 MiB for the archive, 4 MiB for each Vocalink file. An archive may unpack to at most 512 MiB, counting the bytes actually read, so a sparse or highly compressed archive can't exhaust memory.
- The archive is read by the package's own strict tar reader in PHP and Rust, and by Go's with PAX and long-name entries refused. Only plain files and folders are accepted; absolute names, `..`, null bytes, the same name twice and malformed number fields are refused.
- Every path in the manifest must be a safe relative path.
- New data is written to a fresh folder and renamed into place, then the `current` pointer is replaced by a rename. Vocalink's copy is written to a temporary file and renamed. A failure at any point leaves the data as it was.
- Vocalink's files aren't signed, so they are parsed strictly: a line with the wrong number of fields, an unknown method or exception, or a weight out of range refuses the whole file. A table with fewer than 90% of the lines of the copy it replaces is refused too. The worst a hostile copy can do is make UK accounts pass or fail wrongly.
- Fuzz tests feed damaged archives, manifests (signed by a test key, so they pass the signature), Vocalink files and Vocalink pages to each language's reader.

**4. Answers never claim more than was checked**

- `confidence` is `format` unless the bank was found in a list. A valid number whose bank isn't listed gets `bank_not_listed`, and a UK account the rules can't check gets `account_not_checked`, rather than an error.
- `stale` turns true once the data is more than 45 days old, and an old Vocalink copy never makes an answer invalid.
- The documentation says plainly that `valid` never means the account exists.

**5. The same answer everywhere**

- The three libraries share one set of data files, and CI fails if the copies drift.
- Every language passes the same shared cases in [`e2e/`](../e2e/README.md), written by Python generators that work out each answer independently: IBANs, BICs, every scheme, the requirements per country, the data updates and Vocalink's modulus checking.

**6. The package can be trusted as shipped**

- Releases come only from the release workflow, after every test has passed and each fuzz target has run for an hour, through the `release` environment that needs the maintainer's approval.
- Each release is signed with Sigstore, and its tags with gitsign, as [SECURITY.md](../SECURITY.md) says how to check. crates.io publishing uses trusted publishing, with no stored token.
- Dependencies are few: Laravel's own packages and laravel-country-utils in PHP; laravel-country-utils in Go; and in Rust, `ed25519-dalek`, `flate2`, `laravel-country-utils`, `serde`, `serde_json`, `sha2` and, behind the `update` feature, `ureq`. CI checks them with `composer audit`, `govulncheck` and `cargo audit` on every change and every week.
- CI scans the code with CodeQL for Go, Rust and the workflows, and Semgrep for PHP, on every change and every week. OpenSSF Scorecard checks how the repository is kept.
- Every workflow action is pinned to a commit, and workflows get read-only permissions unless a job needs more.
- No Vocalink file is ever shipped: CI checks the repository, and the data workflow checks each archive, with `e2e/no_vocalink.py`.

## Common weaknesses countered

| Weakness | How it is countered |
| --- | --- |
| [CWE-20](https://cwe.mitre.org/data/definitions/20.html) Improper input validation | Every check refuses what its layout doesn't allow; downloads are parsed strictly |
| [CWE-22](https://cwe.mitre.org/data/definitions/22.html) Path traversal | Input never names a file; archive and manifest paths must be safe relative paths |
| [CWE-345](https://cwe.mitre.org/data/definitions/345.html) Insufficient verification of data authenticity | Ed25519 signature and SHA-256 of every file, checked before use |
| [CWE-400](https://cwe.mitre.org/data/definitions/400.html) Uncontrolled resource consumption | Download and unpacking limits; linear-time checks |
| [CWE-409](https://cwe.mitre.org/data/definitions/409.html) Highly compressed data | Unpacked bytes are counted; sparse and PAX entries refused |
| [CWE-494](https://cwe.mitre.org/data/definitions/494.html) Download of code without integrity check | Only data is downloaded, never code, and it is signed |
| [CWE-1333](https://cwe.mitre.org/data/definitions/1333.html) Inefficient regular expressions | No nested repetition; Go's `regexp` is linear and Rust uses none |
| [CWE-1357](https://cwe.mitre.org/data/definitions/1357.html) Reliance on insufficiently trustworthy component | Few dependencies, audited on every change and every week |

## Evidence

- The tests in [`tests/`](../tests), [`go/`](../go) and [`rust/`](../rust), including the fuzz tests, and the shared cases in [`e2e/`](../e2e/README.md)
- The CI workflows in [`.github/workflows`](../.github/workflows), and their results on each commit
- PHPStan at its strictest level, `go vet` and Clippy with warnings as errors
