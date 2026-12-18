<?php

namespace Outafrica\Bank;

/**
 * Why an input isn't valid, or can't become valid.
 */
enum Reason: string
{
    case Empty = 'empty';
    case BadCharacters = 'bad_characters';
    case UnknownCountry = 'unknown_country';
    case UnsupportedCountry = 'unsupported_country';
    case BadLength = 'bad_length';
    case BadFormat = 'bad_format';
    case BadCheckDigits = 'bad_check_digits';
    case BadNationalCheckDigits = 'bad_national_check_digits';
}
