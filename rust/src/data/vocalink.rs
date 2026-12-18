//! UK sort codes and account numbers checked with Vocalink's modulus rules, from whichever copy of
//! Vocalink's files the app has, and the update that fetches them. See docs/uk-modulus.md.

use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::Path;
use std::time::UNIX_EPOCH;

use serde::Serialize;
use serde_json::Value;

use super::{UpdateError, VocalinkUpdated, date, today, unique};

/// The name of the source in an answer checked with the rules.
pub(crate) const SOURCE: &str = "Vocalink modulus checking";
/// The most a file of Vocalink's may hold.
pub(crate) const MAX_FILE: usize = 4 << 20;
/// The page that links to the files.
pub(crate) const PAGE: &str = "https://www.vocalink.com/tools/modulus-checking/";
const SITE: &str = "https://www.vocalink.com";
/// The share of the copy's lines a new weight table must keep.
#[cfg_attr(not(feature = "update"), allow(dead_code))]
const KEEP: f64 = 0.9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Method {
    Mod10,
    Mod11,
    Dblal,
}

/// A line of the weight table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Rule {
    pub(super) first: u32,
    pub(super) last: u32,
    pub(super) method: Method,
    pub(super) weights: [i64; 14],
    /// 0 for none.
    pub(super) exception: u8,
}

/// A copy of the rules: the weight table and the substitutions, and the copy's date.
#[derive(Debug)]
pub(crate) struct Copy {
    pub(crate) date: String,
    pub(super) rules: Vec<Rule>,
    pub(super) substitutes: HashMap<String, String>,
}

/// The downloaded copy, with the files' text.
pub(crate) struct Held {
    pub(crate) copy: Copy,
    valacdos: String,
    scsubtab: String,
}

fn six_digits(text: &str) -> bool {
    text.len() == 6 && text.bytes().all(|c| c.is_ascii_digit())
}

/// The fields of each line that isn't blank. Lines end with `\n` or `\r\n`; fields are separated by
/// spaces or tabs.
fn lines(text: &str) -> impl Iterator<Item = Vec<&str>> {
    text.split('\n')
        .map(|line| {
            line.trim_end_matches('\r')
                .trim_matches([' ', '\t'])
                .split([' ', '\t'])
                .filter(|field| !field.is_empty())
                .collect::<Vec<_>>()
        })
        .filter(|fields| !fields.is_empty())
}

/// Reads valacdos.txt; `None` if any line doesn't parse or there is none.
pub(crate) fn parse_rules(text: &str) -> Option<Vec<Rule>> {
    if text.len() > MAX_FILE {
        return None;
    }
    let mut rules = Vec::new();
    for fields in lines(text) {
        if !(fields.len() == 17 || fields.len() == 18)
            || !six_digits(fields[0])
            || !six_digits(fields[1])
            || fields[0] > fields[1]
        {
            return None;
        }
        let method = match fields[2] {
            "MOD10" => Method::Mod10,
            "MOD11" => Method::Mod11,
            "DBLAL" => Method::Dblal,
            _ => return None,
        };
        let mut weights = [0; 14];
        for (weight, field) in weights.iter_mut().zip(&fields[3..17]) {
            let digits = field.strip_prefix('-').unwrap_or(field);
            if !(1..=3).contains(&digits.len()) || !digits.bytes().all(|c| c.is_ascii_digit()) {
                return None;
            }
            *weight = field.parse().ok()?;
        }
        let mut exception = 0;
        if let Some(field) = fields.get(17) {
            if !(1..=2).contains(&field.len()) || !field.bytes().all(|c| c.is_ascii_digit()) {
                return None;
            }
            exception = field.parse().ok().filter(|e| (1..=14).contains(e))?;
        }
        rules.push(Rule { first: fields[0].parse().ok()?, last: fields[1].parse().ok()?, method, weights, exception });
    }
    (!rules.is_empty()).then_some(rules)
}

/// Reads scsubtab.txt; `None` if any line doesn't parse. It may be empty.
pub(crate) fn parse_substitutes(text: &str) -> Option<HashMap<String, String>> {
    if text.len() > MAX_FILE {
        return None;
    }
    let mut substitutes = HashMap::new();
    for fields in lines(text) {
        if fields.len() != 2 || !six_digits(fields[0]) || !six_digits(fields[1]) {
            return None;
        }
        substitutes.insert(fields[0].to_owned(), fields[1].to_owned());
    }
    Some(substitutes)
}

