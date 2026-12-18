# Answers

Every check, in PHP, Rust and Go, returns the same answer. This page is the contract the three languages follow, and the shared cases in [`e2e/`](../e2e/README.md) hold them to it.

## Fields

In JSON, and in the shared cases, the fields are written in `snake_case`. Each language spells them its own way: `canComplete` in PHP, `CanComplete` in Go, `can_complete` in Rust.

| Field | Type | Meaning |
|---|---|---|
| `scheme` | text | What was checked: `iban`, `bic`, or a national scheme such as `us_aba`. |
| `valid` | true or false | The input is complete and right. |
| `complete` | true or false | Nothing more needs typing. |
| `can_complete` | true or false | What is typed can still become valid. False as soon as it can't, so a form can say so early. |
| `expected_length` | number or null | How many characters the finished input has, once the country or scheme is known. |
| `formatted` | text | The input as it is usually printed, so far. For an IBAN, groups of four. |
| `electronic` | text | The input with spaces removed and letters in capitals. |
| `country` | text or null | The two-letter country, once known. |
| `confidence` | text or null | How far the answer is confirmed, when `valid` is true. See below. |
| `bank` | object or null | The bank or branch, when a list has it: `name`, `bic`, `branch`, `address`, `city`. Each may be null. |
| `source` | object or null | The list that confirmed it: `name` and `date` (`YYYY-MM-DD`). |
| `stale` | true or false | The data in use is older than the limit, 45 days by default. |
| `reason` | text or null | Why it isn't valid, or can't become valid. One code from the list below. |
| `warnings` | list of text | Things to tell the user without blocking them. Codes from the list below. |

## Confidence

| Code | Meaning |
|---|---|
| `format` | The format and every check digit are right. No open list confirms the bank. |
| `bank` | The bank was found in a list. |
| `branch` | The branch was found in a list. |

## Reasons

| Code | Meaning |
|---|---|
| `empty` | Nothing was given. |
| `bad_characters` | A character that the format never allows, such as punctuation. |
| `unknown_country` | Not a country code. |
| `unsupported_country` | A real country that doesn't use this scheme, such as an IBAN for a country without IBANs. |
| `bad_length` | Too long, or complete but too short. |
| `bad_format` | A character in a place where the country's layout doesn't allow it. |
| `bad_check_digits` | The scheme's own check digits are wrong, such as an IBAN's mod-97 digits. Usually known only once the input is complete; an IBAN's check digits 00, 01 and 99 are never valid, so those are flagged as soon as both are typed. |
| `bad_national_check_digits` | A national check inside the number is wrong, such as Belgium's inside an IBAN. |

Unfinished input has no reason while it can still complete. A missing bank is never a reason: see `bank_not_listed`.

## Warnings

| Code | Meaning |
|---|---|
| `bank_not_listed` | The format is right, but the bank or branch isn't in the list of `source.date`. It may be new since then. |
| `test_bic` | A BIC used only for testing (its location's second character is `0`). |
| `passive_bic` | A BIC of a passive participant, which isn't connected to SWIFT directly (its location's second character is `1`). |
| `account_not_checked` | A UK account number that couldn't be checked against its sort code: there is no copy of Vocalink's rules, or they don't cover it. See [UK account numbers](uk-modulus.md). |

The fields and codes are listed for machines in [`e2e/codes.json`](../e2e/codes.json). Each language's tests check that its answers have exactly these fields and that it knows exactly these codes.
