package bank

import (
	"os"
	"testing"
)

// Run by the release workflow, with SHIPPED_DATA_DATE set, once it has put the newest data
// release in bankdata. The repository's bankdata files are empty, so elsewhere it is skipped.
func TestTheShippedDataVerifiesWithThePinnedKeysAndIsUsed(t *testing.T) {
	date := os.Getenv("SHIPPED_DATA_DATE")
	if date == "" {
		t.Skip("only when a release ships data")
	}
	data, err := loadShipped(shippedArchiveEmbed, shippedSigEmbed, pinnedKeys)
	if err != nil || data == nil {
		t.Fatalf("the shipped data doesn't verify with the pinned keys: %v", err)
	}
	if data.date() != date {
		t.Fatalf("the shipped data is of %s, want %s", data.date(), date)
	}
	for name := range data.manifest.Files {
		if _, ok := data.file(name); !ok {
			t.Errorf("%s is missing or doesn't match the manifest", name)
		}
	}
	if a := CheckIBAN("DE89 3704 0044 0532 0130 00"); a.Confidence == nil || *a.Confidence != ConfidenceBank {
		t.Errorf("a Commerzbank IBAN isn't named from the shipped data: %+v", a)
	}
}
