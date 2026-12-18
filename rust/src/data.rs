//! The bank data: the lists shipped with the crate, or a newer copy in a directory the update fills.
//! See docs/data-file.md.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::{Answer, BankDetails, Confidence, Source, Warning};

/// A source list is stale once its date is more than this many days before today.
const STALE_DAYS: i64 = 45;
/// How often, at most, the directory is looked at again for data another process wrote.
const RECHECK_SECONDS: u64 = 60;
/// The most a release's archive may be, packed and unpacked.
#[cfg_attr(not(feature = "update"), allow(dead_code))]
const MAX_DOWNLOAD: usize = 64 << 20;
const MAX_UNPACKED: u64 = 512 << 20;

#[cfg_attr(not(feature = "update"), allow(dead_code))]
const RELEASES: &str = "https://api.github.com/repos/outafrica/laravel-bank/releases?per_page=30";
#[cfg_attr(not(feature = "update"), allow(dead_code))]
const DOWNLOADS: &str = "https://github.com/outafrica/laravel-bank/releases/download";

/// The public keys the data must be signed with.
#[derive(Clone)]
pub(crate) struct Keys {
    pub(crate) monthly: [u8; 32],
    pub(crate) offline: [u8; 32],
}

impl Keys {
    pub(crate) fn from_json(text: &str) -> Option<Keys> {
        let keys: HashMap<String, String> = serde_json::from_str(text).ok()?;
        Some(Keys { monthly: key(keys.get("monthly")?)?, offline: key(keys.get("offline")?)? })
    }
}

static PINNED: LazyLock<Keys> = LazyLock::new(|| Keys::from_json(include_str!("../keys.json")).expect("keys.json"));
static SHIPPED_ARCHIVE: &[u8] = include_bytes!("../bankdata/bank-data.tar.gz");
static SHIPPED_SIGNATURE: &[u8] = include_bytes!("../bankdata/manifest.json.sig");

#[derive(Deserialize)]
struct Manifest {
    date: String,
    files: BTreeMap<String, String>,
    format: u64,
    sources: Vec<SourceEntry>,
}

#[derive(Deserialize)]
struct SourceEntry {
    id: String,
    name: String,
}

#[derive(Deserialize)]
struct KeyChange {
    format: u32,
    new: String,
    retires: String,
}

#[derive(Deserialize)]
struct BankList {
    banks: HashMap<String, BankEntry>,
    code_at: HashMap<String, (usize, usize)>,
    date: String,
    source: String,
}

#[derive(Deserialize)]
struct BankEntry {
    name: Option<String>,
    bic: Option<String>,
    city: Option<String>,
}

#[derive(Deserialize)]
struct BicList {
    bics: HashMap<String, BicEntry>,
    date: String,
    source: String,
}

#[derive(Deserialize)]
struct BicEntry {
    name: Option<String>,
    address: Option<String>,
    city: Option<String>,
}

/// Where a verified copy keeps its files.
enum Store {
    Folder(PathBuf),
    Memory(HashMap<String, Vec<u8>>),
}

/// A copy of the data whose manifest has been verified. Its files are checked and read when first
/// needed.
pub(crate) struct Data {
    date: String,
    files: BTreeMap<String, String>,
    sources: HashMap<String, String>,
    /// The monthly key the manifest verified with.
    key: [u8; 32],
    store: Store,
    banks: Mutex<HashMap<String, Option<Arc<BankList>>>>,
    bics: Mutex<HashMap<String, Option<Arc<BicList>>>>,
}

impl Data {
    fn new(manifest: Manifest, key: [u8; 32], store: Store) -> Data {
        Data {
            date: manifest.date,
            files: manifest.files,
            sources: manifest.sources.into_iter().map(|s| (s.id, s.name)).collect(),
            key,
            store,
            banks: Mutex::default(),
            bics: Mutex::default(),
        }
    }

    #[cfg(test)]
    pub(crate) fn date(&self) -> &str {
        &self.date
    }

