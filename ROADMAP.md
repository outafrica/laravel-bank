# Roadmap

What Laravel Bank plans for the year to December 2027, and what it won't do. Plans change. Changes to this page go through a pull request.

## Planned

**More banks named**

- Bring India's IFSC list back into the monthly data, by asking the Reserve Bank of India for a way to fetch it, or finding another approved source.
- Review more central banks' lists, starting with the countries where apps using this package send the most payments. A list is added only once its licence is approved in [docs/data-sources.md](docs/data-sources.md).
- Give `branch` confidence where a list has branches, such as Austria's and India's.

**More checks**

- Check digits for more national schemes, where the rule is published.
- What to ask a payer for when collecting from more countries, as public sources for their debits are found. Today the IBAN countries and twelve others are covered.

**Correct data**

- Follow each new edition of SWIFT's IBAN registry within a month.
- Follow each new edition of Vocalink's modulus checking specification.

**The same answers everywhere**

- Keep the PHP, Go and Rust libraries giving the same answer for every shared case, and every fuzzed input.

**Keeping up with Laravel**

- Support each new release of Laravel within a month of it coming out. The weekly test run shows when one breaks something.

**Trust in the releases**

- Earn the OpenSSF Best Practices passing badge with the first release, then the silver one.

**People**

- Find a second maintainer. See [GOVERNANCE.md](GOVERNANCE.md).

## Not planned

- **Checking that an account exists, or who owns it.** That needs the bank, through services such as confirmation of payee, and sends what users type away from the app.
- **Payments.** The package checks details; it never moves money.
- **Fields for one rail's payments within a country**, such as a domestic transfer's own codes. They differ by rail, so apps add them when they integrate the rail. What a payer gives to be debited is covered, because it is the same whatever the rail.
- **Mandate and compliance details**, such as mandate references, creditor IDs and the payer's address. They come with each rail's own rules.
- **Shipping lists whose licences don't allow it**, such as SWIFT's BIC directory, or Vocalink's files.
- **Scraping.** Lists come only from their publisher's own downloads, never from pages behind bot checks.
