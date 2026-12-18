package bank

import (
	"archive/tar"
	"bytes"
	"compress/gzip"
	"crypto/ed25519"
	"crypto/sha256"
	_ "embed"
	"encoding/base64"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"sync"
	"time"
)

// The bank data: shipped in the module, or refreshed into a directory by Update. See
// docs/data-file.md.

//go:embed keys.json
var keysJSON []byte

//go:embed bankdata/bank-data.tar.gz
var shippedArchiveEmbed []byte

//go:embed bankdata/manifest.json.sig
var shippedSigEmbed []byte

const (
	maxDownload = 64 << 20
	maxUnpacked = 512 << 20
	staleDays   = 45
)

type keySet struct {
	monthly ed25519.PublicKey
	offline ed25519.PublicKey
}

func parseKeys(data []byte) (keySet, error) {
	var raw struct {
		Monthly string `json:"monthly"`
		Offline string `json:"offline"`
	}
	if err := json.Unmarshal(data, &raw); err != nil {
		return keySet{}, err
	}
	monthly, err := parseKey(raw.Monthly)
	if err != nil {
		return keySet{}, err
	}
	offline, err := parseKey(raw.Offline)
	if err != nil {
		return keySet{}, err
	}
	return keySet{monthly: monthly, offline: offline}, nil
}

func parseKey(text string) (ed25519.PublicKey, error) {
	key, err := base64.StdEncoding.DecodeString(text)
	if err != nil || len(key) != ed25519.PublicKeySize {
		return nil, errors.New("bad public key")
	}
	return ed25519.PublicKey(key), nil
}

// Test hooks: the pinned keys, the shipped data and today.
var (
	pinnedKeys = func() keySet {
		keys, err := parseKeys(keysJSON)
		if err != nil {
			panic("keys.json: " + err.Error())
		}
		return keys
	}()
	shippedArchive = shippedArchiveEmbed
	shippedSig     = shippedSigEmbed
	now            = time.Now
)

var (
	datePattern   = regexp.MustCompile(`^\d{4}-\d{2}-\d{2}$`)
	folderPattern = regexp.MustCompile(`^data-(\d{4})\.(\d{2})\.(\d{2})$`)
)

// folderDate turns data-2026.12.18 into 2026-12-18, or gives "" if the name isn't one.
func folderDate(name string) string {
	m := folderPattern.FindStringSubmatch(name)
	if m == nil {
		return ""
	}
	date := m[1] + "-" + m[2] + "-" + m[3]
	if _, err := time.Parse(time.DateOnly, date); err != nil {
		return ""
	}
	return date
}

type manifest struct {
	Date    string            `json:"date"`
	Files   map[string]string `json:"files"`
	Format  int               `json:"format"`
	Sources []struct {
		ID   string `json:"id"`
		Name string `json:"name"`
	} `json:"sources"`
}

type keyChange struct {
	Date    string `json:"date"`
	Format  int    `json:"format"`
	New     string `json:"new"`
	Retires string `json:"retires"`
}

// verifyManifest checks the signature, the format and the paths, and gives the manifest.
func verifyManifest(data, sig []byte, key ed25519.PublicKey) (*manifest, error) {
	if !ed25519.Verify(key, data, sig) {
		return nil, errors.New("manifest.json: bad signature")
	}
	var m manifest
	if err := json.Unmarshal(data, &m); err != nil {
		return nil, fmt.Errorf("manifest.json: %w", err)
	}
	if m.Format != 2 {
		return nil, fmt.Errorf("manifest.json: format %d, want 2", m.Format)
	}
	if !datePattern.MatchString(m.Date) {
		return nil, errors.New("manifest.json: bad date")
	}
	if _, err := time.Parse(time.DateOnly, m.Date); err != nil {
		return nil, errors.New("manifest.json: bad date")
	}
	if m.Files == nil || m.Sources == nil {
		return nil, errors.New("manifest.json: no files or sources")
	}
	for name := range m.Files {
		if !safePath(name) || name == "manifest.json" {
			return nil, fmt.Errorf("manifest.json: bad file name %q", name)
		}
	}
	return &m, nil
}

