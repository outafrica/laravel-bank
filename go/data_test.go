package bank

import (
	"archive/tar"
	"bytes"
	"compress/gzip"
	"context"
	"crypto/ed25519"
	"crypto/x509"
	"encoding/json"
	"encoding/pem"
	"errors"
	"io/fs"
	"os"
	"path/filepath"
	"reflect"
	"strings"
	"testing"
	"time"
)

// The bank data, with the test releases in e2e/data/.

const testReleases = "../e2e/data/"

// useTestData trusts the test keys, ships no data and uses no directory, until the test ends.
func useTestData(t *testing.T) {
	t.Helper()
	data, err := os.ReadFile(testReleases + "keys.json")
	if err != nil {
		t.Skip("only the repository has e2e/data")
	}
	keys, err := parseKeys(data)
	if err != nil {
		t.Fatal(err)
	}
	savedKeys, savedArchive, savedSig, savedNow := pinnedKeys, shippedArchive, shippedSig, now
	t.Cleanup(func() {
		pinnedKeys, shippedArchive, shippedSig, now = savedKeys, savedArchive, savedSig, savedNow
		UseDataDir("")
		resetData()
	})
	pinnedKeys, shippedArchive, shippedSig = keys, nil, nil
	UseDataDir("")
	resetData()
}

// ship makes the given archive and signature the shipped data.
func ship(archive, sig []byte) {
	shippedArchive, shippedSig = archive, sig
	resetData()
}

func setToday(t *testing.T, date string) {
	t.Helper()
	day, err := time.Parse(time.DateOnly, date)
	if err != nil {
		t.Fatal(err)
	}
	now = func() time.Time { return day.Add(12 * time.Hour) }
}

func readRelease(t *testing.T, tag, name string) []byte {
	t.Helper()
	data, err := os.ReadFile(testReleases + "releases/" + tag + "/" + name)
	if err != nil {
		t.Fatal(err)
	}
	return data
}

// fakeFetch serves the offered test releases as GitHub would.
func fakeFetch(t *testing.T, offered []string) func(context.Context, string) ([]byte, error) {
	t.Helper()
	var all map[string]json.RawMessage
	data, err := os.ReadFile(testReleases + "releases.json")
	if err != nil {
		t.Fatal(err)
	}
	if err := json.Unmarshal(data, &all); err != nil {
		t.Fatal(err)
	}
	listing := []json.RawMessage{}
	for _, tag := range offered {
		listing = append(listing, all[tag])
	}
	return func(_ context.Context, url string) ([]byte, error) {
		if url == releasesURL {
			return json.Marshal(listing)
		}
		if rest, ok := strings.CutPrefix(url, downloadURL); ok {
			tag, name, _ := strings.Cut(rest, "/")
			for _, offer := range offered {
				if offer == tag && !strings.Contains(name, "/") {
					if data, err := os.ReadFile(testReleases + "releases/" + tag + "/" + name); err == nil {
						return data, nil
					}
				}
			}
		}
		return nil, errors.New(url + ": 404 Not Found")
	}
}

func updateTo(t *testing.T, dir string, offered ...string) (Updated, error) {
	t.Helper()
	return update(context.Background(), dir, fakeFetch(t, offered), pinnedKeys, shippedData())
}

// tree reads every file under dir.
func tree(t *testing.T, dir string) map[string]string {
	t.Helper()
	out := map[string]string{}
	err := filepath.WalkDir(dir, func(path string, d fs.DirEntry, err error) error {
		if err != nil || d.IsDir() {
			return err
		}
		data, err := os.ReadFile(path)
		out[path] = string(data)
		return err
	})
	if err != nil {
		t.Fatal(err)
	}
	return out
}

