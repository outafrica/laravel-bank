<?php

namespace Outafrica\Bank;

/**
 * Checks BICs, also called SWIFT codes (ISO 9362), finished or still being typed.
 */
final class Bic
{
    public static function check(string $input): Answer
    {
        return Data::fill(self::answer($input));
    }

    private static function answer(string $input): Answer
    {
        $electronic = Input::electronic($input);
        if ($electronic === null) {
            return new Answer('bic', false, false, false, 8, '', '', reason: Reason::BadCharacters);
        }
        // Printed in its parts: institution, country, location and, if there is one, the branch,
        // which takes whatever is left.
        $formatted = Input::grouped($electronic, [4, 2, 2, PHP_INT_MAX]);
        $length = mb_strlen($electronic, 'UTF-8');
        $country = null;
        $warnings = [];
        $answer = function (bool $valid = false, bool $canComplete = true, ?Reason $reason = null) use ($length, $formatted, $electronic, &$country, &$warnings): Answer {
            return new Answer(
                scheme: 'bic',
                valid: $valid,
                complete: $valid,
                canComplete: $canComplete,
                // 8 characters, or 11 once a branch is being typed.
                expectedLength: $length <= 8 ? 8 : 11,
                formatted: $formatted,
                electronic: $electronic,
                country: $country,
                confidence: $valid ? Confidence::Format : null,
                reason: $reason,
                warnings: $warnings,
            );
        };

        if ($electronic === '') {
            return $answer(reason: Reason::Empty);
        }
        if (! Input::onlyLettersAndDigits($electronic)) {
            return $answer(canComplete: false, reason: Reason::BadCharacters);
        }
        if ($length > 11) {
            return $answer(canComplete: false, reason: Reason::BadLength);
        }
        // The country code is two letters.
        if (preg_match('/\d/', substr($electronic, 4, 2))) {
            return $answer(canComplete: false, reason: Reason::BadFormat);
        }
        if ($length >= 6) {
            if (! Countries::exists(substr($electronic, 4, 2))) {
                return $answer(canComplete: false, reason: Reason::UnknownCountry);
            }
            $country = substr($electronic, 4, 2);
        }
        if ($length >= 8) {
            $warnings = match ($electronic[7]) {
                '0' => [Warning::TestBic],
                '1' => [Warning::PassiveBic],
                default => [],
            };
        }

        return $answer(valid: $length === 8 || $length === 11);
    }
}
