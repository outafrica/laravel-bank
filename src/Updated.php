<?php

namespace Outafrica\Bank;

/**
 * What an update did.
 */
final readonly class Updated
{
    public function __construct(
        /** Whether newer data was fetched. */
        public bool $updated,
        /** The date of the data in use after the update, or null if there is none. */
        public ?string $date,
        /** The date of the data in use before, or null if there was none. */
        public ?string $previous,
    ) {}
}
