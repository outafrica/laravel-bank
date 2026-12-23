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

- **What:** the two-letter ISO 3166-1 codes, plus XK for Kosovo, which IBANs and BICs use.
- **Where from:** laravel-country-utils' list of 245 countries and territories (MIT, same maintainer), which this package requires in PHP, Go and Rust, as laravel-momo does. It keeps no copy of its own.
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
- **Status:** approved as a download by each app, not as a file to ship. Built in [UK account numbers](uk-modulus.md); `e2e/no_vocalink.py` checks in CI that the repository and each data release hold none of Vocalink's files.

## National bank number layouts and check digits

- **What:** `data/schemes.json`: for each national scheme, its country, its layout (n a digit, a a letter, c either, or a fixed character), how it is printed, and its check digit rule if it has one.
- **Schemes:** US ABA routing numbers, UK sort codes, Australian BSBs, Canadian routing numbers (electronic form, 0 then institution and transit), Indian IFSCs, Kenyan bank and branch codes, Mexican CLABEs, Argentine CBUs and South African branch codes.
- **Where the rules come from:** layouts are facts each country's banking body publishes. The three check digit rules (ABA, CLABE, CBU) were read from [python-stdnum](https://github.com/arthurdejong/python-stdnum) (LGPL 2.1). We copied no code: we wrote the rules ourselves and checked them on published numbers, such as the Federal Reserve Bank of Boston's routing number 011000015.
- **Left out for now:** New Zealand's account check depends on the bank and needs the account number, and Nigeria's NUBAN needs the account number too. Both are checks of the account's form, not lookups, and can come later.
- **UK:** sort codes are checked for format only until an app downloads Vocalink's files (see above).

## What a payment to each country needs

- **What:** `data/requirements.json`: the SEPA countries and territories, the territories that use another country's IBANs, and for countries without IBANs the national codes a payment from abroad needs.
- **SEPA:** the European Payments Council's [EPC List of SEPA Scheme Countries](https://www.europeanpaymentscouncil.eu/document-library/other/epc-list-sepa-scheme-countries), EPC409-09 version 8.0 of 24 December 2025, read on 2026-12-18: 41 countries and the territories in its section 5, by the country codes their BICs use. Serbia's earliest start was May 2026. A list of facts, which we wrote out ourselves.
- **Territories with another country's IBANs:** from the same EPC list (the IBAN column) and SWIFT's IBAN Registry: Åland (FI); French Guiana, Guadeloupe, Martinique, Mayotte, Réunion, Saint Barthélemy, Saint Martin, Saint Pierre and Miquelon (FR); New Caledonia, French Polynesia and Wallis and Futuna, which use FR IBANs outside SEPA; Guernsey, Isle of Man and Jersey (GB).
- **National codes for payments from abroad:** US routing number, Australian BSB, Canadian routing number and Indian IFSC are required; the Kenyan bank and branch code and South African branch code are optional (South African banks have universal branch codes); Mexico's CLABE and Argentina's CBU take the account number's place. These are each country's own payment practice, to be confirmed with the user's bank partners before an app relies on them.
- **Review:** approved by the maintainer on 2026-12-18; each entry is open to correction.
- **Later:** payments within a country.

## What collecting from an account in each country needs

