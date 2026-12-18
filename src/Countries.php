<?php

namespace Outafrica\Bank;

/**
 * The two-letter ISO 3166-1 country codes, plus XK for Kosovo, from data/countries.json.
 *
 * @internal
 */
final class Countries
{
    /** @var array<string, true>|null */
    private static ?array $codes = null;

    public static function exists(string $code): bool
    {
        if (self::$codes === null) {
            /** @var list<string> $codes */
            $codes = json_decode((string) file_get_contents(__DIR__.'/../data/countries.json'), true);
            self::$codes = array_fill_keys($codes, true);
        }

        return isset(self::$codes[$code]);
    }
}
