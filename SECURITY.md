# Security

Please report security problems privately. Do not open a public issue.

On GitHub, open this repository's **Security** tab and choose **Report a vulnerability**. Include the versions you use and the steps to reproduce the problem.

## What happens next

1. **Within 7 days:** the maintainer confirms the report, and says whether it is a vulnerability.
2. **Within 30 days:** a fix is ready, or the maintainer explains why it takes longer and what to do meanwhile. The fix is prepared in a private GitHub security advisory, with you invited to check it.
3. **On release:** the fix ships in a new patch version for PHP, Rust and Go together. The advisory is published, with a CVE when the problem is serious, and the release notes name it.

You are credited by name in the advisory and the release notes, unless you ask not to be. Please keep the problem private until the fix is released.

## Supported versions

| Version | Security fixes |
| --- | --- |
| Latest 0.1.x | Yes |
| Older versions | No. Update to the latest |

Before 1.0, only the latest release gets fixes. [CHANGELOG.md](CHANGELOG.md) lists what each version changes. How the package is built to be secure is in the [assurance case](docs/assurance-case.md).

## What to be careful of

- **Valid is not verified.** `valid` means the details are well formed and, where a list confirms it, that the bank exists. It never means the account exists or belongs to the person who typed it.
- **Nothing you check leaves the app.** The package never sends what users type anywhere. Updating only downloads our signed data file from GitHub and Vocalink's two files from Vocalink's site.
- **The bank data is signed.** Apps check its Ed25519 signature against keys pinned in the package before using it, and refuse data older than what they hold. A way to make an app accept unsigned, damaged or older data is a security problem: report it as above.
- **Vocalink's files aren't signed.** Vocalink publishes them over HTTPS without a signature, so an app trusts its TLS connection to Vocalink, or keeps its own copy. The worst a bad copy can do is call UK accounts valid or invalid wrongly; it can't run code or reach files.
- **Answers are only as fresh as their data.** `stale` turns true when the data in use is more than 45 days old. Schedule `bank:update` daily.

## Verifying a release

Each release is signed with [Sigstore](https://www.sigstore.dev/) by the release workflow, with no key stored anywhere. The signature says which commit and workflow run made the file. Check it with the [GitHub CLI](https://cli.github.com/):

- **Rust:** download the crate that crates.io serves, and check it:

  ```bash
  curl -sSfLO https://static.crates.io/crates/laravel-bank/laravel-bank-0.1.0.crate
  gh attestation verify laravel-bank-0.1.0.crate --repo outafrica/laravel-bank
  ```

- **PHP and Go:** Composer and Go install from the release's tag. Each GitHub release has the same files as `laravel-bank-<version>.tar.gz`. Check it, and compare it with what you installed:

  ```bash
  gh release download v0.1.0 --repo outafrica/laravel-bank --pattern '*.tar.gz'
  gh attestation verify laravel-bank-0.1.0.tar.gz --repo outafrica/laravel-bank
  ```

- **Tags:** the `v<version>` and `go/v<version>` tags are signed by the release workflow with [gitsign](https://github.com/sigstore/gitsign). GitHub doesn't list them as verified, since it doesn't know Sigstore's certificates. Check one with gitsign itself, in a clone of the repository:

  ```bash
  git fetch --tags
  gitsign verify-tag --certificate-identity https://github.com/outafrica/laravel-bank/.github/workflows/release.yml@refs/heads/main \
    --certificate-oidc-issuer https://token.actions.githubusercontent.com v<version>
  ```

- **Go** also checks every module it downloads against the public [checksum database](https://sum.golang.org/), so a changed tag is refused.

A valid signature comes from the workflow `.github/workflows/release.yml` on `main` in this repository.

## Verifying a data release

Apps check each `data-YYYY.MM.DD` release themselves before using it. To check one by hand, download it and check the Ed25519 signature against the pinned monthly key, then each file's SHA-256 against the manifest, as [docs/data-file.md](docs/data-file.md#checking-it) says. In a clone of the repository:

```bash
gh release download data-2026.12.18 --repo outafrica/laravel-bank
python3 -I data-build/verify.py --key monthly --file manifest.json --signature manifest.json.sig
```

Each data release's archive and manifest are also signed with Sigstore by the data workflow (`manifest.sigstore.json`), so you can see which run built them:

```bash
gh attestation verify manifest.json --repo outafrica/laravel-bank --signer-workflow outafrica/laravel-bank/.github/workflows/data.yml
```

The data comes only from the workflow `.github/workflows/data.yml` on `main`, after the maintainer approves the `release` environment.
