//! The cases in e2e/ that PHP and Go must pass too.

use laravel_bank::{Answer, BankDetails, Confidence, Reason, Source, Warning};
use serde::Deserialize;
use serde_json::Value;

fn read<T: for<'de> Deserialize<'de>>(name: &str) -> Option<T> {
    let path = format!("{}/../e2e/{name}", env!("CARGO_MANIFEST_DIR"));
    // Only the repository has e2e/; a published crate doesn't.
    let text = std::fs::read_to_string(path).ok()?;
    Some(serde_json::from_str(&text).unwrap())
}

#[derive(Deserialize)]
struct Codes {
    fields: Vec<String>,
    bank: Vec<String>,
    source: Vec<String>,
    confidence: Vec<String>,
    reasons: Vec<String>,
    warnings: Vec<String>,
}

fn codes<T: serde::Serialize>(values: &[T]) -> Vec<String> {
    values.iter().map(|value| serde_json::to_value(value).unwrap().as_str().unwrap().to_owned()).collect()
}

fn keys(value: &Value) -> Vec<String> {
    value.as_object().unwrap().keys().cloned().collect()
}

#[test]
fn it_knows_exactly_the_shared_codes() {
    let Some(want) = read::<Codes>("codes.json") else { return };
    assert_eq!(codes(Confidence::ALL), want.confidence);
    assert_eq!(codes(Reason::ALL), want.reasons);
    assert_eq!(codes(Warning::ALL), want.warnings);
}

#[test]
fn an_answer_has_exactly_the_shared_fields() {
    let Some(want) = read::<Codes>("codes.json") else { return };
    let answer = Answer {
        scheme: "iban".into(),
        valid: true,
        complete: true,
        can_complete: true,
        expected_length: Some(22),
        formatted: "GB82 WEST 1234 5698 7654 32".into(),
        electronic: "GB82WEST12345698765432".into(),
        country: Some("GB".into()),
        confidence: Some(Confidence::Bank),
        bank: Some(BankDetails {
            name: Some("A bank".into()),
            bic: Some("WESTGB2L".into()),
            branch: None,
            address: None,
            city: Some("London".into()),
        }),
        source: Some(Source { name: "A list".into(), date: "2026-12-01".into() }),
        stale: false,
        reason: None,
        warnings: vec![Warning::TestBic],
    };
    let value = serde_json::to_value(&answer).unwrap();
    assert_eq!(keys(&value), want.fields);
    assert_eq!(keys(&value["bank"]), want.bank);
    assert_eq!(keys(&value["source"]), want.source);
    assert_eq!(value["confidence"], "bank");
    assert_eq!(value["reason"], Value::Null);
    assert_eq!(value["warnings"], serde_json::json!(["test_bic"]));
}

#[derive(Deserialize)]
struct Case {
    input: String,
    expect: serde_json::Map<String, Value>,
    #[serde(default)]
    note: String,
}

/// Compares each answer with the fields its case names.
fn check_cases(scheme: &str, check: impl Fn(&str) -> Answer) {
    let Some(cases) = read::<Vec<Case>>(&format!("cases/{scheme}.json")) else { return };
    assert!(!cases.is_empty());
    let mut wrong = Vec::new();
    for case in cases {
        let got = serde_json::to_value(check(&case.input)).unwrap();
        for (field, want) in &case.expect {
            if &got[field] != want {
                wrong.push(format!("{:?} ({}): {field} is {}, want {want}", case.input, case.note, got[field]));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn ibans_are_answered_as_the_shared_cases_say() {
    check_cases("iban", laravel_bank::iban::check);
}

#[test]
fn bics_are_answered_as_the_shared_cases_say() {
    check_cases("bic", laravel_bank::bic::check);
}

#[test]
fn national_numbers_are_answered_as_the_shared_cases_say() {
    let schemes: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(include_str!("../schemes.json")).unwrap();
    assert_eq!(schemes.keys().map(String::as_str).collect::<Vec<_>>(), laravel_bank::routing::schemes());
    for scheme in laravel_bank::routing::schemes() {
        check_cases(scheme, |input| laravel_bank::routing::check(scheme, input).unwrap());
    }
}

#[test]
fn an_unknown_scheme_is_an_error() {
    assert!(laravel_bank::routing::check("xx_nothing", "1").is_err());
}

#[test]
fn the_fields_to_collect_from_each_country_are_as_the_shared_cases_say() {
    let Some(cases) = read::<Vec<Value>>("cases/collections.json") else { return };
    assert!(!cases.is_empty());
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|case| {
            let country = case["country"].as_str().unwrap();
            let got = serde_json::to_value(laravel_bank::requirements::collection(country)).unwrap();
            (got != case["expect"]).then(|| format!("{country:?}: {got}, want {}", case["expect"]))
        })
        .collect();
    assert_eq!(wrong, Vec::<String>::new());
}

#[test]
fn the_fields_for_each_country_are_as_the_shared_cases_say() {
    let Some(cases) = read::<Vec<Value>>("cases/requirements.json") else { return };
    assert!(!cases.is_empty());
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|case| {
            let country = case["country"].as_str().unwrap();
            let got = serde_json::to_value(laravel_bank::requirements::international(country)).unwrap();
            (got != case["expect"]).then(|| format!("{country:?}: {got}, want {}", case["expect"]))
        })
        .collect();
    assert_eq!(wrong, Vec::<String>::new());
}
