# Releasing

PHP, Rust and Go always get the same version number. Code releases (`v<version>`) and data releases (`data-YYYY.MM.DD`) are separate: the data changes monthly without a new version of the code.

## Set up once

1. **GitHub:** in Settings → Environments, create the environment `release`, with a required reviewer and only the `main` branch allowed. It also holds the `BANK_DATA_SIGNING_KEY` secret, as [docs/data-file.md](docs/data-file.md#setting-them-up) says.
2. **Packagist:** submit the repository's address at [packagist.org/packages/submit](https://packagist.org/packages/submit). Let Packagist's GitHub app update it.
3. **crates.io:** the first version must be published by hand. Sign in with `cargo login`, then run `cargo publish` in the `rust` folder.
4. **crates.io again:** in the crate's Settings → Trusted Publishing, add this repository, the workflow `release.yml` and the environment `release`. Then revoke the token from step 3.

Go needs no account.

## Each code release

1. Set the version in `rust/Cargo.toml`, and run `cargo check` there to update `Cargo.lock`.
2. Rename "Unreleased" in `CHANGELOG.md` to the version, such as `## 0.1.0`.
3. Merge to `main`.
4. In the Actions tab, run **Release** with that version. Approve it twice when asked: once for crates.io, then once for the tags.
5. Merge nothing into `main` until the release has finished. If `main` changes a workflow file meanwhile, GitHub refuses the tags. Then push `v<version>` and `go/v<version>` to the released commit yourself, and re-run the failed job.

The workflow first runs every test, with each fuzz target for an hour. It then copies the newest data release into the package, so each version ships with fresh bank data. It publishes to crates.io, creates the tags that Packagist and Go read and signs them with gitsign, signs the crate and a source archive with Sigstore, and waits until Packagist lists the version. For the first release, publish to crates.io by hand from the same commit; the workflow skips that step.

A published version can't be changed or reused. If something is wrong, release a new one.

## Each month's data

The **Data** workflow runs on the 3rd of each month, and can be run by hand from the Actions tab.

1. It checks last month's data release, downloads every approved list from its publisher, and builds the data. No Vocalink file may be in it.
2. It prints a line for each list in the run's summary, then waits for the `release` environment.
3. Read the summary. A list that failed to download, has fewer banks than its floor, or shrank by more than a tenth since last month keeps last month's copy, and the summary says why. If that keeps happening, or anything looks wrong, reject the run and find out why. Otherwise approve it.
4. It signs the manifest with the monthly key, signs it again with Sigstore, and publishes the release `data-YYYY.MM.DD`. Apps fetch it with `bank:update` within a day.

So one publisher's outage doesn't stop the release, and a bad download never replaces good data. Changing the monthly key, if it leaks or as a precaution, is in [docs/data-file.md](docs/data-file.md#changing-the-monthly-key).
