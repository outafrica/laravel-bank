# Changelog

## Unreleased

- The answer every check gives, the same in PHP, Rust and Go
- Checks IBANs for the 89 countries that use them: the country, the length, the kind of character in each place, and the check digits, finished or still being typed
- Checks the national check digits inside IBANs from 23 countries, such as France's RIB key and Italy's CIN
- Checks BICs (SWIFT codes): the length, the country and the kind of character in each place, finished or still being typed, and warns about test BICs and passive participants
- Checks national bank numbers for nine schemes: US routing numbers, UK sort codes, Australian BSBs, Canadian routing numbers, Indian IFSCs, Kenyan bank and branch codes, Mexican CLABEs, Argentine CBUs and South African branch codes, with the check digits where a scheme has them
- A monthly data build, `data.yml`: bank names, BICs and towns for Germany, Austria, Belgium, Spain and Mexico, and a BIC directory from GLEIF. The data is signed with Ed25519 and Sigstore and published as `data-YYYY.MM.DD` releases (see docs/data-file.md)
- Lists the fields a form needs to send money to a country from abroad, and the check for each: IBAN and BIC (optional within SEPA), or BIC, account number and the national bank code where one is needed
- Flags an IBAN's check digits 00, 01 and 99 as soon as they are typed, since they are never valid
