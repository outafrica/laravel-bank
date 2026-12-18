package bank

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"os"
	"path/filepath"
	"slices"
)

const (
	releasesURL = "https://api.github.com/repos/outafrica/laravel-bank/releases?per_page=30"
	downloadURL = "https://github.com/outafrica/laravel-bank/releases/download/"
)

// Updated says what Update did. Date is the date of the data held after it, Previous the date
// before it ("" if there was none).
type Updated struct {
	Updated  bool
	Date     string
	Previous string
}

// Update fetches the newest monthly data release into dir, if it is newer than the data in use,
// and verifies it as docs/data-file.md says. On any failure dir is left as it was. Use UseDataDir
// to have checks use what it fetches.
func Update(ctx context.Context, dir string) (Updated, error) {
	if dir == "" {
		return Updated{}, errors.New("no directory to update")
	}
	result, err := update(ctx, dir, fetchFunc, pinnedKeys, shippedData())
	if err == nil && result.Updated {
		loaded.Lock()
		if loaded.dir != "" && filepath.Clean(loaded.dir) == filepath.Clean(dir) {
			loaded.refreshed, loaded.dirLoaded = nil, false
		}
		loaded.Unlock()
	}
	return result, err
}

// fetchFunc is how Update fetches, a test hook.
var fetchFunc = fetch

// fetch gets a URL, at most maxDownload bytes of it.
func fetch(ctx context.Context, url string) ([]byte, error) {
	return fetchUpTo(ctx, url, maxDownload, "application/vnd.github+json")
}

// fetchUpTo gets a URL, at most limit bytes of it.
func fetchUpTo(ctx context.Context, url string, limit int64, accept string) ([]byte, error) {
	request, err := http.NewRequestWithContext(ctx, http.MethodGet, url, nil)
	if err != nil {
		return nil, err
	}
	request.Header.Set("Accept", accept)
	response, err := http.DefaultClient.Do(request)
	if err != nil {
		return nil, err
	}
	defer response.Body.Close()
	if response.StatusCode != http.StatusOK {
		return nil, fmt.Errorf("%s: %s", url, response.Status)
	}
	body, err := io.ReadAll(io.LimitReader(response.Body, limit+1))
	if err != nil {
		return nil, err
	}
	if int64(len(body)) > limit {
		return nil, fmt.Errorf("%s: more than %d bytes", url, limit)
	}
	return body, nil
}

type release struct {
	TagName    string  `json:"tag_name"`
	Draft      bool    `json:"draft"`
	Prerelease bool    `json:"prerelease"`
	Assets     []asset `json:"assets"`
}

type asset struct {
	Name string `json:"name"`
}

func (r release) has(name string) bool {
	return slices.Contains(r.Assets, asset{Name: name})
}

