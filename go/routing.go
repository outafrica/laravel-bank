package bank

import (
	_ "embed"
	"encoding/json"
	"fmt"
	"slices"
	"strconv"
	"strings"
	"sync"
	"unicode/utf8"
)

//go:embed schemes.json
var schemesJSON []byte

type scheme struct {
	Country   string `json:"country"`
	Layout    string `json:"layout"`
	Groups    []int  `json:"groups"`
	Separator string `json:"separator"`
	Check     string `json:"check"`
}

var loadSchemes = sync.OnceValues(func() (map[string]scheme, []string) {
	var schemes map[string]scheme
	if err := json.Unmarshal(schemesJSON, &schemes); err != nil {
		panic("schemes.json: " + err.Error())
	}
	names := make([]string, 0, len(schemes))
	for name := range schemes {
		names = append(names, name)
	}
	slices.Sort(names)
	return schemes, names
})

// RoutingSchemes lists the national bank number schemes that can be checked, such as "us_aba" and
// "gb_sort_code".
func RoutingSchemes() []string {
	_, names := loadSchemes()
	return slices.Clone(names)
}

// CheckRouting checks a national bank number, such as a US routing number or a UK sort code,
// finished or still being typed. It returns an error only if there is no such scheme. With bank
// data in use, the bank is looked up once its code is typed.
func CheckRouting(name, input string) (Answer, error) {
	a, err := checkRoutingFormat(name, input)
	if err == nil && a.Country != nil {
		withBankList(&a, name, *a.Country)
	}
	return a, err
}

func checkRoutingFormat(name, input string) (Answer, error) {
	schemes, _ := loadSchemes()
	spec, ok := schemes[name]
	if !ok {
		return Answer{}, fmt.Errorf("no bank number scheme called %s", name)
	}
	places := layoutPlaces(spec.Layout)
	length := len(places)
	electronic := electronicWith(input, true)
	country := spec.Country
	a := Answer{Scheme: name, CanComplete: true, ExpectedLength: &length,
		Formatted: groupedWith(electronic, spec.Separator, spec.Groups...), Electronic: electronic, Country: &country}
	stop := func(reason Reason) (Answer, error) {
		a.CanComplete = false
		a.Reason = &reason
		return a, nil
	}

	if electronic == "" {
		reason := ReasonEmpty
		a.Reason = &reason
		return a, nil
	}
	if !onlyLettersAndDigits(electronic) {
		return stop(ReasonBadCharacters)
	}
	if utf8.RuneCountInString(electronic) > length {
		return stop(ReasonBadLength)
	}
	for i := range len(electronic) {
		if !fits(places[i], electronic[i]) {
			return stop(ReasonBadFormat)
		}
	}
	if len(electronic) < length {
		return a, nil
	}
	a.Complete = true
	if spec.Check == "uk_modulus" {
		a.Valid = true
		confidence := ConfidenceFormat
		a.Confidence = &confidence
		withUKAccount(&a)
		return a, nil
	}
	if spec.Check != "" && !routingCheckDigits(spec.Check, electronic) {
		return stop(ReasonBadCheckDigits)
	}
	a.Valid = true
	confidence := ConfidenceFormat
	a.Confidence = &confidence
	return a, nil
}

// layoutPlaces turns "a4 0 c6" into a, a, a, a, 0, c, ...: a kind of character (n a digit, a a
// letter, c either), or the one character that must be there.
func layoutPlaces(layout string) []string {
	var places []string
	for _, part := range strings.Fields(layout) {
		if strings.ContainsRune("nac", rune(part[0])) {
			n, _ := strconv.Atoi(part[1:])
			for range n {
				places = append(places, part[:1])
			}
		} else {
			places = append(places, part)
		}
	}
	return places
}

func fits(place string, c byte) bool {
	switch place {
	case "n":
		return c >= '0' && c <= '9'
	case "a":
		return c >= 'A' && c <= 'Z'
	case "c":
		return true
	}
	return string(c) == place
}

func routingCheckDigits(rule, number string) bool {
	d := func(i int) int { return int(number[i] - '0') }
	weighted := func(from, count int, weights ...int) int {
		sum := 0
		for i := range count {
			sum += d(from+i) * weights[i%len(weights)]
		}
		return sum
	}
	switch rule {
	case "aba":
		// 3, 7 and 1 times the digits in turn add up to a multiple of 10.
		return weighted(0, 9, 3, 7, 1)%10 == 0
	case "clabe":
		// The last digit makes the units of 3, 7 and 1 times the digits add up to a multiple of 10.
		sum := 0
		for i := range 17 {
			sum += d(i) * []int{3, 7, 1}[i%3] % 10
		}
		return d(17) == (10-sum%10)%10
	case "cbu":
		// Two blocks, each ending in a check digit.
		return d(7) == (10-weighted(0, 7, 7, 1, 3, 9)%10)%10 && d(21) == (10-weighted(8, 13, 3, 9, 7, 1)%10)%10
	}
	panic("no check digit rule called " + rule)
}
