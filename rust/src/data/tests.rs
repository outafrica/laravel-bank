//! The data tests: the shared cases in e2e/cases/updates.json and lookups.json, with the test
//! releases in e2e/data/, and some of Rust's own.

use std::io::Write;

use serde_json::Value;

use super::*;

/// The tests share the data in use, so they take turns.
pub(super) static TURN: Mutex<()> = Mutex::new(());

fn e2e(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../e2e").join(path)
}

/// Only the repository has e2e/; a published crate doesn't.
fn has_e2e() -> bool {
    e2e("data/releases.json").exists()
}

fn read_json(path: &str) -> Value {
    serde_json::from_slice(&fs::read(e2e(path)).unwrap()).unwrap()
}

fn test_keys() -> Keys {
    Keys::from_json(&fs::read_to_string(e2e("data/keys.json")).unwrap()).unwrap()
}

fn release_file(tag: &str, name: &str) -> Vec<u8> {
    fs::read(e2e(&format!("data/releases/{tag}/{name}"))).unwrap()
}

/// A directory of its own under the system's temporary one, removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> TempDir {
        static COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("laravel-bank-test{}", unique(&n.to_string())));
        fs::create_dir_all(&path).unwrap();
        TempDir(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Serves the release list with just the offered releases, and their files.
fn fake_fetch(offered: &[String]) -> impl Fn(&str) -> Result<Vec<u8>, String> + '_ {
    let releases = read_json("data/releases.json");
    move |url: &str| {
        if url == RELEASES {
            let list: Vec<&Value> = offered.iter().map(|tag| &releases[tag]).collect();
            return Ok(serde_json::to_vec(&list).unwrap());
        }
        let rest = url.strip_prefix(DOWNLOADS).and_then(|r| r.strip_prefix('/')).ok_or(format!("no {url}"))?;
        let (tag, name) = rest.split_once('/').ok_or(format!("no {url}"))?;
        if !offered.iter().any(|t| t == tag) {
            return Err(format!("no {url}"));
        }
        fs::read(e2e(&format!("data/releases/{tag}/{name}"))).map_err(|e| format!("{url}: {e}"))
    }
}

fn update_to(dir: &Path, offered: &[String]) -> Result<Updated, UpdateError> {
    update_with(dir, &fake_fetch(offered), &test_keys(), None)
}

/// Puts the hooks in place: the test keys, the shipped data (none if `None`), the directory and
/// today's date.
fn set(shipped: Option<(Vec<u8>, Vec<u8>)>, dir: Option<&Path>, today: &str) {
    let mut state = lock(&STATE);
    *state = State::default();
    state.keys = Some(test_keys());
    state.shipped_bytes = Some(shipped.unwrap_or_default());
    state.today = Some(days(today).unwrap());
    state.dir = dir.map(Path::to_path_buf);
    state.now = Some(0);
}

fn reset() {
    *lock(&STATE) = State::default();
}

fn listing(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut found = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(at) = stack.pop() {
        for entry in fs::read_dir(at).unwrap().flatten() {
            let path = entry.path();
            let name = path.strip_prefix(dir).unwrap().to_string_lossy().into_owned();
            if path.is_dir() {
                found.push((name, Vec::new()));
                stack.push(path);
            } else {
                found.push((name, fs::read(&path).unwrap()));
            }
        }
    }
    found.sort();
    found
}