// verifyKeyChange checks a key change against the offline key, and that it retires the given
// monthly key. It gives the new key.
func verifyKeyChange(data, sig []byte, offline, retires ed25519.PublicKey) (ed25519.PublicKey, *keyChange, error) {
	if !ed25519.Verify(offline, data, sig) {
		return nil, nil, errors.New("key-change.json: bad signature")
	}
	var change keyChange
	if err := json.Unmarshal(data, &change); err != nil {
		return nil, nil, fmt.Errorf("key-change.json: %w", err)
	}
	if change.Format != 1 {
		return nil, nil, fmt.Errorf("key-change.json: format %d, want 1", change.Format)
	}
	old, err := parseKey(change.Retires)
	if err != nil || !old.Equal(retires) {
		return nil, nil, errors.New("key-change.json: does not retire the key in use")
	}
	key, err := parseKey(change.New)
	if err != nil {
		return nil, nil, fmt.Errorf("key-change.json: %w", err)
	}
	return key, &change, nil
}

// safePath is a relative path with no empty, . or .. parts, and no backslash or NUL, as in PHP.
func safePath(name string) bool {
	if name == "" || strings.HasPrefix(name, "/") || strings.ContainsAny(name, "\\\x00") {
		return false
	}
	for _, part := range strings.Split(name, "/") {
		if part == "" || part == "." || part == ".." {
			return false
		}
	}
	return true
}

func sha256Hex(data []byte) string {
	sum := sha256.Sum256(data)
	return hex.EncodeToString(sum[:])
}

// readArchive unpacks a bank-data.tar.gz: regular files only, with names as the manifest gives
// them, and at most maxUnpacked bytes.
func readArchive(gz []byte) (map[string][]byte, error) {
	zr, err := gzip.NewReader(bytes.NewReader(gz))
	if err != nil {
		return nil, fmt.Errorf("bank-data.tar.gz: %w", err)
	}
	limited := &io.LimitedReader{R: zr, N: maxUnpacked + 1}
	tr := tar.NewReader(limited)
	files := map[string][]byte{}
	var unpacked int64 // the bytes of the files read, as a sparse file's holes don't pass through limited
	for {
		header, err := tr.Next()
		if err == io.EOF {
			break
		}
		if err != nil {
			return nil, fmt.Errorf("bank-data.tar.gz: %w", err)
		}
		if limited.N <= 0 {
			return nil, errors.New("bank-data.tar.gz: too large unpacked")
		}
		// Go reads PAX extended headers into the entry after them, where PHP refuses them as
		// entries that aren't files or folders. They could also make a sparse file, whose holes
		// unpack to zeros that the limit above never counts.
		if len(header.PAXRecords) > 0 {
			return nil, fmt.Errorf("bank-data.tar.gz: %q has a PAX header", header.Name)
		}
		// A GNU tar name over 100 bytes comes from a long-name entry, which PHP refuses as an
		// entry that isn't a file or folder.
		if header.Format&tar.FormatGNU != 0 && len(header.Name) > 100 {
			return nil, fmt.Errorf("bank-data.tar.gz: %q has a long-name entry", header.Name)
		}
		name := header.Name
		if strings.HasPrefix(name, "/") {
			return nil, fmt.Errorf("bank-data.tar.gz: absolute name %q", name)
		}
		for _, part := range strings.Split(name, "/") {
			if part == ".." {
				return nil, fmt.Errorf("bank-data.tar.gz: name %q has ..", name)
			}
		}
		name = strings.TrimPrefix(name, "./")
		switch header.Typeflag {
		case tar.TypeDir:
			continue
		case tar.TypeReg:
		default:
			return nil, fmt.Errorf("bank-data.tar.gz: %q is not a regular file", header.Name)
		}
		if !safePath(name) {
			return nil, fmt.Errorf("bank-data.tar.gz: bad name %q", header.Name)
		}
		if _, ok := files[name]; ok {
			return nil, fmt.Errorf("bank-data.tar.gz: %q twice", name)
		}
		if header.Size > maxUnpacked {
			return nil, errors.New("bank-data.tar.gz: too large unpacked")
		}
		data, err := io.ReadAll(io.LimitReader(tr, maxUnpacked+1-unpacked))
		if err != nil {
			return nil, fmt.Errorf("bank-data.tar.gz: %w", err)
		}
		unpacked += int64(len(data))
		if limited.N <= 0 || unpacked > maxUnpacked {
			return nil, errors.New("bank-data.tar.gz: too large unpacked")
		}
		files[name] = data
	}
	return files, nil
}

