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

Spaces and hyphens are ignored. US routing numbers, Mexican CLABEs and Argentine CBUs have their check digits checked; the others are checked for their layout. UK sort codes get Vocalink's account checks once an app downloads Vocalink's files, in a later version.

## Fast enough for every keystroke

Every check works on unfinished input and needs no network, so a form can run one on each key press. On an Apple M-series laptop (2026):

| Check | PHP 8.4 | Go | Rust |
|---|---|---|---|
| An IBAN | 6.8 µs | 0.8 µs | 1.4 µs |
| An IBAN typed a key at a time (22 checks) | 76 µs | 9 µs | 21 µs |
| A BIC | 2.2 µs | 0.3 µs | 0.7 µs |
| A US routing number | 3.6 µs | 0.3 µs | 0.7 µs |

Run them yourself with `php benchmarks/keystrokes.php`, `go test -run '^$' -bench . ./...` in `go/`, and `cargo run --release --example keystrokes` in `rust/`.