func TestUpdatesAreAsTheSharedCasesSay(t *testing.T) {
	var cases []struct {
		Note    string   `json:"note"`
		Held    []string `json:"held"`
		Offered []string `json:"offered"`
		Expect  struct {
			Updated bool    `json:"updated"`
			Date    *string `json:"date"`
			Error   bool    `json:"error"`
		} `json:"expect"`
	}
	readCases(t, "cases/updates.json", &cases)
	if len(cases) == 0 {
		t.Fatal("no cases")
	}
	useTestData(t)
	for _, c := range cases {
		t.Run(c.Note, func(t *testing.T) {
			dir := t.TempDir()
			for _, tag := range c.Held {
				if _, err := updateTo(t, dir, tag); err != nil {
					t.Fatalf("holding %s: %v", tag, err)
				}
			}
			before := tree(t, dir)
			got, err := updateTo(t, dir, c.Offered...)
			if (err != nil) != c.Expect.Error {
				t.Errorf("error %v, want an error: %v", err, c.Expect.Error)
			}
			if got.Updated != c.Expect.Updated {
				t.Errorf("updated %v, want %v", got.Updated, c.Expect.Updated)
			}
			want := ""
			if c.Expect.Date != nil {
				want = *c.Expect.Date
			}
			if got.Date != want {
				t.Errorf("date %q, want %q", got.Date, want)
			}
			held, _, _ := loadDir(dir, pinnedKeys)
			if held.date() != want {
				t.Errorf("the directory holds %q, want %q", held.date(), want)
			}
			if !got.Updated && !reflect.DeepEqual(tree(t, dir), before) {
				t.Error("the directory changed")
			}
		})
	}
}

func TestLookupsAreAsTheSharedCasesSay(t *testing.T) {
	var cases []struct {
		Note   string                     `json:"note"`
		Data   string                     `json:"data"`
		Today  string                     `json:"today"`
		Scheme string                     `json:"scheme"`
		Input  string                     `json:"input"`
		Expect map[string]json.RawMessage `json:"expect"`
	}
	readCases(t, "cases/lookups.json", &cases)
	if len(cases) == 0 {
		t.Fatal("no cases")
	}
	useTestData(t)
	for _, c := range cases {
		t.Run(c.Note, func(t *testing.T) {
			dir := t.TempDir()
			if _, err := updateTo(t, dir, c.Data); err != nil {
				t.Fatal(err)
			}
			UseDataDir(dir)
			defer UseDataDir("")
			setToday(t, c.Today)
			var answer Answer
			switch c.Scheme {
			case "iban":
				answer = CheckIBAN(c.Input)
			case "bic":
				answer = CheckBIC(c.Input)
			default:
				var err error
				if answer, err = CheckRouting(c.Scheme, c.Input); err != nil {
					t.Fatal(err)
				}
			}
			data, err := json.Marshal(answer)
			if err != nil {
				t.Fatal(err)
			}
			var got map[string]json.RawMessage
			if err := json.Unmarshal(data, &got); err != nil {
				t.Fatal(err)
			}
			for field, want := range c.Expect {
				if !jsonEqual(t, got[field], want) {
					t.Errorf("%q: %s is %s, want %s", c.Input, field, got[field], want)
				}
			}
		})
	}
}

const (
	commerzbankIBAN = "DE89370400440532013000"
	ingIBAN         = "DE12500105170648489890" // listed from data-2027.01.03
	banamexCLABE    = "002180000118359710"
)

func checkedDate(t *testing.T, iban string) string {
	t.Helper()
	a := CheckIBAN(iban)
	if a.Source == nil {
		return ""
	}
	return a.Source.Date
}

func TestTheNewerOfShippedAndRefreshedDataIsUsed(t *testing.T) {
	useTestData(t)
	setToday(t, "2027-01-03")
	old, recent := t.TempDir(), t.TempDir()
	if _, err := updateTo(t, old, "data-2026.12.20"); err != nil {
		t.Fatal(err)
	}
	if _, err := updateTo(t, recent, "data-2027.01.03"); err != nil {
		t.Fatal(err)
	}
	if CheckIBAN(commerzbankIBAN).Source != nil {
		t.Fatal("no data should be in use")
	}

	// Shipped newer than the directory.
	ship(readRelease(t, "data-2027.01.03", "bank-data.tar.gz"), readRelease(t, "data-2027.01.03", "manifest.json.sig"))
	UseDataDir(old)
	if got := inUse().date(); got != "2027-01-03" {
		t.Errorf("shipped newer: %s in use", got)
	}
	if a := CheckIBAN(ingIBAN); a.Confidence == nil || *a.Confidence != ConfidenceBank {
		t.Errorf("shipped newer: ING not found: %+v", a)
	}

	// The directory newer than shipped.
	ship(readRelease(t, "data-2026.12.20", "bank-data.tar.gz"), readRelease(t, "data-2026.12.20", "manifest.json.sig"))
	UseDataDir(recent)
	if got := inUse().date(); got != "2027-01-03" {
		t.Errorf("refreshed newer: %s in use", got)
	}
	if a := CheckIBAN(ingIBAN); a.Confidence == nil || *a.Confidence != ConfidenceBank {
		t.Errorf("refreshed newer: ING not found: %+v", a)
	}
	UseDataDir(old)
	if got := inUse().date(); got != "2026-12-20" {
		t.Errorf("the same date: %s in use", got)
	}

	// Data shipped newer than what is offered: the update takes nothing.
	ship(readRelease(t, "data-2027.01.03", "bank-data.tar.gz"), readRelease(t, "data-2027.01.03", "manifest.json.sig"))
	got, err := updateTo(t, old, "data-2027.01.03")
	if err != nil || got.Updated || got.Date != "2027-01-03" {
		t.Errorf("update over newer shipped data: %+v, %v", got, err)
	}
}

