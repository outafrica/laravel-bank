<?php

namespace Outafrica\Bank;

/**
 * Checks IBANs (ISO 13616), finished or still being typed.
 */
final class Iban
{
    /** @var array<string, array{length: int, bban: string, national?: string}>|null */
    private static ?array $layouts = null;

    /** @var array<string, true>|null */
    private static ?array $countries = null;

    public static function check(string $input): Answer
    {
        // Unicode's White_Space characters are spaces, such as the no-break space that copying from
        // a page brings. Only a to z become capitals: any other letter is never part of an IBAN.
        $stripped = preg_replace('/[\p{Z}\t\n\x0B\f\r\x{85}]+/u', '', $input);
        $electronic = $stripped === null ? '' : strtoupper($stripped);
        $formatted = implode(' ', array_map(implode(...), array_chunk(mb_str_split($electronic, 1, 'UTF-8'), 4)));
        if ($stripped === null) {
            // Not UTF-8 text at all.
            return new Answer('iban', false, false, false, null, '', '', reason: Reason::BadCharacters);
        }
        $answer = fn (bool $valid = false, bool $complete = false, bool $canComplete = true, ?int $length = null, ?string $country = null, ?Reason $reason = null) => new Answer(
            scheme: 'iban',
            valid: $valid,
            complete: $complete,
            canComplete: $canComplete,
            expectedLength: $length,
            formatted: $formatted,
            electronic: $electronic,
            country: $country,
            confidence: $valid ? Confidence::Format : null,
            reason: $reason,
        );

        if ($electronic === '') {
            return $answer(reason: Reason::Empty);
        }
        if (preg_match('/[^A-Z0-9]/', $electronic)) {
            return $answer(canComplete: false, reason: Reason::BadCharacters);
        }
        if (preg_match('/^.?\d/', substr($electronic, 0, 2))) {
            return $answer(canComplete: false, reason: Reason::BadFormat);
        }
        if (strlen($electronic) < 2) {
            return $answer();
        }

        $country = substr($electronic, 0, 2);
        if (! isset(self::countries()[$country])) {
            return $answer(canComplete: false, reason: Reason::UnknownCountry);
        }
        $layout = self::layouts()[$country] ?? null;
        if ($layout === null) {
            return $answer(canComplete: false, country: $country, reason: Reason::UnsupportedCountry);
        }

        $length = $layout['length'];
        if (strlen($electronic) > $length) {
            return $answer(canComplete: false, length: $length, country: $country, reason: Reason::BadLength);
        }
        $pattern = 'nn'.self::kinds($layout['bban']);
        foreach (str_split(substr($electronic, 2)) as $i => $char) {
            if (! self::fits($pattern[$i], $char)) {
                return $answer(canComplete: false, length: $length, country: $country, reason: Reason::BadFormat);
            }
        }
        if (strlen($electronic) < $length) {
            return $answer(length: $length, country: $country);
        }

        // Check digits run from 02 to 98, so 00, 01 and 99 are wrong even where the remainder is 1.
        $digits = (int) substr($electronic, 2, 2);
        if ($digits < 2 || $digits > 98 || self::remainder($electronic) !== 1) {
            return $answer(complete: true, canComplete: false, length: $length, country: $country, reason: Reason::BadCheckDigits);
        }

        if (isset($layout['national']) && ! NationalCheckDigits::check($layout['national'], substr($electronic, 4))) {
            return $answer(complete: true, canComplete: false, length: $length, country: $country, reason: Reason::BadNationalCheckDigits);
        }

        return $answer(valid: true, complete: true, length: $length, country: $country);
    }

    /**
     * The IBAN with its first four characters moved to the end, letters as numbers (A is 10),
     * modulo 97, worked out a few digits at a time so it never needs big numbers.
     */
    private static function remainder(string $iban): int
    {
        $number = '';
        foreach (str_split(substr($iban, 4).substr($iban, 0, 4)) as $char) {
            $number .= ctype_digit($char) ? $char : (string) (ord($char) - 55);
        }
        $remainder = 0;
        foreach (str_split($number, 7) as $chunk) {
            $remainder = (int) ($remainder.$chunk) % 97;
        }

        return $remainder;
    }

    /**
     * 'a4 n6' becomes 'aaaannnnnn'.
     */
    private static function kinds(string $bban): string
    {
        $kinds = '';
        foreach (explode(' ', $bban) as $part) {
            $kinds .= str_repeat($part[0], (int) substr($part, 1));
        }

        return $kinds;
    }

    private static function fits(string $kind, string $char): bool
    {
        return match ($kind) {
            'n' => ctype_digit($char),
            'a' => ctype_alpha($char),
            default => true,
        };
    }

    /**
     * @return array<string, array{length: int, bban: string, national?: string}>
     */
    private static function layouts(): array
    {
        /** @var array<string, array{length: int, bban: string, national?: string}> $layouts */
        $layouts = self::$layouts ??= json_decode((string) file_get_contents(__DIR__.'/../data/iban.json'), true);

        return $layouts;
    }

    /**
     * @return array<string, true>
     */
    private static function countries(): array
    {
        if (self::$countries === null) {
            /** @var list<string> $codes */
            $codes = json_decode((string) file_get_contents(__DIR__.'/../data/countries.json'), true);
            self::$countries = array_fill_keys($codes, true);
        }

        return self::$countries;
    }
}