    /// A file's bytes, if the manifest lists it and its SHA-256 matches.
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        let want = self.files.get(path)?;
        let bytes = match &self.store {
            Store::Folder(folder) => fs::read(folder.join(path)).ok()?,
            Store::Memory(files) => files.get(path)?.clone(),
        };
        (&sha256(&bytes) == want).then_some(bytes)
    }

    fn parsed<T: for<'de> Deserialize<'de>>(
        &self,
        cache: &Mutex<HashMap<String, Option<Arc<T>>>>,
        path: String,
    ) -> Option<Arc<T>> {
        let mut cache = lock(cache);
        cache
            .entry(path)
            .or_insert_with_key(|path| self.read(path).and_then(|b| serde_json::from_slice(&b).ok()).map(Arc::new))
            .clone()
    }

    fn bank_list(&self, country: &str) -> Option<Arc<BankList>> {
        self.parsed(&self.banks, format!("banks/{country}.json"))
    }

    fn bic_list(&self, country: &str) -> Option<Arc<BicList>> {
        self.parsed(&self.bics, format!("bics/{country}.json"))
    }

    /// The source's name from the manifest, and the list's date.
    fn source(&self, id: &str, date: &str) -> Source {
        let name = self.sources.get(id).cloned().unwrap_or_else(|| id.to_owned());
        Source { name, date: date.to_owned() }
    }
}

