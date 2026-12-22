//! How every check reads what was typed, the same in PHP, Rust and Go.

use std::collections::HashSet;
use std::sync::LazyLock;

/// The two-letter ISO 3166-1 country codes, plus XK for Kosovo, from laravel-country-utils.
pub(crate) static COUNTRIES: LazyLock<HashSet<&'static str>> =
    LazyLock::new(|| laravel_country_utils::all().iter().map(|country| country.iso2.as_str()).collect());

/// The input without spaces, with a to z as capitals. Spaces are Unicode's White_Space characters,
/// such as the no-break space that copying from a page brings. Any letter outside a to z stays as
/// it is: it is never part of bank details.
pub(crate) fn electronic(input: &str) -> String {
    electronic_with(input, false)
}

/// The same, also leaving out hyphens if asked: national numbers are often written with them, such
/// as a UK sort code 20-00-00.
pub(crate) fn electronic_with(input: &str, hyphens: bool) -> String {
    input.chars().filter(|&c| !c.is_whitespace() && !(hyphens && c == '-')).map(|c| c.to_ascii_uppercase()).collect()
}

/// The input cut into parts of the given lengths, counted in characters, joined by spaces. The last
/// length repeats for whatever is left.
pub(crate) fn grouped(text: &str, lengths: &[usize]) -> String {
    grouped_with(text, " ", lengths)
}

/// The same with another separator.
pub(crate) fn grouped_with(text: &str, separator: &str, lengths: &[usize]) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut parts = Vec::new();
    let mut rest = &chars[..];
    let mut i = 0;
    while !rest.is_empty() {
        let n = lengths[i.min(lengths.len() - 1)].min(rest.len());
        parts.push(rest[..n].iter().collect::<String>());
        rest = &rest[n..];
        i += 1;
    }
    parts.join(separator)
}

pub(crate) fn only_letters_and_digits(text: &str) -> bool {
    text.bytes().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
}
