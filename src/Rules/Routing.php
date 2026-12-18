<?php

namespace Outafrica\Bank\Rules;

use InvalidArgumentException;
use Outafrica\Bank\Answer;

class Routing extends Check
{
    /**
     * @param  string  $scheme  one of Routing::schemes(), such as 'us_aba'
     *
     * @throws InvalidArgumentException if there is no such scheme
     */
    public function __construct(private readonly string $scheme)
    {
        if (! in_array($scheme, \Outafrica\Bank\Routing::schemes(), true)) {
            throw new InvalidArgumentException("No bank number scheme called {$scheme}");
        }
    }

    protected function check(string $value): Answer
    {
        return \Outafrica\Bank\Routing::check($this->scheme, $value);
    }

    protected function message(): string
    {
        return self::messageFor($this->scheme);
    }

    /**
     * The scheme's own message, or a general one for a scheme the translations don't have yet.
     *
     * @internal
     */
    public static function messageFor(string $scheme): string
    {
        $key = 'bank::validation.routing.'.$scheme;

        return trans()->has($key) ? $key : 'bank::validation.bank_number';
    }
}