impl Copy {
    /// Whether the rules pass the 6-digit sort code and 8-digit account number; `None` when they
    /// can't say.
    pub(crate) fn check(&self, sort_code: &str, account: &str) -> Option<bool> {
        if !six_digits(sort_code) || account.len() != 8 || !account.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        let code: u32 = sort_code.parse().ok()?;
        let mine: Vec<&Rule> = self.rules.iter().filter(|r| r.first <= code && code <= r.last).take(2).collect();
        let first = mine.first()?;
        let digit = |i: usize| account.as_bytes()[i] - b'0';
        if mine.iter().any(|r| r.exception == 6) && (4..=8).contains(&digit(0)) && digit(6) == digit(7) {
            return None; // A foreign currency account, which the rules can't check.
        }
        let passes = |n: usize, account: &str| self.passes(mine[n], sort_code, account);
        Some(match first.exception {
            14 => passes(0, account) || (matches!(digit(7), 0 | 1 | 9) && passes(0, &format!("0{}", &account[..7]))),
            _ if mine.len() == 1 => passes(0, account),
            2 | 10 | 12 => passes(0, account) || passes(1, account),
            _ => passes(0, account) && passes(1, account),
        })
    }

    /// Whether one rule passes.
    fn passes(&self, rule: &Rule, sort_code: &str, account: &str) -> bool {
        let exception = rule.exception;
        let a = account.as_bytes();
        let (g, h) = (i64::from(a[6] - b'0'), i64::from(a[7] - b'0'));
        if exception == 3 && (a[2] == b'6' || a[2] == b'9') {
            return true;
        }
        let sort_code = match exception {
            5 => self.substitutes.get(sort_code).map_or(sort_code, String::as_str),
            8 => "090126",
            9 => "309634",
            _ => sort_code,
        };
        let mut weights = rule.weights;
        if (exception == 7 && g == 9) || (exception == 10 && (&a[..2] == b"09" || &a[..2] == b"99") && g == 9) {
            weights[..8].fill(0);
        }
        if exception == 2 && a[0] != b'0' {
            weights = if g == 9 {
                [0, 0, 0, 0, 0, 0, 0, 0, 8, 7, 10, 9, 3, 1]
            } else {
                [0, 0, 1, 2, 5, 3, 6, 4, 8, 7, 10, 9, 3, 1]
            };
        }
        let digits = sort_code.bytes().chain(account.bytes()).map(|c| i64::from(c - b'0'));
        let total: i64 = digits
            .zip(weights)
            .map(|(digit, weight)| {
                let product = digit * weight;
                if rule.method == Method::Dblal { digit_sum(product.unsigned_abs()) } else { product }
            })
            .sum();
        if rule.method == Method::Dblal {
            let rest = (total + if exception == 1 { 27 } else { 0 }).rem_euclid(10);
            return if exception == 5 { if rest == 0 { h == 0 } else { 10 - rest == h } } else { rest == 0 };
        }
        let rest = total.rem_euclid(if rule.method == Method::Mod10 { 10 } else { 11 });
        match exception {
            4 => rest == g * 10 + h,
            5 => {
                if rest == 0 {
                    g == 0
                } else {
                    rest != 1 && 11 - rest == g
                }
            }
            _ => rest == 0,
        }
    }
}

fn digit_sum(mut n: u64) -> i64 {
    let mut sum = 0;
    while n > 0 {
        sum += (n % 10) as i64;
        n /= 10;
    }
    sum
}

/// The downloaded copy in a bank data directory, or `None` if there is none that parses.
pub(crate) fn downloaded(dir: &Path) -> Option<Held> {
    let json: Value = serde_json::from_slice(&fs::read(dir.join("vocalink.json")).ok()?).ok()?;
    let date = json.get("date")?.as_str()?;
    let b = date.as_bytes();
    let dated = b.len() == 10
        && b.iter().enumerate().all(|(i, &c)| if i == 4 || i == 7 { c == b'-' } else { c.is_ascii_digit() });
    if json.get("format")?.as_u64() != Some(1) || !dated {
        return None;
    }
    let valacdos = json.get("valacdos")?.as_str()?;
    let scsubtab = json.get("scsubtab")?.as_str()?;
    let copy = Copy { date: date.to_owned(), rules: parse_rules(valacdos)?, substitutes: parse_substitutes(scsubtab)? };
    Some(Held { copy, valacdos: valacdos.to_owned(), scsubtab: scsubtab.to_owned() })
}

