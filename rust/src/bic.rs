//! Checks BICs, also called SWIFT codes (ISO 9362), finished or still being typed.

use crate::input::{self, COUNTRIES};
use crate::{Answer, Confidence, Reason, Warning};

/// Checks a BIC, finished or still being typed.
pub fn check(input: &str) -> Answer {
    let mut answer = shape(input);
    crate::data::add_bic(&mut answer);
    answer
}

/// The answer from the BIC's format alone.
fn shape(input: &str) -> Answer {
    let electronic = input::electronic(input);
    let length = electronic.chars().count();
    let mut answer = Answer {
        scheme: "bic".into(),
        valid: false,
        complete: false,
        can_complete: true,
        // 8 characters, or 11 once a branch is being typed.
        expected_length: Some(if length <= 8 { 8 } else { 11 }),
        // Printed in its parts: institution, country, location and, if there is one, the branch,
        // which takes whatever is left.
        formatted: input::grouped(&electronic, &[4, 2, 2, usize::MAX]),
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
    if length > 11 {
        return stop(answer, Reason::BadLength);
    }
    let bytes = electronic.as_bytes();
    // The country code is two letters.
    if bytes.iter().take(6).skip(4).any(u8::is_ascii_digit) {
        return stop(answer, Reason::BadFormat);
    }
    if length >= 6 {
        let country = &electronic[4..6];
        if !COUNTRIES.contains(country) {
            return stop(answer, Reason::UnknownCountry);
        }
        answer.country = Some(country.to_owned());
    }
    if length >= 8 {
        match bytes[7] {
            b'0' => answer.warnings.push(Warning::TestBic),
            b'1' => answer.warnings.push(Warning::PassiveBic),
            _ => {}
        }
    }
    if length == 8 || length == 11 {
        answer.valid = true;
        answer.complete = true;
        answer.confidence = Some(Confidence::Format);
    }
    answer
}
