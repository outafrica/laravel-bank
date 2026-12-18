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
