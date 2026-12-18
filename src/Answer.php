<?php

namespace Outafrica\Bank;

use Illuminate\Contracts\Support\Arrayable;
use JsonSerializable;

/**
 * What a check says about an input. The same in PHP, Rust and Go: see docs/answers.md.
 *
 * @implements Arrayable<string, mixed>
 */
final readonly class Answer implements Arrayable, JsonSerializable
{
    /**
     * @param  list<Warning>  $warnings
     */
    public function __construct(
        public string $scheme,
        public bool $valid,
        public bool $complete,
        public bool $canComplete,
        public ?int $expectedLength,
        public string $formatted,
        public string $electronic,
        public ?string $country = null,
        public ?Confidence $confidence = null,
        public ?BankDetails $bank = null,
        public ?Source $source = null,
        public bool $stale = false,
        public ?Reason $reason = null,
        public array $warnings = [],
    ) {}

    /**
     * @return array{scheme: string, valid: bool, complete: bool, can_complete: bool, expected_length: ?int, formatted: string, electronic: string, country: ?string, confidence: ?string, bank: ?array{name: ?string, bic: ?string, branch: ?string, address: ?string, city: ?string}, source: ?array{name: string, date: string}, stale: bool, reason: ?string, warnings: list<string>}
     */
    public function toArray(): array
    {
        return [
            'scheme' => $this->scheme,
            'valid' => $this->valid,
            'complete' => $this->complete,
            'can_complete' => $this->canComplete,
            'expected_length' => $this->expectedLength,
            'formatted' => $this->formatted,
            'electronic' => $this->electronic,
            'country' => $this->country,
            'confidence' => $this->confidence?->value,
            'bank' => $this->bank?->toArray(),
            'source' => $this->source?->toArray(),
            'stale' => $this->stale,
            'reason' => $this->reason?->value,
            'warnings' => array_map(fn (Warning $warning) => $warning->value, $this->warnings),
        ];
    }

    /**
     * @return array<string, mixed>
     */
    public function jsonSerialize(): array
    {
        return $this->toArray();
    }
}