func TestShippedDataSignedByAnotherKeyIsNotUsed(t *testing.T) {
	useTestData(t)
	ship(readRelease(t, "data-2027.01.11", "bank-data.tar.gz"), readRelease(t, "data-2027.01.11", "manifest.json.sig"))
	if set := inUse(); set != nil {
		t.Errorf("%s in use", set.date())
	}
}

func TestATamperedDirectoryFallsBackToTheShippedData(t *testing.T) {
	useTestData(t)
	setToday(t, "2027-01-03")
	ship(readRelease(t, "data-2026.12.20", "bank-data.tar.gz"), readRelease(t, "data-2026.12.20", "manifest.json.sig"))

	for name, tamper := range map[string]func(dir string) error{
		"a changed manifest": func(dir string) error {
			path := filepath.Join(dir, "data-2027.01.03", "manifest.json")
			data, err := os.ReadFile(path)
			if err != nil {
				return err
			}
			return os.WriteFile(path, bytes.Replace(data, []byte("2027-01-03"), []byte("2027-01-04"), 1), 0o644)
		},
		"a missing signature": func(dir string) error {
			return os.Remove(filepath.Join(dir, "data-2027.01.03", "manifest.json.sig"))
		},
		"current names no data folder": func(dir string) error {
			return os.WriteFile(filepath.Join(dir, "current"), []byte("../data-2027.01.03"), 0o644)
		},
		"current names another folder": func(dir string) error {
			return os.Rename(filepath.Join(dir, "data-2027.01.03"), filepath.Join(dir, "data-2027.01.04"))
		},
	} {
		t.Run(name, func(t *testing.T) {
			dir := t.TempDir()
			if _, err := updateTo(t, dir, "data-2027.01.03"); err != nil {
				t.Fatal(err)
			}
			if err := tamper(dir); err != nil {
				t.Fatal(err)
			}
			UseDataDir(dir)
			defer UseDataDir("")
			if got := inUse().date(); got != "2026-12-20" {
				t.Errorf("%s in use", got)
			}
			if a := CheckIBAN(commerzbankIBAN); a.Source == nil || a.Source.Date != "2026-12-18" {
				t.Errorf("the shipped data isn't used: %+v", a.Source)
			}
		})
	}
}

func TestATamperedFileIsNotUsed(t *testing.T) {
	useTestData(t)
	setToday(t, "2027-01-03")
	dir := t.TempDir()
	if _, err := updateTo(t, dir, "data-2027.01.03"); err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(dir, "data-2027.01.03", "banks", "DE.json")
	data, _ := os.ReadFile(path)
	if err := os.WriteFile(path, bytes.Replace(data, []byte("Commerzbank"), []byte("Commerzbonk"), 1), 0o644); err != nil {
		t.Fatal(err)
	}
	UseDataDir(dir)
	if a := CheckIBAN(commerzbankIBAN); a.Bank != nil || a.Source != nil {
		t.Errorf("the tampered list is used: %+v", a)
	}
	if a, _ := CheckRouting("mx_clabe", banamexCLABE); a.Bank == nil {
		t.Error("the other lists should still be used")
	}
}

// signer reads a test private key.
func signer(t *testing.T, name string) ed25519.PrivateKey {
	t.Helper()
	data, err := os.ReadFile(testReleases + "keys/" + name + ".pem")
	if err != nil {
		t.Fatal(err)
	}
	block, _ := pem.Decode(data)
	key, err := x509.ParsePKCS8PrivateKey(block.Bytes)
	if err != nil {
		t.Fatal(err)
	}
	return key.(ed25519.PrivateKey)
}

type tarEntry struct {
	name     string
	typeflag byte
	data     []byte
}