/// Up to `MAX_FILE + 1` bytes of a file; an empty text if it can't be read.
fn read_limited(path: &Path) -> Option<String> {
    let mut bytes = Vec::new();
    if let Ok(file) = fs::File::open(path) {
        let _ = file.take(MAX_FILE as u64 + 1).read_to_end(&mut bytes);
    }
    String::from_utf8(bytes).ok()
}

/// The app's own copy: a folder holding valacdos.txt and scsubtab.txt, dated by the day
/// valacdos.txt was last changed (UTC).
pub(crate) fn own(folder: &Path) -> Option<Copy> {
    let file = folder.join("valacdos.txt");
    let meta = fs::metadata(&file).ok()?;
    if meta.len() > MAX_FILE as u64 {
        return None;
    }
    let seconds = match meta.modified().ok()?.duration_since(UNIX_EPOCH) {
        Ok(after) => i64::try_from(after.as_secs()).ok()?,
        Err(before) => -i64::try_from(before.duration().as_secs()).ok()?,
    };
    // A missing substitution table reads as an empty one, as in PHP.
    let rules = parse_rules(&read_limited(&file)?)?;
    let substitutes = parse_substitutes(&read_limited(&folder.join("scsubtab.txt"))?)?;
    Some(Copy { date: date(seconds.div_euclid(86_400)), rules, substitutes })
}

/// The newer of the app's own copy and the downloaded one; on the same date, the app's own.
pub(crate) fn load(own_folder: Option<&Path>, dir: Option<&Path>) -> Option<Copy> {
    let own = own_folder.and_then(own);
    let downloaded = dir.and_then(downloaded).map(|held| held.copy);
    match (own, downloaded) {
        (Some(own), Some(downloaded)) => Some(if downloaded.date > own.date { downloaded } else { own }),
        (own, downloaded) => own.or(downloaded),
    }
}

#[derive(Serialize)]
struct Written<'a> {
    format: u8,
    date: &'a str,
    valacdos_url: &'a str,
    scsubtab_url: &'a str,
    valacdos: &'a str,
    scsubtab: &'a str,
}

fn fail<T>(message: impl Into<String>) -> Result<T, UpdateError> {
    Err(UpdateError::vocalink(message.into()))
}

