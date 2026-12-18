<?php

namespace Outafrica\Bank\Tests;

use Closure;
use Outafrica\Bank\Data;
use Outafrica\Bank\Iban;
use Outafrica\Bank\Modulus;
use Outafrica\Bank\Routing;
use Outafrica\Bank\UpdateFailed;
use Outafrica\Bank\Updater;
use Outafrica\Bank\VocalinkUpdater;
use Outafrica\Bank\Warning;
use PHPUnit\Framework\Attributes\Test;
use RuntimeException;

/**
 * UK accounts checked with a copy of Vocalink's rules, and fetching that copy, with the made-up
 * tables in e2e/data/modulus. The cases there are the ones Go and Rust must pass too.
 */
class ModulusTest extends TestCase
{
    private const E2E = __DIR__.'/../e2e';

    private const MADE_UP = self::E2E.'/data/modulus';

    /** @var list<string> */
    private array $made = [];

    protected function setUp(): void
    {
        parent::setUp();
        Data::useDirectory(null);
        Modulus::useCopy(null);
    }

    protected function tearDown(): void
    {
        Data::testWith();
        Data::useDirectory(null);
        Modulus::useCopy(null);
        foreach ($this->made as $folder) {
            foreach (glob($folder.'/{,.}*', GLOB_BRACE) ?: [] as $file) {
                if (is_file($file)) {
                    unlink($file);
                }
            }
            rmdir($folder);
        }
        parent::tearDown();
    }

    #[Test]
    public function accounts_are_checked_as_the_shared_cases_say(): void
    {
        /** @var array{date: string, cases: list<array{scheme: string, input: string, today: string, expect: array<string, mixed>, note: string}>} $file */
        $file = json_decode((string) file_get_contents(self::E2E.'/cases/modulus.json'), true);
        Data::useDirectory($this->downloadedCopy($file['date']));

        $wrong = [];
        foreach ($file['cases'] as $case) {
            Data::testWith(today: $case['today']);
            $answer = $case['scheme'] === 'iban' ? Iban::check($case['input']) : Routing::check($case['scheme'], $case['input']);
            $got = array_intersect_key($answer->toArray(), $case['expect']);
            if (self::sorted($got) !== self::sorted($case['expect'])) {
                $wrong[] = "{$case['input']} ({$case['note']}): ".json_encode($got).', want '.json_encode($case['expect']);
            }
        }
        $this->assertNotEmpty($file['cases']);
        $this->assertSame([], $wrong);
    }

    #[Test]
    public function updates_fetch_or_refuse_vocalinks_files_as_the_shared_cases_say(): void
    {
        /** @var array{page: string, texts: array<string, string>, cases: list<array{note: string, today: string, before: array{date: string, valacdos: string, scsubtab: string}|null, responses: array<string, array{text: string}|string|null>, expect: array{error: bool, updated: bool, date: string|null, valacdos: string|null, scsubtab: string|null}}>} $file */
        $file = json_decode((string) file_get_contents(self::E2E.'/cases/vocalink_updates.json'), true);
        $this->assertSame(VocalinkUpdater::PAGE, $file['page']);

        $wrong = [];
        foreach ($file['cases'] as $case) {
            Data::testWith(today: $case['today']);
            $directory = $this->folder();
            if ($case['before'] !== null) {
                self::writeCopy($directory, $case['before']['date'], $file['texts'][$case['before']['valacdos']], $file['texts'][$case['before']['scsubtab']]);
            }
            $before = @file_get_contents($directory.'/vocalink.json');
            $error = false;
            $updated = false;
            try {
                $updated = (new VocalinkUpdater($directory, self::fetch($case['responses'], $file['texts'])))->run()->updated;
            } catch (UpdateFailed) {
                $error = true;
            }
            $copy = json_decode((string) @file_get_contents($directory.'/vocalink.json'), true);
            $text = fn (?string $name) => $name === null ? null : $file['texts'][$name];
            $got = [
                'error' => $error,
                'updated' => $updated,
                'date' => $copy['date'] ?? null,
                'valacdos' => $copy['valacdos'] ?? null,
                'scsubtab' => $copy['scsubtab'] ?? null,
            ];
            $want = [...$case['expect'], 'valacdos' => $text($case['expect']['valacdos']), 'scsubtab' => $text($case['expect']['scsubtab'])];
            if ($got !== $want || ($error && @file_get_contents($directory.'/vocalink.json') !== $before)) {
                $wrong[] = "{$case['note']}: ".json_encode([...$got, 'valacdos' => null, 'scsubtab' => null]);
            }
            if (glob($directory.'/.vocalink-*') !== []) {
                $wrong[] = "{$case['note']}: a temporary file was left";
            }
        }
        $this->assertSame([], $wrong);
    }

    #[Test]
    public function an_apps_own_copy_works_with_no_download(): void
    {
        Data::testWith(today: '2027-01-10');
        $own = $this->ownCopy('2027-01-05 12:00:00');
        Modulus::useCopy($own);
        $answer = Routing::check('gb_account', '990000 12575329');
        $this->assertTrue($answer->valid);
        $this->assertSame(['name' => Modulus::SOURCE, 'date' => '2027-01-05'], $answer->source?->toArray());
        $this->assertFalse(Routing::check('gb_account', '990000 12345678')->valid);
        $this->assertFalse(Iban::check('GB87NWBK99010012345678')->valid);
    }