/// Which data the checks use, and the hooks the tests set.
#[derive(Default)]
struct State {
    dir: Option<PathBuf>,
    /// The shipped data, unpacked the first time it is needed.
    shipped: Option<Option<Arc<Data>>>,
    /// The data in use, worked out again when the directory changes.
    chosen: Option<Option<Arc<Data>>>,
    /// What `dir/current` named and that folder's manifest when the directory was last read, and
    /// when it was last looked at.
    seen: (Option<String>, Option<Vec<u8>>),
    checked: u64,
    /// The app's own copy of Vocalink's files, the copy in use, and when it was last looked for.
    vocalink_copy: Option<PathBuf>,
    vocalink: Option<Option<Arc<vocalink::Copy>>>,
    vocalink_checked: u64,
    #[cfg(test)]
    keys: Option<Keys>,
    #[cfg(test)]
    shipped_bytes: Option<(Vec<u8>, Vec<u8>)>,
    #[cfg(test)]
    today: Option<i64>,
    #[cfg(test)]
    now: Option<u64>,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(Mutex::default);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl State {
    fn keys(&self) -> Keys {
        #[cfg(test)]
        if let Some(keys) = &self.keys {
            return keys.clone();
        }
        PINNED.clone()
    }

    fn shipped(&mut self) -> Option<Arc<Data>> {
        if self.shipped.is_none() {
            let (archive, signature) = (SHIPPED_ARCHIVE, SHIPPED_SIGNATURE);
            #[cfg(test)]
            let (archive, signature) = match &self.shipped_bytes {
                Some((a, s)) => (a.as_slice(), s.as_slice()),
                None => (archive, signature),
            };
            self.shipped = Some(load_archive(archive, signature, &self.keys().monthly).map(Arc::new));
        }
        self.shipped.clone().flatten()
    }

    /// Seconds since 1970.
    fn now(&self) -> u64 {
        #[cfg(test)]
        if let Some(now) = self.now {
            return now;
        }
        SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
    }

    fn chosen(&mut self) -> Option<Arc<Data>> {
        // Another process may have updated the directory: look again now and then, and read it
        // again if it changed.
        let now = self.now();
        if self.chosen.is_some()
            && let Some(dir) = &self.dir
            && now >= self.checked.saturating_add(RECHECK_SECONDS)
        {
            self.checked = now;
            if seen(dir) != self.seen {
                self.chosen = None;
            }
        }
        if self.chosen.is_none() {
            let shipped = self.shipped();
            let keys = self.keys();
            let refreshed = self.dir.as_deref().and_then(|dir| {
                self.seen = seen(dir);
                load_dir(dir, &keys)
            });
            self.checked = now;
            self.chosen = Some(newer(shipped, refreshed.map(Arc::new)));
        }
        self.chosen.clone().flatten()
    }
}

/// The folder `dir/current` names and that folder's manifest, to tell when they change.
fn seen(dir: &Path) -> (Option<String>, Option<Vec<u8>>) {
    let name = current_folder(dir);
    let manifest = name.as_ref().and_then(|name| fs::read(dir.join(name).join("manifest.json")).ok());
    (name, manifest)
}

/// The newer of two copies by date, the first if they are the same.
fn newer(a: Option<Arc<Data>>, b: Option<Arc<Data>>) -> Option<Arc<Data>> {
    match (a, b) {
        (Some(a), Some(b)) => Some(if b.date > a.date { b } else { a }),
        (a, b) => a.or(b),
    }
}

/// Uses the data in `dir`, which [`update`] fills, when it is newer than the data shipped with the
/// crate. `None` uses only the shipped data. A directory that is missing, unreadable or doesn't
/// verify is passed over.
pub fn use_dir(dir: Option<PathBuf>) {
    let mut state = lock(&STATE);
    state.dir = dir;
    state.chosen = None;
    state.vocalink = None;
}

/// Uses the app's own copy of Vocalink's modulus checking files: a folder holding `valacdos.txt`
/// and `scsubtab.txt` as Vocalink publishes them. Its date is the day `valacdos.txt` was last
/// changed (UTC). When the copy [`update_vocalink`] keeps in the directory given to [`use_dir`] is
/// newer, that is used instead. `None` uses only the downloaded copy. A copy that can't be read or
/// doesn't parse is passed over. See docs/uk-modulus.md.
pub fn use_vocalink_copy(folder: Option<PathBuf>) {
    let mut state = lock(&STATE);
    state.vocalink_copy = folder;
    state.vocalink = None;
}

/// The copy of Vocalink's rules in use, if any: looked for again at most every minute.
fn vocalink_copy() -> Option<Arc<vocalink::Copy>> {
    let mut state = lock(&STATE);
    let now = state.now();
    if state.vocalink.is_none() || now >= state.vocalink_checked.saturating_add(RECHECK_SECONDS) {
        let copy = vocalink::load(state.vocalink_copy.as_deref(), state.dir.as_deref());
        state.vocalink = Some(copy.map(Arc::new));
        state.vocalink_checked = now;
    }
    state.vocalink.clone().flatten()
}

/// Checks a UK sort code and account number with Vocalink's rules: whether they pass, and the date
/// of the copy. `None` when there is no copy or the rules can't say.
pub(crate) fn check_uk_account(sort_code: &str, account: &str) -> Option<(bool, String)> {
    let copy = vocalink_copy()?;
    copy.check(sort_code, account).map(|passes| (passes, copy.date.clone()))
}

/// The data in use, if any.
pub(crate) fn current() -> Option<Arc<Data>> {
    lock(&STATE).chosen()
}

/// Reads the shipped archive and its signature. Empty bytes mean no shipped data.
fn load_archive(archive: &[u8], signature: &[u8], monthly: &[u8; 32]) -> Option<Data> {
    if archive.is_empty() || signature.is_empty() {
        return None;
    }
    let mut files = unpack(archive).ok()?;
    let manifest = files.remove("manifest.json")?;
    let manifest = check_manifest(&manifest, signature, monthly)?;
    Some(Data::new(manifest, *monthly, Store::Memory(files)))
}

/// Reads the folder that `dir/current` names, verifying its manifest.
pub(crate) fn load_dir(dir: &Path, keys: &Keys) -> Option<Data> {
    let name = current_folder(dir)?;
    let folder = dir.join(&name);
    let manifest = fs::read(folder.join("manifest.json")).ok()?;
    let signature = fs::read(folder.join("manifest.json.sig")).ok()?;
    let change = fs::read(folder.join("key-change.json")).ok();
    let change_signature = fs::read(folder.join("key-change.json.sig")).ok();
    let change = change.as_deref().zip(change_signature.as_deref());
    let (manifest, key) = verify(&manifest, &signature, change, &keys.monthly, &keys.offline)?;
    Some(Data::new(manifest, key, Store::Folder(folder)))
}

/// The folder name in `dir/current`, if it is one the update writes.
fn current_folder(dir: &Path) -> Option<String> {
    let name = fs::read_to_string(dir.join("current")).ok()?;
    let name = name.trim();
    folder_date(name).is_some().then(|| name.to_owned())
}

/// `data-2026.12.20` gives `2026-12-20`.
fn folder_date(name: &str) -> Option<String> {
    let date = name.strip_prefix("data-")?;
    let b = date.as_bytes();
    let ok = b.len() == 10
        && b.iter().enumerate().all(|(i, &c)| if i == 4 || i == 7 { c == b'.' } else { c.is_ascii_digit() });
    ok.then(|| date.replace('.', "-"))
}

/// Checks a manifest with the monthly key in use or, if that fails, with the key a key change signed
/// by the offline key gives in place of it. Gives the manifest and the key it verified with.
fn verify(
    manifest: &[u8],
    signature: &[u8],
    change: Option<(&[u8], &[u8])>,
    monthly: &[u8; 32],
    offline: &[u8; 32],
) -> Option<(Manifest, [u8; 32])> {
    if let Some(found) = check_manifest(manifest, signature, monthly) {
        return Some((found, *monthly));
    }
    let (change, change_signature) = change?;
    if !signed(change, change_signature, offline) {
        return None;
    }
    let change: KeyChange = serde_json::from_slice(change).ok()?;
    if change.format != 1 || key(&change.retires)? != *monthly {
        return None;
    }
    let new = key(&change.new)?;
    Some((check_manifest(manifest, signature, &new)?, new))
}

/// A manifest whose signature is good, whose format is 2, whose date is a date and whose files'
/// paths stay within the data's folder.
fn check_manifest(manifest: &[u8], signature: &[u8], key: &[u8; 32]) -> Option<Manifest> {
    if !signed(manifest, signature, key) {
        return None;
    }
    let manifest: Manifest = serde_json::from_slice(manifest).ok()?;
    (manifest.format == 2 && days(&manifest.date).is_some() && manifest.files.keys().all(|path| safe_path(path)))
        .then_some(manifest)
}

/// A relative path that stays within its folder: no part is empty, `.` or `..`, or holds a backslash or
/// NUL.
fn safe_path(path: &str) -> bool {
    path.split('/').all(|part| !part.is_empty() && part != "." && part != ".." && !part.contains(['\\', '\0']))
}

fn signed(message: &[u8], signature: &[u8], key: &[u8; 32]) -> bool {
    let Ok(signature) = <&[u8; 64]>::try_from(signature) else { return false };
    let Ok(key) = VerifyingKey::from_bytes(key) else { return false };
    key.verify(message, &Signature::from_bytes(signature)).is_ok()
}

/// A 32-byte key in base64.
fn key(text: &str) -> Option<[u8; 32]> {
    base64(text)?.try_into().ok()
}

fn base64(text: &str) -> Option<Vec<u8>> {
    let text = text.trim_end_matches('=');
    let mut out = Vec::new();
    let (mut bits, mut count) = (0u32, 0);
    for c in text.bytes() {
        let value = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        bits = bits << 6 | u32::from(value);
        count += 6;
        if count >= 8 {
            count -= 8;
            out.push((bits >> count) as u8);
            bits &= (1 << count) - 1;
        }
    }
    Some(out)
}

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// Days since 1970-01-01 for a `YYYY-MM-DD` date.
fn days(date: &str) -> Option<i64> {
    let b = date.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let number = |from: usize, to: usize| -> Option<i64> {
        let part = &date[from..to];
        part.bytes().all(|c| c.is_ascii_digit()).then(|| part.parse().ok()).flatten()
    };
    let (y, m, d) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // Howard Hinnant's days_from_civil.
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

/// `YYYY-MM-DD` for days since 1970-01-01.
fn date(days: i64) -> String {
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Today in UTC, in days since 1970-01-01.
fn today() -> i64 {
    #[cfg(test)]
    if let Some(today) = lock(&STATE).today {
        return today;
    }
    let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    i64::try_from(seconds / 86_400).unwrap_or(0)
}

pub(crate) fn stale(date: &str) -> bool {
    days(date).is_some_and(|date| today() - date > STALE_DAYS)
}

/// Looks up the bank code of an IBAN or national number in the country's bank list, once the code
/// has been typed. `scheme` is `iban` or the national scheme's name.
pub(crate) fn add_bank(answer: &mut Answer, scheme: &str) {
    if !answer.can_complete {
        return;
    }
    let Some(country) = answer.country.clone() else { return };
    let Some(data) = current() else { return };
    let Some(list) = data.bank_list(&country) else { return };
    let Some(&(offset, length)) = list.code_at.get(scheme) else { return };
    let Some(code) = offset.checked_add(length).and_then(|end| answer.electronic.get(offset..end)) else {
        return;
    };
    match list.banks.get(code) {
        Some(entry) => {
            answer.bank = Some(BankDetails {
                name: entry.name.clone(),
                bic: entry.bic.clone(),
                branch: None,
                address: None,
                city: entry.city.clone(),
            });
            if answer.valid {
                answer.confidence = Some(Confidence::Bank);
            }
        }
        None if answer.valid => answer.warnings.push(Warning::BankNotListed),
        None => return,
    }
    answer.source = Some(data.source(&list.source, &list.date));
    answer.stale = stale(&list.date);
}

/// Looks up a valid BIC by its 11-character form in the list for its country.
pub(crate) fn add_bic(answer: &mut Answer) {
    if !answer.valid {
        return;
    }
    let Some(country) = answer.country.clone() else { return };
    let Some(data) = current() else { return };
    let Some(list) = data.bic_list(&country) else { return };
    let mut bic = answer.electronic.clone();
    if bic.len() == 8 {
        bic.push_str("XXX");
    }
    let Some(entry) = list.bics.get(&bic) else { return };
    answer.confidence = Some(Confidence::Bank);
    answer.bank = Some(BankDetails {
        name: entry.name.clone(),
        bic: Some(bic),
        branch: None,
        address: entry.address.clone(),
        city: entry.city.clone(),
    });
    answer.source = Some(data.source(&list.source, &list.date));
    answer.stale = stale(&list.date);
}

/// Gunzips a tar archive and gives its regular files by name. Names lose a leading `./`, folders
/// are skipped, and anything else, or a name that is absolute or has `..`, refuses the archive.
pub(crate) fn unpack(archive: &[u8]) -> Result<HashMap<String, Vec<u8>>, String> {
    let mut tar = Vec::new();
    flate2::read::GzDecoder::new(archive)
        .take(MAX_UNPACKED + 1)
        .read_to_end(&mut tar)
        .map_err(|e| format!("the archive doesn't unpack: {e}"))?;
    if tar.len() as u64 > MAX_UNPACKED {
        return Err("the archive unpacks to more than 512 MiB".into());
    }
    read_tar(&tar)
}

fn read_tar(tar: &[u8]) -> Result<HashMap<String, Vec<u8>>, String> {
    let mut files = HashMap::new();
    let mut at = 0;
    while at + 512 <= tar.len() {
        let header = &tar[at..at + 512];
        if header.iter().all(|&b| b == 0) {
            return Ok(files);
        }
        // A text field: without the NULs that pad it.
        let field = |from: usize, to: usize| {
            let part = &header[from..to];
            &part[..part.iter().rposition(|&b| b != 0).map_or(0, |last| last + 1)]
        };
        // A number field: 1 to 11 octal digits, padded with spaces and NULs.
        let octal = |from: usize, to: usize| -> Result<u64, String> {
            let part = &header[from..to];
            let pad = |b: &u8| *b == b' ' || *b == 0;
            let start = part.iter().position(|b| !pad(b)).unwrap_or(part.len());
            let end = part.iter().rposition(|b| !pad(b)).map_or(start, |last| last + 1);
            let digits = &part[start..end];
            if !(1..=11).contains(&digits.len()) || !digits.iter().all(|b| (b'0'..=b'7').contains(b)) {
                return Err("a bad tar header".into());
            }
            Ok(digits.iter().fold(0, |n, &b| n * 8 + u64::from(b - b'0')))
        };
        let sum: u64 =
            header.iter().enumerate().map(|(i, &b)| if (148..156).contains(&i) { 32 } else { u64::from(b) }).sum();
        if !field(257, 262).starts_with(b"ustar") || octal(148, 156)? != sum {
            return Err("a bad tar header".into());
        }
        let size = usize::try_from(octal(124, 136)?).map_err(|_| "a bad tar header")?;
        let (prefix, name) = (field(345, 500), field(0, 100));
        let name = if prefix.is_empty() { name.to_vec() } else { [prefix, b"/", name].concat() };
        let name = String::from_utf8(name).map_err(|_| "a tar name that isn't UTF-8")?;
        let start = at + 512;
        let end = start.checked_add(size).filter(|&end| end <= tar.len()).ok_or("a cut-off tar archive")?;
        let path = tar_path(&name)?;
        match header[156] {
            b'0' | 0 => {
                let path = path.filter(|p| !p.ends_with('/')).ok_or_else(|| format!("a bad file name {name:?}"))?;
                if files.insert(path, tar[start..end].to_vec()).is_some() {
                    return Err(format!("the file {name:?} twice"));
                }
            }
            b'5' => {}
            kind => return Err(format!("{name:?} isn't a file or folder (type {:?})", char::from(kind))),
        }
        at = start + size.div_ceil(512) * 512;
    }
    Err("a cut-off tar archive".into())
}

/// The name without a leading `./`, `None` for the archive's own folder `.`. Refuses absolute names
/// and any with `..`, a backslash or NUL.
fn tar_path(name: &str) -> Result<Option<String>, String> {
    let bad = || format!("a bad name {name:?}");
    if name.starts_with('/') || name.contains(['\\', '\0']) || name.split('/').any(|part| part == "..") {
        return Err(bad());
    }
    let path = name.strip_prefix("./").unwrap_or(name);
    if path.is_empty() || path == "." {
        return Ok(None);
    }
    let parts: Vec<&str> = path.trim_end_matches('/').split('/').collect();
    if parts.iter().any(|part| part.is_empty() || *part == ".") {
        return Err(bad());
    }
    Ok(Some(path.to_owned()))
}

/// What an update did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Updated {
    /// Whether newer data was fetched.
    pub updated: bool,
    /// The date of the data in use after the update.
    pub date: String,
    /// The date of the data in use before, or `None` if there was none.
    pub previous: Option<String>,
}

/// Why an update failed. The data held is as it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateError {
    message: String,
    /// Whether it was the update of Vocalink's files that failed.
    vocalink: bool,
}

impl UpdateError {
    fn data(message: String) -> UpdateError {
        UpdateError { message, vocalink: false }
    }

