package bank

import (
	"encoding/json"
	"io"
	"os"
	"path/filepath"
	"regexp"
	"strconv"
	"strings"
	"sync"
	"time"
)

// UK accounts checked with Vocalink's modulus rules, from whichever copy of Vocalink's files the
// app has. See docs/uk-modulus.md.

const (
	// vocalinkSource names the source of an answer the rules gave.
	vocalinkSource = "Vocalink modulus checking"
	// maxVocalinkFile is the most a file of Vocalink's may hold.
	maxVocalinkFile = 4 << 20
	// vocalinkFile is the downloaded copy, in the bank data directory.
	vocalinkFile = "vocalink.json"
)

// modulusRule is one line of valacdos.txt. Exception 0 means none.
type modulusRule struct {
	first, last int
	method      string
	weights     [14]int
	exception   int
}

// modulusCopy is a copy of Vocalink's files, read.
type modulusCopy struct {
	date        string
	rules       []modulusRule
	substitutes map[string]string
}

var (
	sixDigits    = regexp.MustCompile(`^\d{6}$`)
	weightPat    = regexp.MustCompile(`^-?\d{1,3}$`)
	exceptionPat = regexp.MustCompile(`^\d{1,2}$`)
)

// parseRules reads valacdos.txt; nil if any line doesn't parse or there is none.
func parseRules(text string) []modulusRule {
	if len(text) > maxVocalinkFile {
		return nil
	}
	var rules []modulusRule
	for _, fields := range vocalinkLines(text) {
		count := len(fields)
		if (count != 17 && count != 18) || !sixDigits.MatchString(fields[0]) || !sixDigits.MatchString(fields[1]) ||
			fields[0] > fields[1] || (fields[2] != "MOD10" && fields[2] != "MOD11" && fields[2] != "DBLAL") {
			return nil
		}
		rule := modulusRule{method: fields[2]}
		rule.first, _ = strconv.Atoi(fields[0])
		rule.last, _ = strconv.Atoi(fields[1])
		for i, weight := range fields[3:17] {
			if !weightPat.MatchString(weight) {
				return nil
			}
			rule.weights[i], _ = strconv.Atoi(weight)
		}
		if count == 18 {
			n, _ := strconv.Atoi(fields[17])
			if !exceptionPat.MatchString(fields[17]) || n < 1 || n > 14 {
				return nil
			}
			rule.exception = n
		}
		rules = append(rules, rule)
	}
	return rules
}

// parseSubstitutes reads scsubtab.txt; nil if any line doesn't parse. An empty file gives an empty
// map.
func parseSubstitutes(text string) map[string]string {
	if len(text) > maxVocalinkFile {
		return nil
	}
	substitutes := map[string]string{}
	for _, fields := range vocalinkLines(text) {
		if len(fields) != 2 || !sixDigits.MatchString(fields[0]) || !sixDigits.MatchString(fields[1]) {
			return nil
		}
		substitutes[fields[0]] = fields[1]
	}
	return substitutes
}

// vocalinkLines gives the fields of each line that isn't blank. Lines end with \n or \r\n, and
// fields are separated by spaces or tabs.
func vocalinkLines(text string) [][]string {
	var out [][]string
	for _, line := range strings.Split(text, "\n") {
		line = strings.Trim(strings.TrimRight(line, "\r"), " \t")
		fields := strings.FieldsFunc(line, func(r rune) bool { return r == ' ' || r == '\t' })
		if len(fields) > 0 {
			out = append(out, fields)
		}
	}
	return out
}

// vocalinkJSON is vocalink.json, as the update writes it.
type vocalinkJSON struct {
	Format      int    `json:"format"`
	Date        string `json:"date"`
	ValacdosURL string `json:"valacdos_url"`
	ScsubtabURL string `json:"scsubtab_url"`
	Valacdos    string `json:"valacdos"`
	Scsubtab    string `json:"scsubtab"`
}

// downloadedCopy is the copy in a bank data directory with the text of its files.
type downloadedCopy struct {
	modulusCopy
	valacdos, scsubtab string
}

