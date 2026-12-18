<?php

namespace Outafrica\Bank;

/**
 * What fetching Vocalink's files did.
 */
final readonly class VocalinkUpdated
{
    public function __construct(
        /** Whether either file differs from the copy held before. */
        public bool $updated,
        /** The copy's date now: today. */
        public string $date,
        /** The date of the copy held before, or null if there was none. */
        public ?string $previous,
    ) {}
}