#[test]
fn updates_take_or_refuse_releases_as_the_shared_cases_say() {
    if !has_e2e() {
        return;
    }
    let _turn = lock(&TURN);
    let cases = read_json("cases/updates.json");
    let mut wrong = Vec::new();
    for case in cases.as_array().unwrap() {
        let note = case["note"].as_str().unwrap();
        let tags = |field: &str| -> Vec<String> {
            case[field].as_array().unwrap().iter().map(|t| t.as_str().unwrap().to_owned()).collect()
        };
        let dir = TempDir::new();
        for tag in tags("held") {
            update_to(&dir.0, std::slice::from_ref(&tag)).unwrap_or_else(|e| panic!("{note}: holding {tag}: {e}"));
        }
        let before = listing(&dir.0);
        let result = update_to(&dir.0, &tags("offered"));
        let date = load_dir(&dir.0, &test_keys()).map(|d| d.date);
        let expect = &case["expect"];
        if result.is_err() != expect["error"].as_bool().unwrap() {
            wrong.push(format!("{note}: {result:?}"));
        }
        if result.as_ref().is_ok_and(|r| Value::Bool(r.updated) != expect["updated"]) {
            wrong.push(format!("{note}: updated is {result:?}, want {}", expect["updated"]));
        }
        if serde_json::to_value(&date).unwrap() != expect["date"] {
            wrong.push(format!("{note}: date is {date:?}, want {}", expect["date"]));
        }
        if result.is_err() && listing(&dir.0) != before {
            wrong.push(format!("{note}: a failed update changed the directory"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

fn check(scheme: &str, input: &str) -> Answer {
    match scheme {
        "iban" => crate::iban::check(input),
        "bic" => crate::bic::check(input),
        _ => crate::routing::check(scheme, input).unwrap(),
    }
}

#[test]
fn lookups_answer_as_the_shared_cases_say() {
    if !has_e2e() {
        return;
    }
    let _turn = lock(&TURN);
    let cases = read_json("cases/lookups.json");
    let mut wrong = Vec::new();
    for case in cases.as_array().unwrap() {
        let note = case["note"].as_str().unwrap();
        let dir = TempDir::new();
        update_to(&dir.0, &[case["data"].as_str().unwrap().to_owned()]).unwrap();
        set(None, Some(&dir.0), case["today"].as_str().unwrap());
        let input = case["input"].as_str().unwrap();
        let got = serde_json::to_value(check(case["scheme"].as_str().unwrap(), input)).unwrap();
        for (field, want) in case["expect"].as_object().unwrap() {
            if &got[field] != want {
                wrong.push(format!("{input:?} ({note}): {field} is {}, want {want}", got[field]));
            }
        }
    }
    reset();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A tar entry, as GNU tar writes it.
fn tar_entry(name: &str, kind: u8, data: &[u8]) -> Vec<u8> {
    let mut header = [0u8; 512];
    header[..name.len()].copy_from_slice(name.as_bytes());
    header[100..108].copy_from_slice(b"0000644\0");
    header[108..116].copy_from_slice(b"0000000\0");
    header[116..124].copy_from_slice(b"0000000\0");
    header[124..136].copy_from_slice(format!("{:011o}\0", data.len()).as_bytes());
    header[136..148].copy_from_slice(b"00000000000\0");
    header[156] = kind;
    header[257..263].copy_from_slice(b"ustar\0");
    header[263..265].copy_from_slice(b"00");
    header[148..156].copy_from_slice(b"        ");
    let sum: u32 = header.iter().map(|&b| u32::from(b)).sum();
    header[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
    let mut entry = header.to_vec();
    entry.extend_from_slice(data);
    entry.resize(entry.len().div_ceil(512) * 512, 0);
    entry
}

fn tar_gz(entries: &[Vec<u8>]) -> Vec<u8> {
    let mut tar = entries.concat();
    tar.extend_from_slice(&[0; 1024]);
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    gz.write_all(&tar).unwrap();
    gz.finish().unwrap()
}

/// A release's archive built again, leaving out the files named, with its manifest's signature.
fn shipped(tag: &str, leave_out: &[&str]) -> (Vec<u8>, Vec<u8>) {
    let files = unpack(&release_file(tag, "bank-data.tar.gz")).unwrap();
    let mut names: Vec<&String> = files.keys().filter(|n| !leave_out.contains(&n.as_str())).collect();
    names.sort();
    let mut entries = vec![tar_entry("./", b'5', b""), tar_entry("./banks/", b'5', b"")];
    entries.extend(names.iter().map(|name| tar_entry(&format!("./{name}"), b'0', &files[*name])));
    (tar_gz(&entries), release_file(tag, "manifest.json.sig"))
}

fn held(dir: &Path, tag: &str) {
    update_to(dir, &[tag.to_owned()]).unwrap();
}

const ING: &str = "DE12500105170648489890";

#[test]
fn the_newer_of_the_shipped_and_refreshed_data_is_used() {
    if !has_e2e() {
        return;
    }
    let _turn = lock(&TURN);
    let dir = TempDir::new();

    held(&dir.0, "data-2026.12.20");
    set(Some(shipped("data-2027.01.03", &[])), Some(&dir.0), "2027-01-03");
    let data = current().unwrap();
    assert_eq!(data.date(), "2027-01-03");
    assert!(matches!(data.store, Store::Memory(_)));
    assert_eq!(crate::iban::check(ING).confidence, Some(Confidence::Bank));

    let dir = TempDir::new();
    held(&dir.0, "data-2027.01.03");
    set(Some(shipped("data-2026.12.20", &[])), Some(&dir.0), "2027-01-03");
    let data = current().unwrap();
    assert_eq!(data.date(), "2027-01-03");
    assert!(matches!(data.store, Store::Folder(_)));
    assert_eq!(crate::iban::check(ING).confidence, Some(Confidence::Bank));

    // Without the directory, the shipped data.
    use_dir(None);
    assert_eq!(current().unwrap().date(), "2026-12-20");
    assert_eq!(crate::iban::check(ING).warnings, vec![Warning::BankNotListed]);
    reset();
}

#[test]
fn tampered_data_in_the_directory_is_passed_over() {
    if !has_e2e() {
        return;
    }
    let _turn = lock(&TURN);
    let dir = TempDir::new();
    held(&dir.0, "data-2027.01.03");
    let manifest = dir.0.join("data-2027.01.03/manifest.json");
    let text = fs::read_to_string(&manifest).unwrap().replace("2027-01-02", "2027-01-09");
    fs::write(&manifest, text).unwrap();
    set(Some(shipped("data-2026.12.20", &[])), Some(&dir.0), "2027-01-03");
    assert_eq!(current().unwrap().date(), "2026-12-20");
    set(None, Some(&dir.0), "2027-01-03");
    assert!(current().is_none());

    // A list that doesn't match its SHA-256 isn't used.
    let dir = TempDir::new();
    held(&dir.0, "data-2027.01.03");
    let list = dir.0.join("data-2027.01.03/banks/DE.json");
    fs::write(&list, fs::read_to_string(&list).unwrap().replace("Commerzbank", "Commerzbonk")).unwrap();
    set(None, Some(&dir.0), "2027-01-03");
    let answer = crate::iban::check("DE89370400440532013000");
    assert!(answer.valid);
    assert_eq!((answer.confidence, answer.bank, answer.source), (Some(Confidence::Format), None, None));

    // A `current` that isn't a data folder's name.
    fs::write(dir.0.join("current"), "../data-2027.01.03").unwrap();
    use_dir(Some(dir.0.clone()));
    assert!(current().is_none());
    reset();
}

#[test]
fn a_country_the_shipped_data_lacks_comes_with_the_refreshed_data() {
    if !has_e2e() {
        return;
    }
    let _turn = lock(&TURN);
    let banamex = "002180000118359710";
    set(Some(shipped("data-2026.12.20", &["banks/MX.json"])), None, "2026-12-20");
    assert_eq!(current().unwrap().date(), "2026-12-20");
    let answer = crate::routing::check("mx_clabe", banamex).unwrap();
    assert_eq!((answer.confidence, answer.bank), (Some(Confidence::Format), None));

    let dir = TempDir::new();
    held(&dir.0, "data-2027.01.03");
    use_dir(Some(dir.0.clone()));
    let answer = crate::routing::check("mx_clabe", banamex).unwrap();
    assert_eq!(answer.confidence, Some(Confidence::Bank));
    assert_eq!(answer.bank.unwrap().name.as_deref(), Some("BANAMEX"));
    reset();
}

#[test]
fn an_update_follows_a_key_change_and_keeps_it() {
    if !has_e2e() {
        return;
    }
    let _turn = lock(&TURN);
    let dir = TempDir::new();
    held(&dir.0, "data-2027.01.03");
    held(&dir.0, "data-2027.02.03");
    assert!(dir.0.join("data-2027.02.03/key-change.json.sig").exists());
    // The one before is kept.
    assert!(dir.0.join("data-2027.01.03").exists());
    held(&dir.0, "data-2027.02.03");
    assert_eq!(fs::read_to_string(dir.0.join("current")).unwrap(), "data-2027.02.03");
}

#[test]
fn an_archive_with_anything_but_files_and_folders_is_refused() {
    let file = tar_entry("./banks/DE.json", b'0', b"{}");
    let ok = unpack(&tar_gz(&[tar_entry(".", b'5', b""), tar_entry("./banks", b'5', b""), file.clone()])).unwrap();
    assert_eq!(ok.keys().collect::<Vec<_>>(), ["banks/DE.json"]);

    for bad in [
        tar_entry("../x", b'0', b"x"),
        tar_entry("./banks/../../x", b'0', b"x"),
        tar_entry("/etc/x", b'0', b"x"),
        tar_entry("./link", b'2', b""),
        tar_entry("./hard", b'1', b""),
        tar_entry("./pax", b'x', b""),
        tar_entry("./fifo", b'6', b""),
    ] {
        assert!(unpack(&tar_gz(&[file.clone(), bad])).is_err());
    }
    assert!(unpack(&tar_gz(&[file.clone(), file])).is_err());
    assert!(unpack(b"not gzip").is_err());
}

#[test]
fn dates_count_days() {
    assert_eq!(days("1970-01-01"), Some(0));
    assert_eq!(days("2027-02-10").unwrap() - days("2026-12-18").unwrap(), 54);
    assert_eq!(days("2027-02-01").unwrap() - days("2026-12-18").unwrap(), 45);
    assert_eq!(days("2026-13-01"), None);
    assert_eq!(folder_date("data-2026.12.20").as_deref(), Some("2026-12-20"));
    assert_eq!(folder_date("data-2026-12-20"), None);
}

#[test]
fn data_another_process_writes_is_picked_up_within_a_minute() {
    if !has_e2e() {
        return;
    }
    let _turn = lock(&TURN);
    let dir = TempDir::new();
    held(&dir.0, "data-2026.12.20");
    set(None, Some(&dir.0), "2027-01-03");
    lock(&STATE).now = Some(1_000);
    assert_eq!(current().unwrap().date(), "2026-12-20");

    // Not through this process's update, so nothing here is told.
    held(&dir.0, "data-2027.01.03");
    lock(&STATE).now = Some(1_030);
    assert_eq!(current().unwrap().date(), "2026-12-20");
    assert_eq!(crate::iban::check(ING).warnings, vec![Warning::BankNotListed]);
    lock(&STATE).now = Some(1_061);
    assert_eq!(current().unwrap().date(), "2027-01-03");
    assert_eq!(crate::iban::check(ING).confidence, Some(Confidence::Bank));

    // A directory that didn't load is tried again the same way.
    let empty = TempDir::new();
    use_dir(Some(empty.0.clone()));
    assert!(current().is_none());
    held(&empty.0, "data-2026.12.20");
    lock(&STATE).now = Some(1_090);
    assert!(current().is_none());
    lock(&STATE).now = Some(1_122);
    assert_eq!(current().unwrap().date(), "2026-12-20");
    reset();
}

/// Writes a downloaded copy of Vocalink's files into `dir`.
fn write_vocalink(dir: &Path, date: &str, valacdos: &str, scsubtab: &str) {
    let json = serde_json::json!({
        "format": 1, "date": date, "valacdos_url": "x", "scsubtab_url": "y", "valacdos": valacdos, "scsubtab": scsubtab,
    });
    fs::write(dir.join("vocalink.json"), serde_json::to_vec(&json).unwrap()).unwrap();
}

fn made_up(name: &str) -> String {
    fs::read_to_string(e2e(&format!("data/modulus/{name}"))).unwrap()
}

/// The app's own copy of the made-up files, with valacdos.txt last changed at `changed` seconds
/// since 1970.
fn own_vocalink(changed: u64) -> TempDir {
    let folder = TempDir::new();
    fs::write(folder.0.join("valacdos.txt"), made_up("valacdos.txt")).unwrap();
    fs::write(folder.0.join("scsubtab.txt"), made_up("scsubtab.txt")).unwrap();
    let file = fs::File::options().write(true).open(folder.0.join("valacdos.txt")).unwrap();
    file.set_modified(UNIX_EPOCH + std::time::Duration::from_secs(changed)).unwrap();
    folder
}

/// Seconds since 1970 at a time of a day.
fn at(date: &str, seconds: u64) -> u64 {
    u64::try_from(days(date).unwrap()).unwrap() * 86_400 + seconds
}

#[test]
fn uk_accounts_are_checked_as_the_shared_cases_say() {
    if !has_e2e() {
        return;
    }
    let _turn = lock(&TURN);
    let file = read_json("cases/modulus.json");
    let dir = TempDir::new();
    write_vocalink(&dir.0, file["date"].as_str().unwrap(), &made_up("valacdos.txt"), &made_up("scsubtab.txt"));
    let cases = file["cases"].as_array().unwrap();
    assert!(!cases.is_empty());
    let mut wrong = Vec::new();
    for case in cases {
        set(None, Some(&dir.0), case["today"].as_str().unwrap());
        let (input, note) = (case["input"].as_str().unwrap(), case["note"].as_str().unwrap());
        let got = serde_json::to_value(check(case["scheme"].as_str().unwrap(), input)).unwrap();
        for (field, want) in case["expect"].as_object().unwrap() {
            if &got[field] != want {
                wrong.push(format!("{input:?} ({note}): {field} is {}, want {want}", got[field]));
            }
        }
    }
    reset();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn vocalink_updates_fetch_or_refuse_the_files_as_the_shared_cases_say() {
    if !has_e2e() {
        return;
    }
    let _turn = lock(&TURN);
    let file = read_json("cases/vocalink_updates.json");
    assert_eq!(file["page"], vocalink::PAGE);
    let texts = &file["texts"];
    let text = |name: &Value| -> Value { name.as_str().map_or(Value::Null, |name| texts[name].clone()) };
    let mut wrong = Vec::new();
    for case in file["cases"].as_array().unwrap() {
        let note = case["note"].as_str().unwrap();
        set(None, None, case["today"].as_str().unwrap());
        let dir = TempDir::new();
        let before = &case["before"];
        if !before.is_null() {
            let (valacdos, scsubtab) = (text(&before["valacdos"]), text(&before["scsubtab"]));
            write_vocalink(
                &dir.0,
                before["date"].as_str().unwrap(),
                valacdos.as_str().unwrap(),
                scsubtab.as_str().unwrap(),
            );
        }
        let held = fs::read(dir.0.join("vocalink.json")).ok();
        let responses = &case["responses"];
        let fetch = |url: &str| -> Result<Vec<u8>, String> {
            match &responses[url] {
                Value::String(body) => Ok(body.clone().into_bytes()),
                Value::Object(named) => Ok(texts[named["text"].as_str().unwrap()].as_str().unwrap().into()),
                _ => Err(format!("404 {url}")),
            }
        };
        let result = vocalink::update_with(&dir.0, &fetch);
        let copy: Value =
            fs::read(dir.0.join("vocalink.json")).map_or(Value::Null, |bytes| serde_json::from_slice(&bytes).unwrap());
        let got = serde_json::json!({
            "error": result.is_err(),
            "updated": result.as_ref().is_ok_and(|r| r.updated),
            "date": copy["date"],
            "valacdos": copy["valacdos"],
            "scsubtab": copy["scsubtab"],
        });
        let expect = &case["expect"];
        let want = serde_json::json!({
            "error": expect["error"],
            "updated": expect["updated"],
            "date": expect["date"],
            "valacdos": text(&expect["valacdos"]),
            "scsubtab": text(&expect["scsubtab"]),
        });
        if got != want {
            wrong.push(format!("{note}: {result:?}, date {}", copy["date"]));
        }
        if let Ok(updated) = &result
            && updated.date != case["today"]
        {
            wrong.push(format!("{note}: {updated:?}"));
        }
        if result.is_err() && fs::read(dir.0.join("vocalink.json")).ok() != held {
            wrong.push(format!("{note}: a failed update changed vocalink.json"));
        }
        if listing(&dir.0).iter().any(|(name, _)| name.starts_with(".vocalink-")) {
            wrong.push(format!("{note}: a temporary file was left"));
        }
    }
    reset();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_downloaded_vocalink_copy_is_written_for_php_and_go_to_read() {
    if !has_e2e() {
        return;
    }
    let _turn = lock(&TURN);
    set(None, None, "2027-01-10");
    let dir = TempDir::new();
    let page = r#"<a HREF = '/media/a/valacdos.txt'>x</a><a href="https://www.vocalink.com/media/b/scsubtab.txt?v=1&amp;x=2">y</a>"#;
    let fetch = |url: &str| -> Result<Vec<u8>, String> {
        match url {
            vocalink::PAGE => Ok(page.into()),
            "https://www.vocalink.com/media/a/valacdos.txt" => Ok(made_up("valacdos.txt").into()),
            "https://www.vocalink.com/media/b/scsubtab.txt?v=1&x=2" => Ok(made_up("scsubtab.txt").into()),
            _ => Err(format!("404 {url}")),
        }
    };
    let updated = vocalink::update_with(&dir.0, &fetch).unwrap();
    assert_eq!(updated, VocalinkUpdated { updated: true, date: "2027-01-10".into(), previous: None });
    let copy: Value = serde_json::from_slice(&fs::read(dir.0.join("vocalink.json")).unwrap()).unwrap();
    assert_eq!(copy["format"], 1);
    assert_eq!(copy["valacdos_url"], "https://www.vocalink.com/media/a/valacdos.txt");
    assert_eq!(copy["scsubtab_url"], "https://www.vocalink.com/media/b/scsubtab.txt?v=1&x=2");
    assert_eq!(vocalink::downloaded(&dir.0).unwrap().copy.date, "2027-01-10");

    // A file over 4 MiB is refused.
    let big = |url: &str| -> Result<Vec<u8>, String> {
        if url == vocalink::PAGE { Ok(vec![b' '; vocalink::MAX_FILE + 1]) } else { fetch(url) }
    };
    assert!(vocalink::update_with(&dir.0, &big).unwrap_err().to_string().contains("larger than 4 MiB"));
    reset();
}

#[test]
fn an_apps_own_vocalink_copy_works_with_no_download() {
    if !has_e2e() {
        return;
    }
    let _turn = lock(&TURN);
    set(None, None, "2027-01-10");
    let own = own_vocalink(at("2027-01-05", 12 * 3600));
    use_vocalink_copy(Some(own.0.clone()));
    let answer = crate::routing::check("gb_account", "990000 12575329").unwrap();
    assert!(answer.valid);
    assert_eq!(answer.source, Some(Source { name: vocalink::SOURCE.into(), date: "2027-01-05".into() }));
    assert!(!answer.stale);
    let answer = crate::routing::check("gb_account", "990000 12345678").unwrap();
    assert_eq!((answer.valid, answer.reason), (false, Some(crate::Reason::BadCheckDigits)));
    assert_eq!(crate::iban::check("GB87NWBK99010012345678").reason, Some(crate::Reason::BadNationalCheckDigits));

    // Old, but still used.
    set(None, None, "2027-03-10");
    use_vocalink_copy(Some(own.0.clone()));
    let answer = crate::routing::check("gb_account", "990000 12575329").unwrap();
    assert!(answer.valid && answer.stale);

    use_vocalink_copy(None);
    assert_eq!(crate::routing::check("gb_account", "990000 12345678").unwrap().warnings, [Warning::AccountNotChecked]);
    reset();
}

#[test]
fn the_newer_vocalink_copy_is_used_and_the_apps_own_on_the_same_day() {
    if !has_e2e() {
        return;
    }
    let _turn = lock(&TURN);
    let dir = TempDir::new();
    // The downloaded copy has no rules for 990000, so an account there isn't checked with it.
    let table = "991400 991400 DBLAL    2    1    2    1    2    1    2    1    2    1    2    1    2    1\r\n";
    write_vocalink(&dir.0, "2027-01-06", table, "");
    set(None, Some(&dir.0), "2027-01-10");
    let own = own_vocalink(at("2027-01-05", 86_399));
    use_vocalink_copy(Some(own.0.clone()));
    assert_eq!(vocalink_copy().unwrap().date, "2027-01-06");
    assert_eq!(crate::routing::check("gb_account", "990000 12345678").unwrap().warnings, [Warning::AccountNotChecked]);

    let own = own_vocalink(at("2027-01-06", 0));
    use_vocalink_copy(Some(own.0.clone()));
    assert_eq!(vocalink_copy().unwrap().date, "2027-01-06");
    assert!(!crate::routing::check("gb_account", "990000 12345678").unwrap().valid);

    // A copy written by another process is picked up within a minute.
    lock(&STATE).now = Some(1_000);
    use_vocalink_copy(Some(own.0.clone()));
    assert_eq!(vocalink_copy().unwrap().date, "2027-01-06");
    write_vocalink(&dir.0, "2027-01-07", table, "");
    lock(&STATE).now = Some(1_059);
    assert_eq!(vocalink_copy().unwrap().date, "2027-01-06");
    lock(&STATE).now = Some(1_060);
    assert_eq!(vocalink_copy().unwrap().date, "2027-01-07");
    reset();
}

#[test]
fn a_vocalink_copy_that_doesnt_parse_is_passed_over() {
    if !has_e2e() {
        return;
    }
    let _turn = lock(&TURN);
    let dir = TempDir::new();
    write_vocalink(&dir.0, "2027-01-09", "990000 990099 MOD12    1\r\n", "");
    set(None, Some(&dir.0), "2027-01-10");
    let own = own_vocalink(at("2027-01-01", 0));
    use_vocalink_copy(Some(own.0.clone()));
    assert_eq!(vocalink_copy().unwrap().date, "2027-01-01");

    use_vocalink_copy(None);
    let answer = crate::routing::check("gb_account", "990000 12345678").unwrap();
    assert!(answer.valid);
    assert_eq!((answer.source, answer.warnings), (None, vec![Warning::AccountNotChecked]));

    // Nor is an own copy whose weight table doesn't parse.
    fs::write(own.0.join("valacdos.txt"), "990000 990099 MOD10 1 2 3\n").unwrap();
    use_vocalink_copy(Some(own.0.clone()));
    assert!(vocalink_copy().is_none());
    reset();
}

#[test]
fn vocalinks_files_are_read_strictly() {
    let line = "990000 990099 MOD10    0    0    0    0    0    0    7    1    3    7    1    3    7    1";
    assert_eq!(vocalink::parse_rules(&format!("{line}\r\n\r\n \t\n{line}")).unwrap().len(), 2);
    assert_eq!(vocalink::parse_rules(&format!("\t{line}\t14\r\n")).unwrap().len(), 1);
    assert_eq!(vocalink::parse_rules(&format!("{line} 01")).unwrap().len(), 1);
    for bad in [
        String::new(),
        "\r\n".into(),
        format!("{line} 0"),
        format!("{line} 15"),
        format!("{line} 014"),
        format!("{line} 1 2"),
        line.replace("    0    0    0", "    0 1000    0"),
        line.replace("    0    0    0", "    0  +1    0"),
        line.replace("    0    0    0", "    0  --1    0"),
        line.replace("990000", "99000"),
        line.replace("990099", "989999"),
        line.replace("MOD10", "mod10"),
        line.trim_end_matches("    1").to_owned(),
        format!("{line}\r \r\n"),
        format!("{line}\u{b}"),
        "x".repeat(vocalink::MAX_FILE + 1),
    ] {
        assert!(vocalink::parse_rules(&bad).is_none(), "{bad:?}");
    }
    assert_eq!(vocalink::parse_rules(&line.replace("    0    0    0", "   -1  999 -999")).unwrap().len(), 1);
    assert_eq!(vocalink::parse_substitutes("").unwrap().len(), 0);
    assert_eq!(vocalink::parse_substitutes("990701 990702\r\n\n990750\t990700\n").unwrap().len(), 2);
    for bad in ["990701", "990701 990702 990703", "99070 990702", "990701 99070a"] {
        assert!(vocalink::parse_substitutes(bad).is_none(), "{bad:?}");
    }
}

#[test]
fn dates_come_back_from_days() {
    for d in ["1970-01-01", "2000-02-29", "2026-12-31", "2027-01-01", "2100-03-01", "1969-12-31"] {
        assert_eq!(date(days(d).unwrap()), d);
    }
}

/// Run by the release workflow, with SHIPPED_DATA_DATE set, once it has put the newest data
/// release in bankdata. The repository's bankdata files are empty, so elsewhere it passes at once.
#[test]
fn the_shipped_data_verifies_with_the_pinned_keys_and_is_used() {
    let Ok(date) = std::env::var("SHIPPED_DATA_DATE") else { return };
    let _turn = lock(&TURN);
    reset();
    let data = load_archive(SHIPPED_ARCHIVE, SHIPPED_SIGNATURE, &PINNED.monthly)
        .expect("the shipped data verifies with the pinned monthly key");
    assert_eq!(data.date(), date);
    for path in data.files.keys() {
        assert!(data.read(path).is_some(), "{path} is missing or doesn't match the manifest");
    }
    let answer = crate::iban::check("DE89 3704 0044 0532 0130 00");
    assert_eq!(answer.confidence, Some(Confidence::Bank), "{answer:?}");
}
