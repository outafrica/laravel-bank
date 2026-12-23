package bank

import (
	"bytes"
	"compress/gzip"
	"context"
	"crypto/ed25519"
	"encoding/json"
	"errors"
	"fmt"
	"hash/fnv"
	"maps"
	"math/rand/v2"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"testing"
	"unicode"
	"unicode/utf8"
)

// Fuzz tests, as tests/RandomInputTest.php does in PHP: whatever comes in, nothing panics, answers
// keep their promises, and nothing unsafe gets through. Each corpus starts from the real inputs in
// e2e/. A plain go test runs only those; to fuzz one, for example:
//
//	go test -run '^$' -fuzz '^FuzzCheck$' -fuzztime 60s .

const e2eDir = "../e2e/"

// caseFiles gives the JSON of each e2e/cases file, by name without .json.
func caseFiles(f *testing.F) map[string][]byte {
	f.Helper()
	names, _ := filepath.Glob(e2eDir + "cases/*.json")
	out := map[string][]byte{}
	for _, name := range names {
		data, err := os.ReadFile(name)
		if err != nil {
			f.Fatal(err)
		}
		out[strings.TrimSuffix(filepath.Base(name), ".json")] = data
	}
	return out
}

// casesOf gives a cases file's cases: the file is a list of them, or an object with a list in cases.
func casesOf(data []byte) []map[string]json.RawMessage {
	var list []map[string]json.RawMessage
	if json.Unmarshal(data, &list) == nil {
		return list
	}
	var object struct {
		Cases []map[string]json.RawMessage `json:"cases"`
	}
	_ = json.Unmarshal(data, &object)
	return object.Cases
}

func stringField(c map[string]json.RawMessage, name string) (string, bool) {
	var s string
	raw, ok := c[name]
	return s, ok && json.Unmarshal(raw, &s) == nil
}

// checkKinds are what FuzzCheck checks: an IBAN, a BIC or each national scheme.
func checkKinds() []string {
	return append([]string{"iban", "bic"}, RoutingSchemes()...)
}

func checkKind(t *testing.T, kind, input string) Answer {
	switch kind {
	case "iban":
		return CheckIBAN(input)
	case "bic":
		return CheckBIC(input)
	}
	a, err := CheckRouting(kind, input)
	if err != nil {
		t.Fatal(err)
	}
	return a
}

func FuzzCheck(f *testing.F) {
	kinds := checkKinds()
	index := map[string]byte{}
	for i, kind := range kinds {
		index[kind] = byte(i)
	}
	for name, data := range caseFiles(f) {
		for _, c := range casesOf(data) {
			if country, ok := stringField(c, "country"); ok {
				f.Add(country, index["iban"])
			}
			input, ok := stringField(c, "input")
			if !ok {
				continue
			}
			kind, ok := stringField(c, "scheme")
			if !ok {
				kind = name
			}
			if i, ok := index[kind]; ok {
				f.Add(input, i)
			} else {
				f.Add(input, byte(len(input)))
			}
		}
	}
	f.Add("GB82 WEST 1234 5698 7654 32", index["iban"])
	f.Add("de89 3704 0044\t0532\n0130 00", index["iban"])
	f.Add("DEUTDEFF500", index["bic"])
	f.Add("20-00-00", index["gb_sort_code"])
	f.Add("\xff\xfe", byte(0))

	// The made-up Vocalink rules, so that UK accounts are checked by them too.
	UseVocalinkCopy(madeUpModulus)
	f.Cleanup(func() { UseVocalinkCopy("") })

	f.Fuzz(func(t *testing.T, input string, k byte) {
		kind := kinds[int(k)%len(kinds)]
		a := checkKind(t, kind, input)
		keepsPromises(t, kind, a)
		InternationalRequirements(input[:min(2, len(input))])
		CollectionRequirements(input[:min(2, len(input))])
		if !a.Valid {
			return
		}
		// The formatted and electronic forms check the same, and every start of a valid input can
		// still complete.
		for _, again := range []string{a.Formatted, a.Electronic} {
			if other := checkKind(t, kind, again); !other.Valid || other.Electronic != a.Electronic {
				t.Fatalf("%q doesn't check the same as %q: %+v", again, input, other)
			}
		}
		for n := 1; n < len(a.Electronic); n++ {
			if start := checkKind(t, kind, a.Electronic[:n]); !start.CanComplete {
				t.Fatalf("the first %d characters of %q can't complete: %+v", n, a.Electronic, start)
			}
		}
	})
}

