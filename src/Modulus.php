<?php

namespace Outafrica\Bank;

/**
 * Checks a UK sort code and account number with Vocalink's modulus rules, from whichever copy of
 * Vocalink's files the app has. See docs/uk-modulus.md.
 */
final class Modulus
{
    public const SOURCE = 'Vocalink modulus checking';

    /** The most a file of Vocalink's may hold. */
    public const MAX_FILE = 4 * 1024 * 1024;

    /** How often, in seconds, a long-running process looks for a newer copy. */
    private const RECHECK = 60;

    private static ?string $appCopy = null;

    /** @var array{date: string, rules: list<array{int, int, string, list<int>, int}>, substitutes: array<string, string>}|null */
    private static ?array $copy = null;

    private static bool $loaded = false;

    private static int $checkedAt = 0;

    /**
     * A folder the app keeps its own copy of valacdos.txt and scsubtab.txt in; null for none.
     */
    public static function useCopy(?string $folder): void
    {
        self::$appCopy = $folder;
        self::forget();
    }

    /**
     * The date of the copy in use, or null if there is none.
     */
    public static function date(): ?string
    {
        return self::copy()['date'] ?? null;
    }

    /**
     * Whether the rules pass the 6-digit sort code and 8-digit account number; null when they
     * can't say, or there is no copy.
     */
    public static function check(string $sortCode, string $account): ?bool
    {
        $copy = self::copy();
        if ($copy === null || ! preg_match('/^\d{6}\z/', $sortCode) || ! preg_match('/^\d{8}\z/', $account)) {
            return null;
        }

        return self::apply($copy['rules'], $copy['substitutes'], $sortCode, $account);
    }

    /**
     * The check with the given tables.
     *
     * @internal
     *
     * @param  list<array{int, int, string, list<int>, int}>  $rules
     * @param  array<string, string>  $substitutes
     */
    public static function apply(array $rules, array $substitutes, string $sortCode, string $account): ?bool
    {
        $code = (int) $sortCode;
        $mine = [];
        foreach ($rules as $rule) {
            if ($rule[0] <= $code && $code <= $rule[1]) {
                $mine[] = $rule;
                if (count($mine) === 2) {
                    break;
                }
            }
        }
        if ($mine === []) {
            return null;
        }
        $a = (int) $account[0];
        if (in_array(6, array_column($mine, 4), true) && $a >= 4 && $a <= 8 && $account[6] === $account[7]) {
            return null; // A foreign currency account, which the rules can't check.
        }
        $passes = fn (int $n, ?string $number = null): bool => self::passes($mine[$n], $substitutes, $sortCode, $number ?? $account);
        $exception = $mine[0][4];
        if ($exception === 14) {
            return $passes(0) || (str_contains('019', $account[7]) && $passes(0, '0'.substr($account, 0, 7)));
        }
        if (count($mine) === 1) {
            return $passes(0);
        }
        if (in_array($exception, [2, 10, 12], true)) {
            return $passes(0) || $passes(1);
        }

        return $passes(0) && $passes(1);
    }

    /**
     * Whether one rule passes.
     *
     * @param  array{int, int, string, list<int>, int}  $rule
     * @param  array<string, string>  $substitutes
     */
    private static function passes(array $rule, array $substitutes, string $sortCode, string $account): bool
    {
        [, , $method, $weights, $exception] = $rule;
        $g = (int) $account[6];
        $h = (int) $account[7];
        if ($exception === 3 && ($account[2] === '6' || $account[2] === '9')) {
            return true;
        }
        $sortCode = match ($exception) {
            5 => $substitutes[$sortCode] ?? $sortCode,
            8 => '090126',
            9 => '309634',
            default => $sortCode,
        };
        if (($exception === 7 && $g === 9) || ($exception === 10 && in_array(substr($account, 0, 2), ['09', '99'], true) && $g === 9)) {
            array_splice($weights, 0, 8, array_fill(0, 8, 0));
        }
        if ($exception === 2 && $account[0] !== '0') {
            $weights = $g !== 9 ? [0, 0, 1, 2, 5, 3, 6, 4, 8, 7, 10, 9, 3, 1] : [0, 0, 0, 0, 0, 0, 0, 0, 8, 7, 10, 9, 3, 1];
        }
        $digits = array_map(intval(...), str_split($sortCode.$account));
        $total = 0;
        foreach ($digits as $i => $digit) {
            $product = $digit * $weights[$i];
            $total += $method === 'DBLAL' ? array_sum(array_map(intval(...), str_split((string) abs($product)))) : $product;
        }
        if ($method === 'DBLAL') {
            $total += $exception === 1 ? 27 : 0;
            $rest = self::rest($total, 10);

            return $exception === 5 ? ($rest === 0 ? $h === 0 : 10 - $rest === $h) : $rest === 0;
        }
        $rest = self::rest($total, $method === 'MOD10' ? 10 : 11);

        return match ($exception) {
            4 => $rest === $g * 10 + $h,
            5 => $rest === 0 ? $g === 0 : $rest !== 1 && 11 - $rest === $g,
            default => $rest === 0,
        };
    }

    private static function rest(int $total, int $by): int
    {
        return (($total % $by) + $by) % $by;
    }

