package bank

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"html"
	"net/url"
	"os"
	"path"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"time"
)

// VocalinkPage is Vocalink's modulus checking page, which links to the files UpdateVocalink
// fetches.
const VocalinkPage = "https://www.vocalink.com/tools/modulus-checking/"

const vocalinkSite = "https://www.vocalink.com"

// VocalinkUpdated says what UpdateVocalink did. Updated is whether either file differs from the
// copy held before; Date is the date of the copy held after it (today, when it succeeds); Previous
// the date of the copy held before it ("" if there was none).
type VocalinkUpdated struct {
	Updated  bool
	Date     string
	Previous string
}

// UpdateVocalink fetches Vocalink's modulus checking files from Vocalink's own site into dir, the
// bank data directory, as vocalink.json, as docs/uk-modulus.md says. On any failure the copy held
// before stays as it was. Use UseDataDir with the same dir to have checks use what it fetches.
func UpdateVocalink(ctx context.Context, dir string) (VocalinkUpdated, error) {
	if dir == "" {
		return VocalinkUpdated{}, errors.New("no directory to update")
	}
	result, err := updateVocalink(ctx, dir, vocalinkFetchFunc)
	if err == nil {
		forgetVocalink()
	}
	return result, err
}

// vocalinkFetchFunc is how UpdateVocalink fetches, a test hook.
var vocalinkFetchFunc = func(ctx context.Context, url string) ([]byte, error) {
	return fetchUpTo(ctx, url, maxVocalinkFile, "text/html, text/plain, */*;q=0.8")
}

func updateVocalink(ctx context.Context, dir string, fetch func(context.Context, string) ([]byte, error)) (VocalinkUpdated, error) {
	held := readDownloaded(dir)
	var before VocalinkUpdated
	if held != nil {
		before = VocalinkUpdated{Date: held.date, Previous: held.date}
	}
	get := func(url string) (string, error) {
		body, err := fetch(ctx, url)
		if err != nil {
			return "", fmt.Errorf("can't fetch %s: %w", url, err)
		}
		return string(body), nil
	}

	page, err := get(VocalinkPage)
	if err != nil {
		return before, err
	}
	tableURL, err := vocalinkLink(page, "valacdos.txt")
	if err != nil {
		return before, err
	}
	substitutesURL, err := vocalinkLink(page, "scsubtab.txt")
	if err != nil {
		return before, err
	}
	table, err := get(tableURL)
	if err != nil {
		return before, err
	}
	substitutes, err := get(substitutesURL)
	if err != nil {
		return before, err
	}
	rules := parseRules(table)
	if rules == nil {
		return before, fmt.Errorf("%s doesn't read as a weight table", tableURL)
	}
	if parseSubstitutes(substitutes) == nil {
		return before, fmt.Errorf("%s doesn't read as a substitution table", substitutesURL)
	}
	// A table much shorter than the copy's is more likely broken than new.
	if held != nil && float64(len(rules)) < 0.9*float64(len(held.rules)) {
		return before, fmt.Errorf("the new weight table has %d lines, under 90%% of the copy's", len(rules))
	}

	date := now().UTC().Format(time.DateOnly)
	var out bytes.Buffer
	encoder := json.NewEncoder(&out)
	encoder.SetEscapeHTML(false)
	encoder.SetIndent("", "    ")
	if err := encoder.Encode(vocalinkJSON{Format: 1, Date: date, ValacdosURL: tableURL, ScsubtabURL: substitutesURL,
		Valacdos: table, Scsubtab: substitutes}); err != nil {
		return before, err
	}
	if err := writeVocalink(dir, out.Bytes()); err != nil {
		return before, err
	}
	result := VocalinkUpdated{Updated: true, Date: date}
	if held != nil {
		result.Updated = held.valacdos != table || held.scsubtab != substitutes
		result.Previous = held.date
	}
	return result, nil
}

// writeVocalink writes vocalink.json through a temporary file in dir renamed into place.
func writeVocalink(dir string, data []byte) (err error) {
	if err := os.MkdirAll(dir, 0o755); err != nil {
		return err
	}
	temp, err := os.CreateTemp(dir, ".vocalink-*.json")
	if err != nil {
		return err
	}
	defer func() {
		if err != nil {
			os.Remove(temp.Name())
		}
	}()
	_, err = temp.Write(data)
	if closeErr := temp.Close(); err == nil {
		err = closeErr
	}
	if err == nil {
		err = os.Chmod(temp.Name(), 0o644)
	}
	if err == nil {
		err = os.Rename(temp.Name(), filepath.Join(dir, vocalinkFile))
	}
	return err
}

var hrefPattern = regexp.MustCompile(`(?i)href\s*=\s*(?:"([^"]*)"|'([^']*)')`)

// vocalinkLink gives the one link on the page to a file of this name, on Vocalink's own site and
// of visible ASCII only.
func vocalinkLink(page, name string) (string, error) {
	var links []string
	for _, match := range hrefPattern.FindAllStringSubmatch(page, -1) {
		href := match[1]
		if href == "" {
			href = match[2]
		}
		href = html.UnescapeString(href)
		parsed, err := url.Parse(href)
		if err != nil || asciiLower(path.Base(parsed.EscapedPath())) != name {
			continue
		}
		if strings.HasPrefix(href, "/") && !strings.HasPrefix(href, "//") {
			href = vocalinkSite + href
		}
		if !strings.HasPrefix(href, vocalinkSite+"/") || !visibleASCII(href) {
			return "", fmt.Errorf("the link to %s isn't on %s: %s", name, vocalinkSite, href)
		}
		if !slices.Contains(links, href) {
			links = append(links, href)
		}
	}
	if len(links) != 1 {
		return "", fmt.Errorf("the page has %d links to %s, not one", len(links), name)
	}
	return links[0], nil
}

// visibleASCII says whether s holds only visible ASCII characters, 0x21 to 0x7E.
func visibleASCII(s string) bool {
	for i := range len(s) {
		if s[i] < 0x21 || s[i] > 0x7e {
			return false
		}
	}
	return true
}

// asciiLower lower-cases A to Z only, as PHP's strtolower does.
func asciiLower(s string) string {
	b := []byte(s)
	for i, c := range b {
		if c >= 'A' && c <= 'Z' {
			b[i] = c + 'a' - 'A'
		}
	}
	return string(b)
}