// dataSet is one verified manifest and its files, read and checked the first time they are needed.
type dataSet struct {
	manifest *manifest
	key      ed25519.PublicKey // the monthly key it verified with
	change   *keyChange        // the key change that made key trusted, if any
	read     func(name string) ([]byte, error)

	mu    sync.Mutex
	banks map[string]*bankList
	bics  map[string]*bicList
}

func newDataSet(m *manifest, key ed25519.PublicKey, change *keyChange, read func(string) ([]byte, error)) *dataSet {
	return &dataSet{manifest: m, key: key, change: change, read: read,
		banks: map[string]*bankList{}, bics: map[string]*bicList{}}
}

func (d *dataSet) date() string {
	if d == nil {
		return ""
	}
	return d.manifest.Date
}

// file gives a file the manifest lists, if its SHA-256 matches.
func (d *dataSet) file(name string) ([]byte, bool) {
	want, ok := d.manifest.Files[name]
	if !ok {
		return nil, false
	}
	data, err := d.read(name)
	if err != nil || sha256Hex(data) != want {
		return nil, false
	}
	return data, true
}

func (d *dataSet) sourceName(id string) string {
	for _, s := range d.manifest.Sources {
		if s.ID == id {
			return s.Name
		}
	}
	return ""
}

type bankEntry struct {
	Name *string `json:"name"`
	BIC  *string `json:"bic"`
	City *string `json:"city"`
}

type bankList struct {
	Banks  map[string]bankEntry `json:"banks"`
	CodeAt map[string][2]int    `json:"code_at"`
	Date   string               `json:"date"`
	Source string               `json:"source"`
}

type bicEntry struct {
	Address *string `json:"address"`
	City    *string `json:"city"`
	Name    *string `json:"name"`
}

type bicList struct {
	BICs   map[string]bicEntry `json:"bics"`
	Date   string              `json:"date"`
	Source string              `json:"source"`
}

// bankList gives banks/<country>.json, or nil if there is none that checks out.
func (d *dataSet) bankList(country string) *bankList {
	d.mu.Lock()
	defer d.mu.Unlock()
	if list, ok := d.banks[country]; ok {
		return list
	}
	var list *bankList
	if data, ok := d.file("banks/" + country + ".json"); ok {
		var parsed bankList
		if json.Unmarshal(data, &parsed) == nil {
			list = &parsed
		}
	}
	d.banks[country] = list
	return list
}

// bicList gives bics/<country>.json, or nil if there is none that checks out.
func (d *dataSet) bicList(country string) *bicList {
	d.mu.Lock()
	defer d.mu.Unlock()
	if list, ok := d.bics[country]; ok {
		return list
	}
	var list *bicList
	if data, ok := d.file("bics/" + country + ".json"); ok {
		var parsed bicList
		if json.Unmarshal(data, &parsed) == nil {
			list = &parsed
		}
	}
	d.bics[country] = list
	return list
}

// loadShipped verifies the data embedded in the module. Empty files mean none.
func loadShipped(archive, sig []byte, keys keySet) (*dataSet, error) {
	if len(archive) == 0 || len(sig) == 0 {
		return nil, nil
	}
	if len(archive) > maxDownload {
		return nil, errors.New("bank-data.tar.gz: too large")
	}
	files, err := readArchive(archive)
	if err != nil {
		return nil, err
	}
	data, ok := files["manifest.json"]
	if !ok {
		return nil, errors.New("bank-data.tar.gz: no manifest.json")
	}
	m, err := verifyManifest(data, sig, keys.monthly)
	if err != nil {
		return nil, err
	}
	return newDataSet(m, keys.monthly, nil, func(name string) ([]byte, error) {
		if data, ok := files[name]; ok {
			return data, nil
		}
		return nil, os.ErrNotExist
	}), nil
}