// readDownloaded gives the downloaded copy in a bank data directory, or nil if there is none that
// parses.
func readDownloaded(dir string) *downloadedCopy {
	data, err := os.ReadFile(filepath.Join(dir, vocalinkFile))
	if err != nil {
		return nil
	}
	var raw struct {
		Format   json.RawMessage `json:"format"`
		Date     *string         `json:"date"`
		Valacdos *string         `json:"valacdos"`
		Scsubtab *string         `json:"scsubtab"`
	}
	if json.Unmarshal(data, &raw) != nil || string(raw.Format) != "1" || raw.Date == nil ||
		!datePattern.MatchString(*raw.Date) || raw.Valacdos == nil || raw.Scsubtab == nil {
		return nil
	}
	rules, substitutes := parseRules(*raw.Valacdos), parseSubstitutes(*raw.Scsubtab)
	if rules == nil || substitutes == nil {
		return nil
	}
	return &downloadedCopy{modulusCopy{*raw.Date, rules, substitutes}, *raw.Valacdos, *raw.Scsubtab}
}

// readOwnCopy gives the app's own copy in a folder, dated the day valacdos.txt was last changed
// (UTC), or nil if it doesn't parse. A missing scsubtab.txt reads as an empty one.
func readOwnCopy(folder string) *modulusCopy {
	file := filepath.Join(folder, "valacdos.txt")
	info, err := os.Stat(file)
	if err != nil || info.Size() > maxVocalinkFile {
		return nil
	}
	table, err := os.ReadFile(file)
	if err != nil {
		return nil
	}
	rules := parseRules(string(table))
	substitutes := parseSubstitutes(readUpTo(filepath.Join(folder, "scsubtab.txt"), maxVocalinkFile+1))
	if rules == nil || substitutes == nil {
		return nil
	}
	return &modulusCopy{info.ModTime().UTC().Format(time.DateOnly), rules, substitutes}
}

// readUpTo reads at most limit bytes of a file, "" if it can't be read.
func readUpTo(name string, limit int64) string {
	f, err := os.Open(name)
	if err != nil {
		return ""
	}
	defer f.Close()
	data, err := io.ReadAll(io.LimitReader(f, limit))
	if err != nil {
		return ""
	}
	return string(data)
}

// The copy in use, loaded the first time a check needs it and looked at again at most every
// recheckEvery.
var vocalink struct {
	sync.Mutex
	own       string
	copy      *modulusCopy
	loaded    bool
	checkedAt time.Time
}

// UseVocalinkCopy sets a folder that holds the app's own copy of Vocalink's modulus checking
// files, valacdos.txt and scsubtab.txt as Vocalink publishes them. An empty string means none. Its
// date is the day valacdos.txt was last changed (UTC). When the bank data directory also holds a
// copy fetched by UpdateVocalink, the newer is used, and on the same date the app's own. See
// docs/uk-modulus.md.
func UseVocalinkCopy(folder string) {
	vocalink.Lock()
	defer vocalink.Unlock()
	vocalink.own = folder
	vocalink.copy, vocalink.loaded = nil, false
}

// forgetVocalink drops the copy loaded, so the next check loads it again.
func forgetVocalink() {
	vocalink.Lock()
	defer vocalink.Unlock()
	vocalink.copy, vocalink.loaded = nil, false
}

// vocalinkCopy gives the copy in use, or nil if there is none.
func vocalinkCopy() *modulusCopy {
	vocalink.Lock()
	defer vocalink.Unlock()
	if vocalink.loaded && now().Sub(vocalink.checkedAt) < recheckEvery {
		return vocalink.copy
	}
	var own *modulusCopy
	if vocalink.own != "" {
		own = readOwnCopy(vocalink.own)
	}
	loaded.Lock()
	dir := loaded.dir
	loaded.Unlock()
	var downloaded *downloadedCopy
	if dir != "" {
		downloaded = readDownloaded(dir)
	}
	vocalink.copy = own
	if downloaded != nil && (own == nil || downloaded.date > own.date) {
		vocalink.copy = &downloaded.modulusCopy
	}
	vocalink.loaded, vocalink.checkedAt = true, now()
	return vocalink.copy
}

// checkUKAccount checks a 6-digit sort code and 8-digit account number with the copy in use. It
// gives whether the rules pass, whether they could say, and the copy's date.
func checkUKAccount(sortCode, account string) (passes, checked bool, date string) {
	c := vocalinkCopy()
	if c == nil || !allDigits(sortCode, 6) || !allDigits(account, 8) {
		return false, false, ""
	}
	passes, checked = c.apply(sortCode, account)
	return passes, checked, c.date
}

