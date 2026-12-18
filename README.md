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

A BIC is checked against ISO 9362: 8 or 11 characters, letters or digits for the institution, a real country, then the location and the branch. Whether the bank exists comes with the bank lists, in a later version.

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

## Fast enough for every keystroke

Every check works on unfinished input and needs no network, so a form can run one on each key press. On an Apple M-series laptop (2026):

| Check | PHP 8.4 | Go | Rust |
|---|---|---|---|
| An IBAN | 6.8 µs | 0.8 µs | 1.4 µs |
| An IBAN typed a key at a time (22 checks) | 76 µs | 9 µs | 21 µs |
| A BIC | 2.2 µs | 0.3 µs | 0.7 µs |
| A US routing number | 3.6 µs | 0.3 µs | 0.7 µs |

Run them yourself with `php benchmarks/keystrokes.php`, `go test -run '^$' -bench . ./...` in `go/`, and `cargo run --release --example keystrokes` in `rust/`.
