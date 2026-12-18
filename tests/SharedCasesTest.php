<?php

namespace Outafrica\Bank\Tests;

use Outafrica\Bank\Bic;
use Outafrica\Bank\Iban;
use Outafrica\Bank\Routing;
use PHPUnit\Framework\Attributes\Test;

/**
 * The cases in e2e/cases that Rust and Go must pass too.
 */
class SharedCasesTest extends TestCase
{
    #[Test]
    public function ibans_are_answered_as_the_shared_cases_say(): void
    {
        $this->assertCases('iban', fn (string $input) => Iban::check($input)->toArray());
    }

    #[Test]
    public function bics_are_answered_as_the_shared_cases_say(): void
    {
        $this->assertCases('bic', fn (string $input) => Bic::check($input)->toArray());
    }

    #[Test]
    public function national_numbers_are_answered_as_the_shared_cases_say(): void
    {
        $this->assertSame(
            array_keys(json_decode((string) file_get_contents(__DIR__.'/../data/schemes.json'), true)),
            Routing::schemes(),
        );
        foreach (Routing::schemes() as $scheme) {
            $this->assertCases($scheme, fn (string $input) => Routing::check($scheme, $input)->toArray());
        }
    }

    /**
     * @param  callable(string): array<string, mixed>  $check
     */
    private function assertCases(string $scheme, callable $check): void
    {
        /** @var list<array{input: string, expect: array<string, mixed>, note?: string}> $cases */
        $cases = json_decode((string) file_get_contents(__DIR__."/../e2e/cases/{$scheme}.json"), true);
        $this->assertNotEmpty($cases);

        $wrong = [];
        foreach ($cases as $case) {
            $got = array_intersect_key($check($case['input']), $case['expect']);
            ksort($got);
            $want = $case['expect'];
            ksort($want);
            if ($got !== $want) {
                $wrong[] = json_encode($case['input']).' ('.($case['note'] ?? '').'): '.json_encode($got).', want '.json_encode($want);
            }
        }
        $this->assertSame([], $wrong);
    }
}
