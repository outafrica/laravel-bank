<?php

namespace Outafrica\Bank\Tests;

use Outafrica\Bank\Iban;
use Outafrica\Bank\Reason;
use PHPUnit\Framework\Attributes\Test;

/**
 * What only PHP can be given. The shared cases cover the rest.
 */
class IbanTest extends TestCase
{
    #[Test]
    public function bytes_that_are_not_utf8_are_bad_characters(): void
    {
        $answer = Iban::check("GB82\xFFWEST");

        $this->assertFalse($answer->valid);
        $this->assertFalse($answer->canComplete);
        $this->assertSame(Reason::BadCharacters, $answer->reason);
        $this->assertSame('', $answer->electronic);
    }
}
