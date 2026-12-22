//! Which fields a form needs to send money to a country, and the check each field goes through.

use std::collections::HashMap;
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

use crate::iban;
use crate::input::COUNTRIES;

/// One field a payment form needs, such as the IBAN, and the check it goes through.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Requirement {
    /// `iban`, `bic`, `bank_code` or `account_number`.
    pub field: String,
    /// `iban`, `bic` or one of [`crate::routing::schemes`]; `None` when this crate can't check it.
    pub scheme: Option<String>,
    pub required: bool,
}

#[derive(Deserialize)]
struct National {
    field: String,
    scheme: String,
    required: bool,
}

#[derive(Deserialize)]
struct Data {
    iban_territories: HashMap<String, String>,
    sepa: Vec<String>,
    national: HashMap<String, Vec<National>>,
}

static DATA: LazyLock<Data> =
    LazyLock::new(|| serde_json::from_str(include_str!("../requirements.json")).expect("requirements.json"));

fn requirement(field: &str, scheme: Option<&str>, required: bool) -> Requirement {
    Requirement { field: field.into(), scheme: scheme.map(Into::into), required }
}

/// The fields needed to send money to the country from abroad: an IBAN (and a BIC outside SEPA)
/// where the country has IBANs, otherwise a BIC, an account number and any national bank code.
/// `None` if there is no such country.
#[must_use]
pub fn international(country: &str) -> Option<Vec<Requirement>> {
    // Country codes come from a list the app shows, so only a missing shift is forgiven.
    let code = country.to_ascii_uppercase();
    if code.len() != 2 || !COUNTRIES.contains(code.as_str()) {
        return None;
    }

    // A territory that uses another country's IBANs, such as Jersey's GB IBANs, needs an IBAN too.
    if iban::has_country(&code) || DATA.iban_territories.contains_key(&code) {
        return Some(vec![
            requirement("iban", Some("iban"), true),
            // Within SEPA the IBAN alone is enough to send money; elsewhere banks also want the BIC.
            requirement("bic", Some("bic"), !DATA.sepa.contains(&code)),
        ]);
    }

    let mut fields = vec![requirement("bic", Some("bic"), true)];
    let mut account = requirement("account_number", None, true);
    for national in DATA.national.get(&code).into_iter().flatten() {
        if national.field == "account_number" {
            // Where the national number is the account number, such as Mexico's CLABE, it takes its place.
            account = requirement("account_number", Some(&national.scheme), true);
        } else {
            fields.push(requirement(&national.field, Some(&national.scheme), national.required));
        }
    }
    fields.push(account);
    Some(fields)
}