- **What:** the `collection` table in `data/requirements.json`: for countries whose debits ask for national details, the fields to ask the payer for. Every answer also asks for the account holder's name, and the other IBAN countries and territories ask for the IBAN. Countries with no data answer `null`. Decided by the maintainer on 2026-12-23: rail-neutral answers, no mandate or compliance fields, a scheme's rulebook or a bank's own pages as sources. Read on 2026-12-23.
- **IBAN countries:** the debtor's IBAN and name are what the European Payments Council's [SDD mandate layout guidelines](https://www.europeanpaymentscouncil.eu/sites/default/files/kb/file/2025-10/EPC392-08%20v11.0%20SDD%20Mandate%20Layout%20Guidelines_0.pdf) (EPC392-08 v11.0) ask for to identify the account. The debtor's address, which those guidelines now also require, is compliance data and left out. Outside SEPA, the IBAN is still the account's identifier in each country of SWIFT's IBAN Registry; confirm with the app's bank partners before relying on it there.
- **UK, Guernsey, Isle of Man, Jersey:** sort code, account number and the account holders' names, from Bacs' [Little Bacs guide to Direct Debit](https://www.bacs.co.uk/media/ezwlg0dn/little_bacs_guide_to_direct_debit-v2.pdf), and an Isle of Man company's Direct Debit Instruction asking for the same.
- **US:** routing number, account number, and checking or savings, from Nacha's sample [debit authorization form](https://www.nacha.org/system/files/2021-07/DP-Authorization-Form.pdf) and its [authorization requirements toolkit](https://www.nacha.org/sites/default/files/2021-06/NonprofitToolkit_%20AuthorizationRequirements_June2021.pdf).
- **Canada:** institution and transit number, and account number, from Payments Canada's [Rule H1](https://www.payments.ca/sites/default/files/h1eng.pdf) and [pre-authorized debit guide](https://payments.ca/resources/payment-guides/business-guides/pre-authorized-debit).
- **Australia:** BSB, account number and account name, from AusPayNet's [guidelines for establishing DDRs electronically](https://auspaynet.com.au/sites/default/files/2018-02/guidelines_for_establishing_ddrs_electronically_or_by_telephone.pdf).
- **India:** IFSC, account number, and the account type (savings, current, cash credit or other), from the NACH mandate forms of [Karur Vysya Bank](https://www.kvb.bank.in/ways-to-bank/nach/) and [IndusInd Bank](https://bank.indusind.com/content/dam/indusind-corporate/account-operation/NACH_Mandate_Registration.pdf), and the RBI's [ECS mandate](https://rbi.org.in/Scripts/ECSUserView.aspx?Id=25). The maintainer chose to include the account type on 2026-12-23.
- **Kenya:** bank and branch code, and account number, from banks' own direct debit pages: [I&M Bank's Direct Debit Scheme](https://www.imbankgroup.com/ke/business-solutions/direct-debit-scheme/) and [Standard Bank's direct debits fact sheet](https://sponsorships.standardbank.com/static_file/Kenya/Downloadable%20files/Regulatory/CIB%20TPS/Direct%20Debits%20Fact%20Sheet.pdf). No public scheme rule was found; the maintainer chose the banks' pages on 2026-12-23.
- **South Africa:** branch code, account number, and the account type (savings, current or cheque), which PASA's DebiCheck mandates require, as [Netcash's DebiCheck guide](https://help.netcash.co.za/wp-content/uploads/2024/11/DebiCheck-Authentication-Detail.pdf) describes. The maintainer chose to include the account type on 2026-12-23.
- **Mexico:** the 18-digit CLABE, from Banco de México's rules on domiciliación and banks' domiciliación forms, such as [BBVA's](https://www.bbva.mx:443/content/dam/public-web/mexico/documents/18-sep/personas/hipotecario/do1_Anexo1_Formato_Solicitud_Domiciliacion_oct17.pdf).
- **Argentina:** the CBU, from the BCRA's ordered text on [débito directo](https://www.bcra.gob.ar/archivos/Pdfs/texord/t-snp-dd.pdf).
- **Review:** each entry is open to correction, and each country's own practice should be confirmed with the app's bank partners before an app relies on it.

## Bank lists: reviews for approval (2026-12-18)

Each entry below was read on the publisher's own pages on 2026-12-18. The sentences that decide each verdict were checked word for word. No data file was downloaded for the reviews. **Status** is `proposed` until the user approves or turns down each source. The user approved all eight sources in the first group on 2026-12-18. The data build reads only sources marked `approved`.

What we would do with each list: keep the bank code, the bank's name, the BIC and, where there is one, the branch and town. We would change the file format and leave out other columns, but never change a value. Each value keeps the name and date of its source, and the monthly data file carries every notice these terms ask for. Database rights that exist apart from these terms, such as the EU's, have not been reviewed by a lawyer.

### Approved: their terms allow our use

**GLEIF's BIC-to-LEI relationship file** (built by SWIFT)
- **Where:** [GLEIF's download page](https://www.gleif.org/en/lei-data/lei-mapping/download-bic-to-lei-relationship-files), a zipped CSV with a full file every month.
- **Licence:** the BIC/LEI Mapping Table License Agreement, version 1.0 of 2017-12-21. It is a free, worldwide, sub-licensable licence "for any purpose whatsoever, including without limitation commercial" purposes.
- **Conditions:**
  - Every copy, whole or in part, carries SWIFT's notice, with the file's month and year, word for word.
  - No trademark rights, so we never imply endorsement by SWIFT or GLEIF.
- **Gives us:** the BIC for each LEI, so that a BIC can be linked to a bank's name and address.
- **Status:** approved by the user, 2026-12-18.

**GLEIF's LEI records** (Golden Copy)
- **Where:** [GLEIF's Golden Copy](https://www.gleif.org/en/lei-data/gleif-golden-copy/download-the-golden-copy), in CSV, JSON or XML, three times a day.
- **Licence:** the [LEI Data Terms of Use](https://www.gleif.org/en/meta/lei-data-terms-of-use): "provided under the CC0 licence".
- **Conditions:** no GLEIF logo, no implied endorsement, and downloads only through GLEIF's own endpoints. Credit is a courtesy, not a requirement.
- **Gives us:** the legal name and address for each BIC, through the file above.
- **Status:** approved by the user, 2026-12-18.

**Deutsche Bundesbank's bank sort code file** (Bankleitzahlendatei)
- **Where:** [the Bundesbank's download page](https://www.bundesbank.de/de/aufgaben/unbarer-zahlungsverkehr/serviceangebot/bankleitzahlen/download-bankleitzahlen-602592), in TXT, CSV or XML, four times a year.
- **Licence:** the [website terms of use](https://www.bundesbank.de/de/startseite/benutzerhinweise/nutzungsbedingungen-fuer-den-allgemeinen-gebrauch-der-website-763554), section 4.1. They allow storing, passing on and copying the information "für Ihren persönlichen oder geschäftlichen Gebrauch" (for personal or business use).
- **Conditions:**
  - The information "darf nicht verändert oder verfälscht werden" (must not be altered or falsified). We keep every value as it is.
  - Every copy says "Quelle: Deutsche Bundesbank".
  - The online file is the Bundesbank's non-binding copy, and we say so.
- **Gives us:** German bank codes, with bank names, BICs and towns.
- **Status:** approved by the user, 2026-12-18.

**Oesterreichische Nationalbank's directories** (SEPA-Zahlungsverkehrs-Verzeichnis, Bankstellenverzeichnis)
- **Where:** [OeNB's directories](https://www.oenb.at/daten-und-forschung/verzeichnisse/verzeichnisse-finanzinstitute.html), in CSV, updated daily.
- **Licence:** [Impressum und Haftung](https://www.oenb.at/serviceportal/impressum-und-haftung.html), section 2.2. OeNB data may be reused under CC BY 4.0, including for commercial purposes, without asking.
- **Conditions:**
  - Credit OeNB, link the licence and say we changed the format.
  - OeNB may ask for data it thinks is misused to be deleted.
  - Still to check when the first file is fetched: that it carries OeNB's copyright mark, which brings it under CC BY.
- **Gives us:** Austrian bank codes, names, BICs and branches.
- **Status:** approved by the user, 2026-12-18.

**National Bank of Belgium's bank identification codes**
- **Where:** [NBB's page](https://www.nbb.be/en/payments-and-securities/payment-standards/bank-identification-codes), in XLSX or PDF, updated whenever something changes.
- **Licence:** [NBB's copyright and use information](https://www.nbb.be/en/disclaimer-and-legal-information/copyright-and-use-information): the information "may be distributed or reproduced, provided the integrity and accuracy thereof are maintained and the NBB is acknowledged as the source".
- **Conditions:**
  - Credit the NBB and keep values exact.
  - Anyone who sells the data must first tell buyers it is free on nbb.be. The data file's notice passes this on to apps.
  - Still to check when the first file is fetched: an older page called the BICs in the list "for exploratory reasons only".
- **Gives us:** Belgian bank codes, names and BICs.
- **Status:** approved by the user, 2026-12-18.

**Banco de España's register of entities**
- **Where:** [the register](https://www.bde.es/wbe/es/punto-informacion/contenidos/registros/registros-entidades/), in XLSX.
- **Licence:** the [aviso legal](https://www.bde.es/wbe/es/pie/aviso-legal/). Its information may be distributed if done "fielmente, sin manipular ni alterar los contenidos" (faithfully, without altering the content), always citing the Banco de España.
- **Conditions:**
  - Credit the Banco de España and keep values exact.
  - Anyone who sells the data must tell buyers it is free from bde.es.
  - The terms can change, so the data build checks them again each year.
  - Still to check: that the file carries the four-digit entity code that Spanish IBANs use.
- **Gives us:** Spanish entity codes and names.
- **Status:** approved by the user, 2026-12-18.

**Reserve Bank of India's IFSC list**
- **Where:** [the RBI's bank-wise IFSC list](https://www.rbi.org.in/Scripts/bs_viewcontent.aspx?Id=2009), one XLSX per bank, updated monthly.
- **Licence:** the RBI's [copyright policy](https://www.rbi.org.in/Scripts/Disclaimer.aspx): its material "may be reproduced accurately and without modification, subject to appropriate acknowledgement of the RBI as the source".
- **Conditions:**
  - Credit the RBI, keep values exact and imply no endorsement.
  - Commercial use is neither allowed nor forbidden in so many words.
  - The RBI asks for permission before deep links, so the docs name the RBI without linking deep into its site.
- **Gives us:** Indian IFSCs with bank, branch and town.
- **Can't be fetched automatically (found 2026-12-18):** rbi.org.in answers automated downloads with a bot check, a picture code to type. We don't get around bot checks, so the monthly build leaves India out. Asking the RBI for a way to fetch the list, or finding another approved source, would bring it back.
- **Not the razorpay/ifsc dataset:** it calls its data public domain, but the data is copied from the RBI, NPCI and banks' sites, so their terms still apply. We would read the RBI's files directly.
- **Status:** approved by the user, 2026-12-18.

**Banco de México's list of financial institutions**
- **Where:** [Banxico's list](https://www.banxico.org.mx/cep-scl/listaInstituciones.do), an HTML table of 5-digit codes and names. CLABEs use the last three digits.
- **Licence:** Banxico's [usage policy](https://www.banxico.org.mx/footer-es/salvedad-politicas-uso-banco-.html) gives a general authorisation for its information to be reproduced or used.
- **Conditions:** name the Banco de México as the source, with its web address, so others can check the data.
- **Gives us:** Mexican bank codes and names.
- **Status:** approved by the user, 2026-12-18.

### Not usable without the publisher's written permission

| Source | Why | Who to ask |
|---|---|---|
| Betaalvereniging Nederland's BIC list (Netherlands) | Its [disclaimer](https://www.betaalvereniging.nl/en/disclaimer/) grants use only for personal, non-commercial purposes, and forbids passing it on without prior written consent | Betaalvereniging Nederland |
| AusPayNet's BSB files (Australia) | Its website terms forbid reproducing, adapting or distributing material without prior written consent | AusPayNet |
| Payments NZ's bank branch register (New Zealand) | Its [terms](https://www.paymentsnz.co.nz/terms-of-use/) allow personal use only; anything else needs written permission | Payments NZ |
| BCRA's list of financial entities (Argentina) | Its [aviso legal](https://www.bcra.gob.ar/aviso-legal/) forbids commercial use without the BCRA's prior express authorisation | BCRA |
| PASA's material (South Africa) | Commercial use needs prior written permission. No public branch list was found; the list now comes from PayInc | PASA or PayInc |
| NIBSS's bank codes (Nigeria) | Its terms forbid copying its data without prior written permission | NIBSS |

Until one of these says yes, those countries stay at `confidence: format`, and missing banks get `bank_not_listed` as everywhere else.

### Unclear

- **SIX's Swiss Bank Master:** its record description says the information "may be used freely". SIX's general website terms forbid reproducing content. The dataset's own statement is the more specific one, but it doesn't mention redistribution. We'd want SIX to confirm in writing.
- **Kenya:** the Kenya Bankers Association's branch code PDF says "All Rights Reserved" and gives no reuse terms. The Central Bank of Kenya's site blocked automated reading, so its terms are unread.
- **Nigeria, Central Bank of Nigeria:** its terms allow copying with credit and without changes, but no current list of NUBAN bank codes was found on its site.
