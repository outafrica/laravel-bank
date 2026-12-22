package bank

import (
	_ "embed"
	"encoding/json"
	"strings"
	"sync"
	"unicode"

	countryutils "github.com/outafrica/laravel-country-utils/go"
)

//go:embed iban.json
var ibanJSON []byte

type ibanLayout struct {
	Length   int    `json:"length"`
	BBAN     string `json:"bban"`
	National string `json:"national"`
}

var loadIBAN = sync.OnceValues(func() (map[string]ibanLayout, map[string]bool) {
	var layouts map[string]ibanLayout
	if err := json.Unmarshal(ibanJSON, &layouts); err != nil {
		panic(err)
	}
	// The country codes, ISO 3166-1 alpha-2 plus XK for Kosovo, from laravel-country-utils.
	all := countryutils.All()
	countries := make(map[string]bool, len(all))
	for _, country := range all {
		countries[country.ISO2] = true
	}
	return layouts, countries
})

// CheckIBAN checks an IBAN (ISO 13616), finished or still being typed. With bank data in use, the
// bank is looked up once its code is typed.
func CheckIBAN(input string) Answer {
	a := checkIBAN(input)
	if a.Country != nil {
		withBankList(&a, "iban", *a.Country)
	}
	return a
}

func checkIBAN(input string) Answer {
	electronic := electronic(input)
	a := Answer{Scheme: "iban", CanComplete: true, Formatted: grouped(electronic, 4), Electronic: electronic}
	stop := func(reason Reason) Answer {
		a.CanComplete = false
		a.Reason = &reason
		return a
	}

	if electronic == "" {
		reason := ReasonEmpty
		a.Reason = &reason
		return a
	}
	if !onlyLettersAndDigits(electronic) {
		return stop(ReasonBadCharacters)
	}
	for _, c := range electronic[:min(2, len(electronic))] {
		if unicode.IsDigit(c) {
			return stop(ReasonBadFormat)
		}
	}
	if len(electronic) < 2 {
		return a
	}

	layouts, countries := loadIBAN()
	country := electronic[:2]
	if !countries[country] {
		return stop(ReasonUnknownCountry)
	}
	a.Country = &country
	layout, ok := layouts[country]
	if !ok {
		return stop(ReasonUnsupportedCountry)
	}
	length := layout.Length
	a.ExpectedLength = &length
	if len(electronic) > length {
		return stop(ReasonBadLength)
	}
	pattern := "nn" + ibanKinds(layout.BBAN)
	for i, c := range electronic[2:] {
		if !ibanFits(pattern[i], byte(c)) {
			return stop(ReasonBadFormat)
		}
	}
	a.Complete = len(electronic) == length
	// Check digits run from 02 to 98, so 00, 01 and 99 are wrong even where the remainder is 1.
	// That is known as soon as both are typed.
	if len(electronic) >= 4 {
		if digits := int(electronic[2]-'0')*10 + int(electronic[3]-'0'); digits < 2 || digits > 98 {
			return stop(ReasonBadCheckDigits)
		}
	}
	if !a.Complete {
		return a
	}
	if ibanRemainder(electronic) != 1 {
		return stop(ReasonBadCheckDigits)
	}
	// A UK IBAN holds a sort code and account number, which Vocalink's rules check when the app has
	// a copy (docs/uk-modulus.md).
	if (layout.National != "" && !nationalCheckDigits(layout.National, electronic[4:])) ||
		(country == "GB" && ukAccountFails(electronic[8:14], electronic[14:22])) {
		return stop(ReasonBadNationalCheckDigits)
	}
	a.Valid = true
	confidence := ConfidenceFormat
	a.Confidence = &confidence
	return a
}

// ibanRemainder reads the IBAN with its first four characters moved to the end, letters as numbers
// (A is 10), modulo 97, one digit at a time so it never needs big numbers.
func ibanRemainder(iban string) int {
	remainder := 0
	for _, c := range iban[4:] + iban[:4] {
		if c >= 'A' {
			value := int(c-'A') + 10
			remainder = (remainder*100 + value) % 97
		} else {
			remainder = (remainder*10 + int(c-'0')) % 97
		}
	}
	return remainder
}

// ibanKinds turns "a4 n6" into "aaaannnnnn".
func ibanKinds(bban string) string {
	var out strings.Builder
	for _, part := range strings.Fields(bban) {
		count := 0
		for _, d := range part[1:] {
			count = count*10 + int(d-'0')
		}
		out.WriteString(strings.Repeat(part[:1], count))
	}
	return out.String()
}

func ibanFits(kind, c byte) bool {
	switch kind {
	case 'n':
		return c >= '0' && c <= '9'
	case 'a':
		return c >= 'A' && c <= 'Z'
	}
	return true
}
