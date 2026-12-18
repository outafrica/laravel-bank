//! Checks national bank numbers, such as US routing numbers and UK sort codes, finished or still
//! being typed.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde::Deserialize;

use crate::input;
use crate::{Answer, Confidence, Reason, Source, Warning};

#[derive(Deserialize)]
struct Scheme {
    country: String,
    layout: String,
    groups: Vec<usize>,
    separator: String,
    check: Option<String>,
}

static SCHEMES: LazyLock<BTreeMap<String, Scheme>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../schemes.json")).expect("schemes.json"));

/// The schemes that can be checked, such as `us_aba` and `gb_sort_code`.
pub fn schemes() -> Vec<&'static str> {
    SCHEMES.keys().map(String::as_str).collect()
}

/// There is no bank number scheme with that name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownScheme(pub String);

impl std::fmt::Display for UnknownScheme {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "no bank number scheme called {}", self.0)
    }
}

impl std::error::Error for UnknownScheme {}

/// Checks a national bank number, finished or still being typed.
///
/// # Errors
///
/// [`UnknownScheme`] if there is no scheme called `scheme`.
pub fn check(scheme: &str, input: &str) -> Result<Answer, UnknownScheme> {
    let mut answer = shape(scheme, input)?;
    crate::data::add_bank(&mut answer, scheme);
    Ok(answer)
}

/// The answer from the number's format and check digits alone.
fn shape(scheme: &str, input: &str) -> Result<Answer, UnknownScheme> {
    let spec = SCHEMES.get(scheme).ok_or_else(|| UnknownScheme(scheme.to_owned()))?;
    let places = places(&spec.layout);
    let electronic = input::electronic_with(input, true);
    let mut answer = Answer {
        scheme: scheme.into(),
        valid: false,
        complete: false,
        can_complete: true,
        expected_length: Some(places.len()),
        formatted: input::grouped_with(&electronic, &spec.separator, &spec.groups),
        electronic: electronic.clone(),
        country: Some(spec.country.clone()),
        confidence: None,
        bank: None,
        source: None,
        stale: false,
        reason: None,
        warnings: Vec::new(),
    };
    let stop = |mut answer: Answer, reason| {
        answer.can_complete = false;
        answer.reason = Some(reason);
        Ok(answer)
    };

    if electronic.is_empty() {
        answer.reason = Some(Reason::Empty);
        return Ok(answer);
    }
    if !input::only_letters_and_digits(&electronic) {
        return stop(answer, Reason::BadCharacters);
    }
    if electronic.len() > places.len() {
        return stop(answer, Reason::BadLength);
    }
    if !electronic.bytes().zip(&places).all(|(c, place)| fits(place, c)) {
        return stop(answer, Reason::BadFormat);
    }
    if electronic.len() < places.len() {
        return Ok(answer);
    }
    answer.complete = true;
    if spec.check.as_deref() == Some("uk_modulus") {
        return Ok(uk_account(answer));
    }
    if let Some(rule) = &spec.check
        && !check_digits(rule, electronic.as_bytes())
    {
        return stop(answer, Reason::BadCheckDigits);
    }
    answer.valid = true;
    answer.confidence = Some(Confidence::Format);
    Ok(answer)
}

/// A complete UK sort code and account number, checked with Vocalink's rules when the app has a
/// copy (docs/uk-modulus.md).
fn uk_account(mut answer: Answer) -> Answer {
    let (sort_code, account) = answer.electronic.split_at(6);
    match crate::data::check_uk_account(sort_code, account) {
        None => {
            answer.valid = true;
            answer.confidence = Some(Confidence::Format);
            answer.warnings.push(Warning::AccountNotChecked);
        }
        Some((passes, date)) => {
            answer.valid = passes;
            answer.can_complete = passes;
            answer.confidence = passes.then_some(Confidence::Format);
            answer.stale = crate::data::stale(&date);
            answer.source = Some(Source { name: crate::data::VOCALINK_SOURCE.into(), date });
            answer.reason = (!passes).then_some(Reason::BadCheckDigits);
        }
    }
    answer
}

/// `a4 0 c6` becomes a, a, a, a, 0, c, ...: a kind of character (n a digit, a a letter, c
/// either), or the one character that must be there.
fn places(layout: &str) -> Vec<&str> {
    layout
        .split(' ')
        .flat_map(|part| match &part[..1] {
            kind @ ("n" | "a" | "c") => vec![kind; part[1..].parse().expect("a count")],
            _ => vec![part],
        })
        .collect()
}

fn fits(place: &str, c: u8) -> bool {
    match place {
        "n" => c.is_ascii_digit(),
        "a" => c.is_ascii_uppercase(),
        "c" => true,
        _ => place.as_bytes() == [c],
    }
}

fn check_digits(rule: &str, number: &[u8]) -> bool {
    let d = |i: usize| u32::from(number[i] - b'0');
    let weighted = |from: usize, count: usize, weights: &[u32]| -> u32 {
        (0..count).map(|i| d(from + i) * weights[i % weights.len()]).sum()
    };
    match rule {
        // 3, 7 and 1 times the digits in turn add up to a multiple of 10.
        "aba" => weighted(0, 9, &[3, 7, 1]) % 10 == 0,
        // The last digit makes the units of 3, 7 and 1 times the digits add up to a multiple of 10.
        "clabe" => {
            let sum: u32 = (0..17).map(|i| d(i) * [3, 7, 1][i % 3] % 10).sum();
            d(17) == (10 - sum % 10) % 10
        }
        // Two blocks, each ending in a check digit.
        "cbu" => {
            d(7) == (10 - weighted(0, 7, &[7, 1, 3, 9]) % 10) % 10
                && d(21) == (10 - weighted(8, 13, &[3, 9, 7, 1]) % 10) % 10
        }
        _ => panic!("no check digit rule called {rule}"),
    }
}
