//! What a check says about an input. The same in PHP, Rust and Go: see docs/answers.md.

use serde::Serialize;

/// How far a valid answer is confirmed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    /// The format and every check digit are right. No open list confirms the bank.
    Format,
    /// The bank was found in a list.
    Bank,
    /// The branch was found in a list.
    Branch,
}

impl Confidence {
    /// Every confidence, in the order of e2e/codes.json.
    pub const ALL: &[Confidence] = &[Confidence::Format, Confidence::Bank, Confidence::Branch];
}

/// Why an input isn't valid, or can't become valid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    Empty,
    BadCharacters,
    UnknownCountry,
    UnsupportedCountry,
    BadLength,
    BadFormat,
    BadCheckDigits,
    BadNationalCheckDigits,
}

impl Reason {
    /// Every reason, in the order of e2e/codes.json.
    pub const ALL: &[Reason] = &[
        Reason::Empty,
        Reason::BadCharacters,
        Reason::UnknownCountry,
        Reason::UnsupportedCountry,
        Reason::BadLength,
        Reason::BadFormat,
        Reason::BadCheckDigits,
        Reason::BadNationalCheckDigits,
    ];
}

/// Something to tell the user without blocking them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Warning {
    /// The bank or branch isn't in the list in use. It may be new since the list's date.
    BankNotListed,
    /// A BIC used only for testing.
    TestBic,
    /// A BIC of a passive participant, which isn't connected to SWIFT directly.
    PassiveBic,
    /// A UK account number that couldn't be checked against its sort code: there is no copy of
    /// Vocalink's rules, or they don't cover it.
    AccountNotChecked,
}

impl Warning {
    /// Every warning, in the order of e2e/codes.json.
    pub const ALL: &[Warning] =
        &[Warning::BankNotListed, Warning::TestBic, Warning::PassiveBic, Warning::AccountNotChecked];
}

/// The bank or branch a list has for the input. Any part the list doesn't give is `None`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct BankDetails {
    pub name: Option<String>,
    pub bic: Option<String>,
    pub branch: Option<String>,
    pub address: Option<String>,
    pub city: Option<String>,
}

/// The list that confirmed an answer, and that list's date (YYYY-MM-DD).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Source {
    pub name: String,
    pub date: String,
}

/// What a check says about an input.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Answer {
    pub scheme: String,
    pub valid: bool,
    pub complete: bool,
    pub can_complete: bool,
    pub expected_length: Option<usize>,
    pub formatted: String,
    pub electronic: String,
    pub country: Option<String>,
    pub confidence: Option<Confidence>,
    pub bank: Option<BankDetails>,
    pub source: Option<Source>,
    pub stale: bool,
    pub reason: Option<Reason>,
    pub warnings: Vec<Warning>,
}
