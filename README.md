# Laravel Bank

[![OpenSSF Best Practices](https://www.bestpractices.dev/projects/18346/badge)](https://www.bestpractices.dev/projects/18346)
[![OpenSSF Scorecard](https://api.scorecard.dev/projects/github.com/outafrica/laravel-bank/badge)](https://scorecard.dev/viewer/?uri=github.com/outafrica/laravel-bank)

Check IBANs, SWIFT/BIC codes and national routing numbers for Laravel apps in PHP, Rust and Go, with the same answers in all three.

This is a community package. It is not made or endorsed by Laravel.

## What it does

- **IBANs:** checks the country's layout, the check digits and, for 23 countries, the national check digits inside, and names the bank where an open list has it.
- **SWIFT/BIC codes:** checks the format and country, and names the bank where GLEIF's list has it.
- **National bank numbers:** ten schemes, from US routing numbers to UK sort codes with account numbers.
- **As the user types:** every check also answers for unfinished input, so a form can show the country, the bank and any mistake early.
- **Fresh data:** the bank lists are rebuilt monthly into a signed file that apps refresh themselves.

It never checks whether an account exists, and never touches payments. Every check gives the same answer in all three languages, described in [docs/answers.md](docs/answers.md).

## What you need

- **PHP:** 8.3 or later with the sodium and zlib extensions, and Laravel 12 or 13. `composer require outafrica/laravel-bank`
- **Rust:** 1.99 or later. `cargo add laravel-bank`, with `--features update` to refresh the data.
- **Go:** 1.27 or later. `go get github.com/outafrica/laravel-bank/go`

## How far an answer can be trusted

A valid answer says how far it was confirmed, in `confidence`:

| Confidence | Means | When |
|---|---|---|
| `format` | The layout and every check digit are right. | At least this, always. It stays here when no list names the bank. |
| `bank` | And the bank is in its central bank's list, or GLEIF's for a BIC. | The lists in the coverage table below. |

`valid` never means the account exists or belongs to the person. Warnings add what an answer can't say: `bank_not_listed` for a valid number whose bank isn't in the list (it may be newer than the list), and `account_not_checked` for a UK account the modulus rules can't check. `stale` turns true once the data in use is more than 45 days old.

## Coverage

| What | Where | Checked | Bank named from |
|---|---|---|---|
| IBAN | 89 countries and territories, from SWIFT's IBAN registry | Layout and mod-97 check digits | Germany, Austria, Belgium, Spain: the central bank's list |
| IBAN, national check digits | 23 countries: Belgium, Bosnia, Czechia, Estonia, Finland, France, Iceland, Italy, Kosovo, Mauritania, Monaco, Montenegro, North Macedonia, Norway, Poland, Portugal, San Marino, Serbia, Slovakia, Slovenia, Spain, Timor-Leste, Tunisia | The country's own rule | |
| IBAN, UK account | United Kingdom | Vocalink's modulus checking, once the app has a copy | |
| BIC | Every ISO 3166 country | Layout and country | GLEIF's BIC-to-LEI file |
| `us_aba` | United States | Check digit | |
| `mx_clabe` | Mexico | Check digit | Banco de México's list |
| `ar_cbu` | Argentina | Check digits | |
| `gb_account` | United Kingdom | Vocalink's modulus checking, once the app has a copy | |
| `gb_sort_code`, `au_bsb`, `ca_routing`, `in_ifsc`, `ke_bank_branch`, `za_branch` | UK, Australia, Canada, India, Kenya, South Africa | Layout only | |

Where each list and rule comes from, with its licence, is in [docs/data-sources.md](docs/data-sources.md). India's IFSC list is approved but can't be fetched automatically yet. [ROADMAP.md](ROADMAP.md) says what comes next.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Security problems go to [SECURITY.md](SECURITY.md), not to issues.

## IBANs

```php
use Outafrica\Bank\Iban;

$answer = Iban::check('GB82 WEST 1234 5698 7654 32');
$answer->valid;          // true
$answer->formatted;      // 'GB82 WEST 1234 5698 7654 32'
$answer->country;        // 'GB'

Iban::check('GB82 WE')->canComplete;   // true: still being typed
Iban::check('GB82 W3')->reason;        // Reason::BadFormat: a digit where a letter must be
Iban::check('BE41 5390 0754 7035')->reason; // Reason::BadNationalCheckDigits: Belgium's own check fails
```

```go
answer := bank.CheckIBAN("GB82 WEST 1234 5698 7654 32")
```

```rust
let answer = laravel_bank::iban::check("GB82 WEST 1234 5698 7654 32");
```

## BICs (SWIFT codes)

```php
use Outafrica\Bank\Bic;

$answer = Bic::check('deut de ff 500');
$answer->valid;       // true
$answer->formatted;   // 'DEUT DE FF 500'
$answer->country;     // 'DE'

Bic::check('ABCDGB20')->warnings;   // [Warning::TestBic]: a BIC used only for testing
Bic::check('DEUTZZFF')->reason;     // Reason::UnknownCountry
```

```go
answer := bank.CheckBIC("DEUTDEFF500")
```

```rust
let answer = laravel_bank::bic::check("DEUTDEFF500");
```

A BIC is checked against ISO 9362: 8 or 11 characters, letters or digits for the institution, a real country, then the location and the branch. A BIC found in GLEIF's list gets the bank's name, address and town; an 8-character BIC is looked up with XXX added.

## National bank numbers

```php
use Outafrica\Bank\Routing;

Routing::schemes();   // ['ar_cbu', 'au_bsb', 'ca_routing', 'gb_sort_code', 'in_ifsc', ...]

$answer = Routing::check('gb_sort_code', '200000');
$answer->formatted;   // '20-00-00'
$answer->valid;       // true

Routing::check('us_aba', '011000016')->reason;   // Reason::BadCheckDigits
Routing::check('mx_clabe', '0321800')->complete;  // false: still being typed
```

```go
answer, err := bank.CheckRouting("us_aba", "011000015")
```

```rust
let answer = laravel_bank::routing::check("us_aba", "011000015")?;
```

Spaces and hyphens are ignored. US routing numbers, Mexican CLABEs and Argentine CBUs have their check digits checked; the others are checked for their layout.

### UK account numbers

`gb_account` checks a sort code and account number together, with Vocalink's modulus checking rules:

```php
Routing::check('gb_account', '200000 12345678');   // sort code, then the 8-digit account number
```

Vocalink doesn't allow its rule files to be passed on, so this package doesn't ship them. `php artisan bank:update` (`bank.UpdateVocalink` in Go, `data::update_vocalink` in Rust) fetches them from Vocalink's own site and keeps the last good copy. You can also keep your own copy, a folder holding `valacdos.txt` and `scsubtab.txt` as Vocalink publishes them, with `BANK_VOCALINK_PATH` (`bank.UseVocalinkCopy`, `data::use_vocalink_copy`). The newer copy is used.

Until there is a copy, or for a sort code the rules don't cover, the answer is valid with the warning `account_not_checked`. With a copy, a GB IBAN whose account fails the rules isn't valid either. Pad 6 and 7 digit account numbers with zeros in front. See [UK account numbers](docs/uk-modulus.md).

## In Laravel

Validation rules for form requests. Each fails only when the check says the value isn't valid; the full answer is there for showing the bank's name.

```php
$request->validate([
    'iban' => ['required', 'iban'],
    'bic' => ['nullable', 'bic'],
    'routing_number' => ['required', 'routing:us_aba'],   // any scheme from Routing::schemes()
]);

// Or as rule objects:
use Outafrica\Bank\Rules\{Bic, Iban, Routing};
['iban' => [new Iban], 'sort_code' => [new Routing('gb_sort_code')]];
```

The messages are translatable: publish them with `php artisan vendor:publish --tag=bank-lang`, or set `validation.iban` and the like in your own language files, which win.

The `Bank` facade gives every check:

```php
use Outafrica\Bank\Facades\Bank;

Bank::iban($input);                  // an Answer
Bank::bic($input);
Bank::routing('gb_sort_code', $input);
Bank::requirements('KE');            // the fields a payment to Kenya needs
Bank::collectionRequirements('GB');  // the fields to collect from a UK account
Bank::dataDate();                    // the date of the bank data in use
```

## Bank names and keeping the data fresh

Each release carries the newest signed bank data: bank names, BICs and towns for Germany, Austria, Belgium, Spain and Mexico, and a BIC directory from GLEIF (see [docs/data-sources.md](docs/data-sources.md)). With it, answers name the bank:

```php
$answer = Iban::check('DE89 3704 0044 0532 0130 00');
$answer->bank->name;     // 'Commerzbank'
$answer->confidence;     // Confidence::Bank: the bank is in the list
$answer->source->date;   // the list's date
$answer->stale;          // true once the list is more than 45 days old
```

The bank shows as soon as its code is typed. A valid number whose bank isn't in the list is still valid: it gets `Confidence::Format` and the warning `bank_not_listed`, since the bank may be newer than the list.

New data is published each month. To fetch it, schedule the update daily:

```php
// routes/console.php
Schedule::command('bank:update')->daily();
```

It keeps the data in `storage/app/bank` (the `bank.path` config, or `BANK_DATA_PATH`), checks its Ed25519 signature against the keys pinned in the package, refuses data older than what it holds, and leaves the data as it was if anything fails. Go and Rust apps call the update from their own commands:

```go
bank.UseDataDir("/var/lib/myapp/bank")
updated, err := bank.Update(ctx, "/var/lib/myapp/bank")
```

```rust
// Cargo.toml: laravel-bank = { version = "…", features = ["update"] }
laravel_bank::data::use_dir(Some("/var/lib/myapp/bank".into()));
let updated = laravel_bank::data::update(Path::new("/var/lib/myapp/bank"))?;
```

[docs/data-file.md](docs/data-file.md) describes the data, its signing and exactly how it is checked.

## What to ask for when paying a country

Given the country a payment goes to from abroad, `Requirements::international()` lists the fields a form needs and the check each one goes through:

```php
use Outafrica\Bank\Requirements;

Requirements::international('KE');
// bic (required), bank_code ke_bank_branch (optional), account_number (required, not checked)
Requirements::international('DE');
// iban (required), bic (optional: within SEPA the IBAN is enough)
Requirements::international('US');
// bic, bank_code us_aba and account_number, all required
Requirements::international('ZZ');   // null: no such country
```

```go
fields := bank.InternationalRequirements("KE")
```

```rust
let fields = laravel_bank::requirements::international("KE");
```

Each field has a `field` (`iban`, `bic`, `bank_code` or `account_number`), a `scheme` to check it with (`iban`, `bic`, a national scheme, or null when this package can't check it) and `required`. Countries with IBANs, and territories that use another country's, such as Jersey with GB IBANs, ask for an IBAN; the BIC is optional within SEPA. Elsewhere a form asks for the BIC and the account number, plus the national bank code where senders need one. Mexico's CLABE and Argentina's CBU take the account number's place. Payments within a country, which can need different fields (a UK sort code and account number rather than an IBAN), are not covered yet.

## What to ask for when collecting from a country

To collect money from a payer's account, such as by direct debit, `Requirements::collection()` lists what to ask the payer for. The answer is the same whatever rail the app later uses, so it names no rail:

```php
Requirements::collection('DE');
// account_holder (required), iban (required)
Requirements::collection('GB');
// account_holder, bank_code gb_sort_code and account_number gb_account, all required
Requirements::collection('US');
// account_holder, bank_code us_aba, account_number, and account_type: one of checking or savings
Requirements::collection('NG');      // null: no data for Nigeria yet
```

```go
fields := bank.CollectionRequirements("GB")
```

```rust
let fields = laravel_bank::requirements::collection("GB");
```

Every answer starts with `account_holder`, the payer's name as it is on the account. Countries whose debits use IBANs ask for the IBAN. The UK, Guernsey, Isle of Man and Jersey ask for the sort code and account number, which UK debits use. The US, Canada, Australia, India, Kenya and South Africa ask for their national bank code and the account number, and Mexico's CLABE and Argentina's CBU take the account number's place. Where a debit needs the account type (the US, India and South Africa), that field has `values`, the only answers it takes. A country this package has no data for answers `null`, so the app decides itself. Mandate details (references, creditor IDs, signatures and dates) and compliance details, such as the payer's address, come with the rail's own rules and are left out.

## Fast enough for every keystroke

Every check works on unfinished input and needs no network, so a form can run one on each key press. On an Apple M-series laptop (2026):

| Check | PHP 8.4 | Go | Rust |
|---|---|---|---|
| An IBAN | 6.8 µs | 0.8 µs | 1.4 µs |
| An IBAN typed a key at a time (22 checks) | 76 µs | 9 µs | 21 µs |
| A BIC | 2.2 µs | 0.3 µs | 0.7 µs |
| A US routing number | 3.6 µs | 0.3 µs | 0.7 µs |

Run them yourself with `php benchmarks/keystrokes.php`, `go test -run '^$' -bench . ./...` in `go/`, and `cargo run --release --example keystrokes` in `rust/`.
