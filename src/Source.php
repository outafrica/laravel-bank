<?php

namespace Outafrica\Bank;

/**
 * The list that confirmed an answer, and that list's date (YYYY-MM-DD).
 */
final readonly class Source
{
    public function __construct(
        public string $name,
        public string $date,
    ) {}

    /**
     * @return array{name: string, date: string}
     */
    public function toArray(): array
    {
        return ['name' => $this->name, 'date' => $this->date];
    }
}
