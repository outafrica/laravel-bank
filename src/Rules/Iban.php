<?php

namespace Outafrica\Bank\Rules;

use Outafrica\Bank\Answer;

class Iban extends Check
{
    protected function check(string $value): Answer
    {
        return \Outafrica\Bank\Iban::check($value);
    }

    protected function message(): string
    {
        return 'bank::validation.iban';
    }
}
