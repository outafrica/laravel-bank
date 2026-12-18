package bank

import (
	"context"
	"encoding/json"
	"errors"
	"os"
	"path/filepath"
	"reflect"
	"slices"
	"testing"
	"time"
)

// UK accounts checked with a copy of Vocalink's rules, and fetching that copy, with the made-up
// tables in e2e/data/modulus. The cases there are the ones PHP and Rust must pass too.

const madeUpModulus = "../e2e/data/modulus/"

// useNoVocalink starts and ends a test with no copy of Vocalink's files and no bank data.
func useNoVocalink(t *testing.T) {
	t.Helper()
	useTestData(t)
	UseVocalinkCopy("")
	t.Cleanup(func() { UseVocalinkCopy("") })
}

func readMadeUp(t *testing.T, name string) string {
	t.Helper()
	data, err := os.ReadFile(madeUpModulus + name)
	if err != nil {
		t.Skip("only the repository has e2e/data/modulus")
	}
	return string(data)
}

// writeDownloaded writes a vocalink.json as the update would.
func writeDownloaded(t *testing.T, dir, date, valacdos, scsubtab string) {
	t.Helper()
	data, err := json.Marshal(vocalinkJSON{Format: 1, Date: date, ValacdosURL: "x", ScsubtabURL: "y", Valacdos: valacdos, Scsubtab: scsubtab})
	if err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(dir, vocalinkFile), data, 0o644); err != nil {
		t.Fatal(err)
	}
}

