//! Checks IBANs, SWIFT/BIC codes and national routing numbers, with the same answers as the PHP and
//! Go packages.

mod answer;
pub mod bic;
pub mod data;
pub mod iban;
mod input;
mod national;
pub mod requirements;
pub mod routing;

pub use answer::{Answer, BankDetails, Confidence, Reason, Source, Warning};
