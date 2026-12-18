//! Each country's own check digits inside the national part of an IBAN (the BBAN). The rules are
//! named in iban.json; docs/data-sources.md says where each comes from.

const FRENCH_LETTERS: &[u8; 26] = b"12345678912345678923456789";

const ITALIAN_ODD: [u32; 26] =
    [1, 0, 5, 7, 9, 13, 15, 17, 19, 21, 2, 4, 18, 20, 11, 3, 6, 8, 12, 14, 16, 10, 22, 25, 24, 23];

/// Whether the BBAN's own check digits are right, by the rule `iban.json` names for its country.
pub(crate) fn check(rule: &str, bban: &[u8]) -> bool {
    let n = bban.len();
    match rule {
        "belgium" => number(&bban[10..12]) == Some(mod_digits(&bban[..10], 97)).filter(|&r| r != 0).unwrap_or(97),
        "mod97" => number(&bban[n - 2..]) == 98 - mod_digits(&[base36(&bban[..n - 2]), b"00".to_vec()].concat(), 97),
        "mod97_97" => number(&bban[n - 2..]) == 97 - mod_digits(&[base36(&bban[..n - 2]), b"00".to_vec()].concat(), 97),
        "france" => {
            let sum = 89 * number(&bban[0..5]) + 15 * number(&bban[5..10]) + 3 * mod_digits(&french(&bban[10..21]), 97);
            number(&bban[21..23]) == 97 - sum % 97
        }
        "spain" => {
            number(&bban[8..9]) == spain(&[b"00", &bban[0..8]].concat()) && number(&bban[9..10]) == spain(&bban[10..20])
        }
        "italy" => {
            let sum: u32 = bban[1..23]
                .iter()
                .enumerate()
                .map(|(i, &c)| {
                    let n = if c.is_ascii_digit() { u32::from(c - b'0') } else { u32::from(c - b'A') };
                    if i % 2 == 0 { ITALIAN_ODD[n as usize] } else { n }
                })
                .sum();
            u32::from(bban[0]) == u32::from(b'A') + sum % 26
        }
        // A check digit of 10 can't be written, so no right account number needs one.
        "norway" => {
            let digit = 11 - weighted(&bban[..10], &[5, 4, 3, 2, 7, 6, 5, 4, 3, 2], 11);
            digit != 10 && number(&bban[10..11]) == digit % 11
        }
        "poland" => number(&bban[7..8]) == (10 - weighted(&bban[..7], &[3, 9, 7, 1, 3, 9, 7], 10)) % 10,
        "czech" => {
            weighted(&bban[4..10], &[10, 5, 8, 4, 2, 1], 11) == 0
                && weighted(&bban[10..20], &[6, 3, 7, 9, 10, 5, 8, 4, 2, 1], 11) == 0
        }
        "estonia" => {
            let reversed: Vec<u8> = bban[2..15].iter().rev().copied().collect();
            number(&bban[15..16]) == (10 - weighted(&reversed, &[7, 3, 1, 7, 3, 1, 7, 3, 1, 7, 3, 1, 7], 10)) % 10
        }
        "finland" => number(&bban[13..14]) == luhn(&bban[..13]),
        "iceland" => number(&bban[20..21]) == (11 - weighted(&bban[12..20], &[3, 2, 7, 6, 5, 4, 3, 2], 11)) % 11,
        _ => panic!("no national check digit rule called {rule}"),
    }
}

/// A few digits read as a number.
fn number(digits: &[u8]) -> u32 {
    digits.iter().fold(0, |n, &c| n * 10 + u32::from(c - b'0'))
}

/// A long number, written as digits, modulo `by`, one digit at a time.
fn mod_digits(digits: &[u8], by: u32) -> u32 {
    digits.iter().fold(0, |r, &c| (r * 10 + u32::from(c - b'0')) % by)
}

/// Digits as themselves, letters as numbers from A = 10.
fn base36(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() * 2);
    for &c in text {
        if c.is_ascii_digit() {
            out.push(c);
        } else {
            let n = c - b'A' + 10;
            out.extend([b'0' + n / 10, b'0' + n % 10]);
        }
    }
    out
}

/// Letters as digits, as French account numbers count them: A to I as 1 to 9, J to R as 1 to 9, S
/// to Z as 2 to 9.
fn french(text: &[u8]) -> Vec<u8> {
    text.iter().map(|&c| if c.is_ascii_digit() { c } else { FRENCH_LETTERS[usize::from(c - b'A')] }).collect()
}

fn weighted(digits: &[u8], weights: &[u32], by: u32) -> u32 {
    digits.iter().zip(weights).map(|(&c, w)| u32::from(c - b'0') * w).sum::<u32>() % by
}

fn spain(digits: &[u8]) -> u32 {
    match 11 - weighted(digits, &[1, 2, 4, 8, 5, 10, 9, 7, 3, 6], 11) {
        11 => 0,
        10 => 1,
        n => n,
    }
}

fn luhn(digits: &[u8]) -> u32 {
    let sum: u32 = digits
        .iter()
        .rev()
        .enumerate()
        .map(|(i, &c)| {
            let d = u32::from(c - b'0') * if i % 2 == 0 { 2 } else { 1 };
            d / 10 + d % 10
        })
        .sum();
    (10 - sum % 10) % 10
}
