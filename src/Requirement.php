<?php

namespace Outafrica\Bank;

/**
 * One field a payment form needs, such as the IBAN, and the check it goes through.
 */
final readonly class Requirement
{
    public function __construct(
        /** 'iban', 'bic', 'bank_code' or 'account_number'. */
        public string $field,
        /** 'iban', 'bic' or a scheme from Routing::schemes(); null when this package can't check it. */
        public ?string $scheme,
        public bool $required,
    ) {}

    /**
     * @return array{field: string, scheme: string|null, required: bool}
     */
    public function toArray(): array
    {
        return ['field' => $this->field, 'scheme' => $this->scheme, 'required' => $this->required];
    }
}
