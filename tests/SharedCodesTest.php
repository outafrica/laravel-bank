<?php

namespace Outafrica\Bank\Tests;

use Outafrica\Bank\Answer;
use Outafrica\Bank\BankDetails;
use Outafrica\Bank\Confidence;
use Outafrica\Bank\Reason;
use Outafrica\Bank\Source;
use Outafrica\Bank\Warning;
use PHPUnit\Framework\Attributes\Test;

/**
 * e2e/codes.json, which Rust and Go must match too.
 */
class SharedCodesTest extends TestCase
{
    /** @var array{fields: list<string>, bank: list<string>, source: list<string>, confidence: list<string>, reasons: list<string>, warnings: list<string>} */
    private array $codes;

    protected function setUp(): void
    {
        parent::setUp();
        $this->codes = json_decode((string) file_get_contents(__DIR__.'/../e2e/codes.json'), true);
    }

    #[Test]
    public function it_knows_exactly_the_shared_codes(): void
    {
        $this->assertSame($this->codes['confidence'], array_column(Confidence::cases(), 'value'));
        $this->assertSame($this->codes['reasons'], array_column(Reason::cases(), 'value'));
        $this->assertSame($this->codes['warnings'], array_column(Warning::cases(), 'value'));
    }

    #[Test]
    public function an_answer_has_exactly_the_shared_fields(): void
    {
        $answer = new Answer(
            scheme: 'iban',
            valid: true,
            complete: true,
            canComplete: true,
            expectedLength: 22,
            formatted: 'GB82 WEST 1234 5698 7654 32',
            electronic: 'GB82WEST12345698765432',
            country: 'GB',
            confidence: Confidence::Bank,
            bank: new BankDetails('A bank', 'WESTGB2L', null, null, 'London'),
            source: new Source('A list', '2026-12-01'),
            warnings: [Warning::TestBic],
        );

        $array = $answer->toArray();

        $this->assertSame($this->codes['fields'], array_keys($array));
        $this->assertSame($this->codes['bank'], array_keys($array['bank']));
        $this->assertSame($this->codes['source'], array_keys($array['source']));
        $this->assertSame('bank', $array['confidence']);
        $this->assertSame(['test_bic'], $array['warnings']);
        $this->assertNull($array['reason']);
        $this->assertFalse($array['stale']);
        $this->assertSame($array, json_decode((string) json_encode($answer), true));
    }
}
