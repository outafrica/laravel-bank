//! Checks IBANs, SWIFT/BIC codes and national routing numbers, with the same answers as the PHP and
//! Go packages.

mod answer;
pub mod iban;
mod national;

pub use answer::{Answer, BankDetails, Confidence, Reason, Source, Warning};
