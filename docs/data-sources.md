# Data sources

Every list the package reads or ships is reviewed here first. A source is used only once the maintainer has approved it. The review asks:

- Does the licence allow redistribution, including commercial use by the apps that install this package?
- Is the source downloaded from its publisher, never scraped?
- How often is it updated?

## SWIFT's IBAN Registry

- **Publisher:** SWIFT, the registration authority for ISO 13616.
- **Where:** [the IBAN page on swift.com](https://www.swift.com/standards/data-standards/iban-international-bank-account-number), as a PDF and a tab-separated text file. Both are free to download.
- **What it has:** for each country that uses IBANs, the length, the layout of the national part (BBAN), where the bank and branch codes sit, and an example IBAN.
- **Version read:** Release 103, September 2026.
- **Licence:** none is given. The PDF's legal notice reads "Copyright SWIFT © 2022. All rights reserved." It grants no right to copy or redistribute. The text file has no notice at all. Older releases said the registry "is public, and may be copied or otherwise distributed provided it is not used as a source of profit", but the current release no longer says this. SWIFT's other terms claim database rights in the registry.
- **Updates:** a few releases a year, whenever a country registers or changes its format.
- **Finding:** we may not ship the registry, or a file converted from it, without SWIFT's permission.
- **Status:** turned down as a file to ship. Used only to check our own table, below.

### Decision

The maintainer chose to keep our own table, `data/iban.json` (2026-12-18). It holds facts only: each country's IBAN length and the kinds of characters in each place of its national part, in our own notation (`n` a digit, `a` a capital letter, `c` either). It is not converted from SWIFT's file.

- **Where the facts came from:** the IBAN formats in [Apache Commons Validator](https://github.com/apache/commons-validator/blob/master/src/main/java/org/apache/commons/validator/routines/IBANValidator.java) (Apache License 2.0).
- **Checked against:** SWIFT's IBAN Registry, Release 103. All 89 countries agree, with two exceptions:
  - Apache also accepts some French, Finnish and British territories under their own codes, which the registry no longer lists. We follow the registry's 89 codes.
  - For Brazil, Apache allows only digits for the bank code and a letter in the second-last place, where the registry allows letters or digits in all three places. We follow the registry, so no real IBAN is rejected.
- **Risk the maintainer accepted:** SWIFT claims database rights over the registry as a whole. Several open-source libraries ship such tables, but a lawyer can say how much risk remains.
- **Keeping it current:** when SWIFT publishes a new release, compare it with `data/iban.json` and change our table by hand.

The options considered were: this table; asking SWIFT for permission; and checking only the country code and the check digits.

## Country codes

- **What:** `data/countries.json`, the two-letter ISO 3166-1 codes, plus XK for Kosovo, which IBANs and BICs use.
- **Where from:** laravel-country-utils' own list of 245 countries and territories (MIT, same maintainer).
- **Status:** approved (our own data).

## National check digits inside IBANs

Rules, not data: how 23 countries compute the check digits inside the national part of an IBAN. `data/iban.json` names each country's rule.

| Rule | Countries |
|---|---|
| ISO 7064 MOD 97-10 on the BBAN | Bosnia and Herzegovina, Montenegro, North Macedonia, Portugal, Serbia, Slovenia, East Timor, Kosovo |
| The same, but 97 minus the remainder | Mauritania, Tunisia |
| Belgium's (first ten digits modulo 97) | Belgium |
| The French RIB key | France, Monaco |
| Spain's two control digits | Spain |
| The Italian CIN letter | Italy, San Marino |
| Weighted modulo 11 | Norway, Czechia, Slovakia, Iceland (in the account holder's ID number) |
| Weighted modulo 10 | Poland (in the bank and branch code), Estonia |
| Luhn | Finland |

- **Where the rules came from:** [schwifty](https://github.com/mdomke/schwifty)'s `checksum` modules (MIT licence), written again in each language here.
- **Checked against:** SWIFT's example IBAN for each of the 23 countries in its IBAN Registry, Release 103; all pass. The examples were used only for this check and aren't kept in this repository. Each rule as written in `e2e/iban.py` also agrees with schwifty's on 20,000 random accounts per country.
- **Banks with their own rule:** schwifty's bank lists name none for these 23 countries. Countries where banks choose their own rule, such as Germany, aren't checked.
- **What a failure means:** the account number can't exist, so the IBAN isn't valid (`bad_national_check_digits`). schwifty only checks these when asked to; we always check them.
- **Status:** approved with the IBAN table (2026-12-18).

## Vocalink's UK modulus checking files

- **Publisher:** Vocalink, a Mastercard company, for Pay.UK.
- **Where:** [Vocalink's modulus checking page](https://www.vocalink.com/tools/modulus-checking/): the specification (PDF), the weight table (`valacdos.txt`) and the sorting code substitutions (`scsubtab.txt`). All are free to download.
- **What they have:** which check, with which weights, applies to each sort code range, so that an app can tell whether a sort code and an account number can belong together.
- **Version read:** specification 9.20, 4 November 2026; weight table valid from 5 December 2026.
- **Licence:** none is given. The specification says "© Vocalink Limited 2026. All rights reserved", and that its information "shall only be used for the purpose for which it was originally provided". It grants no right to redistribute.
- **Updates:** several times a year, as sort codes are added or removed.
- **Decision (2026-12-18):** the package never ships these files. Each app's update command downloads them from Vocalink's own site, so the app uses them as Vocalink provides them and we redistribute nothing. Until an app has run the update, UK sort codes are checked for format only. The other options were our own table, checked against Vocalink's (the same risk as the IBAN table, and the rules change more often), and format only.
- **Status:** approved as a download by each app, not as a file to ship.

## National bank number layouts and check digits

- **What:** `data/schemes.json`: for each national scheme, its country, its layout (n a digit, a a letter, c either, or a fixed character), how it is printed, and its check digit rule if it has one.
- **Schemes:** US ABA routing numbers, UK sort codes, Australian BSBs, Canadian routing numbers (electronic form, 0 then institution and transit), Indian IFSCs, Kenyan bank and branch codes, Mexican CLABEs, Argentine CBUs and South African branch codes.
- **Where the rules come from:** layouts are facts each country's banking body publishes. The three check digit rules (ABA, CLABE, CBU) were read from [python-stdnum](https://github.com/arthurdejong/python-stdnum) (LGPL 2.1). We copied no code: we wrote the rules ourselves and checked them on published numbers, such as the Federal Reserve Bank of Boston's routing number 011000015.
- **Left out for now:** New Zealand's account check depends on the bank and needs the account number, and Nigeria's NUBAN needs the account number too. Both are checks of the account's form, not lookups, and can come later.
- **UK:** sort codes are checked for format only until an app downloads Vocalink's files (see above).
