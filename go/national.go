package bank

// Each country's own check digits inside the national part of an IBAN (the BBAN). The rules are
// named in iban.json; docs/data-sources.md says where each comes from.

const frenchLetters = "12345678912345678923456789"

var italianOdd = [26]int{1, 0, 5, 7, 9, 13, 15, 17, 19, 21, 2, 4, 18, 20, 11, 3, 6, 8, 12, 14, 16, 10, 22, 25, 24, 23}

func nationalCheckDigits(rule, bban string) bool {
	switch rule {
	case "belgium":
		r := mod(bban[:10], 97)
		if r == 0 {
			r = 97
		}
		return number(bban[10:12]) == r
	case "mod97":
		return number(bban[len(bban)-2:]) == 98-mod(base36(bban[:len(bban)-2])+"00", 97)
	case "mod97_97":
		return number(bban[len(bban)-2:]) == 97-mod(base36(bban[:len(bban)-2])+"00", 97)
	case "france":
		sum := 89*number(bban[0:5]) + 15*number(bban[5:10]) + 3*mod(french(bban[10:21]), 97)
		return number(bban[21:23]) == 97-sum%97
	case "spain":
		return number(bban[8:9]) == spain("00"+bban[0:8]) && number(bban[9:10]) == spain(bban[10:20])
	case "italy":
		sum := 0
		for i, c := range []byte(bban[1:23]) {
			n := int(c - 'A')
			if c <= '9' {
				n = int(c - '0')
			}
			if i%2 == 0 {
				n = italianOdd[n]
			}
			sum += n
		}
		return bban[0] == byte('A'+sum%26)
	case "norway":
		// A check digit of 10 can't be written, so no right account number needs one.
		digit := 11 - weighted(bban[:10], []int{5, 4, 3, 2, 7, 6, 5, 4, 3, 2}, 11)
		return digit != 10 && number(bban[10:11]) == digit%11
	case "poland":
		return number(bban[7:8]) == (10-weighted(bban[:7], []int{3, 9, 7, 1, 3, 9, 7}, 10))%10
	case "czech":
		return weighted(bban[4:10], []int{10, 5, 8, 4, 2, 1}, 11) == 0 &&
			weighted(bban[10:20], []int{6, 3, 7, 9, 10, 5, 8, 4, 2, 1}, 11) == 0
	case "estonia":
		digits := []byte(bban[2:15])
		for i, j := 0, len(digits)-1; i < j; i, j = i+1, j-1 {
			digits[i], digits[j] = digits[j], digits[i]
		}
		return number(bban[15:16]) == (10-weighted(string(digits), []int{7, 3, 1, 7, 3, 1, 7, 3, 1, 7, 3, 1, 7}, 10))%10
	case "finland":
		return number(bban[13:14]) == luhn(bban[:13])
	case "iceland":
		return number(bban[20:21]) == (11-weighted(bban[12:20], []int{3, 2, 7, 6, 5, 4, 3, 2}, 11))%11
	}
	panic("no national check digit rule called " + rule)
}

// number reads a few digits as a number.
func number(digits string) int {
	n := 0
	for _, c := range digits {
		n = n*10 + int(c-'0')
	}
	return n
}

// mod is a long number, written as digits, modulo by, one digit at a time.
func mod(digits string, by int) int {
	r := 0
	for _, c := range digits {
		r = (r*10 + int(c-'0')) % by
	}
	return r
}

// base36 writes digits as themselves and letters as numbers from A = 10.
func base36(text string) string {
	out := make([]byte, 0, len(text)*2)
	for _, c := range []byte(text) {
		if c <= '9' {
			out = append(out, c)
		} else {
			n := int(c-'A') + 10
			out = append(out, byte('0'+n/10), byte('0'+n%10))
		}
	}
	return string(out)
}

// french writes letters as digits, as French account numbers count them: A to I as 1 to 9, J to R
// as 1 to 9, S to Z as 2 to 9.
func french(text string) string {
	out := []byte(text)
	for i, c := range out {
		if c > '9' {
			out[i] = frenchLetters[c-'A']
		}
	}
	return string(out)
}

func weighted(digits string, weights []int, by int) int {
	sum := 0
	for i, c := range digits {
		sum += int(c-'0') * weights[i]
	}
	return sum % by
}

func spain(digits string) int {
	switch n := 11 - weighted(digits, []int{1, 2, 4, 8, 5, 10, 9, 7, 3, 6}, 11); n {
	case 11:
		return 0
	case 10:
		return 1
	default:
		return n
	}
}

func luhn(digits string) int {
	sum := 0
	for i := 0; i < len(digits); i++ {
		d := int(digits[len(digits)-1-i]-'0') * (2 - i%2)
		sum += d/10 + d%10
	}
	return (10 - sum%10) % 10
}
