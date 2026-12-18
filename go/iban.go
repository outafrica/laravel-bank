package bank

import (
	_ "embed"
	"encoding/json"
	"strings"
	"sync"
	"unicode"
)

//go:embed iban.json
var ibanJSON []byte

//go:embed countries.json
var countriesJSON []byte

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
	var codes []string
	if err := json.Unmarshal(countriesJSON, &codes); err != nil {
		panic(err)
	}
	countries := make(map[string]bool, len(codes))
	for _, code := range codes {
		countries[code] = true
	}
	return layouts, countries
})

// CheckIBAN checks an IBAN (ISO 13616), finished or still being typed.
func CheckIBAN(input string) Answer {
	// Unicode's White_Space characters are spaces, such as the no-break space that copying from a
	// page brings. Only a to z become capitals: any other letter is never part of an IBAN.
	electronic := strings.Map(func(c rune) rune {
		switch {
		case unicode.In(c, unicode.White_Space):
			return -1
		case c >= 'a' && c <= 'z':
			return c - 'a' + 'A'
		}
		return c
	}, input)
	var groups []string
	runes := []rune(electronic)
	for i := 0; i < len(runes); i += 4 {
		groups = append(groups, string(runes[i:min(i+4, len(runes))]))
	}
	a := Answer{Scheme: "iban", CanComplete: true, Formatted: strings.Join(groups, " "), Electronic: electronic}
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
	for _, c := range electronic {
		if !(c >= 'A' && c <= 'Z' || c >= '0' && c <= '9') {
			return stop(ReasonBadCharacters)
		}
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
	if len(electronic) < length {
		return a
	}

	a.Complete = true
	// Check digits run from 02 to 98, so 00, 01 and 99 are wrong even where the remainder is 1.
	digits := int(electronic[2]-'0')*10 + int(electronic[3]-'0')
	if digits < 2 || digits > 98 || ibanRemainder(electronic) != 1 {
		return stop(ReasonBadCheckDigits)
	}
	if layout.National != "" && !nationalCheckDigits(layout.National, electronic[4:]) {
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
