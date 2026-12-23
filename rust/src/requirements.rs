//! Which fields a form needs to send money to a country, or to collect money from an account there,
//! and the check each field goes through.

use std::collections::HashMap;
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

use crate::iban;
use crate::input::COUNTRIES;

/// One field a payment form needs, such as the IBAN, and the check it goes through.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Requirement {
    /// `iban`, `bic`, `bank_code`, `account_number`, `account_holder` or `account_type`.
    pub field: String,
    /// `iban`, `bic` or one of [`crate::routing::schemes`]; `None` when this crate can't check it.
    pub scheme: Option<String>,
    pub required: bool,
    /// The only values the field may take, such as `checking` and `savings`; `None` when it is free text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub values: Option<Vec<String>>,
}

#[derive(Deserialize)]
struct Collected {
    field: String,
    scheme: Option<String>,
    required: bool,
    values: Option<Vec<String>>,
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
    collection: HashMap<String, Vec<Collected>>,
}

static DATA: LazyLock<Data> =
    LazyLock::new(|| serde_json::from_str(include_str!("../requirements.json")).expect("requirements.json"));

fn requirement(field: &str, scheme: Option<&str>, required: bool) -> Requirement {
    Requirement { field: field.into(), scheme: scheme.map(Into::into), required, values: None }
}

/// The fields needed to collect money from a payer's account in the country, such as by direct
/// debit: the name on the account, then the IBAN where the country's debits use IBANs, otherwise its
/// national bank code, the account number and, where the debit needs it, the account type. Mandate
/// and compliance details are left to the rail the app uses. `None` if there is no such country, or
/// this crate has no data for it.
#[must_use]
pub fn collection(country: &str) -> Option<Vec<Requirement>> {
    // Country codes come from a list the app shows, so only a missing shift is forgiven.
    let code = country.to_ascii_uppercase();
    if code.len() != 2 || !COUNTRIES.contains(code.as_str()) {
        return None;
    }

    // Every debit names the account's holder, whatever the rail.
    let mut fields = vec![requirement("account_holder", None, true)];
    if let Some(national) = DATA.collection.get(&code) {
        // Countries whose debits ask for national details, such as the UK's sort code, even where IBANs exist.
        fields.extend(national.iter().map(|field| Requirement {
            field: field.field.clone(),
            scheme: field.scheme.clone(),
            required: field.required,
            values: field.values.clone(),
        }));
        return Some(fields);
    }
    if iban::has_country(&code) || DATA.iban_territories.contains_key(&code) {
        fields.push(requirement("iban", Some("iban"), true));
        return Some(fields);
    }
    None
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
