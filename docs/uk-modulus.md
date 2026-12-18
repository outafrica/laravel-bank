# UK account numbers

A UK sort code and account number can be checked against each other with Vocalink's modulus checking rules. The rules come in two files that Vocalink publishes on [its modulus checking page](https://www.vocalink.com/tools/modulus-checking/): `valacdos.txt` (which check applies to each sort code range) and `scsubtab.txt` (sort codes that some checks replace). Vocalink gives no right to pass them on, so this package never ships them, never puts them in its data releases and never mirrors them (see [data sources](data-sources.md#vocalinks-uk-modulus-checking-files)). Each app gets its own copy. This page is the contract PHP, Go and Rust follow; the shared cases in `e2e/cases/modulus.json` and `e2e/cases/vocalink_updates.json` hold them to it.

## Checking

The scheme is `gb_account`: the 6-digit sort code followed by the 8-digit account number, 14 digits, printed as `200000 12345678`. An app pads a 6 or 7 digit account number with zeros in front, and converts a 9 or 10 digit one as Vocalink's specification says for that bank, before checking.

Once all 14 digits are typed:

- **The rules pass:** `valid` is true, `confidence` is `format`, and `source` is `Vocalink modulus checking` with the date of the copy.
- **The rules fail:** `valid` is false, with the reason `bad_check_digits`, and the same `source`.
- **The rules can't say:** the sort code is in no range, the account is one the rules call a foreign currency account, or there is no copy. `valid` is true, `confidence` is `format`, with the warning `account_not_checked` and no `source`.

`stale` is true when the copy's date is more than 45 days before today (UTC). An old copy is still used, and never makes an answer invalid because of its age.

A complete GB IBAN holds a sort code and an account number too. When a copy is there and its rules fail, the IBAN isn't valid, with the reason `bad_national_check_digits`. When the rules pass or can't say, the IBAN's answer is as before.

### The rules

The weight table has one line per rule: a first and last sort code, a method (`MOD10`, `MOD11` or `DBLAL`), 14 weights (which may be negative) and an optional exception number from 1 to 14. A sort code has the rules of the lines whose range holds it, in the table's order; only the first two count. The 14 digits are the sort code then the account number, called u v w x y z a b c d e f g h.

- `MOD10` and `MOD11`: the sum of each digit times its weight, divided by 10 or 11, leaves no remainder.
- `DBLAL`: the same, but each product adds its digits (18 adds 9), and the divisor is 10.

Exceptions change a rule as follows. Changed digits and weights are for the check only.

| Exception | Change |
|---|---|
| 1 | Add 27 to the `DBLAL` sum. |
| 2 | If a isn't 0, use the weights 0 0 1 2 5 3 6 4 8 7 10 9 3 1, or 0 0 0 0 0 0 0 0 8 7 10 9 3 1 when g is 9. The sort code passes if this rule passes; otherwise the next rule decides. |
| 3 | If c is 6 or 9, this rule passes without checking. |
| 4 | The `MOD11` remainder must equal the two digits gh. |
| 5 | Use the sort code's substitute from `scsubtab.txt`, if it has one. For `MOD11`: remainder 0 passes if g is 0; remainder 1 fails; otherwise 11 minus the remainder must be g. For `DBLAL`: remainder 0 passes if h is 0; otherwise 10 minus the remainder must be h. |
| 6 | If a is 4 to 8 and g equals h, the account is a foreign currency account the rules can't check. |
| 7 | If g is 9, the weights of u to b are 0. |
| 8 | Use the sort code 090126. |
| 9 | Use the sort code 309634. |
| 10 | If ab is 09 or 99 and g is 9, the weights of u to b are 0. Either this rule or the next passing is enough. |
| 11 | (Paired with 10.) |
| 12 | Either this rule or the next passing is enough. |
| 13 | (Paired with 12.) |
| 14 | If the rule fails and h is 0, 1 or 9, try again with h dropped and a 0 put in front of the account number. |

With two rules, both must pass, except where exceptions 2, 10 and 12 say otherwise.

## Where the copy comes from

- **Downloaded:** the update (`php artisan bank:update`, `UpdateVocalink` in Go, `data::update_vocalink` in Rust) keeps it as `vocalink.json` in the bank data folder.
- **The app's own:** a folder the app names, holding `valacdos.txt` and `scsubtab.txt` as Vocalink publishes them (`bank.sources.vocalink.path` in Laravel, `UseVocalinkCopy` in Go, `data::use_vocalink_copy` in Rust). Its date is the day `valacdos.txt` was last changed (UTC).

When both are there, the newer is used; on the same date, the app's own. A copy that can't be read or doesn't parse is treated as missing. A long-running process looks for a newer copy at most every 60 seconds.

### `vocalink.json`

```json
{
    "format": 1,
    "date": "2027-01-02",
    "valacdos_url": "https://www.vocalink.com/media/.../valacdos.txt",
    "scsubtab_url": "https://www.vocalink.com/media/.../scsubtab.txt",
    "valacdos": "the file's text",
    "scsubtab": "the file's text"
}
```

`date` is the last day the update fetched the files from Vocalink, whether or not they had changed.

### Reading the files

Lines end with `\n` or `\r\n`; blank lines are skipped. Fields are separated by spaces or tabs.

- `valacdos.txt`: 17 or 18 fields. Two 6-digit sort codes, the first not after the second; `MOD10`, `MOD11` or `DBLAL`; 14 whole numbers from -999 to 999; and, if there, an exception from 1 to 14. At least one line.
- `scsubtab.txt`: two 6-digit sort codes per line.

Any other line, or a file over 4 MiB, means the file doesn't parse.

## Updating

1. Fetch `https://www.vocalink.com/tools/modulus-checking/`.
2. Find the links (`href` values) whose last path segment is `valacdos.txt`, and those whose last is `scsubtab.txt`, ignoring case. A link starting with `/` is on `https://www.vocalink.com`; any other such link must start with `https://www.vocalink.com/`, and a link may hold only visible ASCII characters (after HTML entities are decoded), or the update fails. Each file must have exactly one link (the same link twice counts once).
3. Fetch both files and read them as above.
4. If there is a downloaded copy, refuse a weight table with fewer than 90% of its lines.
5. Write `vocalink.json` with today's date (UTC), through a temporary file renamed into place. It is updated when either file's text differs from the copy's.

Any failure leaves the copy as it was and is reported; the data update runs either way. Each fetch is limited to 4 MiB.