func makeArchive(t *testing.T, entries ...tarEntry) []byte {
	t.Helper()
	var out bytes.Buffer
	zw := gzip.NewWriter(&out)
	tw := tar.NewWriter(zw)
	for _, e := range entries {
		header := &tar.Header{Name: e.name, Typeflag: e.typeflag, Size: int64(len(e.data)), Mode: 0o644}
		if e.typeflag != tar.TypeReg {
			header.Size = 0
			header.Linkname = "/etc/passwd"
		}
		if err := tw.WriteHeader(header); err != nil {
			t.Fatal(err)
		}
		if e.typeflag == tar.TypeReg {
			if _, err := tw.Write(e.data); err != nil {
				t.Fatal(err)
			}
		}
	}
	if err := tw.Close(); err != nil {
		t.Fatal(err)
	}
	if err := zw.Close(); err != nil {
		t.Fatal(err)
	}
	return out.Bytes()
}

func TestACountryMissingFromTheShippedDataIsFoundOnceRefreshed(t *testing.T) {
	useTestData(t)
	setToday(t, "2027-01-03")
	// Shipped data with the German list only, as when a large list arrives with the first refresh.
	german := readRelease(t, "data-2026.12.20", "manifest.json")
	var m map[string]any
	if err := json.Unmarshal(german, &m); err != nil {
		t.Fatal(err)
	}
	files := m["files"].(map[string]any)
	m["files"] = map[string]any{"banks/DE.json": files["banks/DE.json"]}
	manifestJSON, _ := json.Marshal(m)
	unpacked, err := readArchive(readRelease(t, "data-2026.12.20", "bank-data.tar.gz"))
	if err != nil {
		t.Fatal(err)
	}
	ship(makeArchive(t,
		tarEntry{name: "./", typeflag: tar.TypeDir},
		tarEntry{name: "./banks/", typeflag: tar.TypeDir},
		tarEntry{name: "./banks/DE.json", typeflag: tar.TypeReg, data: unpacked["banks/DE.json"]},
		tarEntry{name: "./manifest.json", typeflag: tar.TypeReg, data: manifestJSON},
	), ed25519.Sign(signer(t, "monthly"), manifestJSON))

	if a := CheckIBAN(commerzbankIBAN); a.Bank == nil {
		t.Fatalf("the shipped list isn't used: %+v", a)
	}
	if a, _ := CheckRouting("mx_clabe", banamexCLABE); a.Bank != nil || a.Source != nil {
		t.Fatalf("no Mexican list was shipped: %+v", a)
	}
	dir := t.TempDir()
	if _, err := updateTo(t, dir, "data-2027.01.03"); err != nil {
		t.Fatal(err)
	}
	UseDataDir(dir)
	if a, _ := CheckRouting("mx_clabe", banamexCLABE); a.Bank == nil || a.Source == nil || a.Source.Date != "2027-01-02" {
		t.Errorf("the refreshed list isn't used: %+v", a)
	}
}

func TestAnArchiveIsReadAsTheSpecSays(t *testing.T) {
	file := []byte("{}\n")
	got, err := readArchive(makeArchive(t,
		tarEntry{name: ".", typeflag: tar.TypeDir},
		tarEntry{name: "./bics/", typeflag: tar.TypeDir},
		tarEntry{name: "./bics/DE.json", typeflag: tar.TypeReg, data: file},
		tarEntry{name: "manifest.json", typeflag: tar.TypeReg, data: file},
	))
	if err != nil {
		t.Fatal(err)
	}
	if want := map[string][]byte{"bics/DE.json": file, "manifest.json": file}; !reflect.DeepEqual(got, want) {
		t.Errorf("got %v", got)
	}
	for name, entry := range map[string]tarEntry{
		"a name with ..":   {name: "../x", typeflag: tar.TypeReg, data: file},
		"a hidden ..":      {name: "./banks/../../x", typeflag: tar.TypeReg, data: file},
		"an absolute name": {name: "/etc/x", typeflag: tar.TypeReg, data: file},
		"a symlink":        {name: "./banks/DE.json", typeflag: tar.TypeSymlink},
		"a hard link":      {name: "./banks/DE.json", typeflag: tar.TypeLink},
		"a device":         {name: "./banks/DE.json", typeflag: tar.TypeChar},
	} {
		if _, err := readArchive(makeArchive(t, entry)); err == nil {
			t.Errorf("%s is not refused", name)
		}
	}
	if _, err := readArchive(makeArchive(t,
		tarEntry{name: "./a.json", typeflag: tar.TypeReg, data: file},
		tarEntry{name: "a.json", typeflag: tar.TypeReg, data: file},
	)); err == nil {
		t.Error("a file twice is not refused")
	}
}

