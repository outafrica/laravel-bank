# Changelog

## Unreleased

- The answer every check gives, the same in PHP, Rust and Go
- Checks IBANs for the 89 countries that use them: the country, the length, the kind of character in each place, and the check digits, finished or still being typed
- Checks the national check digits inside IBANs from 23 countries, such as France's RIB key and Italy's CIN
- Checks BICs (SWIFT codes): the length, the country and the kind of character in each place, finished or still being typed, and warns about test BICs and passive participants