// keepsPromises fails the test if the answer breaks a promise docs/answers.md makes.
func keepsPromises(t *testing.T, kind string, a Answer) {
	t.Helper()
	data, err := json.Marshal(a)
	if err != nil {
		t.Fatal(err)
	}
	broken := func(why string) { t.Fatalf("%s %s: %s", kind, why, data) }
	if a.Valid && (!a.Complete || !a.CanComplete || a.Reason != nil || a.Confidence == nil) {
		broken("valid, but not complete, or with a reason")
	}
	if !a.CanComplete && a.Reason == nil {
		broken("can't complete, without a reason")
	}
	if a.Complete && !a.Valid && a.CanComplete {
		broken("complete and not valid, but can still complete")
	}
	if strings.IndexFunc(a.Electronic, unicode.IsSpace) >= 0 {
		broken("white space in the electronic form")
	}
	// PHP can't encode an answer that isn't UTF-8.
	if !utf8.ValidString(a.Electronic) || !utf8.ValidString(a.Formatted) {
		broken("not UTF-8")
	}
}

// releaseFiles gives the named file of each release in e2e/data/releases.
func releaseFiles(f *testing.F, name string) [][]byte {
	f.Helper()
	paths, _ := filepath.Glob(e2eDir + "data/releases/*/" + name)
	var out [][]byte
	for _, path := range paths {
		data, err := os.ReadFile(path)
		if err != nil {
			f.Fatal(err)
		}
		out = append(out, data)
	}
	return out
}

func FuzzArchive(f *testing.F) {
	for _, gz := range releaseFiles(f, "bank-data.tar.gz") {
		var tar bytes.Buffer
		zr, err := gzip.NewReader(bytes.NewReader(gz))
		if err == nil {
			_, err = tar.ReadFrom(zr)
		}
		if err != nil {
			f.Fatal(err)
		}
		// Without the zeros that pad it and end it, which the reader doesn't need, so that the
		// fuzzer spends less time on them.
		f.Add(bytes.TrimRight(tar.Bytes(), "\x00"))
		f.Add(tar.Bytes())
	}
	f.Add([]byte{})
	f.Add(paxArchive(map[string]string{"path": "a.json"}, "{}"))
	// A sparse file: a few bytes that would unpack to 400 MB of zeros.
	f.Add(paxArchive(map[string]string{"GNU.sparse.major": "1", "GNU.sparse.minor": "0",
		"GNU.sparse.name": "a.json", "GNU.sparse.realsize": "400000000"}, "0\n"+strings.Repeat("\x00", 510)))

	f.Fuzz(func(t *testing.T, tar []byte) {
		var gz bytes.Buffer
		zw, _ := gzip.NewWriterLevel(&gz, gzip.BestSpeed)
		_, _ = zw.Write(tar)
		_ = zw.Close()
		files, err := readArchive(gz.Bytes())
		if err != nil {
			return
		}
		unpacked := 0
		for name, data := range files {
			if !safePath(name) || strings.HasPrefix(name, "./") {
				t.Fatalf("unsafe name %q", name)
			}
			unpacked += len(data)
		}
		// Every byte of a file is in the archive: nothing unpacks to more than was downloaded.
		if unpacked > len(tar) {
			t.Fatalf("%d bytes unpacked from %d", unpacked, len(tar))
		}
	})
}

// paxArchive makes a tar with a PAX extended header of these records, then a file a.json holding
// data, then the end.
func paxArchive(records map[string]string, data string) []byte {
	var body strings.Builder
	for _, key := range slices.Sorted(maps.Keys(records)) {
		record := " " + key + "=" + records[key] + "\n"
		n := len(record)
		for len(strconv.Itoa(n))+len(record) != n {
			n = len(strconv.Itoa(n)) + len(record)
		}
		body.WriteString(strconv.Itoa(n) + record)
	}
	block := func(name string, typeflag byte, size int) []byte {
		h := make([]byte, 512)
		copy(h, name)
		copy(h[100:], "0000644\x00")
		copy(h[124:], fmt.Sprintf("%011o\x00", size))
		copy(h[136:], "00000000000\x00")
		h[156] = typeflag
		copy(h[257:], "ustar\x0000")
		copy(h[148:], "        ")
		sum := 0
		for _, b := range h {
			sum += int(b)
		}
		copy(h[148:], fmt.Sprintf("%06o\x00 ", sum))
		return h
	}
	padded := func(s string) []byte { return append([]byte(s), make([]byte, (512-len(s)%512)%512)...) }
	var out []byte
	out = append(out, block("PaxHeaders/a.json", 'x', body.Len())...)
	out = append(out, padded(body.String())...)
	out = append(out, block("a.json", '0', len(data))...)
	out = append(out, padded(data)...)
	return append(out, make([]byte, 1024)...)
}

var manifestDate = regexp.MustCompile(`^\d{4}-\d{2}-\d{2}$`)