/// The update's steps, with the downloads done by `fetch`. See docs/uk-modulus.md.
#[cfg_attr(not(feature = "update"), allow(dead_code))]
pub(crate) fn update_with(
    dir: &Path,
    fetch: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<VocalinkUpdated, UpdateError> {
    let get = |url: &str| -> Result<String, UpdateError> {
        let body = fetch(url).map_err(|e| UpdateError::vocalink(format!("can't fetch {url}: {e}")))?;
        if body.len() > MAX_FILE {
            return fail(format!("{url} is larger than 4 MiB"));
        }
        String::from_utf8(body).map_err(|_| UpdateError::vocalink(format!("{url} isn't UTF-8 text")))
    };
    let page = get(PAGE)?;
    let table_url = link(&page, "valacdos.txt")?;
    let substitutes_url = link(&page, "scsubtab.txt")?;
    let table = get(&table_url)?;
    let substitutes = get(&substitutes_url)?;
    let Some(rules) = parse_rules(&table) else { return fail(format!("{table_url} doesn't read as a weight table")) };
    if parse_substitutes(&substitutes).is_none() {
        return fail(format!("{substitutes_url} doesn't read as a substitution table"));
    }

    let held = downloaded(dir);
    if let Some(held) = &held
        && (rules.len() as f64) < KEEP * held.copy.rules.len() as f64
    {
        return fail(format!("the new weight table has {} lines, under 90% of the copy's", rules.len()));
    }

    let date = date(today());
    let written = Written {
        format: 1,
        date: &date,
        valacdos_url: &table_url,
        scsubtab_url: &substitutes_url,
        valacdos: &table,
        scsubtab: &substitutes,
    };
    let mut json = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(b"    ");
    let mut serializer = serde_json::Serializer::with_formatter(&mut json, formatter);
    written.serialize(&mut serializer).map_err(|e| UpdateError::vocalink(e.to_string()))?;
    json.push(b'\n');
    let target = dir.join("vocalink.json");
    let temp = dir.join(format!("{}.json", unique("vocalink")));
    let wrote =
        fs::create_dir_all(dir).and_then(|()| fs::write(&temp, &json)).and_then(|()| fs::rename(&temp, &target));
    if let Err(e) = wrote {
        let _ = fs::remove_file(&temp);
        return fail(format!("can't write {}: {e}", target.display()));
    }

    Ok(VocalinkUpdated {
        updated: held.as_ref().is_none_or(|h| h.valacdos != table || h.scsubtab != substitutes),
        date,
        previous: held.map(|h| h.copy.date),
    })
}

/// The one link on the page to a file of this name, on Vocalink's own site.
fn link(page: &str, name: &str) -> Result<String, UpdateError> {
    let mut links: Vec<String> = Vec::new();
    for href in hrefs(page) {
        let href = decode_entities(&href);
        let path = url_path(&href);
        let base = path.trim_end_matches('/').rsplit('/').next().unwrap_or("");
        if !base.eq_ignore_ascii_case(name) {
            continue;
        }
        let href = if href.starts_with('/') && !href.starts_with("//") { format!("{SITE}{href}") } else { href };
        if !href.starts_with(&format!("{SITE}/")) || !href.bytes().all(|c| (0x21..=0x7e).contains(&c)) {
            return fail(format!("the link to {name} isn't on {SITE}: {href}"));
        }
        if !links.contains(&href) {
            links.push(href);
        }
    }
    if links.len() != 1 {
        return fail(format!("the page has {} links to {name}, not one", links.len()));
    }
    Ok(links.remove(0))
}

/// The values of `href="..."` and `href='...'` attributes, in order.
fn hrefs(page: &str) -> Vec<String> {
    let b = page.as_bytes();
    let space = |c: u8| matches!(c, b' ' | b'\t' | b'\n' | b'\r' | b'\x0b' | b'\x0c');
    let mut found = Vec::new();
    let mut at = 0;
    while at + 4 <= b.len() {
        let matched = (|| {
            if !b[at..at + 4].eq_ignore_ascii_case(b"href") {
                return None;
            }
            let mut i = at + 4;
            while i < b.len() && space(b[i]) {
                i += 1;
            }
            if b.get(i) != Some(&b'=') {
                return None;
            }
            i += 1;
            while i < b.len() && space(b[i]) {
                i += 1;
            }
            let quote = *b.get(i).filter(|&&c| c == b'"' || c == b'\'')?;
            let end = i + 1 + b[i + 1..].iter().position(|&c| c == quote)?;
            Some((page[i + 1..end].to_owned(), end + 1))
        })();
        match matched {
            Some((value, end)) => {
                found.push(value);
                at = end;
            }
            None => at += 1,
        }
    }
    found
}

/// The path of a URL: without its scheme, host, query and fragment.
fn url_path(url: &str) -> &str {
    let url = url.split(['#', '?']).next().unwrap_or("");
    let has_scheme = url.find(':').is_some_and(|colon| {
        let scheme = &url.as_bytes()[..colon];
        scheme.first().is_some_and(u8::is_ascii_alphabetic)
            && scheme.iter().all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'-' | b'.'))
    });
    let rest = if has_scheme { &url[url.find(':').unwrap_or(0) + 1..] } else { url };
    match rest.strip_prefix("//") {
        Some(authority) => authority.find('/').map_or("", |slash| &authority[slash..]),
        None => rest,
    }
}

/// HTML character references: the numeric ones and the few named ones a link may hold.
fn decode_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        rest = &rest[amp..];
        let decoded = rest.find(';').and_then(|semi| {
            let name = &rest[1..semi];
            let c = match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "sol" => Some('/'),
                "period" => Some('.'),
                _ => {
                    let number = name.strip_prefix('#')?;
                    let code = match number.strip_prefix(['x', 'X']) {
                        Some(hex) => u32::from_str_radix(hex, 16).ok(),
                        None => number.parse().ok(),
                    };
                    code.and_then(char::from_u32)
                }
            };
            c.map(|c| (c, semi + 1))
        });
        match decoded {
            Some((c, len)) => {
                out.push(c);
                rest = &rest[len..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}
