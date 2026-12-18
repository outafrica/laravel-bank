# Releasing

PHP, Rust and Go always get the same version number. Code releases (`v<version>`) and data releases (`data-YYYY.MM.DD`) are separate: the data changes monthly without a new version of the code.

## Set up once

1. **GitHub:** in Settings → Environments, create the environment `release`, with a required reviewer and only the `main` branch allowed. It also holds the `BANK_DATA_SIGNING_KEY` secret, as [docs/data-file.md](docs/data-file.md#setting-them-up) says.
2. **Packagist:** submit the repository's address at [packagist.org/packages/submit](https://packagist.org/packages/submit). Let Packagist's GitHub app update it.
3. **crates.io:** the first version must be published by hand, from the release commit (below). Sign in with `cargo login` first.
4. **crates.io again:** in the crate's Settings → Trusted Publishing, add this repository, the workflow `release.yml` and the environment `release`. Then revoke the token from step 3.

Go needs no account.

## Each code release

1. Set the version in `rust/Cargo.toml`, and run `cargo check` there to update `Cargo.lock`.
2. Rename "Unreleased" in `CHANGELOG.md` to the version, such as `## 0.1.0`.
3. Merge to `main`.
4. In the Actions tab, run **Release** with that version. Approve it twice when asked: once for crates.io, then once for the tags.
5. Merge nothing into `main` until the release has finished. If `main` changes a workflow file meanwhile, GitHub refuses the tags. Then push `v<version>` and `go/v<version>` to the released commit yourself, and re-run the failed job.

The workflow first runs every test, with each fuzz target for an hour. Meanwhile it downloads the newest data release, checks its signature against the pinned monthly key and its Sigstore signature from the Data workflow, and runs tests in PHP, Go and Rust that the shipped data is used. Each version so ships with fresh bank data.

The repository's data folders stay empty: the workflow adds the data in a commit of its own on top of `main`, and the tags name that commit. Its author, dates and message are fixed, so anyone can make the same commit again and check it. The run's summary names it.

The workflow then publishes that commit to crates.io, creates the tags that Packagist and Go read and signs them with gitsign, signs the crate and a source archive with Sigstore, and waits until Packagist lists the version.

### The first release

crates.io must have the crate before the workflow may publish it, so the first run stops at **Publish to crates.io**. Publish it by hand from the same release commit, with `jq` and the GitHub CLI installed, in a clone of the repository:

```bash
git checkout --detach <the commit the run released from>
gh release download data-YYYY.MM.DD --dir ../shipped-data   # the data release the run's summary names
python3 -I data-build/verify.py --key monthly --file ../shipped-data/manifest.json --signature ../shipped-data/manifest.json.sig
.github/ship-data.sh ../shipped-data
VERSION=0.1.0 .github/release-commit.sh   # must print the release commit the run's summary names
cd rust && cargo publish
```

Then re-run the failed jobs. The workflow sees the version on crates.io and goes on.

A published version can't be changed or reused. If something is wrong, release a new one.

## Each month's data

The **Data** workflow runs on the 3rd of each month, and can be run by hand from the Actions tab.

1. It checks last month's data release, downloads every approved list from its publisher, and builds the data. No Vocalink file may be in it.
2. It prints a line for each list in the run's summary, then waits for the `release` environment.
3. Read the summary. A list that failed to download, has fewer banks than its floor, or shrank by more than a tenth since last month keeps last month's copy, and the summary says why. If that keeps happening, or anything looks wrong, reject the run and find out why. Otherwise approve it.
4. It signs the manifest with the monthly key, signs it again with Sigstore, and publishes the release `data-YYYY.MM.DD`. Apps fetch it with `bank:update` within a day.

So one publisher's outage doesn't stop the release, and a bad download never replaces good data. Changing the monthly key, if it leaks or as a precaution, is in [docs/data-file.md](docs/data-file.md#changing-the-monthly-key).