func FuzzManifest(f *testing.F) {
	for _, manifest := range releaseFiles(f, "manifest.json") {
		f.Add(manifest, false)
		f.Add(manifest, true)
	}
	for _, change := range releaseFiles(f, "key-change.json") {
		f.Add(change, false)
	}
	f.Add([]byte(`{"format":2,"date":"2027-01-03","files":{"a\u0000b":"x"},"sources":[]}`), false)
	public, secret, err := ed25519.GenerateKey(nil)
	if err != nil {
		f.Fatal(err)
	}

	f.Fuzz(func(t *testing.T, manifest []byte, damageSig bool) {
		sig := ed25519.Sign(secret, manifest)
		if damageSig {
			n := len(manifest)
			sig[n%len(sig)] ^= 1 << (n % 8)
		}
		m, err := verifyManifest(manifest, sig, public)
		if err != nil {
			return
		}
		if damageSig {
			t.Fatal("a damaged signature was taken")
		}
		if !manifestDate.MatchString(m.Date) {
			t.Fatalf("a bad date %q", m.Date)
		}
		for name := range m.Files {
			if !safePath(name) || strings.Contains(name, "\x00") {
				t.Fatalf("an unsafe path %q", name)
			}
		}
	})
}

func FuzzVocalinkFiles(f *testing.F) {
	table, err1 := os.ReadFile(madeUpModulus + "valacdos.txt")
	subs, err2 := os.ReadFile(madeUpModulus + "scsubtab.txt")
	if err := errors.Join(err1, err2); err != nil {
		f.Fatal(err)
	}
	f.Add(string(table), string(subs))
	f.Add(strings.ReplaceAll(string(table), "\n", "\r\n"), "")
	var modulus struct {
		Texts map[string]string `json:"texts"`
	}
	_ = json.Unmarshal(caseFiles(f)["vocalink_updates"], &modulus)
	for _, text := range modulus.Texts {
		f.Add(text, string(subs))
		f.Add(string(table), text)
	}

	f.Fuzz(func(t *testing.T, table, subs string) {
		rules := parseRules(table)
		substitutes := parseSubstitutes(subs)
		if rules == nil || substitutes == nil {
			return
		}
		for _, r := range rules {
			if r.first > r.last || r.last > 999999 || len(r.weights) != 14 || r.exception < 0 || r.exception > 14 ||
				(r.method != "MOD10" && r.method != "MOD11" && r.method != "DBLAL") {
				t.Fatalf("a bad rule was read: %+v", r)
			}
		}
		// Any rules, any substitutes, any digits: an answer, never a panic.
		h := fnv.New64a()
		h.Write([]byte(table))
		h.Write([]byte(subs))
		random := rand.New(rand.NewPCG(h.Sum64(), 0))
		c := &modulusCopy{rules: rules, substitutes: substitutes}
		for range 20 {
			code := random.IntN(1000000)
			if random.IntN(10) < 7 {
				code = rules[random.IntN(len(rules))].first
			}
			c.apply(fmt.Sprintf("%06d", code), fmt.Sprintf("%08d", random.IntN(100000000)))
		}
	})
}

func FuzzVocalinkPage(f *testing.F) {
	table, err1 := os.ReadFile(madeUpModulus + "valacdos.txt")
	subs, err2 := os.ReadFile(madeUpModulus + "scsubtab.txt")
	if err := errors.Join(err1, err2); err != nil {
		f.Fatal(err)
	}
	f.Add(`<html><a href="/media/a/valacdos.txt">w</a> <A HREF='/media/b/SCSUBTAB.txt'>s</A><a href="https://www.vocalink.com/x.pdf">p</a></html>`)
	var modulus struct {
		Cases []struct {
			Responses map[string]json.RawMessage `json:"responses"`
		} `json:"cases"`
	}
	_ = json.Unmarshal(caseFiles(f)["vocalink_updates"], &modulus)
	for _, c := range modulus.Cases {
		var page string
		if json.Unmarshal(c.Responses[VocalinkPage], &page) == nil {
			f.Add(page)
		}
	}
	saved := vocalinkFetchFunc
	f.Cleanup(func() { vocalinkFetchFunc = saved; forgetVocalink() })

	f.Fuzz(func(t *testing.T, page string) {
		vocalinkFetchFunc = func(_ context.Context, url string) ([]byte, error) {
			switch {
			case url == VocalinkPage:
				return []byte(page), nil
			case !strings.HasPrefix(url, vocalinkSite+"/"):
				t.Fatalf("fetched %q", url)
			case strings.Contains(asciiLower(url), "valacdos"):
				return table, nil
			}
			return subs, nil
		}
		_, _ = UpdateVocalink(context.Background(), t.TempDir())
	})
}
