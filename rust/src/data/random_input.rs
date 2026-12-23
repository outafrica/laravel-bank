//! Damages inputs at random: what users type, data archives, manifests and Vocalink's files, as
//! tests/RandomInputTest.php does in PHP. Whatever comes in, nothing panics, answers keep their
//! promises, and nothing unsafe gets through.
//!
//! Set `FUZZ_SECONDS` to run for longer (each test runs that long), and `FUZZ_SEED` to repeat a run.

use std::cell::RefCell;
use std::fmt::Debug;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use ed25519_dalek::{Signer, SigningKey};
use serde_json::Value;

use super::vocalink::{self, Method};
use super::*;
use crate::{Answer, requirements, routing};

/// The data tests share the data in use, so the typed input test takes its turn with them.
use super::tests::TURN;

/// SplitMix64: enough to pick inputs, and the same seed always gives the same run.
struct Random {
    seed: u64,
    state: u64,
}

impl Random {
    /// Seeded from `FUZZ_SEED`, or else the clock.
    fn new() -> Random {
        let seed = std::env::var("FUZZ_SEED").ok().map(|s| s.parse::<u64>().expect("FUZZ_SEED is a whole number"));
        let clock = || u64::try_from(SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_micros()).unwrap();
        let seed = seed.unwrap_or_else(clock);
        Random { seed, state: seed }
    }

    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.state;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }

    /// A number from 0 to `end - 1`.
    fn below(&mut self, end: usize) -> usize {
        usize::try_from(self.next() % end as u64).unwrap()
    }

    /// A number from `from` to `to`, both included.
    fn between(&mut self, from: usize, to: usize) -> usize {
        from + self.below(to - from + 1)
    }

    fn pick<'a, T: ?Sized>(&mut self, choices: &[&'a T]) -> &'a T {
        choices[self.below(choices.len())]
    }

    fn bytes(&mut self, n: usize) -> Vec<u8> {
        (0..n).map(|_| self.next() as u8).collect()
    }

    /// Text a user might type, or a file might hold: a few characters changed, added or taken
    /// out. It may not be UTF-8 any more.
    fn damage_text(&mut self, text: &[u8]) -> Vec<u8> {
        let pieces = [
            " ",
            "-",
            "\u{a0}",
            "\u{2028}",
            "\t",
            "\n",
            "\r\n",
            "0",
            "9",
            "A",
            "z",
            "é",
            "ß",
            "İ",
            "\u{ff10}",
            "٣",
            "\0",
            ".",
            "/",
            "..",
            "\"",
            "'",
            "<",
            ">",
            "&amp;",
            "=",
            "href=",
            "//",
            "https://",
            "www.vocalink.com",
            "MOD11",
            "DBLAL",
            "-1",
            "999",
            "15",
            "  ",
            "9999999",
            "%2e",
        ];
        let mut text = text.to_vec();
        for _ in 0..self.between(0, 4) {
            let at = self.between(0, text.len());
            let one = (at + 1).min(text.len());
            match self.below(6) {
                0 => text.truncate(at),
                1 => drop(text.splice(at..at, self.pick(&pieces).bytes())),
                2 => drop(text.splice(at..one, self.pick(&pieces).bytes())),
                3 => drop(text.drain(at..(at + self.between(1, 6)).min(text.len()))),
                4 => drop(text.splice(at..one, self.bytes(1))),
                _ => drop(text.splice(at..one, [b'0' + self.below(10) as u8])),
            }
        }
        text
    }

    /// Bytes with a few changed, added or cut, as a damaged download would be.
    fn damage_bytes(&mut self, bytes: &[u8]) -> Vec<u8> {
        let mut bytes = bytes.to_vec();
        let mut times = self.between(1, 4);
        while times > 0 && !bytes.is_empty() {
            times -= 1;
            let at = self.below(bytes.len());
            match self.below(5) {
                0 => bytes.truncate(at),
                1 => {
                    let n = self.between(1, 8);
                    drop(bytes.splice(at..at, self.bytes(n)));
                }
                2 => drop(bytes.splice(at..=at, self.bytes(1))),
                3 => drop(bytes.drain(at..(at + self.between(1, 600)).min(bytes.len()))),
                _ => {
                    let piece = self.pick(&["/", "..", "./", "../", "7", "0", "5", "\0", "\"", "{", "}", "-", "9"]);
                    drop(bytes.splice(at..=at, piece.bytes()));
                }
            }
        }
        bytes
    }
}

