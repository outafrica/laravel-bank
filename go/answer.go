// Package bank checks IBANs, SWIFT/BIC codes and national routing numbers, with the same answers as
// the PHP and Rust packages.
package bank

import "encoding/json"

// Confidence says how far a valid answer is confirmed.
type Confidence string

const (
	// ConfidenceFormat means the format and every check digit are right, and no open list confirms the bank.
	ConfidenceFormat Confidence = "format"
	// ConfidenceBank means the bank was found in a list.
	ConfidenceBank Confidence = "bank"
	// ConfidenceBranch means the branch was found in a list.
	ConfidenceBranch Confidence = "branch"
)

// Confidences lists every Confidence, in the order of e2e/codes.json.
var Confidences = []Confidence{ConfidenceFormat, ConfidenceBank, ConfidenceBranch}

// Reason says why an input isn't valid, or can't become valid.
type Reason string

const (
	ReasonEmpty                  Reason = "empty"
	ReasonBadCharacters          Reason = "bad_characters"
	ReasonUnknownCountry         Reason = "unknown_country"
	ReasonUnsupportedCountry     Reason = "unsupported_country"
	ReasonBadLength              Reason = "bad_length"
	ReasonBadFormat              Reason = "bad_format"
	ReasonBadCheckDigits         Reason = "bad_check_digits"
	ReasonBadNationalCheckDigits Reason = "bad_national_check_digits"
)

// Reasons lists every Reason, in the order of e2e/codes.json.
var Reasons = []Reason{
	ReasonEmpty, ReasonBadCharacters, ReasonUnknownCountry, ReasonUnsupportedCountry, ReasonBadLength,
	ReasonBadFormat, ReasonBadCheckDigits, ReasonBadNationalCheckDigits,
}

// Warning is something to tell the user without blocking them.
type Warning string

const (
	// WarningBankNotListed means the bank or branch isn't in the list in use. It may be new since the list's date.
	WarningBankNotListed Warning = "bank_not_listed"
	// WarningTestBIC means a BIC used only for testing.
	WarningTestBIC Warning = "test_bic"
	// WarningPassiveBIC means a BIC of a passive participant, which isn't connected to SWIFT directly.
	WarningPassiveBIC Warning = "passive_bic"
	// WarningAccountNotChecked means a UK account number that couldn't be checked against its sort
	// code: there is no copy of Vocalink's rules, or they don't cover it.
	WarningAccountNotChecked Warning = "account_not_checked"
)

// Warnings lists every Warning, in the order of e2e/codes.json.
var Warnings = []Warning{WarningBankNotListed, WarningTestBIC, WarningPassiveBIC, WarningAccountNotChecked}

// BankDetails is the bank or branch a list has for the input. Any part the list doesn't give is nil.
type BankDetails struct {
	Name    *string `json:"name"`
	BIC     *string `json:"bic"`
	Branch  *string `json:"branch"`
	Address *string `json:"address"`
	City    *string `json:"city"`
}

// Source is the list that confirmed an answer, and that list's date (YYYY-MM-DD).
type Source struct {
	Name string `json:"name"`
	Date string `json:"date"`
}

// Answer is what a check says about an input. The same in PHP, Rust and Go: see docs/answers.md.
type Answer struct {
	Scheme         string       `json:"scheme"`
	Valid          bool         `json:"valid"`
	Complete       bool         `json:"complete"`
	CanComplete    bool         `json:"can_complete"`
	ExpectedLength *int         `json:"expected_length"`
	Formatted      string       `json:"formatted"`
	Electronic     string       `json:"electronic"`
	Country        *string      `json:"country"`
	Confidence     *Confidence  `json:"confidence"`
	Bank           *BankDetails `json:"bank"`
	Source         *Source      `json:"source"`
	Stale          bool         `json:"stale"`
	Reason         *Reason      `json:"reason"`
	Warnings       []Warning    `json:"warnings"`
}

// MarshalJSON writes no warnings as an empty list, as PHP and Rust do, rather than null.
func (a Answer) MarshalJSON() ([]byte, error) {
	type plain Answer
	if a.Warnings == nil {
		a.Warnings = []Warning{}
	}
	return json.Marshal(plain(a))
}
