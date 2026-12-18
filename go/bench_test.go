package bank

import "testing"

// How long a check takes, so a form can run one on every keystroke:
//
//	go test -run '^$' -bench . ./...

const benchIBAN = "GB82WEST12345698765432"

func BenchmarkIBAN(b *testing.B) {
	for b.Loop() {
		CheckIBAN(benchIBAN)
	}
}

func BenchmarkIBANTypedAKeyAtATime(b *testing.B) {
	for b.Loop() {
		for n := 1; n <= len(benchIBAN); n++ {
			CheckIBAN(benchIBAN[:n])
		}
	}
}

func BenchmarkBIC(b *testing.B) {
	for b.Loop() {
		CheckBIC("DEUTDEFF500")
	}
}

func BenchmarkUSRoutingNumber(b *testing.B) {
	for b.Loop() {
		if _, err := CheckRouting("us_aba", "011000015"); err != nil {
			b.Fatal(err)
		}
	}
}
