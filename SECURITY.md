# Security

Please report security problems privately. Do not open a public issue.

On GitHub, open this repository's **Security** tab and choose **Report a vulnerability**. Include the versions you use and the steps to reproduce the problem.

## What happens next

1. **Within 7 days:** the maintainer confirms the report, and says whether it is a vulnerability.
2. **Within 30 days:** a fix is ready, or the maintainer explains why it takes longer and what to do meanwhile. The fix is prepared in a private GitHub security advisory, with you invited to check it.
3. **On release:** the fix ships in a new patch version for PHP, Rust and Go together. The advisory is published, with a CVE when the problem is serious, and the release notes name it.

You are credited by name in the advisory and the release notes, unless you ask not to be. Please keep the problem private until the fix is released.

## Supported versions

Nothing is released yet. Before 1.0, only the latest release will get fixes. [CHANGELOG.md](CHANGELOG.md) lists what each version changes.

## What to be careful of

- The package checks what users type. It never sends that input anywhere: refreshing the bank data only downloads the data file.
- The bank data is signed, and apps check the signature before using a new file. A way to make an app accept unsigned or older data is a security problem; please report it as above.
- An answer is only as fresh as its data. `valid` means the details are well formed and, where a list confirms it, that the bank exists. It never means that the account exists or belongs to the user.