// ukAccountFails says whether the copy in use fails a sort code and account number, as held in a
// complete GB IBAN.
func ukAccountFails(sortCode, account string) bool {
	passes, checked, _ := checkUKAccount(sortCode, account)
	return checked && !passes
}

func allDigits(s string, length int) bool {
	if len(s) != length {
		return false
	}
	for i := range len(s) {
		if s[i] < '0' || s[i] > '9' {
			return false
		}
	}
	return true
}

// apply runs the rules for the sort code: whether they pass, and whether they can say.
func (c *modulusCopy) apply(sortCode, account string) (passes, checked bool) {
	code, _ := strconv.Atoi(sortCode)
	var mine []modulusRule
	for _, rule := range c.rules {
		if rule.first <= code && code <= rule.last {
			mine = append(mine, rule)
			if len(mine) == 2 {
				break
			}
		}
	}
	if len(mine) == 0 {
		return false, false
	}
	a := account[0]
	for _, rule := range mine {
		if rule.exception == 6 && a >= '4' && a <= '8' && account[6] == account[7] {
			return false, false // A foreign currency account, which the rules can't check.
		}
	}
	pass := func(n int, number string) bool { return mine[n].passes(c.substitutes, sortCode, number) }
	switch exception := mine[0].exception; {
	case exception == 14:
		return pass(0, account) || (strings.ContainsRune("019", rune(account[7])) && pass(0, "0"+account[:7])), true
	case len(mine) == 1:
		return pass(0, account), true
	case exception == 2 || exception == 10 || exception == 12:
		return pass(0, account) || pass(1, account), true
	}
	return pass(0, account) && pass(1, account), true
}

// passes runs one rule.
func (r modulusRule) passes(substitutes map[string]string, sortCode, account string) bool {
	g, h := int(account[6]-'0'), int(account[7]-'0')
	if r.exception == 3 && (account[2] == '6' || account[2] == '9') {
		return true
	}
	switch r.exception {
	case 5:
		if substitute, ok := substitutes[sortCode]; ok {
			sortCode = substitute
		}
	case 8:
		sortCode = "090126"
	case 9:
		sortCode = "309634"
	}
	weights := r.weights
	if (r.exception == 7 && g == 9) || (r.exception == 10 && (account[:2] == "09" || account[:2] == "99") && g == 9) {
		for i := range 8 {
			weights[i] = 0
		}
	}
	if r.exception == 2 && account[0] != '0' {
		if g != 9 {
			weights = [14]int{0, 0, 1, 2, 5, 3, 6, 4, 8, 7, 10, 9, 3, 1}
		} else {
			weights = [14]int{0, 0, 0, 0, 0, 0, 0, 0, 8, 7, 10, 9, 3, 1}
		}
	}
	digits := sortCode + account
	total := 0
	for i := range 14 {
		product := int(digits[i]-'0') * weights[i]
		if r.method == "DBLAL" {
			if product < 0 {
				product = -product
			}
			for _, d := range strconv.Itoa(product) {
				total += int(d - '0')
			}
		} else {
			total += product
		}
	}
	if r.method == "DBLAL" {
		if r.exception == 1 {
			total += 27
		}
		rest := euclidRest(total, 10)
		if r.exception == 5 {
			if rest == 0 {
				return h == 0
			}
			return 10-rest == h
		}
		return rest == 0
	}
	by := 11
	if r.method == "MOD10" {
		by = 10
	}
	rest := euclidRest(total, by)
	switch r.exception {
	case 4:
		return rest == g*10+h
	case 5:
		if rest == 0 {
			return g == 0
		}
		return rest != 1 && 11-rest == g
	}
	return rest == 0
}

// euclidRest is the remainder of total divided by by, never negative.
func euclidRest(total, by int) int {
	return (total%by + by) % by
}

// withUKAccount answers a complete UK sort code and account number with the rules, when the app
// has a copy that covers it (docs/uk-modulus.md).
func withUKAccount(a *Answer) {
	passes, checked, date := checkUKAccount(a.Electronic[:6], a.Electronic[6:])
	if !checked {
		a.Warnings = append(a.Warnings, WarningAccountNotChecked)
		return
	}
	a.Valid, a.CanComplete = passes, passes
	a.Source = &Source{Name: vocalinkSource, Date: date}
	a.Stale = stale(date)
	if passes {
		return
	}
	a.Confidence = nil
	reason := ReasonBadCheckDigits
	a.Reason = &reason
}