func TestAFailedUpdateLeavesNoFolderBehind(t *testing.T) {
	useTestData(t)
	dir := t.TempDir()
	if _, err := updateTo(t, dir, "data-2026.12.20"); err != nil {
		t.Fatal(err)
	}
	if _, err := updateTo(t, dir, "data-2027.01.10"); err == nil {
		t.Fatal("want an error")
	}
	entries, _ := os.ReadDir(dir)
	var names []string
	for _, e := range entries {
		names = append(names, e.Name())
	}
	if want := []string{"current", "data-2026.12.20"}; !reflect.DeepEqual(names, want) {
		t.Errorf("the directory holds %v, want %v", names, want)
	}
}

func TestAnUpdateKeepsOnlyTheFolderBefore(t *testing.T) {
	useTestData(t)
	dir := t.TempDir()
	for _, tag := range []string{"data-2026.12.01", "data-2026.12.20", "data-2027.01.03", "data-2027.02.03"} {
		if _, err := updateTo(t, dir, tag); err != nil {
			t.Fatal(err)
		}
	}
	entries, _ := os.ReadDir(dir)
	var names []string
	for _, e := range entries {
		names = append(names, e.Name())
	}
	if want := []string{"current", "data-2027.01.03", "data-2027.02.03"}; !reflect.DeepEqual(names, want) {
		t.Errorf("the directory holds %v, want %v", names, want)
	}
	for _, name := range []string{"key-change.json", "key-change.json.sig"} {
		if _, err := os.Stat(filepath.Join(dir, "data-2027.02.03", name)); err != nil {
			t.Errorf("the key change isn't kept: %v", err)
		}
	}
	current, _ := os.ReadFile(filepath.Join(dir, "current"))
	if string(current) != "data-2027.02.03" {
		t.Errorf("current is %q", current)
	}
}

func TestUpdateInvalidatesTheDirectoryInUse(t *testing.T) {
	useTestData(t)
	dir := t.TempDir()
	if _, err := updateTo(t, dir, "data-2026.12.20"); err != nil {
		t.Fatal(err)
	}
	UseDataDir(dir)
	if got := inUse().date(); got != "2026-12-20" {
		t.Fatalf("%s in use", got)
	}
	savedFetch := fetchFunc
	fetchFunc = fakeFetch(t, []string{"data-2027.01.03"})
	defer func() { fetchFunc = savedFetch }()
	got, err := Update(context.Background(), dir)
	if err != nil || !got.Updated || got.Previous != "2026-12-20" || got.Date != "2027-01-03" {
		t.Fatalf("%+v, %v", got, err)
	}
	if got := inUse().date(); got != "2027-01-03" {
		t.Errorf("%s in use after the update", got)
	}
}

func TestChecksAreSafeToRunAtOnce(t *testing.T) {
	useTestData(t)
	setToday(t, "2027-01-03")
	dir := t.TempDir()
	if _, err := updateTo(t, dir, "data-2027.01.03"); err != nil {
		t.Fatal(err)
	}
	UseDataDir(dir)
	done := make(chan Answer)
	for range 8 {
		go func() { done <- CheckIBAN(commerzbankIBAN) }()
	}
	for range 8 {
		if a := <-done; a.Bank == nil {
			t.Error("not found")
		}
	}
}

func TestAnUpdateByAnotherProcessIsPickedUpWithinAMinute(t *testing.T) {
	useTestData(t)
	day := time.Date(2027, 1, 3, 12, 0, 0, 0, time.UTC)
	now = func() time.Time { return day }
	dir := t.TempDir()
	if _, err := updateTo(t, dir, "data-2026.12.20"); err != nil {
		t.Fatal(err)
	}
	UseDataDir(dir)
	if got := inUse().date(); got != "2026-12-20" {
		t.Fatalf("%s in use", got)
	}
	// Another process updates the directory: not through Update, so nothing cached is reset.
	if _, err := update(context.Background(), dir, fakeFetch(t, []string{"data-2027.01.03"}), pinnedKeys, nil); err != nil {
		t.Fatal(err)
	}
	day = day.Add(30 * time.Second)
	if got := inUse().date(); got != "2026-12-20" {
		t.Errorf("after 30 seconds %s is in use, want the cached data", got)
	}
	day = day.Add(31 * time.Second)
	if got := inUse().date(); got != "2027-01-03" {
		t.Errorf("after 61 seconds %s is in use", got)
	}
	if a := CheckIBAN(ingIBAN); a.Bank == nil {
		t.Errorf("the new data isn't used: %+v", a)
	}
}
