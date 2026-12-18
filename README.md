# Laravel Bank

Check IBANs, SWIFT/BIC codes and national routing numbers for Laravel apps in PHP, Rust and Go, with the same answers in all three.

This is a community package. It is not made or endorsed by Laravel.

Not released yet. The design is being built in phases.

## What it will do

- **IBANs:** check the country's layout, the check digits and any national check digits, and name the bank where an open list has it.
- **SWIFT/BIC codes:** check the format and country, and name the bank where an open list has it.
- **National routing numbers:** US routing numbers, UK sort codes, Australian BSBs, Indian IFSCs and more, each with its own checks.
- **As the user types:** every check also answers for unfinished input, so a form can show the country, the bank and any mistake early.
- **Fresh data:** the bank lists are rebuilt monthly into a signed file that apps refresh themselves.

It never checks whether an account exists, and never touches payments.

Every check gives the same answer in all three languages, described in [docs/answers.md](docs/answers.md).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Security problems go to [SECURITY.md](SECURITY.md), not to issues.