    fn vocalink(message: String) -> UpdateError {
        UpdateError { message, vocalink: true }
    }
}

impl std::fmt::Display for UpdateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.vocalink {
            write!(f, "Vocalink's modulus checking files weren't fetched: {}", self.message)
        } else {
            write!(f, "the bank data wasn't updated: {}", self.message)
        }
    }
}

impl std::error::Error for UpdateError {}

#[cfg_attr(not(feature = "update"), allow(dead_code))]
fn fail<T>(message: impl Into<String>) -> Result<T, UpdateError> {
    Err(UpdateError::data(message.into()))
}

/// Fetches the newest data release into `dir` if it is newer than the data in use, as
/// docs/data-file.md says, and uses it from then on if `dir` is the directory given to
/// [`use_dir`].
///
/// # Errors
///
/// [`UpdateError`] if there is no data release, it can't be fetched or it doesn't verify. Nothing
/// in `dir` changes then.
#[cfg(feature = "update")]
pub fn update(dir: &Path) -> Result<Updated, UpdateError> {
    let (keys, shipped) = {
        let mut state = lock(&STATE);
        (state.keys(), state.shipped())
    };
    let updated = update_with(dir, &fetch, &keys, shipped)?;
    if updated.updated {
        lock(&STATE).chosen = None;
    }
    Ok(updated)
}

