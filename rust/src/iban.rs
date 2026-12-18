//! Checks IBANs (ISO 13616), finished or still being typed.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use serde::Deserialize;

use crate::{Answer, Confidence, Reason};

#[derive(Deserialize)]
struct Layout {
    length: usize,
    bban: String,
    national: Option<String>,
}

static LAYOUTS: LazyLock<HashMap<String, Layout>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../iban.json")).expect("iban.json"));

static COUNTRIES: LazyLock<HashSet<String>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../countries.json")).expect("countries.json"));

/// Checks an IBAN, finished or still being typed.
pub fn check(input: &str) -> Answer {
    // Unicode's White_Space characters are spaces, such as the no-break space that copying from a
    // page brings. Only a to z become capitals: any other letter is never part of an IBAN.
    let electronic: String = input.chars().filter(|c| !c.is_whitespace()).map(|c| c.to_ascii_uppercase()).collect();
    let chars: Vec<char> = electronic.chars().collect();
    let formatted = chars.chunks(4).map(|group| group.iter().collect::<String>()).collect::<Vec<_>>().join(" ");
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
    if !electronic.bytes().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) {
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
    if bytes.len() < layout.length {
        return answer;
    }

    answer.complete = true;
    // Check digits run from 02 to 98, so 00, 01 and 99 are wrong even where the remainder is 1.
    let digits = (bytes[2] - b'0') * 10 + (bytes[3] - b'0');
    if !(2..=98).contains(&digits) || remainder(bytes) != 1 {
        return stop(answer, Reason::BadCheckDigits);
    }
    if let Some(rule) = &layout.national
        && !crate::national::check(rule, &bytes[4..])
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