/// Runs `attempt` on inputs from `make` for `FUZZ_SECONDS` (1 by default), and gives how many
/// inputs it said were good. A panic fails the test with the seed and the input.
fn repeat<T: Debug>(
    name: &str,
    random: &mut Random,
    mut make: impl FnMut(&mut Random) -> T,
    mut attempt: impl FnMut(&T, &mut Random) -> bool,
) -> u64 {
    let seed = random.seed;
    let seconds = std::env::var("FUZZ_SECONDS").ok().map(|s| s.parse::<u64>().expect("FUZZ_SECONDS is a whole number"));
    let time = Duration::from_secs(seconds.unwrap_or(1));
    let (start, mut runs, mut good) = (Instant::now(), 0_u64, 0_u64);
    // Until no good input has turned up, it goes on for up to ten times as long, as a slow debug
    // build may otherwise try too few inputs for any to be good, but never more than ten minutes
    // longer, so a long run stays within CI's time limit.
    let longest = (time * 10).min(time + Duration::from_secs(600));
    while start.elapsed() < time || (good == 0 && start.elapsed() < longest) {
        let input = make(random);
        match catch_unwind(AssertUnwindSafe(|| attempt(&input, random))) {
            Ok(ok) => good += u64::from(ok),
            Err(_) => {
                let shown = format!("{input:?}");
                let shown: String = shown.chars().take(400).collect();
                panic!("FUZZ_SEED={seed}, input {runs}: {shown}");
            }
        }
        runs += 1;
    }
    if seconds.is_some() {
        eprintln!("{name}: {runs} inputs, {good} good, FUZZ_SEED={seed}");
    }
    good
}

/// Bytes, shown as text with anything else escaped.
struct Bytes(Vec<u8>);

impl Debug for Bytes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "b\"{}\"", self.0.escape_ascii())
    }
}

fn e2e(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../e2e").join(path)
}

/// Only the repository has e2e/; a published crate doesn't.
fn has_e2e() -> bool {
    e2e("data/releases.json").exists()
}

const RELEASE: &str = "data/releases/data-2027.01.03";

/// A path in an archive or manifest that stays within its folder, as PHP's `Data::safePath`
/// says.
fn safe(path: &str) -> bool {
    path.split('/').all(|part| !part.is_empty() && part != "." && part != ".." && !part.contains(['\\', '\0']))
}

fn check(kind: &str, input: &str) -> Answer {
    match kind {
        "iban" => crate::iban::check(input),
        "bic" => crate::bic::check(input),
        _ => routing::check(kind, input).unwrap(),
    }
}

fn keeps_promises(kind: &str, answer: &Answer) {
    let shown = || serde_json::to_string(answer).unwrap();
    serde_json::to_string(answer).expect("the answer turns into JSON");
    assert!(
        !answer.valid
            || (answer.complete && answer.can_complete && answer.reason.is_none() && answer.confidence.is_some()),
        "valid, but not complete, or with a reason: {}",
        shown()
    );
    assert!(answer.can_complete || answer.reason.is_some(), "can't complete, without a reason: {}", shown());
    assert!(
        !(answer.complete && !answer.valid && answer.can_complete),
        "complete and not valid, but can still complete: {}",
        shown()
    );
    assert!(!answer.electronic.chars().any(char::is_whitespace), "white space in the electronic form: {}", shown());
    if !answer.valid {
        return;
    }
    // The formatted and electronic forms check the same, and every start of a valid input can
    // still complete.
    for again in [&answer.formatted, &answer.electronic] {
        let other = check(kind, again);
        assert!(other.valid && other.electronic == answer.electronic, "{again:?} doesn't check the same: {}", shown());
    }
    for (n, _) in answer.electronic.char_indices().skip(1) {
        let start = check(kind, &answer.electronic[..n]);
        assert!(start.can_complete, "the first {n} bytes can't complete: {}", shown());
    }
}

