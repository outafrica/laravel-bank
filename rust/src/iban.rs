//! Checks IBANs (ISO 13616), finished or still being typed.

use std::collections::HashMap;
use std::sync::LazyLock;

use serde::Deserialize;

use crate::input::{self, COUNTRIES};
use crate::{Answer, Confidence, Reason};

#[derive(Deserialize)]
struct Layout {
    length: usize,
    bban: String,
    national: Option<String>,
}

static LAYOUTS: LazyLock<HashMap<String, Layout>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../iban.json")).expect("iban.json"));

/// Whether the country has IBANs of its own, such as `DE`.
pub(crate) fn has_country(code: &str) -> bool {
    LAYOUTS.contains_key(code)
}

/// Checks an IBAN, finished or still being typed.
pub fn check(input: &str) -> Answer {
    let mut answer = shape(input);
    crate::data::add_bank(&mut answer, "iban");
    answer
}

/// The answer from the IBAN's format and check digits alone.
fn shape(input: &str) -> Answer {
    let electronic = input::electronic(input);
    let formatted = input::grouped(&electronic, &[4]);
    let mut answer = Answer {
        scheme: "iban".into(),
        valid: false,
        complete: false,
        can_complete: true,
        expected_length: None,
        formatted,
        electronic: electronic.clone(),
        country: None,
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
        answer
    };

    if electronic.is_empty() {
        answer.reason = Some(Reason::Empty);
        return answer;
    }
    if !input::only_letters_and_digits(&electronic) {
        return stop(answer, Reason::BadCharacters);
    }
    let bytes = electronic.as_bytes();
    if bytes.iter().take(2).any(u8::is_ascii_digit) {
        return stop(answer, Reason::BadFormat);
    }
    if bytes.len() < 2 {
        return answer;
    }

    let country = &electronic[..2];
    if !COUNTRIES.contains(country) {
        return stop(answer, Reason::UnknownCountry);
    }
    answer.country = Some(country.to_owned());
    let Some(layout) = LAYOUTS.get(country) else { return stop(answer, Reason::UnsupportedCountry) };
    answer.expected_length = Some(layout.length);
    if bytes.len() > layout.length {
        return stop(answer, Reason::BadLength);
    }
    let pattern = format!("nn{}", kinds(&layout.bban));
    if !bytes[2..].iter().zip(pattern.bytes()).all(|(&c, kind)| fits(kind, c)) {
        return stop(answer, Reason::BadFormat);
    }
    answer.complete = bytes.len() == layout.length;
    // Check digits run from 02 to 98, so 00, 01 and 99 are wrong even where the remainder is 1.
    // That is known as soon as both are typed.
    if bytes.len() >= 4 && !(2..=98).contains(&((bytes[2] - b'0') * 10 + (bytes[3] - b'0'))) {
        return stop(answer, Reason::BadCheckDigits);
    }
    if !answer.complete {
        return answer;
    }
    if remainder(bytes) != 1 {
        return stop(answer, Reason::BadCheckDigits);
    }
    if let Some(rule) = &layout.national
        && !crate::national::check(rule, &bytes[4..])
    {
        return stop(answer, Reason::BadNationalCheckDigits);
    }
    // A UK IBAN holds a sort code and account number, which Vocalink's rules check when the app has
    // a copy (docs/uk-modulus.md).
    if country == "GB"
        && let (Some(sort_code), Some(account)) = (electronic.get(8..14), electronic.get(14..22))
        && crate::data::check_uk_account(sort_code, account).is_some_and(|(passes, _)| !passes)
    {
        return stop(answer, Reason::BadNationalCheckDigits);
    }
    answer.valid = true;
    answer.confidence = Some(Confidence::Format);
    answer
}

/// The IBAN with its first four characters moved to the end, letters as numbers (A is 10), modulo
/// 97, one digit at a time so it never needs big numbers.
fn remainder(iban: &[u8]) -> u32 {
    iban[4..].iter().chain(&iban[..4]).fold(0, |remainder, &c| {
        if c.is_ascii_uppercase() {
            (remainder * 100 + u32::from(c - b'A') + 10) % 97
        } else {
            (remainder * 10 + u32::from(c - b'0')) % 97
        }
    })
}

/// "a4 n6" becomes "aaaannnnnn".
fn kinds(bban: &str) -> String {
    bban.split_whitespace().map(|part| part[..1].repeat(part[1..].parse().expect("a count"))).collect()
}

fn fits(kind: u8, c: u8) -> bool {
    match kind {
        b'n' => c.is_ascii_digit(),
        b'a' => c.is_ascii_uppercase(),
        _ => true,
    }
}