#[cfg(feature = "update")]
fn fetch(url: &str) -> Result<Vec<u8>, String> {
    fetch_limited(url, "application/vnd.github+json", MAX_DOWNLOAD)
}

/// A URL's body, refused if it is more than `limit` bytes.
#[cfg(feature = "update")]
fn fetch_limited(url: &str, accept: &str, limit: usize) -> Result<Vec<u8>, String> {
    static AGENT: LazyLock<ureq::Agent> = LazyLock::new(ureq::Agent::new_with_defaults);
    let mut response = AGENT
        .get(url)
        .header("Accept", accept)
        .header("User-Agent", "outafrica-laravel-bank")
        .call()
        .map_err(|e| format!("{url}: {e}"))?;
    let body =
        response.body_mut().with_config().limit(limit as u64 + 1).read_to_vec().map_err(|e| format!("{url}: {e}"))?;
    if body.len() > limit {
        return Err(format!("{url} is larger than {} MiB", limit >> 20));
    }
    Ok(body)
}

/// What fetching Vocalink's files did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VocalinkUpdated {
    /// Whether either file differs from the copy held before.
    pub updated: bool,
    /// The copy's date now: today (UTC).
    pub date: String,
    /// The date of the copy held before, or `None` if there was none.
    pub previous: Option<String>,
}

