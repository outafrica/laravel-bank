<?php

namespace Outafrica\Bank\Tests;

use Outafrica\Bank\Bic;
use Outafrica\Bank\Iban;
use Outafrica\Bank\Requirement;
use Outafrica\Bank\Requirements;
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

    #[Test]
    public function the_fields_for_each_country_are_as_the_shared_cases_say(): void
    {
        /** @var list<array{country: string, expect: list<array<string, mixed>>|null, note?: string}> $cases */
        $cases = json_decode((string) file_get_contents(__DIR__.'/../e2e/cases/requirements.json'), true);
        $this->assertNotEmpty($cases);

        $wrong = [];
        foreach ($cases as $case) {
            $fields = Requirements::international($case['country']);
            $got = $fields === null ? null : array_map(fn (Requirement $field) => $field->toArray(), $fields);
            if ($got !== $case['expect']) {
                $wrong[] = json_encode($case['country']).': '.json_encode($got).', want '.json_encode($case['expect']);
            }
        }
        $this->assertSame([], $wrong);
    }

    #[Test]
    public function the_fields_to_collect_from_each_country_are_as_the_shared_cases_say(): void
    {
        /** @var list<array{country: string, expect: list<array<string, mixed>>|null, note?: string}> $cases */
        $cases = json_decode((string) file_get_contents(__DIR__.'/../e2e/cases/collections.json'), true);
        $this->assertNotEmpty($cases);

        $wrong = [];
        foreach ($cases as $case) {
            $fields = Requirements::collection($case['country']);
            $got = $fields === null ? null : array_map(fn (Requirement $field) => $field->toArray(), $fields);
            if ($got !== $case['expect']) {
                $wrong[] = json_encode($case['country']).': '.json_encode($got).', want '.json_encode($case['expect']);
            }
        }
        $this->assertSame([], $wrong);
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
