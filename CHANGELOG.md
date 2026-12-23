# Changelog

## Unreleased

- `Requirements::collection()` in PHP, `bank.CollectionRequirements()` in Go and `laravel_bank::requirements::collection()` in Rust: the fields to ask a payer for so money can be collected from their account, such as by direct debit, in the IBAN countries and the twelve countries and territories with national details. Every answer asks for the account holder's name.
- A `Requirement` can list `values`, the only values its field takes, as the account type does in the US, India and South Africa. In Rust, `Requirement` gains the `values` field.

## 0.2.0

- Takes its country codes from laravel-country-utils 0.5.1 in PHP, Go and Rust, as laravel-momo does, instead of keeping a copy. The codes are the same 245, so every answer stays the same.

## 0.1.1

The first release. Version 0.1.0 reached only crates.io, as its release run couldn't finish, and is yanked there.

- The data build downloads over https only and refuses XML with a DOCTYPE
- CodeQL and Semgrep scan the code, and OpenSSF Scorecard checks the repository

## 0.1.0

- The answer every check gives, the same in PHP, Rust and Go
- Checks IBANs for the 89 countries that use them: the country, the length, the kind of character in each place, and the check digits, finished or still being typed
- Checks the national check digits inside IBANs from 23 countries, such as France's RIB key and Italy's CIN
- Checks BICs (SWIFT codes): the length, the country and the kind of character in each place, finished or still being typed, and warns about test BICs and passive participants
- Checks national bank numbers for ten schemes: US routing numbers, UK sort codes and accounts, Australian BSBs, Canadian routing numbers, Indian IFSCs, Kenyan bank and branch codes, Mexican CLABEs, Argentine CBUs and South African branch codes, with the check digits where a scheme has them
- A monthly data build, `data.yml`: bank names, BICs and towns for Germany, Austria, Belgium, Spain and Mexico, and a BIC directory from GLEIF. The data is signed with Ed25519 and Sigstore and published as `data-YYYY.MM.DD` releases (see docs/data-file.md)
- Lists the fields a form needs to send money to a country from abroad, and the check for each: IBAN and BIC (optional within SEPA), or BIC, account number and the national bank code where one is needed
- Answers name the bank from the signed bank data, with its source and date, and warn when a valid bank code isn't in the list; `php artisan bank:update`, `bank.Update` (Go) and `data::update` (Rust, `update` feature) fetch each month's data and keep the old data if anything fails
- Laravel validation rules `iban`, `bic` and `routing:<scheme>`, as strings or rule objects, with translatable messages, and a `Bank` facade
- Checks UK sort codes and account numbers together (`gb_account`), and the account inside GB IBANs, with Vocalink's modulus rules, which each app fetches from Vocalink itself or keeps its own copy of
- The data file is format 2: the BICs come in one file per country, and each bank list says where its code sits in an IBAN or CLABE
- A release workflow that ships the newest verified data in each version, publishes to crates.io with trusted publishing and signs the tags, crate and source archive with Sigstore
- SECURITY.md says how to verify code and data releases, with an assurance case, RELEASING.md and ROADMAP.md, and the README a coverage table and what each confidence means
- Fuzz tests in all three languages for every parser: what users type, data archives, manifests and Vocalink's files
- Flags an IBAN's check digits 00, 01 and 99 as soon as they are typed, since they are never valid
