<?php

namespace Outafrica\Bank;

/**
 * How every check reads what was typed, the same in PHP, Rust and Go.
 *
 * @internal
 */
final class Input
{
    /**
     * The input without spaces, with a to z as capitals, or null if it isn't UTF-8 text. Spaces are
     * Unicode's White_Space characters, such as the no-break space that copying from a page brings.
     * Any letter outside a to z stays as it is: it is never part of bank details. National numbers
     * may also be written with hyphens, such as a UK sort code 20-00-00.
     */
    public static function electronic(string $input, bool $hyphens = false): ?string
    {
        $stripped = preg_replace($hyphens ? '/[\p{Z}\t\n\x0B\f\r\x{85}-]+/u' : '/[\p{Z}\t\n\x0B\f\r\x{85}]+/u', '', $input);

        return $stripped === null ? null : strtoupper($stripped);
    }

    /**
     * The input cut into parts of the given lengths, counted in characters, joined by the
     * separator. The last length repeats for whatever is left.
     *
     * @param  non-empty-list<positive-int>  $lengths
     */
    public static function grouped(string $electronic, array $lengths, string $separator = ' '): string
    {
        $chars = mb_str_split($electronic, 1, 'UTF-8');
        $parts = [];
        $i = 0;
        while ($chars !== []) {
            $parts[] = implode(array_splice($chars, 0, $lengths[min($i++, count($lengths) - 1)]));
        }

        return implode($separator, $parts);
    }

    public static function onlyLettersAndDigits(string $electronic): bool
    {
        return preg_match('/^[A-Z0-9]*\z/', $electronic) === 1;
    }
}
