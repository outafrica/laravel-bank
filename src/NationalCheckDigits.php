<?php

namespace Outafrica\Bank;

/**
 * Each country's own check digits inside the national part of an IBAN (the BBAN). The rules are
 * named in data/iban.json; docs/data-sources.md says where each comes from.
 */
final class NationalCheckDigits
{
    private const FRENCH_LETTERS = '12345678912345678923456789';

    private const ITALIAN_ODD = [1, 0, 5, 7, 9, 13, 15, 17, 19, 21, 2, 4, 18, 20, 11, 3, 6, 8, 12, 14, 16, 10, 22, 25, 24, 23];

    public static function check(string $rule, string $bban): bool
    {
        return match ($rule) {
            'belgium' => (int) substr($bban, 10, 2) === (self::mod((string) substr($bban, 0, 10), 97) ?: 97),
            'mod97' => (int) substr($bban, -2) === 98 - self::mod(self::base36(substr($bban, 0, -2)).'00', 97),
            'mod97_97' => (int) substr($bban, -2) === 97 - self::mod(self::base36(substr($bban, 0, -2)).'00', 97),
            'france' => (int) substr($bban, 21, 2) === 97 - self::mod((string) (
                89 * (int) substr($bban, 0, 5) + 15 * (int) substr($bban, 5, 5) + 3 * self::mod(self::french(substr($bban, 10, 11)), 97)
            ), 97),
            'spain' => substr($bban, 8, 2) === self::spain('00'.substr($bban, 0, 8)).self::spain(substr($bban, 10, 10)),
            'italy' => $bban[0] === self::italy(substr($bban, 1, 22)),
            'norway' => self::norway($bban),
            'poland' => (int) $bban[7] === (10 - self::weighted(substr($bban, 0, 7), [3, 9, 7, 1, 3, 9, 7], 10)) % 10,
            'czech' => self::weighted(substr($bban, 4, 6), [10, 5, 8, 4, 2, 1], 11) === 0
                && self::weighted(substr($bban, 10, 10), [6, 3, 7, 9, 10, 5, 8, 4, 2, 1], 11) === 0,
            'estonia' => (int) $bban[15] === (10 - self::weighted(strrev(substr($bban, 2, 13)), [7, 3, 1, 7, 3, 1, 7, 3, 1, 7, 3, 1, 7], 10)) % 10,
            'finland' => (int) $bban[13] === self::luhn(substr($bban, 0, 13)),
            'iceland' => (int) $bban[20] === (11 - self::weighted(substr($bban, 12, 8), [3, 2, 7, 6, 5, 4, 3, 2], 11)) % 11,
            default => throw new \LogicException("No national check digit rule called {$rule}"),
        };
    }

    /**
     * A long number, written as digits, modulo $by, a few digits at a time.
     */
    private static function mod(string $digits, int $by): int
    {
        $remainder = 0;
        foreach (str_split($digits, 7) as $chunk) {
            $remainder = (int) ($remainder.$chunk) % $by;
        }

        return $remainder;
    }

    /**
     * Digits as themselves, letters as numbers from A = 10.
     */
    private static function base36(string $text): string
    {
        $out = '';
        foreach (str_split($text) as $char) {
            $out .= ctype_digit($char) ? $char : (string) (ord($char) - 55);
        }

        return $out;
    }

    /**
     * Letters as digits, as French account numbers count them: A to I as 1 to 9, J to R as 1 to 9,
     * S to Z as 2 to 9.
     */
    private static function french(string $text): string
    {
        $out = '';
        foreach (str_split($text) as $char) {
            $out .= ctype_digit($char) ? $char : self::FRENCH_LETTERS[ord($char) - 65];
        }

        return $out;
    }

    /**
     * @param  list<int>  $weights
     */
    private static function weighted(string $digits, array $weights, int $by): int
    {
        $sum = 0;
        foreach (str_split($digits) as $i => $digit) {
            $sum += (int) $digit * $weights[$i];
        }

        return $sum % $by;
    }

    private static function spain(string $digits): int
    {
        $n = 11 - self::weighted($digits, [1, 2, 4, 8, 5, 10, 9, 7, 3, 6], 11);

        return match ($n) {
            11 => 0,
            10 => 1,
            default => $n,
        };
    }

    /**
     * The CIN letter: digits count as themselves and letters from A as 0, at odd places through
     * the table.
     */
    private static function italy(string $text): string
    {
        $sum = 0;
        foreach (str_split($text) as $i => $char) {
            $n = ctype_digit($char) ? (int) $char : ord($char) - 65;
            $sum += $i % 2 === 0 ? self::ITALIAN_ODD[$n] : $n;
        }

        return chr(65 + $sum % 26);
    }

    /**
     * A check digit of 10 can't be written, so no right account number needs one.
     */
    private static function norway(string $bban): bool
    {
        $digit = 11 - self::weighted(substr($bban, 0, 10), [5, 4, 3, 2, 7, 6, 5, 4, 3, 2], 11);

        return $digit !== 10 && (int) $bban[10] === $digit % 11;
    }

    private static function luhn(string $digits): int
    {
        $sum = 0;
        foreach (str_split(strrev($digits)) as $i => $char) {
            $d = (int) $char * ($i % 2 === 0 ? 2 : 1);
            $sum += intdiv($d, 10) + $d % 10;
        }

        return (10 - $sum % 10) % 10;
    }
}