/// Fetches Vocalink's modulus checking files from Vocalink's own site into `dir` as
/// `vocalink.json`, as docs/uk-modulus.md says, and uses them from then on if `dir` is the
/// directory given to [`use_dir`] and they are newer than the app's own copy. Each fetch is limited
/// to 4 MiB.
///
/// # Errors
///
/// [`UpdateError`] if the page, either file or the link to it can't be had, a file doesn't parse or
/// the weight table lost more than a tenth of its lines. Nothing in `dir` changes then.
#[cfg(feature = "update")]
pub fn update_vocalink(dir: &Path) -> Result<VocalinkUpdated, UpdateError> {
    let fetch = |url: &str| fetch_limited(url, "text/html, text/plain, */*;q=0.8", vocalink::MAX_FILE);
    let updated = vocalink::update_with(dir, &fetch)?;
    lock(&STATE).vocalink = None;
    Ok(updated)
}

#[cfg_attr(not(feature = "update"), allow(dead_code))]
#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[cfg_attr(not(feature = "update"), allow(dead_code))]
#[derive(Deserialize)]
struct Asset {
    name: String,
}

/// The update's steps, with the downloads done by `fetch` and the given keys.
#[cfg_attr(not(feature = "update"), allow(dead_code))]
pub(crate) fn update_with(
    dir: &Path,
    fetch: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    keys: &Keys,
    shipped: Option<Arc<Data>>,
) -> Result<Updated, UpdateError> {
    // 1. The newest data release.
    let listing = fetch(RELEASES).map_err(UpdateError::data)?;
    let releases: Vec<Release> = serde_json::from_slice(&listing)
        .map_err(|e| UpdateError::data(format!("the release list doesn't read: {e}")))?;
    let Some((release, date)) = releases
        .iter()
        .filter(|r| !r.draft && !r.prerelease)
        .filter_map(|r| folder_date(&r.tag_name).filter(|d| days(d).is_some()).map(|d| (r, d)))
        .max_by(|a, b| a.0.tag_name.cmp(&b.0.tag_name))
    else {
        return fail("there is no data release");
    };

    // 2. Stop if it isn't newer than the data in use.
    let held = newer(shipped, load_dir(dir, keys).map(Arc::new));
    let previous = held.as_ref().map(|d| d.date.clone());
    if let Some(previous) = &previous
        && date <= *previous
    {
        return Ok(Updated { updated: false, date: previous.clone(), previous: Some(previous.clone()) });
    }

    // 3. The manifest, its signature and any key change.
    let tag = &release.tag_name;
    let download = |name: &str| fetch(&format!("{DOWNLOADS}/{tag}/{name}")).map_err(UpdateError::data);
    let manifest_bytes = download("manifest.json")?;
    let signature = download("manifest.json.sig")?;
    let has = |name: &str| release.assets.iter().any(|a| a.name == name);
    let change = if has("key-change.json") && has("key-change.json.sig") {
        Some((download("key-change.json")?, download("key-change.json.sig")?))
    } else {
        None
    };

    // 4 and 5. The signature, by the key in use or a key change, the format and the date.
    let monthly = held.as_ref().map_or(keys.monthly, |d| d.key);
    let change_ref = change.as_ref().map(|(c, s)| (c.as_slice(), s.as_slice()));
    let Some((manifest, _)) = verify(&manifest_bytes, &signature, change_ref, &monthly, &keys.offline) else {
        return fail(format!("the manifest of {tag} isn't signed by a trusted key, or isn't format 2"));
    };
    if manifest.date != date {
        return fail(format!("the manifest of {tag} is dated {}", manifest.date));
    }

    // 6. The archive.
    let archive = download("bank-data.tar.gz")?;
    if archive.len() > MAX_DOWNLOAD {
        return fail("the archive is more than 64 MiB");
    }
    let mut files = unpack(&archive).map_err(UpdateError::data)?;
    if files.remove("manifest.json").as_deref() != Some(manifest_bytes.as_slice()) {
        return fail("the archive's manifest isn't the one signed");
    }
    for (path, bytes) in &files {
        if manifest.files.get(path) != Some(&sha256(bytes)) {
            return fail(format!("{path} isn't in the manifest, or its SHA-256 doesn't match"));
        }
    }
    if let Some(missing) = manifest.files.keys().find(|path| !files.contains_key(*path)) {
        return fail(format!("the archive has no {missing}"));
    }

    // 7. Write it to a new folder, then point `current` at it.
    files.insert("manifest.json".into(), manifest_bytes);
    files.insert("manifest.json.sig".into(), signature);
    if let Some((change, change_signature)) = change {
        files.insert("key-change.json".into(), change);
        files.insert("key-change.json.sig".into(), change_signature);
    }
    let before = current_folder(dir);
    install(dir, tag, &files)
        .map_err(|e| UpdateError::data(format!("the data couldn't be written to {}: {e}", dir.display())))?;
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if folder_date(&name).is_some() && name < *tag && Some(&name) != before.as_ref() {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
    }
    Ok(Updated { updated: true, date, previous })
}

