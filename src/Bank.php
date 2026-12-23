<?php

namespace Outafrica\Bank;

/**
 * Every check, for the Bank facade and for apps that inject it.
 */
class Bank
{
    public function iban(string $input): Answer
    {
        return Iban::check($input);
    }

    public function bic(string $input): Answer
    {
        return Bic::check($input);
    }

    /**
     * @throws \InvalidArgumentException if there is no such scheme
     */
    public function routing(string $scheme, string $input): Answer
    {
        return Routing::check($scheme, $input);
    }

    /**
     * @return list<string>
     */
    public function schemes(): array
    {
        return Routing::schemes();
    }

    /**
     * @return list<Requirement>|null
     */
    public function requirements(string $country): ?array
    {
        return Requirements::international($country);
    }

    /**
     * @return list<Requirement>|null
     */
    public function collectionRequirements(string $country): ?array
    {
        return Requirements::collection($country);
    }

    /**
     * The date of the bank data in use, or null if there is none.
     */
    public function dataDate(): ?string
    {
        return Data::date();
    }
}