    #[Test]
    public function the_newer_copy_is_used_and_the_apps_own_on_the_same_day(): void
    {
        Data::testWith(today: '2027-01-10');
        $directory = $this->folder();
        // The downloaded copy has no rules for 990000, so an account there isn't checked with it.
        self::writeCopy($directory, '2027-01-06', "991400 991400 DBLAL    2    1    2    1    2    1    2    1    2    1    2    1    2    1\r\n", '');
        Data::useDirectory($directory);
        Modulus::useCopy($this->ownCopy('2027-01-05 23:59:59'));
        $this->assertSame('2027-01-06', Modulus::date());
        $this->assertSame([Warning::AccountNotChecked], Routing::check('gb_account', '990000 12345678')->warnings);

        Modulus::useCopy($this->ownCopy('2027-01-06 00:00:00'));
        $this->assertSame('2027-01-06', Modulus::date());
        $this->assertFalse(Routing::check('gb_account', '990000 12345678')->valid);
    }

    #[Test]
    public function a_copy_that_doesnt_parse_is_left_alone(): void
    {
        Data::testWith(today: '2027-01-10');
        $directory = $this->folder();
        self::writeCopy($directory, '2027-01-09', "990000 990099 MOD12    1\r\n", '');
        Data::useDirectory($directory);
        Modulus::useCopy($this->ownCopy('2027-01-01 00:00:00'));
        $this->assertSame('2027-01-01', Modulus::date());

        Modulus::useCopy(null);
        $answer = Routing::check('gb_account', '990000 12345678');
        $this->assertTrue($answer->valid);
        $this->assertNull($answer->source);
        $this->assertSame([Warning::AccountNotChecked], $answer->warnings);
    }

    #[Test]
    public function the_artisan_command_fetches_vocalinks_files_too(): void
    {
        Data::testWith(today: '2027-01-10');
        $directory = $this->folder();
        Data::useDirectory($directory);
        $this->app?->instance(Updater::class, new Updater($directory, fn () => throw new RuntimeException('offline')));
        $page = '<a href="/media/a/valacdos.txt">x</a><a href="/media/b/scsubtab.txt">y</a>';
        $files = [
            VocalinkUpdater::PAGE => $page,
            'https://www.vocalink.com/media/a/valacdos.txt' => (string) file_get_contents(self::MADE_UP.'/valacdos.txt'),
            'https://www.vocalink.com/media/b/scsubtab.txt' => (string) file_get_contents(self::MADE_UP.'/scsubtab.txt'),
        ];
        $this->app?->instance(VocalinkUpdater::class, new VocalinkUpdater($directory, fn (string $url) => $files[$url] ?? throw new RuntimeException('404')));

        // The data update fails, Vocalink's files are fetched all the same, and the command fails.
        $this->artisan('bank:update')
            ->expectsOutputToContain('The bank data was not updated')
            ->expectsOutput('Fetched new Vocalink modulus files on 2027-01-10.')
            ->assertFailed();
        $this->assertSame('2027-01-10', Modulus::date());
        $this->assertFalse(Routing::check('gb_account', '990000 12345678')->valid);
    }

    #[Test]
    public function the_provider_reads_the_apps_copy_from_the_config(): void
    {
        $this->assertArrayHasKey('path', config('bank.sources.vocalink'));
        $this->assertNull(config('bank.sources.vocalink.path'));
    }

    /**
     * @param  array<string, array{text: string}|string|null>  $responses
     * @param  array<string, string>  $texts
     * @return Closure(string): string
     */
    private static function fetch(array $responses, array $texts): Closure
    {
        return function (string $url) use ($responses, $texts): string {
            $response = $responses[$url] ?? null;
            if ($response === null) {
                throw new RuntimeException("404 {$url}");
            }

            return is_array($response) ? $texts[$response['text']] : $response;
        };
    }

    private function downloadedCopy(string $date): string
    {
        $directory = $this->folder();
        self::writeCopy($directory, $date, (string) file_get_contents(self::MADE_UP.'/valacdos.txt'), (string) file_get_contents(self::MADE_UP.'/scsubtab.txt'));

        return $directory;
    }

    private function ownCopy(string $changed): string
    {
        $folder = $this->folder();
        copy(self::MADE_UP.'/valacdos.txt', $folder.'/valacdos.txt');
        copy(self::MADE_UP.'/scsubtab.txt', $folder.'/scsubtab.txt');
        touch($folder.'/valacdos.txt', (int) strtotime($changed.' UTC'));

        return $folder;
    }

    private static function writeCopy(string $directory, string $date, string $valacdos, string $scsubtab): void
    {
        file_put_contents($directory.'/vocalink.json', json_encode([
            'format' => 1, 'date' => $date, 'valacdos_url' => 'x', 'scsubtab_url' => 'y', 'valacdos' => $valacdos, 'scsubtab' => $scsubtab,
        ]));
    }

    private function folder(): string
    {
        $folder = sys_get_temp_dir().'/bank-modulus-'.bin2hex(random_bytes(6));
        mkdir($folder);
        $this->made[] = $folder;

        return $folder;
    }

    /**
     * @param  array<array-key, mixed>  $value
     * @return array<array-key, mixed>
     */
    private static function sorted(array $value): array
    {
        ksort($value);

        return array_map(fn ($v) => is_array($v) ? self::sorted($v) : $v, $value);
    }
}
