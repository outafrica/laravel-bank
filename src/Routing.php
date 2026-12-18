<?php

namespace Outafrica\Bank;

use InvalidArgumentException;

/**
 * Checks national bank numbers, such as US routing numbers and UK sort codes, finished or still
 * being typed. data/schemes.json describes each scheme.
 */
final class Routing
{
    /** @var array<string, array{country: string, layout: string, groups: non-empty-list<positive-int>, separator: string, check?: string}>|null */
    private static ?array $schemes = null;

    /**
     * The schemes that can be checked, such as 'us_aba' and 'gb_sort_code'.
     *
     * @return list<string>
     */
    public static function schemes(): array
    {
        return array_keys(self::all());
    }

    /**
     * @throws InvalidArgumentException if there is no such scheme
     */
    public static function check(string $scheme, string $input): Answer
    {
        return Data::fill(self::answer($scheme, $input));
    }

    private static function answer(string $scheme, string $input): Answer
    {
        $spec = self::all()[$scheme] ?? throw new InvalidArgumentException("No bank number scheme called {$scheme}");
        $places = self::places($spec['layout']);
        $length = count($places);

        $electronic = Input::electronic($input, hyphens: true);
        if ($electronic === null) {
            return new Answer($scheme, false, false, false, $length, '', '', $spec['country'], reason: Reason::BadCharacters);
        }
        $answer = fn (bool $valid = false, bool $complete = false, bool $canComplete = true, ?Reason $reason = null) => new Answer(
            scheme: $scheme,
            valid: $valid,
            complete: $complete,
            canComplete: $canComplete,
            expectedLength: $length,
            formatted: Input::grouped($electronic, $spec['groups'], $spec['separator']),
            electronic: $electronic,
            country: $spec['country'],
            confidence: $valid ? Confidence::Format : null,
            reason: $reason,
        );

        if ($electronic === '') {
            return $answer(reason: Reason::Empty);
        }
        if (! Input::onlyLettersAndDigits($electronic)) {
            return $answer(canComplete: false, reason: Reason::BadCharacters);
        }
        if (strlen($electronic) > $length) {
            return $answer(canComplete: false, reason: Reason::BadLength);
        }
        foreach (str_split($electronic) as $i => $char) {
            if (! self::fits($places[$i], $char)) {
                return $answer(canComplete: false, reason: Reason::BadFormat);
            }
        }
        if (strlen($electronic) < $length) {
            return $answer();
        }
        if (($spec['check'] ?? null) === 'uk_modulus') {
            return self::ukAccount($answer(valid: true, complete: true), $electronic);
        }
        if (isset($spec['check']) && ! self::checkDigits($spec['check'], $electronic)) {
            return $answer(complete: true, canComplete: false, reason: Reason::BadCheckDigits);
        }

        return $answer(valid: true, complete: true);
    }

    /**
     * A complete UK sort code and account number, checked with Vocalink's rules when the app has a
     * copy (docs/uk-modulus.md).
     */
    private static function ukAccount(Answer $valid, string $electronic): Answer
    {
        $passes = Modulus::check(substr($electronic, 0, 6), substr($electronic, 6));
        if ($passes === null) {
            return new Answer(...[...get_object_vars($valid), 'warnings' => [Warning::AccountNotChecked]]);
        }
        $date = (string) Modulus::date();

        return new Answer(...[
            ...get_object_vars($valid),
            'valid' => $passes,
            'canComplete' => $passes,
            'confidence' => $passes ? Confidence::Format : null,
            'source' => new Source(Modulus::SOURCE, $date),
            'stale' => Data::stale($date),
            'reason' => $passes ? null : Reason::BadCheckDigits,
        ]);
    }

    private static function checkDigits(string $rule, string $number): bool
    {
        $digits = array_map(intval(...), str_split($number));
        $weighted = function (int $from, int $count, array $weights) use ($digits): int {
            $sum = 0;
            for ($i = 0; $i < $count; $i++) {
                $sum += $digits[$from + $i] * $weights[$i % count($weights)];
            }

            return $sum;
        };

        return match ($rule) {
            // ABA routing numbers: 3, 7 and 1 times the digits in turn add up to a multiple of 10.
            'aba' => $weighted(0, 9, [3, 7, 1]) % 10 === 0,
            // CLABE: the last digit makes the units of 3, 7 and 1 times the digits add up to a
            // multiple of 10.
            'clabe' => $digits[17] === (10 - array_sum(array_map(
                fn (int $d, int $i) => $d * [3, 7, 1][$i % 3] % 10,
                array_slice($digits, 0, 17),
                range(0, 16),
            )) % 10) % 10,
            // CBU: two blocks, each ending in a check digit.
            'cbu' => $digits[7] === (10 - $weighted(0, 7, [7, 1, 3, 9]) % 10) % 10
                && $digits[21] === (10 - $weighted(8, 13, [3, 9, 7, 1]) % 10) % 10,
            default => throw new \LogicException("No check digit rule called {$rule}"),
        };
    }

    /**
     * 'a4 0 c6' becomes ['a', 'a', 'a', 'a', '0', 'c', ...]: a kind of character (n a digit, a a
     * letter, c either), or the one character that must be there.
     *
     * @return list<string>
     */
    private static function places(string $layout): array
    {
        $places = [];
        foreach (explode(' ', $layout) as $part) {
            array_push($places, ...(in_array($part[0], ['n', 'a', 'c'], true) ? array_fill(0, (int) substr($part, 1), $part[0]) : [$part]));
        }

        return $places;
    }

    private static function fits(string $place, string $char): bool
    {
        return match ($place) {
            'n' => ctype_digit($char),
            'a' => ctype_alpha($char),
            'c' => true,
            default => $char === $place,
        };
    }

    /**
     * @return array<string, array{country: string, layout: string, groups: non-empty-list<positive-int>, separator: string, check?: string}>
     */
    private static function all(): array
    {
        /** @var array<string, array{country: string, layout: string, groups: non-empty-list<positive-int>, separator: string, check?: string}> $schemes */
        $schemes = self::$schemes ??= json_decode((string) file_get_contents(__DIR__.'/../data/schemes.json'), true);

        return $schemes;
    }
}
