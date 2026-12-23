package bank

import (
	_ "embed"
	"encoding/json"
	"slices"
	"strings"
	"sync"
)

//go:embed requirements.json
var requirementsJSON []byte

// Requirement is one field a payment form needs, such as the IBAN, and the check it goes through.
type Requirement struct {
	// Field is "iban", "bic", "bank_code", "account_number", "account_holder" or "account_type".
	Field string `json:"field"`
	// Scheme is "iban", "bic" or one of RoutingSchemes(); nil when this package can't check it.
	Scheme   *string `json:"scheme"`
	Required bool    `json:"required"`
	// Values are the only values the field may take, such as "checking" and "savings"; nil when it is free text.
	Values []string `json:"values,omitempty"`
}

type requirementsData struct {
	IBANTerritories map[string]string `json:"iban_territories"`
	SEPA            []string          `json:"sepa"`
	National        map[string][]struct {
		Field    string `json:"field"`
		Scheme   string `json:"scheme"`
		Required bool   `json:"required"`
	} `json:"national"`
	Collection map[string][]struct {
		Field    string   `json:"field"`
		Scheme   *string  `json:"scheme"`
		Required bool     `json:"required"`
		Values   []string `json:"values"`
	} `json:"collection"`
}

var loadRequirements = sync.OnceValue(func() requirementsData {
	var data requirementsData
	if err := json.Unmarshal(requirementsJSON, &data); err != nil {
		panic("requirements.json: " + err.Error())
	}
	return data
})

func requirement(field string, scheme string, required bool) Requirement {
	if scheme == "" {
		return Requirement{Field: field, Required: required}
	}
	return Requirement{Field: field, Scheme: &scheme, Required: required}
}

// countryCode upper-cases ASCII letters only: country codes come from a list the app shows, so only a
// missing shift is forgiven.
func countryCode(country string) string {
	return strings.Map(func(r rune) rune {
		if r >= 'a' && r <= 'z' {
			return r - 'a' + 'A'
		}
		return r
	}, country)
}

// CollectionRequirements gives the fields needed to collect money from a payer's account in the
// country, such as by direct debit: the name on the account, then the IBAN where the country's
// debits use IBANs, otherwise its national bank code, the account number and, where the debit needs
// it, the account type. Mandate and compliance details are left to the rail the app uses. It returns
// nil if there is no such country, or this package has no data for it.
func CollectionRequirements(country string) []Requirement {
	code := countryCode(country)
	layouts, countries := loadIBAN()
	if len(code) != 2 || !countries[code] {
		return nil
	}
	data := loadRequirements()

	// Every debit names the account's holder, whatever the rail.
	fields := []Requirement{requirement("account_holder", "", true)}
	if national, ok := data.Collection[code]; ok {
		// Countries whose debits ask for national details, such as the UK's sort code, even where IBANs exist.
		for _, field := range national {
			fields = append(fields, Requirement{Field: field.Field, Scheme: field.Scheme, Required: field.Required, Values: field.Values})
		}
		return fields
	}
	if _, ok := layouts[code]; ok || data.IBANTerritories[code] != "" {
		return append(fields, requirement("iban", "iban", true))
	}
	return nil
}

// InternationalRequirements gives the fields needed to send money to the country from abroad: an
// IBAN (and a BIC outside SEPA) where the country has IBANs, otherwise a BIC, an account number and
// any national bank code. It returns nil if there is no such country.
func InternationalRequirements(country string) []Requirement {
	code := countryCode(country)
	layouts, countries := loadIBAN()
	if len(code) != 2 || !countries[code] {
		return nil
	}
	data := loadRequirements()

	// A territory that uses another country's IBANs, such as Jersey's GB IBANs, needs an IBAN too.
	if _, ok := layouts[code]; ok || data.IBANTerritories[code] != "" {
		return []Requirement{
			requirement("iban", "iban", true),
			// Within SEPA the IBAN alone is enough to send money; elsewhere banks also want the BIC.
			requirement("bic", "bic", !slices.Contains(data.SEPA, code)),
		}
	}

	fields := []Requirement{requirement("bic", "bic", true)}
	account := requirement("account_number", "", true)
	for _, national := range data.National[code] {
		if national.Field == "account_number" {
			// Where the national number is the account number, such as Mexico's CLABE, it takes its place.
			account = requirement("account_number", national.Scheme, true)
		} else {
			fields = append(fields, requirement(national.Field, national.Scheme, national.Required))
		}
	}
	return append(fields, account)
}
