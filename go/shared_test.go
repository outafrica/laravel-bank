package bank

import (
	"bytes"
	"encoding/json"
	"os"
	"reflect"
	"testing"
)

// The cases in e2e/ that PHP and Rust must pass too.

func readCases(t *testing.T, name string, into any) {
	t.Helper()
	data, err := os.ReadFile("../e2e/" + name)
	if err != nil {
		t.Skip("only the repository has e2e/" + name)
	}
	if err := json.Unmarshal(data, into); err != nil {
		t.Fatal(err)
	}
}

type codes struct {
	Fields     []string `json:"fields"`
	Bank       []string `json:"bank"`
	Source     []string `json:"source"`
	Confidence []string `json:"confidence"`
	Reasons    []string `json:"reasons"`
	Warnings   []string `json:"warnings"`
}

func asStrings[T ~string](values []T) []string {
	out := make([]string, len(values))
	for i, v := range values {
		out[i] = string(v)
	}
	return out
}

func TestItKnowsExactlyTheSharedCodes(t *testing.T) {
	var want codes
	readCases(t, "codes.json", &want)
	for name, got := range map[string][2][]string{
		"confidence": {asStrings(Confidences), want.Confidence},
		"reasons":    {asStrings(Reasons), want.Reasons},
		"warnings":   {asStrings(Warnings), want.Warnings},
	} {
		if !reflect.DeepEqual(got[0], got[1]) {
			t.Errorf("%s: %v, want %v", name, got[0], got[1])
		}
	}
}

// keys gives an object's keys in the order the JSON has them.
func keys(t *testing.T, data []byte) []string {
	t.Helper()
	decoder := json.NewDecoder(bytes.NewReader(data))
	if _, err := decoder.Token(); err != nil {
		t.Fatal(err)
	}
	var out []string
	for decoder.More() {
		key, err := decoder.Token()
		if err != nil {
			t.Fatal(err)
		}
		out = append(out, key.(string))
		var skip json.RawMessage
		if err := decoder.Decode(&skip); err != nil {
			t.Fatal(err)
		}
	}
	return out
}

func TestAnAnswerHasExactlyTheSharedFields(t *testing.T) {
	var want codes
	readCases(t, "codes.json", &want)
	length := 22
	country := "GB"
	confidence := ConfidenceBank
	city := "London"
	name := "A bank"
	bic := "WESTGB2L"
	answer := Answer{
		Scheme: "iban", Valid: true, Complete: true, CanComplete: true, ExpectedLength: &length,
		Formatted: "GB82 WEST 1234 5698 7654 32", Electronic: "GB82WEST12345698765432", Country: &country,
		Confidence: &confidence, Bank: &BankDetails{Name: &name, BIC: &bic, City: &city},
		Source: &Source{Name: "A list", Date: "2026-12-01"}, Warnings: []Warning{WarningTestBIC},
	}
	data, err := json.Marshal(answer)
	if err != nil {
		t.Fatal(err)
	}
	if got := keys(t, data); !reflect.DeepEqual(got, want.Fields) {
		t.Errorf("fields %v, want %v", got, want.Fields)
	}
	var decoded struct {
		Bank       json.RawMessage `json:"bank"`
		Source     json.RawMessage `json:"source"`
		Confidence string          `json:"confidence"`
		Reason     *string         `json:"reason"`
		Warnings   []string        `json:"warnings"`
	}
	if err := json.Unmarshal(data, &decoded); err != nil {
		t.Fatal(err)
	}
	if got := keys(t, decoded.Bank); !reflect.DeepEqual(got, want.Bank) {
		t.Errorf("bank %v, want %v", got, want.Bank)
	}
	if got := keys(t, decoded.Source); !reflect.DeepEqual(got, want.Source) {
		t.Errorf("source %v, want %v", got, want.Source)
	}
	if decoded.Confidence != "bank" || decoded.Reason != nil || !reflect.DeepEqual(decoded.Warnings, []string{"test_bic"}) {
		t.Errorf("got %s", data)
	}
	// No warnings is an empty list, as in PHP and Rust, not null.
	data, _ = json.Marshal(Answer{Scheme: "iban"})
	var empty struct{ Warnings []string }
	_ = json.Unmarshal(data, &empty)
	if empty.Warnings == nil {
		t.Errorf("warnings is null in %s", data)
	}
}

