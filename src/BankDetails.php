<?php

namespace Outafrica\Bank;

/**
 * The bank or branch a list has for the input. Any part the list doesn't give is null.
 */
final readonly class BankDetails
{
    public function __construct(
        public ?string $name,
        public ?string $bic,
        public ?string $branch,
        public ?string $address,
        public ?string $city,
    ) {}

    /**
     * @return array{name: ?string, bic: ?string, branch: ?string, address: ?string, city: ?string}
     */
    public function toArray(): array
    {
        return [
            'name' => $this->name,
            'bic' => $this->bic,
            'branch' => $this->branch,
            'address' => $this->address,
            'city' => $this->city,
        ];
    }
}