/// A name no other update running at the same time uses.
#[cfg_attr(not(feature = "update"), allow(dead_code))]
fn unique(prefix: &str) -> String {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    format!(".{prefix}-{}-{nanos}", std::process::id())
}

#[cfg_attr(not(feature = "update"), allow(dead_code))]
fn install(dir: &Path, tag: &str, files: &HashMap<String, Vec<u8>>) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let temp = dir.join(unique("new"));
    let written = (|| {
        for (path, bytes) in files {
            let path = temp.join(path);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(path, bytes)?;
        }
        let folder = dir.join(tag);
        if folder.exists() {
            // A folder of that date that isn't in use, left by an update that didn't finish.
            fs::remove_dir_all(&folder)?;
        }
        fs::rename(&temp, &folder)
    })();
    if let Err(e) = written {
        let _ = fs::remove_dir_all(&temp);
        return Err(e);
    }
    let pointer = dir.join(unique("current"));
    let pointed = fs::write(&pointer, tag).and_then(|()| fs::rename(&pointer, dir.join("current")));
    if let Err(e) = pointed {
        let _ = fs::remove_file(&pointer);
        let _ = fs::remove_dir_all(dir.join(tag));
        return Err(e);
    }
    Ok(())
}

mod vocalink;

pub(crate) use vocalink::SOURCE as VOCALINK_SOURCE;

#[cfg(test)]
mod random_input;
#[cfg(test)]
mod tests;