    /**
     * Reads valacdos.txt; null if any line doesn't parse or there is none.
     *
     * @internal
     *
     * @return list<array{int, int, string, list<int>, int}>|null
     */
    public static function parseRules(string $text): ?array
    {
        if (strlen($text) > self::MAX_FILE) {
            return null;
        }
        $rules = [];
        foreach (self::lines($text) as $fields) {
            $count = count($fields);
            if (($count !== 17 && $count !== 18)
                || ! preg_match('/^\d{6}\z/', $fields[0]) || ! preg_match('/^\d{6}\z/', $fields[1]) || $fields[0] > $fields[1]
                || ! in_array($fields[2], ['MOD10', 'MOD11', 'DBLAL'], true)) {
                return null;
            }
            $weights = [];
            foreach (array_slice($fields, 3, 14) as $weight) {
                if (! preg_match('/^-?\d{1,3}\z/', $weight)) {
                    return null;
                }
                $weights[] = (int) $weight;
            }
            $exception = 0;
            if ($count === 18) {
                if (! preg_match('/^\d{1,2}\z/', $fields[17]) || (int) $fields[17] < 1 || (int) $fields[17] > 14) {
                    return null;
                }
                $exception = (int) $fields[17];
            }
            $rules[] = [(int) $fields[0], (int) $fields[1], $fields[2], $weights, $exception];
        }

        return $rules === [] ? null : $rules;
    }

    /**
     * Reads scsubtab.txt; null if any line doesn't parse.
     *
     * @internal
     *
     * @return array<string, string>|null
     */
    public static function parseSubstitutes(string $text): ?array
    {
        if (strlen($text) > self::MAX_FILE) {
            return null;
        }
        $substitutes = [];
        foreach (self::lines($text) as $fields) {
            if (count($fields) !== 2 || ! preg_match('/^\d{6}\z/', $fields[0]) || ! preg_match('/^\d{6}\z/', $fields[1])) {
                return null;
            }
            $substitutes[$fields[0]] = $fields[1];
        }

        return $substitutes;
    }

    /**
     * The fields of each line that isn't blank.
     *
     * @return list<list<string>>
     */
    private static function lines(string $text): array
    {
        $out = [];
        foreach (explode("\n", $text) as $line) {
            $fields = preg_split('/[ \t]+/', trim(rtrim($line, "\r"), " \t"), -1, PREG_SPLIT_NO_EMPTY) ?: [];
            if ($fields !== []) {
                $out[] = $fields;
            }
        }

        return $out;
    }

    /**
     * The downloaded copy in a bank data directory, or null if there is none that parses.
     *
     * @internal
     *
     * @return array{date: string, valacdos: string, scsubtab: string, rules: list<array{int, int, string, list<int>, int}>, substitutes: array<string, string>}|null
     */
    public static function downloaded(string $directory): ?array
    {
        $json = @file_get_contents($directory.'/vocalink.json');
        $copy = is_string($json) ? json_decode($json, true) : null;
        if (! is_array($copy) || ($copy['format'] ?? null) !== 1 || ! is_string($copy['date'] ?? null) || ! preg_match('/^\d{4}-\d{2}-\d{2}\z/', $copy['date'])
            || ! is_string($copy['valacdos'] ?? null) || ! is_string($copy['scsubtab'] ?? null)) {
            return null;
        }
        $rules = self::parseRules($copy['valacdos']);
        $substitutes = self::parseSubstitutes($copy['scsubtab']);
        if ($rules === null || $substitutes === null) {
            return null;
        }

        return ['date' => $copy['date'], 'valacdos' => $copy['valacdos'], 'scsubtab' => $copy['scsubtab'], 'rules' => $rules, 'substitutes' => $substitutes];
    }

    /**
     * @return array{date: string, rules: list<array{int, int, string, list<int>, int}>, substitutes: array<string, string>}|null
     */
    private static function own(string $folder): ?array
    {
        $file = $folder.'/valacdos.txt';
        $changed = @filemtime($file);
        $size = @filesize($file);
        if ($changed === false || $size === false || $size > self::MAX_FILE) {
            return null;
        }
        $rules = self::parseRules((string) @file_get_contents($file));
        $substitutes = self::parseSubstitutes((string) @file_get_contents($folder.'/scsubtab.txt', length: self::MAX_FILE + 1));
        if ($rules === null || $substitutes === null) {
            return null;
        }

        return ['date' => gmdate('Y-m-d', $changed), 'rules' => $rules, 'substitutes' => $substitutes];
    }

    /**
     * @return array{date: string, rules: list<array{int, int, string, list<int>, int}>, substitutes: array<string, string>}|null
     */
    private static function copy(): ?array
    {
        if (self::$loaded && time() - self::$checkedAt < self::RECHECK) {
            return self::$copy;
        }
        clearstatcache();
        $own = self::$appCopy !== null ? self::own(self::$appCopy) : null;
        $directory = Data::directory();
        $downloaded = $directory !== null ? self::downloaded($directory) : null;
        self::$copy = $downloaded !== null && ($own === null || $downloaded['date'] > $own['date'])
            ? ['date' => $downloaded['date'], 'rules' => $downloaded['rules'], 'substitutes' => $downloaded['substitutes']]
            : $own;
        self::$loaded = true;
        self::$checkedAt = time();

        return self::$copy;
    }

    /**
     * Drops the copy loaded, so the next check loads it again.
     *
     * @internal
     */
    public static function forget(): void
    {
        self::$copy = null;
        self::$loaded = false;
        self::$checkedAt = 0;
    }
}
