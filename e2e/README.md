# Cases all three languages share

The PHP, Go and Rust tests each read these files, so the three give the same answers. The answers are described in [docs/answers.md](../docs/answers.md).

- `codes.json`: the answer's fields, and every confidence, reason and warning code. Each language's tests check that it knows exactly these.
- `cases/<scheme>.json`: inputs and what the check must answer, one file per scheme, such as `cases/iban.json`.

## A case

```json
{
    "input": "GB82 WEST 1234 5698 7654 32",
    "expect": { "valid": true, "country": "GB", "electronic": "GB82WEST12345698765432" },
    "note": "SWIFT's example IBAN for the United Kingdom"
}
```

- `input`: what the user typed, as text.
- `expect`: the fields of the answer that must match, written as in [docs/answers.md](../docs/answers.md). Fields left out aren't checked, so a case names only what it is about.
- `note`: optional. Where the case comes from or why it is there.

Every expected value must come from outside this package, such as a registry's published example or a worked example in a scheme's specification, so none of the three languages checks itself.
