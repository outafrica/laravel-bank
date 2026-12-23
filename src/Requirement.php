<?php

namespace Outafrica\Bank;

/**
 * One field a payment form needs, such as the IBAN, and the check it goes through.
 */
final readonly class Requirement
{
    public function __construct(
        /** 'iban', 'bic', 'bank_code', 'account_number', 'account_holder' or 'account_type'. */
        public string $field,
        /** 'iban', 'bic' or a scheme from Routing::schemes(); null when this package can't check it. */
        public ?string $scheme,
        public bool $required,
        /** @var list<string>|null The only values the field may take, such as 'checking' and 'savings'; null when it is free text. */
        public ?array $values = null,
    ) {}

    /**
     * @return array{field: string, scheme: string|null, required: bool, values?: list<string>}
     */
    public function toArray(): array
    {
        $array = ['field' => $this->field, 'scheme' => $this->scheme, 'required' => $this->required];
        if ($this->values !== null) {
            $array['values'] = $this->values;
        }

        return $array;
    }
}