// loadDir verifies the data a directory's current file points at.
func loadDir(dir string, keys keySet) (*dataSet, string, error) {
	current, err := os.ReadFile(filepath.Join(dir, "current"))
	if err != nil {
		return nil, "", err
	}
	name := strings.TrimSpace(string(current))
	date := folderDate(name)
	if date == "" {
		return nil, "", fmt.Errorf("current: bad folder name %q", name)
	}
	set, err := loadFolder(filepath.Join(dir, name), keys)
	if err != nil {
		return nil, "", err
	}
	if set.manifest.Date != date {
		return nil, "", fmt.Errorf("%s: manifest date is %s", name, set.manifest.Date)
	}
	return set, name, nil
}

// loadFolder verifies one data-YYYY.MM.DD folder: with the pinned monthly key, or with the key a
// key change in the folder gives, if the offline key signed it and it retires the pinned key.
func loadFolder(folder string, keys keySet) (*dataSet, error) {
	data, err := os.ReadFile(filepath.Join(folder, "manifest.json"))
	if err != nil {
		return nil, err
	}
	sig, err := os.ReadFile(filepath.Join(folder, "manifest.json.sig"))
	if err != nil {
		return nil, err
	}
	key, change := keys.monthly, (*keyChange)(nil)
	m, err := verifyManifest(data, sig, key)
	if err != nil {
		changeData, err1 := os.ReadFile(filepath.Join(folder, "key-change.json"))
		changeSig, err2 := os.ReadFile(filepath.Join(folder, "key-change.json.sig"))
		if err1 != nil || err2 != nil {
			return nil, err
		}
		if key, change, err = verifyKeyChange(changeData, changeSig, keys.offline, keys.monthly); err != nil {
			return nil, err
		}
		if m, err = verifyManifest(data, sig, key); err != nil {
			return nil, err
		}
	}
	return newDataSet(m, key, change, func(name string) ([]byte, error) {
		return os.ReadFile(filepath.Join(folder, filepath.FromSlash(name)))
	}), nil
}

// newer gives the newer of the shipped and refreshed data, the shipped data if they are as new.
func newer(shipped, refreshed *dataSet) *dataSet {
	if refreshed != nil && (shipped == nil || refreshed.date() > shipped.date()) {
		return refreshed
	}
	return shipped
}

// The data in use, loaded the first time a check needs it.
var loaded struct {
	sync.Mutex
	dir           string
	shipped       *dataSet
	shippedLoaded bool
	refreshed     *dataSet
	dirLoaded     bool
	// What current named and that folder's manifest when the directory was last read or looked
	// at, and when it was looked at.
	folder    string
	manifest  []byte
	checkedAt time.Time
}

// recheckEvery is how often a check looks whether another process has updated the directory.
const recheckEvery = 60 * time.Second

// dirStamp reads what current names and that folder's manifest, nil if missing.
func dirStamp(dir string) (string, []byte) {
	current, err := os.ReadFile(filepath.Join(dir, "current"))
	if err != nil {
		return "", nil
	}
	name := strings.TrimSpace(string(current))
	if folderDate(name) == "" {
		return name, nil
	}
	manifest, _ := os.ReadFile(filepath.Join(dir, name, "manifest.json"))
	return name, manifest
}

// UseDataDir sets the directory Update fills, whose data is used when it is newer than the data
// shipped with the module. An empty string means none. A directory that is missing or doesn't
// verify is passed over. An update by another process is picked up within a minute. The same
// directory holds the copy of Vocalink's files UpdateVocalink fetches.
func UseDataDir(dir string) {
	loaded.Lock()
	loaded.dir = dir
	loaded.refreshed, loaded.dirLoaded = nil, false
	loaded.Unlock()
	// The directory may hold a downloaded copy of Vocalink's files. Not under loaded's lock:
	// vocalinkCopy takes loaded's lock inside its own.
	forgetVocalink()
}