#[test]
fn random_typed_input_never_panics_and_answers_keep_their_promises() {
    if !has_e2e() {
        return;
    }
    let mut samples = Vec::new();
    for entry in fs::read_dir(e2e("cases")).unwrap().flatten() {
        if entry.path().extension().is_none_or(|e| e != "json") {
            continue;
        }
        let cases: Value = serde_json::from_slice(&fs::read(entry.path()).unwrap()).unwrap();
        for case in cases.as_array().into_iter().flatten() {
            if let Some(input) = case.get("input").and_then(Value::as_str) {
                samples.push(input.as_bytes().to_vec());
            }
        }
    }
    assert!(samples.len() > 100);
    let mut kinds = vec!["iban", "bic"];
    kinds.extend(routing::schemes());

    // Some data to check with: banks and BICs from a test release, and Vocalink's test files.
    let _turn = lock(&TURN);
    {
        let mut state = lock(&STATE);
        *state = State::default();
        state.keys = Some(Keys::from_json(&fs::read_to_string(e2e("data/keys.json")).unwrap()).unwrap());
        let file = |name: &str| fs::read(e2e(&format!("{RELEASE}/{name}"))).unwrap();
        state.shipped_bytes = Some((file("bank-data.tar.gz"), file("manifest.json.sig")));
        state.today = days("2027-01-10");
        state.now = Some(0);
        state.vocalink_copy = Some(e2e("data/modulus"));
    }
    assert!(current().is_some(), "the test release loads");

    let mut random = Random::new();
    let valid = repeat(
        "typed input",
        &mut random,
        |random| {
            let sample = random.pick(&samples.iter().map(Vec::as_slice).collect::<Vec<_>>()).to_vec();
            (String::from_utf8_lossy(&random.damage_text(&sample)).into_owned(), random.pick(&kinds).to_owned())
        },
        |(input, kind), _| {
            let answer = check(kind, input);
            keeps_promises(kind, &answer);
            let start: String = input.chars().take(2).collect();
            let _ = requirements::international(&start);
            let _ = requirements::collection(&start);
            if let Some(start) = input.get(..2) {
                let _ = requirements::international(start);
                let _ = requirements::collection(start);
            }
            answer.valid
        },
    );
    *lock(&STATE) = State::default();
    assert!(valid > 0, "no damaged input was valid, so the checks above proved little");
}

#[test]
fn random_damaged_archives_are_read_or_refused_and_never_give_an_unsafe_name() {
    if !has_e2e() {
        return;
    }
    let packed = fs::read(e2e(&format!("{RELEASE}/bank-data.tar.gz"))).unwrap();
    let mut good = Vec::new();
    flate2::read::GzDecoder::new(packed.as_slice()).read_to_end(&mut good).unwrap();
    assert!(read_tar(&good).is_ok());

    let mut random = Random::new();
    let read = repeat(
        "archives",
        &mut random,
        |random| {
            // Mostly the tar itself; now and then the packed archive.
            let packed_too = random.below(8) == 0;
            (packed_too, Bytes(random.damage_bytes(if packed_too { &packed } else { &good })))
        },
        |(packed_too, Bytes(bytes)), _| {
            let files = if *packed_too { unpack(bytes) } else { read_tar(bytes) };
            let Ok(files) = files else { return false };
            for name in files.keys() {
                assert!(safe(name) && !name.starts_with("./"), "an unsafe name {name:?}");
            }
            true
        },
    );
    assert!(read > 0);
}

#[test]
fn random_damaged_manifests_signed_by_the_key_are_read_or_refused_and_never_give_an_unsafe_path() {
    if !has_e2e() {
        return;
    }
    let mut random = Random::new();
    let mut secret = [0u8; 32];
    secret.copy_from_slice(&random.bytes(32));
    let signing = SigningKey::from_bytes(&secret);
    let monthly = signing.verifying_key().to_bytes();
    let mut offline = [0u8; 32];
    offline.copy_from_slice(&random.bytes(32));
    let good = fs::read(e2e(&format!("{RELEASE}/manifest.json"))).unwrap();
    assert!(check_manifest(&good, &signing.sign(&good).to_bytes(), &monthly).is_some());

    let read = repeat(
        "manifests",
        &mut random,
        |random| {
            let manifest = random.damage_bytes(&good);
            let signature = signing.sign(&manifest).to_bytes().to_vec();
            let other = if random.below(10) == 0 { random.damage_bytes(&signature) } else { signature.clone() };
            // Now and then with a key change, which the offline key didn't sign.
            (Bytes(manifest), Bytes(signature), Bytes(other), random.below(5) == 0)
        },
        |(Bytes(manifest), Bytes(signature), Bytes(other), change), _| {
            let checked = if *change {
                verify(manifest, other, Some((manifest, other)), &monthly, &offline).map(|(found, _)| found)
            } else {
                check_manifest(manifest, other, &monthly)
            };
            let Some(checked) = checked else { return false };
            assert!(other == signature, "a damaged signature was taken");
            let date = checked.date.as_bytes();
            let dated = date.len() == 10
                && date.iter().enumerate().all(|(i, &c)| if i == 4 || i == 7 { c == b'-' } else { c.is_ascii_digit() });
            assert!(dated, "a bad date {:?}", checked.date);
            for path in checked.files.keys() {
                assert!(safe(path), "an unsafe path {path:?}");
            }
            true
        },
    );
    assert!(read > 0);
}