// ownCopy makes a folder with the made-up files, valacdos.txt last changed at the given UTC time.
func ownCopy(t *testing.T, changed string) string {
	t.Helper()
	at, err := time.Parse(time.DateTime, changed)
	if err != nil {
		t.Fatal(err)
	}
	folder := t.TempDir()
	for _, name := range []string{"valacdos.txt", "scsubtab.txt"} {
		if err := os.WriteFile(filepath.Join(folder, name), []byte(readMadeUp(t, name)), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	if err := os.Chtimes(filepath.Join(folder, "valacdos.txt"), at, at); err != nil {
		t.Fatal(err)
	}
	return folder
}

func checkGBAccount(t *testing.T, input string) Answer {
	t.Helper()
	a, err := CheckRouting("gb_account", input)
	if err != nil {
		t.Fatal(err)
	}
	return a
}

func TestAccountsAreCheckedAsTheSharedCasesSay(t *testing.T) {
	var file struct {
		Date  string `json:"date"`
		Cases []struct {
			Scheme string                     `json:"scheme"`
			Input  string                     `json:"input"`
			Today  string                     `json:"today"`
			Expect map[string]json.RawMessage `json:"expect"`
			Note   string                     `json:"note"`
		} `json:"cases"`
	}
	readCases(t, "cases/modulus.json", &file)
	if len(file.Cases) == 0 {
		t.Fatal("no cases")
	}
	useNoVocalink(t)
	dir := t.TempDir()
	writeDownloaded(t, dir, file.Date, readMadeUp(t, "valacdos.txt"), readMadeUp(t, "scsubtab.txt"))
	UseDataDir(dir)
	for _, c := range file.Cases {
		setToday(t, c.Today)
		var a Answer
		if c.Scheme == "iban" {
			a = CheckIBAN(c.Input)
		} else {
			var err error
			if a, err = CheckRouting(c.Scheme, c.Input); err != nil {
				t.Fatal(err)
			}
		}
		data, err := json.Marshal(a)
		if err != nil {
			t.Fatal(err)
		}
		var got map[string]json.RawMessage
		if err := json.Unmarshal(data, &got); err != nil {
			t.Fatal(err)
		}
		for field, want := range c.Expect {
			if !jsonEqual(t, got[field], want) {
				t.Errorf("%q (%s): %s is %s, want %s", c.Input, c.Note, field, got[field], want)
			}
		}
	}
}

func TestUpdatesFetchOrRefuseVocalinksFilesAsTheSharedCasesSay(t *testing.T) {
	var file struct {
		Page  string            `json:"page"`
		Texts map[string]string `json:"texts"`
		Cases []struct {
			Note   string `json:"note"`
			Today  string `json:"today"`
			Before *struct {
				Date     string `json:"date"`
				Valacdos string `json:"valacdos"`
				Scsubtab string `json:"scsubtab"`
			} `json:"before"`
			Responses map[string]json.RawMessage `json:"responses"`
			Expect    struct {
				Error    bool    `json:"error"`
				Updated  bool    `json:"updated"`
				Date     *string `json:"date"`
				Valacdos *string `json:"valacdos"`
				Scsubtab *string `json:"scsubtab"`
			} `json:"expect"`
		} `json:"cases"`
	}
	readCases(t, "cases/vocalink_updates.json", &file)
	if file.Page != VocalinkPage {
		t.Fatalf("the cases' page is %s, want %s", file.Page, VocalinkPage)
	}
	if len(file.Cases) == 0 {
		t.Fatal("no cases")
	}
	useNoVocalink(t)
	text := func(name *string) *string {
		if name == nil {
			return nil
		}
		text, ok := file.Texts[*name]
		if !ok {
			t.Fatalf("no text called %s", *name)
		}
		return &text
	}
	for _, c := range file.Cases {
		t.Run(c.Note, func(t *testing.T) {
			setToday(t, c.Today)
			dir := t.TempDir()
			if c.Before != nil {
				writeDownloaded(t, dir, c.Before.Date, *text(&c.Before.Valacdos), *text(&c.Before.Scsubtab))
			}
			before, beforeErr := os.ReadFile(filepath.Join(dir, vocalinkFile))
			fetch := func(_ context.Context, url string) ([]byte, error) {
				raw, ok := c.Responses[url]
				if !ok || string(raw) == "null" {
					return nil, errors.New("404 " + url)
				}
				var body string
				if json.Unmarshal(raw, &body) == nil {
					return []byte(body), nil
				}
				var named struct {
					Text string `json:"text"`
				}
				if err := json.Unmarshal(raw, &named); err != nil {
					t.Fatal(err)
				}
				return []byte(*text(&named.Text)), nil
			}
			got, err := updateVocalink(context.Background(), dir, fetch)
			if (err != nil) != c.Expect.Error {
				t.Errorf("error %v, want an error: %v", err, c.Expect.Error)
			}
			if got.Updated != c.Expect.Updated {
				t.Errorf("updated %v, want %v", got.Updated, c.Expect.Updated)
			}
			var held struct {
				Date     *string `json:"date"`
				Valacdos *string `json:"valacdos"`
				Scsubtab *string `json:"scsubtab"`
			}
			after, afterErr := os.ReadFile(filepath.Join(dir, vocalinkFile))
			if afterErr == nil {
				if err := json.Unmarshal(after, &held); err != nil {
					t.Fatalf("vocalink.json: %v", err)
				}
			}
			for name, pair := range map[string][2]*string{
				"date":     {held.Date, c.Expect.Date},
				"valacdos": {held.Valacdos, text(c.Expect.Valacdos)},
				"scsubtab": {held.Scsubtab, text(c.Expect.Scsubtab)},
			} {
				if !reflect.DeepEqual(pair[0], pair[1]) {
					t.Errorf("%s is %v, want %v", name, deref(pair[0]), deref(pair[1]))
				}
			}
			if c.Expect.Date != nil && got.Date != *c.Expect.Date {
				t.Errorf("the result's date is %q, want %q", got.Date, *c.Expect.Date)
			}
			if err != nil && ((beforeErr == nil) != (afterErr == nil) || !slices.Equal(before, after)) {
				t.Error("a failed update changed vocalink.json")
			}
			if temps, _ := filepath.Glob(filepath.Join(dir, ".vocalink-*")); len(temps) > 0 {
				t.Errorf("temporary files left: %v", temps)
			}
		})
	}
}

func deref(s *string) any {
	if s == nil {
		return nil
	}
	if len(*s) > 40 {
		return (*s)[:40] + "..."
	}
	return *s
}

func TestAnAccountIsNotCheckedWithNoCopy(t *testing.T) {
	useNoVocalink(t)
	a := checkGBAccount(t, "990000 12345678")
	if !a.Valid || a.Source != nil || !slices.Equal(a.Warnings, []Warning{WarningAccountNotChecked}) {
		t.Errorf("%+v", a)
	}
}

func TestAnAppsOwnCopyWorksWithNoDownload(t *testing.T) {
	useNoVocalink(t)
	setToday(t, "2027-01-10")
	UseVocalinkCopy(ownCopy(t, "2027-01-05 12:00:00"))
	a := checkGBAccount(t, "990000 12575329")
	if !a.Valid || a.Source == nil || *a.Source != (Source{Name: "Vocalink modulus checking", Date: "2027-01-05"}) || a.Stale {
		t.Errorf("%+v", a)
	}
	if a := checkGBAccount(t, "990000 12345678"); a.Valid || a.Reason == nil || *a.Reason != ReasonBadCheckDigits {
		t.Errorf("%+v", a)
	}
	if a := CheckIBAN("GB87NWBK99010012345678"); a.Valid || a.Reason == nil || *a.Reason != ReasonBadNationalCheckDigits {
		t.Errorf("%+v", a)
	}
}

func TestTheNewerCopyIsUsedAndTheAppsOwnOnTheSameDay(t *testing.T) {
	useNoVocalink(t)
	setToday(t, "2027-01-10")
	dir := t.TempDir()
	// The downloaded copy has no rules for 990000, so an account there isn't checked with it.
	writeDownloaded(t, dir, "2027-01-06", "991400 991400 DBLAL    2    1    2    1    2    1    2    1    2    1    2    1    2    1\r\n", "")
	UseDataDir(dir)
	UseVocalinkCopy(ownCopy(t, "2027-01-05 23:59:59"))
	a := checkGBAccount(t, "990000 12345678")
	if !a.Valid || !slices.Equal(a.Warnings, []Warning{WarningAccountNotChecked}) {
		t.Errorf("the newer downloaded copy isn't used: %+v", a)
	}

	UseVocalinkCopy(ownCopy(t, "2027-01-06 00:00:00"))
	a = checkGBAccount(t, "990000 12345678")
	if a.Valid || a.Source == nil || a.Source.Date != "2027-01-06" {
		t.Errorf("the app's own copy isn't used on the same day: %+v", a)
	}
}

func TestACopyThatDoesntParseIsLeftAlone(t *testing.T) {
	useNoVocalink(t)
	setToday(t, "2027-01-10")
	dir := t.TempDir()
	writeDownloaded(t, dir, "2027-01-09", "990000 990099 MOD12    1\r\n", "")
	UseDataDir(dir)
	UseVocalinkCopy(ownCopy(t, "2027-01-01 00:00:00"))
	if a := checkGBAccount(t, "990000 12345678"); a.Valid || a.Source == nil || a.Source.Date != "2027-01-01" {
		t.Errorf("the app's own copy isn't used: %+v", a)
	}

	UseVocalinkCopy("")
	a := checkGBAccount(t, "990000 12345678")
	if !a.Valid || a.Source != nil || !slices.Equal(a.Warnings, []Warning{WarningAccountNotChecked}) {
		t.Errorf("%+v", a)
	}

	// An own copy that doesn't parse is passed over too.
	own := ownCopy(t, "2027-01-08 00:00:00")
	if err := os.WriteFile(filepath.Join(own, "scsubtab.txt"), []byte("99070 990702\n"), 0o644); err != nil {
		t.Fatal(err)
	}
	UseVocalinkCopy(own)
	if a := checkGBAccount(t, "990000 12345678"); !a.Valid || a.Source != nil {
		t.Errorf("%+v", a)
	}
}

func TestANewerCopyIsPickedUpWithinAMinute(t *testing.T) {
	useNoVocalink(t)
	day := time.Date(2027, 1, 10, 12, 0, 0, 0, time.UTC)
	now = func() time.Time { return day }
	dir := t.TempDir()
	UseDataDir(dir)
	if a := checkGBAccount(t, "990000 12345678"); !a.Valid {
		t.Fatalf("%+v", a)
	}
	// Another process fetches a copy: not through UpdateVocalink, so nothing cached is reset.
	writeDownloaded(t, dir, "2027-01-10", readMadeUp(t, "valacdos.txt"), readMadeUp(t, "scsubtab.txt"))
	day = day.Add(30 * time.Second)
	if a := checkGBAccount(t, "990000 12345678"); !a.Valid {
		t.Errorf("after 30 seconds the copy is used: %+v", a)
	}
	day = day.Add(31 * time.Second)
	if a := checkGBAccount(t, "990000 12345678"); a.Valid {
		t.Errorf("after 61 seconds the copy isn't used: %+v", a)
	}
}

func TestUpdateVocalinkFetchesAndTheCopyIsUsed(t *testing.T) {
	useNoVocalink(t)
	setToday(t, "2027-01-10")
	dir := t.TempDir()
	UseDataDir(dir)
	if a := checkGBAccount(t, "990000 12345678"); !a.Valid {
		t.Fatalf("%+v", a)
	}
	files := map[string]string{
		VocalinkPage: `<a href="/media/a/valacdos.txt">x</a><a href='/media/b/scsubtab.txt?v=1&amp;x=2'>y</a>`,
		"https://www.vocalink.com/media/a/valacdos.txt":         readMadeUp(t, "valacdos.txt"),
		"https://www.vocalink.com/media/b/scsubtab.txt?v=1&x=2": readMadeUp(t, "scsubtab.txt"),
	}
	saved := vocalinkFetchFunc
	vocalinkFetchFunc = func(_ context.Context, url string) ([]byte, error) {
		if body, ok := files[url]; ok {
			return []byte(body), nil
		}
		return nil, errors.New("404 " + url)
	}
	t.Cleanup(func() { vocalinkFetchFunc = saved })

	got, err := UpdateVocalink(context.Background(), dir)
	if err != nil || got != (VocalinkUpdated{Updated: true, Date: "2027-01-10"}) {
		t.Fatalf("%+v, %v", got, err)
	}
	if a := checkGBAccount(t, "990000 12345678"); a.Valid || a.Source == nil || a.Source.Date != "2027-01-10" {
		t.Errorf("the fetched copy isn't used: %+v", a)
	}
	setToday(t, "2027-01-11")
	got, err = UpdateVocalink(context.Background(), dir)
	if err != nil || got != (VocalinkUpdated{Date: "2027-01-11", Previous: "2027-01-10"}) {
		t.Fatalf("%+v, %v", got, err)
	}
	if _, err := UpdateVocalink(context.Background(), ""); err == nil {
		t.Error("no directory, and no error")
	}
}

func TestTheTablesAreReadAsTheSpecSays(t *testing.T) {
	rule := "990000 990099 MOD10    0    0    0    0    0    0    7    1    3    7    1    3    7    1"
	for text, want := range map[string]bool{
		rule:                              true,
		rule + "\r\n\r\n  \t\n":           true,
		"\t" + rule + " 14\t":             true,
		rule + " 0":                       false,
		rule + " 15":                      false,
		rule + " 014":                     false,
		rule + " 1 2":                     false,
		"990100 990099 MOD10" + rule[19:]: false,
		"99000 990099 MOD10" + rule[19:]:  false,
		"990000 990099 MOD12" + rule[19:]: false,
		"990000 990099 mod10" + rule[19:]: false,
		rule[:len(rule)-1] + "1000":       false,
		rule[:len(rule)-1] + "-999":       true,
		rule[:len(rule)-1] + "+1":         false,
		"":                                false,
		"\r\n":                            false,
	} {
		if got := parseRules(text) != nil; got != want {
			t.Errorf("%q parses: %v, want %v", text, got, want)
		}
	}
	for text, want := range map[string]bool{
		"":                     true,
		"990701 990702\r\n":    true,
		"990701\t990702\n\n":   true,
		"990701 990702 990703": false,
		"990701":               false,
		"99070a 990702":        false,
	} {
		if got := parseSubstitutes(text) != nil; got != want {
			t.Errorf("%q parses: %v, want %v", text, got, want)
		}
	}
}
