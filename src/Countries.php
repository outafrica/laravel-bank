<?php

namespace Outafrica\Bank;

use Outafrica\CountryUtils\Countries as CountryList;

/**
 * The two-letter ISO 3166-1 country codes, plus XK for Kosovo, from laravel-country-utils.
 *
 * @internal
 */
final class Countries
{
    private static ?CountryList $countries = null;

    /**
     * Whether this is a country code exactly as written: two capital letters, no space.
     */
    public static function exists(string $code): bool
    {
        return isset((self::$countries ??= new CountryList)->all()[$code]);
    }
}