#[test]
fn random_damaged_vocalink_files_are_read_or_refused_and_any_rules_check_without_panicking() {
    if !has_e2e() {
        return;
    }
    let table = fs::read(e2e("data/modulus/valacdos.txt")).unwrap();
    let substitutes = fs::read(e2e("data/modulus/scsubtab.txt")).unwrap();

    let mut random = Random::new();
    let read = repeat(
        "Vocalink files",
        &mut random,
        |random| {
            let text = |bytes: Vec<u8>| String::from_utf8_lossy(&bytes).into_owned();
            (text(random.damage_text(&table)), text(random.damage_text(&substitutes)))
        },
        |(table, substitutes), random| {
            let (Some(rules), Some(substitutes)) =
                (vocalink::parse_rules(table), vocalink::parse_substitutes(substitutes))
            else {
                return false;
            };
            for rule in &rules {
                assert!(
                    rule.first <= rule.last
                        && rule.last <= 999_999
                        && rule.weights.len() == 14
                        && rule.exception <= 14
                        && matches!(rule.method, Method::Mod10 | Method::Mod11 | Method::Dblal),
                    "a bad rule was read: {rule:?}"
                );
            }
            // Any rules, any substitutes, any digits: an answer, never a panic.
            let firsts: Vec<u32> = rules.iter().map(|rule| rule.first).collect();
            let copy = vocalink::Copy { date: "2027-01-10".into(), rules, substitutes };
            for _ in 0..20 {
                let sort = if random.below(10) < 7 {
                    firsts[random.below(firsts.len())]
                } else {
                    random.below(1_000_000) as u32
                };
                let account = random.below(100_000_000);
                let _ = copy.check(&format!("{sort:06}"), &format!("{account:08}"));
            }
            true
        },
    );
    assert!(read > 0);
}

/// A directory of its own under the system's temporary one, removed when dropped.
struct TempDir(PathBuf);

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn random_vocalink_pages_give_links_on_vocalinks_site_or_none() {
    if !has_e2e() {
        return;
    }
    let dir = TempDir(std::env::temp_dir().join(format!("laravel-bank-random{}", unique("page"))));
    fs::create_dir_all(&dir.0).unwrap();
    let good = br#"<html><a href="/media/a/valacdos.txt">w</a> <A HREF='/media/b/SCSUBTAB.txt'>s</A><a href="https://www.vocalink.com/x.pdf">p</a></html>"#;
    let table = fs::read(e2e("data/modulus/valacdos.txt")).unwrap();
    let substitutes = fs::read(e2e("data/modulus/scsubtab.txt")).unwrap();

    let mut random = Random::new();
    let read = repeat(
        "Vocalink pages",
        &mut random,
        |random| Bytes(random.damage_text(good)),
        |Bytes(page), _| {
            let fetched = RefCell::new(Vec::new());
            let fetch = |url: &str| -> Result<Vec<u8>, String> {
                fetched.borrow_mut().push(url.to_owned());
                if url == vocalink::PAGE {
                    return Ok(page.clone());
                }
                Ok(if url.to_lowercase().contains("valacdos") { table.clone() } else { substitutes.clone() })
            };
            let _ = fs::remove_file(dir.0.join("vocalink.json"));
            let updated = vocalink::update_with(&dir.0, &fetch).is_ok();
            for url in fetched.borrow().iter().filter(|url| *url != vocalink::PAGE) {
                assert!(url.starts_with("https://www.vocalink.com/"), "fetched {url:?}");
                assert!(url.bytes().all(|c| (0x21..=0x7e).contains(&c)), "fetched {url:?}");
            }
            updated
        },
    );
    assert!(read > 0);
}