func update(ctx context.Context, dir string, fetch func(context.Context, string) ([]byte, error), keys keySet, shipped *dataSet) (Updated, error) {
	// 1. The newest data release.
	listing, err := fetch(ctx, releasesURL)
	if err != nil {
		return Updated{}, err
	}
	var releases []release
	if err := json.Unmarshal(listing, &releases); err != nil {
		return Updated{}, fmt.Errorf("release list: %w", err)
	}
	var newest *release
	for i, r := range releases {
		if r.Draft || r.Prerelease || folderDate(r.TagName) == "" {
			continue
		}
		if newest == nil || r.TagName > newest.TagName {
			newest = &releases[i]
		}
	}

	// 2. Stop if it isn't newer than the data in use.
	held, previousFolder, _ := loadDir(dir, keys)
	if held == nil {
		previousFolder = ""
	}
	use := newer(shipped, held)
	before := Updated{Date: use.date(), Previous: use.date()}
	if newest == nil {
		return before, errors.New("no data release found")
	}
	tag := newest.TagName
	date := folderDate(tag)
	if use != nil && date <= use.date() {
		return before, nil
	}

	// 3. The manifest, its signature and any key change.
	get := func(name string) ([]byte, error) {
		return fetch(ctx, downloadURL+tag+"/"+name)
	}
	files := map[string][]byte{}
	for _, name := range []string{"manifest.json", "manifest.json.sig"} {
		if files[name], err = get(name); err != nil {
			return before, err
		}
	}
	hasChange := newest.has("key-change.json") && newest.has("key-change.json.sig")
	if hasChange {
		for _, name := range []string{"key-change.json", "key-change.json.sig"} {
			if files[name], err = get(name); err != nil {
				return before, err
			}
		}
	}

	// 4. The signature, by the key in use or by the key a key change gives.
	key := keys.monthly
	var change *keyChange
	if use != nil {
		key, change = use.key, use.change
	}
	m, err := verifyManifest(files["manifest.json"], files["manifest.json.sig"], key)
	if err != nil {
		if !hasChange {
			return before, err
		}
		newKey, newChange, err := verifyKeyChange(files["key-change.json"], files["key-change.json.sig"], keys.offline, key)
		if err != nil {
			return before, err
		}
		if change != nil && newChange.Date <= change.Date {
			return before, errors.New("key-change.json: not newer than the key change in use")
		}
		if m, err = verifyManifest(files["manifest.json"], files["manifest.json.sig"], newKey); err != nil {
			return before, err
		}
	}

	// 5. The format (checked above) and the date.
	if m.Date != date {
		return before, fmt.Errorf("manifest.json: date %s, but the release is %s", m.Date, tag)
	}

	// 6. The archive.
	archive, err := get("bank-data.tar.gz")
	if err != nil {
		return before, err
	}
	if len(archive) > maxDownload {
		return before, errors.New("bank-data.tar.gz: too large")
	}
	unpacked, err := readArchive(archive)
	if err != nil {
		return before, err
	}
	if !bytes.Equal(unpacked["manifest.json"], files["manifest.json"]) {
		return before, errors.New("bank-data.tar.gz: manifest.json is not the one signed")
	}
	for name, data := range unpacked {
		if name == "manifest.json" {
			continue
		}
		want, ok := m.Files[name]
		if !ok {
			return before, fmt.Errorf("bank-data.tar.gz: %s is not in the manifest", name)
		}
		if sha256Hex(data) != want {
			return before, fmt.Errorf("bank-data.tar.gz: %s does not match its SHA-256", name)
		}
		files[name] = data
	}
	for name := range m.Files {
		if _, ok := unpacked[name]; !ok {
			return before, fmt.Errorf("bank-data.tar.gz: %s is missing", name)
		}
	}

	// 7. Write a new folder, rename it, point current at it, and remove older folders.
	if err := write(dir, tag, previousFolder, files, keys); err != nil {
		return before, err
	}
	return Updated{Updated: true, Date: m.Date, Previous: use.date()}, nil
}

func write(dir, tag, previousFolder string, files map[string][]byte, keys keySet) (err error) {
	if err := os.MkdirAll(dir, 0o755); err != nil {
		return err
	}
	temp, err := os.MkdirTemp(dir, ".new-")
	if err != nil {
		return err
	}
	defer func() {
		if err != nil {
			os.RemoveAll(temp)
		}
	}()
	for name, data := range files {
		path := filepath.Join(temp, filepath.FromSlash(name))
		if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
			return err
		}
		if err := os.WriteFile(path, data, 0o644); err != nil {
			return err
		}
	}
	// What was written must load as it will be read.
	if _, err := loadFolder(temp, keys); err != nil {
		return err
	}

	folder := filepath.Join(dir, tag)
	if err := os.RemoveAll(folder); err != nil {
		return err
	}
	if err := os.Rename(temp, folder); err != nil {
		return err
	}
	pointer, err := os.CreateTemp(dir, ".current-")
	if err == nil {
		_, err = pointer.WriteString(tag)
		if closeErr := pointer.Close(); err == nil {
			err = closeErr
		}
		if err == nil {
			err = os.Rename(pointer.Name(), filepath.Join(dir, "current"))
		}
		if err != nil {
			os.Remove(pointer.Name())
		}
	}
	if err != nil {
		os.RemoveAll(folder)
		return err
	}

	entries, _ := os.ReadDir(dir)
	for _, entry := range entries {
		name := entry.Name()
		if entry.IsDir() && folderDate(name) != "" && name < tag && name != previousFolder {
			os.RemoveAll(filepath.Join(dir, name))
		}
	}
	return nil
}
