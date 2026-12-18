package bank

import (
	"strings"
	"unicode"
)

// How every check reads what was typed, the same in PHP, Rust and Go.

// electronic is the input without spaces, with a to z as capitals. Spaces are Unicode's White_Space
// characters, such as the no-break space that copying from a page brings. Any letter outside a to
// z stays as it is: it is never part of bank details.
func electronic(input string) string {
	return electronicWith(input, false)
}

// electronicWith also leaves out hyphens if asked: national numbers are often written with them,
// such as a UK sort code 20-00-00.
func electronicWith(input string, hyphens bool) string {
	return strings.Map(func(c rune) rune {
		switch {
		case unicode.In(c, unicode.White_Space), hyphens && c == '-':
			return -1
		case c >= 'a' && c <= 'z':
			return c - 'a' + 'A'
		}
		return c
	}, input)
}

// grouped cuts the input into parts of the given lengths, counted in characters, joined by spaces.
// The last length repeats for whatever is left.
func grouped(text string, lengths ...int) string {
	return groupedWith(text, " ", lengths...)
}

// groupedWith is grouped with another separator.
func groupedWith(text, separator string, lengths ...int) string {
	runes := []rune(text)
	var parts []string
	for i := 0; len(runes) > 0; i++ {
		n := min(lengths[min(i, len(lengths)-1)], len(runes))
		parts = append(parts, string(runes[:n]))
		runes = runes[n:]
	}
	return strings.Join(parts, separator)
}

func onlyLettersAndDigits(text string) bool {
	for _, c := range text {
		if !(c >= 'A' && c <= 'Z' || c >= '0' && c <= '9') {
			return false
		}
	}
	return true
}