type sharedCase struct {
	Input  string                     `json:"input"`
	Expect map[string]json.RawMessage `json:"expect"`
	Note   string                     `json:"note"`
}

// checkCases compares each answer with the fields its case names.
func checkCases(t *testing.T, scheme string, check func(string) Answer) {
	t.Helper()
	var cases []sharedCase
	readCases(t, "cases/"+scheme+".json", &cases)
	if len(cases) == 0 {
		t.Fatal("no cases")
	}
	for _, c := range cases {
		data, err := json.Marshal(check(c.Input))
		if err != nil {
			t.Fatal(err)
		}
		var got map[string]json.RawMessage
		if err := json.Unmarshal(data, &got); err != nil {
			t.Fatal(err)
		}
		for field, want := range c.Expect {
			if !jsonEqual(t, got[field], want) {
				t.Errorf("%q (%s): %s is %s, want %s", c.Input, c.Note, field, got[field], want)
			}
		}
	}
}

func jsonEqual(t *testing.T, a, b json.RawMessage) bool {
	t.Helper()
	var x, y any
	if err := json.Unmarshal(a, &x); err != nil {
		return false
	}
	if err := json.Unmarshal(b, &y); err != nil {
		t.Fatal(err)
	}
	return reflect.DeepEqual(x, y)
}

func TestIBANsAreAnsweredAsTheSharedCasesSay(t *testing.T) {
	checkCases(t, "iban", CheckIBAN)
}

func TestBICsAreAnsweredAsTheSharedCasesSay(t *testing.T) {
	checkCases(t, "bic", CheckBIC)
}

func TestNationalNumbersAreAnsweredAsTheSharedCasesSay(t *testing.T) {
	var schemes map[string]json.RawMessage
	readCases(t, "../data/schemes.json", &schemes)
	if len(schemes) != len(RoutingSchemes()) {
		t.Fatalf("%d schemes, want %d", len(RoutingSchemes()), len(schemes))
	}
	for _, name := range RoutingSchemes() {
		t.Run(name, func(t *testing.T) {
			checkCases(t, name, func(input string) Answer {
				a, err := CheckRouting(name, input)
				if err != nil {
					t.Fatal(err)
				}
				return a
			})
		})
	}
}

func TestAnUnknownSchemeIsAnError(t *testing.T) {
	if _, err := CheckRouting("xx_nothing", "1"); err == nil {
		t.Fatal("want an error")
	}
}

func TestTheFieldsToCollectFromEachCountryAreAsTheSharedCasesSay(t *testing.T) {
	var cases []struct {
		Country string          `json:"country"`
		Expect  json.RawMessage `json:"expect"`
	}
	readCases(t, "cases/collections.json", &cases)
	if len(cases) == 0 {
		t.Fatal("no cases")
	}
	for _, c := range cases {
		got, err := json.Marshal(CollectionRequirements(c.Country))
		if err != nil {
			t.Fatal(err)
		}
		var want, have any
		_ = json.Unmarshal(c.Expect, &want)
		_ = json.Unmarshal(got, &have)
		if !reflect.DeepEqual(have, want) {
			t.Errorf("%q: %s, want %s", c.Country, got, c.Expect)
		}
	}
}

func TestTheFieldsForEachCountryAreAsTheSharedCasesSay(t *testing.T) {
	var cases []struct {
		Country string          `json:"country"`
		Expect  json.RawMessage `json:"expect"`
	}
	readCases(t, "cases/requirements.json", &cases)
	if len(cases) == 0 {
		t.Fatal("no cases")
	}
	for _, c := range cases {
		got, err := json.Marshal(InternationalRequirements(c.Country))
		if err != nil {
			t.Fatal(err)
		}
		var want, have any
		_ = json.Unmarshal(c.Expect, &want)
		_ = json.Unmarshal(got, &have)
		if !reflect.DeepEqual(have, want) {
			t.Errorf("%q: %s, want %s", c.Country, got, c.Expect)
		}
	}
}
