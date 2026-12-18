<?php

namespace Outafrica\Bank\Rules;

use Closure;
use Illuminate\Contracts\Validation\ValidationRule;
use Outafrica\Bank\Answer;

/**
 * Fails only when the check says the value isn't valid. Unfinished input isn't valid.
 */
abstract class Check implements ValidationRule
{
    abstract protected function check(string $value): Answer;

    abstract protected function message(): string;

    public function validate(string $attribute, mixed $value, Closure $fail): void
    {
        if (! is_string($value) || ! $this->check($value)->valid) {
            $fail($this->message())->translate();
        }
    }
}