// resetData forgets everything loaded, for tests and after an update.
func resetData() {
	loaded.Lock()
	loaded.shipped, loaded.shippedLoaded = nil, false
	loaded.refreshed, loaded.dirLoaded = nil, false
	loaded.Unlock()
	forgetVocalink()
}

// shippedData gives the verified shipped data, or nil.
func shippedData() *dataSet {
	loaded.Lock()
	defer loaded.Unlock()
	return shippedLocked()
}

func shippedLocked() *dataSet {
	if !loaded.shippedLoaded {
		loaded.shipped, _ = loadShipped(shippedArchive, shippedSig, pinnedKeys)
		loaded.shippedLoaded = true
	}
	return loaded.shipped
}

// inUse gives the data checks use, or nil if there is none.
func inUse() *dataSet {
	loaded.Lock()
	defer loaded.Unlock()
	shipped := shippedLocked()
	if loaded.dirLoaded && loaded.dir != "" && now().Sub(loaded.checkedAt) >= recheckEvery {
		// Another process may have updated the directory.
		folder, manifest := dirStamp(loaded.dir)
		if folder != loaded.folder || !bytes.Equal(manifest, loaded.manifest) {
			loaded.dirLoaded = false
		}
		loaded.checkedAt = now()
	}
	if !loaded.dirLoaded {
		loaded.refreshed = nil
		if loaded.dir != "" {
			loaded.folder, loaded.manifest = dirStamp(loaded.dir)
			loaded.checkedAt = now()
			loaded.refreshed, _, _ = loadDir(loaded.dir, pinnedKeys)
		}
		loaded.dirLoaded = true
	}
	return newer(shipped, loaded.refreshed)
}

// Filling answers from the data.

func stale(date string) bool {
	d, err := time.Parse(time.DateOnly, date)
	if err != nil {
		return false
	}
	t := now().UTC()
	today := time.Date(t.Year(), t.Month(), t.Day(), 0, 0, 0, 0, time.UTC)
	return today.Sub(d) > staleDays*24*time.Hour
}

func (d *dataSet) source(id, date string) *Source {
	return &Source{Name: d.sourceName(id), Date: date}
}

// withBankList looks up the bank code of an answer that can still complete in the country's bank
// list, at the place code_at gives for the scheme.
func withBankList(a *Answer, scheme, country string) {
	if !a.CanComplete {
		return
	}
	set := inUse()
	if set == nil {
		return
	}
	list := set.bankList(country)
	if list == nil {
		return
	}
	at, ok := list.CodeAt[scheme]
	if !ok || at[0] < 0 || at[1] <= 0 || len(a.Electronic) < at[0]+at[1] {
		return
	}
	entry, found := list.Banks[a.Electronic[at[0]:at[0]+at[1]]]
	switch {
	case found:
		a.Bank = &BankDetails{Name: entry.Name, BIC: entry.BIC, City: entry.City}
		if a.Valid {
			confidence := ConfidenceBank
			a.Confidence = &confidence
		}
	case a.Valid:
		a.Warnings = append(a.Warnings, WarningBankNotListed)
	default:
		return
	}
	a.Source = set.source(list.Source, list.Date)
	a.Stale = stale(list.Date)
}

// withBICList looks up a valid BIC by its 11-character form.
func withBICList(a *Answer) {
	if !a.Valid {
		return
	}
	set := inUse()
	if set == nil {
		return
	}
	list := set.bicList(a.Electronic[4:6])
	if list == nil {
		return
	}
	bic := a.Electronic
	if len(bic) == 8 {
		bic += "XXX"
	}
	entry, ok := list.BICs[bic]
	if !ok {
		return
	}
	a.Bank = &BankDetails{Name: entry.Name, BIC: &bic, Address: entry.Address, City: entry.City}
	confidence := ConfidenceBank
	a.Confidence = &confidence
	a.Source = set.source(list.Source, list.Date)
	a.Stale = stale(list.Date)
}
