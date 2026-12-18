<?php

namespace Outafrica\Bank\Rules;

use Outafrica\Bank\Answer;

class Bic extends Check
{
    protected function check(string $value): Answer
    {
        return \Outafrica\Bank\Bic::check($value);
    }

    protected function message(): string
    {
        return 'bank::validation.bic';
    }
}
