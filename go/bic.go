package bank

import "unicode/utf8"

// CheckBIC checks a BIC, also called a SWIFT code (ISO 9362), finished or still being typed. With
// bank data in use, a valid BIC is looked up.
func CheckBIC(input string) Answer {
	a := checkBIC(input)
	withBICList(&a)
	return a
}

func checkBIC(input string) Answer {
	electronic := electronic(input)
	length := utf8.RuneCountInString(electronic)
	expected := 8
	if length > 8 {
		// 11 once a branch is being typed.
		expected = 11
	}
	// Printed in its parts: institution, country, location and, if there is one, the branch, which
	// takes whatever is left.
	a := Answer{Scheme: "bic", CanComplete: true, ExpectedLength: &expected,
		Formatted: grouped(electronic, 4, 2, 2, length), Electronic: electronic}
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
	if length > 11 {
		return stop(ReasonBadLength)
	}
	// The country code is two letters.
	for i := 4; i < min(6, length); i++ {
		if electronic[i] <= '9' {
			return stop(ReasonBadFormat)
		}
	}
	if length >= 6 {
		_, countries := loadIBAN()
		country := electronic[4:6]
		if !countries[country] {
			return stop(ReasonUnknownCountry)
		}
		a.Country = &country
	}
	if length >= 8 {
		switch electronic[7] {
		case '0':
			a.Warnings = []Warning{WarningTestBIC}
		case '1':
			a.Warnings = []Warning{WarningPassiveBIC}
		}
	}
	if length == 8 || length == 11 {
		a.Valid, a.Complete = true, true
		confidence := ConfidenceFormat
		a.Confidence = &confidence
	}
	return a
}
