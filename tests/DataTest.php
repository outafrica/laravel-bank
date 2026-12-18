<?php

namespace Outafrica\Bank\Tests;

use Closure;
use Outafrica\Bank\Bic;
use Outafrica\Bank\Data;
use Outafrica\Bank\Iban;
use Outafrica\Bank\Routing;
use Outafrica\Bank\Tar;
use Outafrica\Bank\UpdateFailed;
use Outafrica\Bank\Updater;
use Outafrica\Bank\VocalinkUpdater;
use PHPUnit\Framework\Attributes\Test;
use RuntimeException;

/**
 * Loading and updating the bank data, with the signed test releases in e2e/data. The cases there
 * are the ones Go and Rust must pass too.
 */
class DataTest extends TestCase
{
    private const E2E = __DIR__.'/../e2e';

    /** @var list<string> */
    private array $made = [];

    protected function setUp(): void
    {
        parent::setUp();
        Data::testWith(keys: self::fixtureKeys(), shipped: $this->folder());
        Data::useDirectory(null);
    }

    protected function tearDown(): void
    {
        Data::testWith();
        Data::useDirectory(null);
        foreach ($this->made as $folder) {
            self::remove($folder);
        }
        parent::tearDown();
    }

    #[Test]
    public function updates_take_or_refuse_releases_as_the_shared_cases_say(): void
    {
        /** @var list<array{note: string, held: list<string>, offered: list<string>, expect: array{updated: bool, date: ?string, error: bool}}> $cases */
        $cases = json_decode((string) file_get_contents(self::E2E.'/cases/updates.json'), true);
        $this->assertNotEmpty($cases);

        $wrong = [];
        foreach ($cases as $case) {
            $directory = $this->folder();
            foreach ($case['held'] as $tag) {
                $this->updater($directory, [$tag])->run();
            }
            $updated = false;
            $error = false;
            try {
                $updated = $this->updater($directory, $case['offered'])->run()->updated;
            } catch (UpdateFailed) {
                $error = true;
            }
            $folder = Data::refreshedFolder($directory);
            $manifest = $folder !== null ? Data::verifiedManifest($folder, self::fixtureKeys()) : null;
            $got = ['updated' => $updated, 'date' => $manifest['date'] ?? null, 'error' => $error];
            if (self::sorted($got) !== self::sorted($case['expect'])) {
                $wrong[] = $case['note'].': '.json_encode($got).', want '.json_encode($case['expect']);
            }
        }
        $this->assertSame([], $wrong);
    }

    #[Test]
    public function checks_answer_from_the_data_as_the_shared_cases_say(): void
    {
        /** @var list<array{note: string, data: string, today: string, scheme: string, input: string, expect: array<string, mixed>}> $cases */
        $cases = json_decode((string) file_get_contents(self::E2E.'/cases/lookups.json'), true);
        $this->assertNotEmpty($cases);

        $wrong = [];
        foreach ($cases as $case) {
            $directory = $this->folder();
            $this->updater($directory, [$case['data']])->run();
            Data::testWith(keys: self::fixtureKeys(), shipped: $this->folder(), today: $case['today']);
            Data::useDirectory($directory);
            $answer = match ($case['scheme']) {
                'iban' => Iban::check($case['input']),
                'bic' => Bic::check($case['input']),
                default => Routing::check($case['scheme'], $case['input']),
            };
            $got = self::sorted(array_intersect_key($answer->toArray(), $case['expect']));
            $want = self::sorted($case['expect']);
            if ($got !== $want) {
                $wrong[] = $case['note'].': '.json_encode($got).', want '.json_encode($want);
            }
        }
        $this->assertSame([], $wrong);
    }

    #[Test]
    public function the_newer_of_the_shipped_and_the_refreshed_data_is_used(): void
    {
        $shipped = $this->unpacked('data-2027.01.03');
        $directory = $this->folder();
        $this->updater($directory, ['data-2026.12.20'])->run();
        Data::testWith(keys: self::fixtureKeys(), shipped: $shipped);
        Data::useDirectory($directory);
        $this->assertSame('2027-01-03', Data::date());

        // An update doesn't fetch what is no newer than the shipped data.
        $this->assertFalse($this->updater($directory, ['data-2027.01.03'])->run()->updated);

        $this->updater($directory, ['data-2027.02.03'])->run();
        Data::forget();
        $this->assertSame('2027-02-03', Data::date());
    }

    #[Test]
    public function a_country_only_the_refreshed_data_has_is_found(): void
    {
        // Lists too large to ship arrive with the first refresh.
        $shipped = $this->unpacked('data-2027.01.03');
        unlink($shipped.'/banks/MX.json');
        Data::testWith(keys: self::fixtureKeys(), shipped: $shipped, today: '2027-02-03');
        $this->assertNull(Routing::check('mx_clabe', '002180000118359710')->bank);

        $directory = $this->folder();
        $this->updater($directory, ['data-2027.02.03'])->run();
        Data::useDirectory($directory);
        $this->assertSame('BANAMEX', Routing::check('mx_clabe', '002180000118359710')->bank?->name);
    }

    #[Test]
    public function data_that_does_not_verify_is_passed_over(): void
    {
        $directory = $this->folder();
        $this->updater($directory, ['data-2026.12.20'])->run();
        Data::useDirectory($directory);
        $this->assertSame('Commerzbank', Iban::check('DE89370400440532013000')->bank?->name);

        // A file changed after the update is not used.
        $folder = (string) Data::refreshedFolder($directory);
        file_put_contents($folder.'/banks/DE.json', str_replace('Commerzbank', 'Commerzbonk', (string) file_get_contents($folder.'/banks/DE.json')));
        Data::forget();
        $this->assertNull(Iban::check('DE89370400440532013000')->bank);

        // A manifest that doesn't verify means no data from that folder at all.
        file_put_contents($folder.'/manifest.json', ' ', FILE_APPEND);
        Data::forget();
        $this->assertNull(Data::date());
    }

    #[Test]
    public function the_archive_reader_refuses_links_and_paths_out_of_the_folder(): void
    {
        foreach (['../x' => '0', '/etc/x' => '0', 'a/../../x' => '0', 'link' => '2', 'hard' => '1'] as $name => $type) {
            try {
                Tar::files(self::tarEntry($name, $type, 'x'));
                $this->fail("{$name} was read");
            } catch (UpdateFailed) {
                $this->addToAssertionCount(1);
            }
        }
        $this->assertSame(['banks/DE.json' => 'x'], Tar::files(self::tarEntry('./banks', '5', '').self::tarEntry('./banks/DE.json', '0', 'x')));
    }

    #[Test]
    public function the_artisan_command_updates_the_data(): void
    {
        $directory = $this->folder();
        Data::useDirectory($directory);
        // Vocalink's files, which the command fetches too, from the made-up tables.
        $made = self::E2E.'/data/modulus/';
        $files = [
            VocalinkUpdater::PAGE => '<a href="/v/valacdos.txt"></a><a href="/s/scsubtab.txt"></a>',
            'https://www.vocalink.com/v/valacdos.txt' => (string) file_get_contents($made.'valacdos.txt'),
            'https://www.vocalink.com/s/scsubtab.txt' => (string) file_get_contents($made.'scsubtab.txt'),
        ];
        $this->app?->instance(VocalinkUpdater::class, new VocalinkUpdater($directory, fn (string $url) => $files[$url]));
        $this->app?->instance(Updater::class, $this->updater($directory, ['data-2026.12.20']));
        $this->artisan('bank:update')->expectsOutput('Updated the bank data to 2026-12-20.')->assertSuccessful();

        $this->app?->instance(Updater::class, $this->updater($directory, ['data-2026.12.20']));
        $this->artisan('bank:update')->expectsOutput('The bank data of 2026-12-20 is the newest.')->assertSuccessful();

        $this->app?->instance(Updater::class, $this->updater($directory, ['data-2027.01.10']));
        $this->artisan('bank:update')->assertFailed();
        $this->assertSame('2026-12-20', Data::date());
    }

    #[Test]
    public function the_provider_points_the_data_at_the_configured_path(): void
    {
        $this->assertSame(config('bank.path'), storage_path('app/bank'));
    }

    /**
     * An updater that fetches from the test releases, offering only the given tags.
     *
     * @param  list<string>  $offered
     */
    private function updater(string $directory, array $offered): Updater
    {
        return new Updater($directory, self::fetch($offered), self::fixtureKeys());
    }

    /**
     * @param  list<string>  $offered
     * @return Closure(string): string
     */
    private static function fetch(array $offered): Closure
    {
        /** @var array<string, array<string, mixed>> $releases */
        $releases = json_decode((string) file_get_contents(self::E2E.'/data/releases.json'), true);

        return function (string $url) use ($offered, $releases): string {
            if ($url === Updater::RELEASES) {
                return (string) json_encode(array_map(fn (string $tag) => $releases[$tag], $offered));
            }
            foreach ($offered as $tag) {
                $prefix = Updater::DOWNLOADS.$tag.'/';
                if (str_starts_with($url, $prefix) && is_file($file = self::E2E.'/data/releases/'.$tag.'/'.substr($url, strlen($prefix)))) {
                    return (string) file_get_contents($file);
                }
            }
            throw new RuntimeException("404 {$url}");
        };
    }

    /**
     * A test release unpacked as the package ships it.
     */
    private function unpacked(string $tag): string
    {
        $folder = $this->folder();
        $release = self::E2E.'/data/releases/'.$tag;
        foreach (Tar::files((string) gzdecode((string) file_get_contents($release.'/bank-data.tar.gz'))) as $path => $contents) {
            @mkdir(dirname($folder.'/'.$path), 0755, true);
            file_put_contents($folder.'/'.$path, $contents);
        }
        foreach (['manifest.json.sig', 'key-change.json', 'key-change.json.sig'] as $name) {
            if (is_file($release.'/'.$name)) {
                copy($release.'/'.$name, $folder.'/'.$name);
            }
        }

        return $folder;
    }

    private function folder(): string
    {
        $folder = sys_get_temp_dir().'/bank-test-'.bin2hex(random_bytes(6));
        mkdir($folder);

        return $this->made[] = $folder;
    }

    /**
     * @return array{monthly: string, offline: string}
     */
    private static function fixtureKeys(): array
    {
        /** @var array{monthly: string, offline: string} */
        return json_decode((string) file_get_contents(self::E2E.'/data/keys.json'), true);
    }

    private static function tarEntry(string $name, string $type, string $contents): string
    {
        $header = str_pad($name, 100, "\0").str_pad('0000644', 8, "\0").str_repeat("\0", 16)
            .str_pad(sprintf('%011o', strlen($contents)), 12, "\0").str_pad('00000000000', 12, "\0")
            .'        '.$type.str_repeat("\0", 100).str_pad("ustar\0".'00', 8, "\0");
        $header = str_pad($header, 512, "\0");
        $sum = array_sum(array_map(ord(...), str_split($header)));
        $header = substr_replace($header, sprintf('%06o', $sum)."\0 ", 148, 8);

        return $header.str_pad($contents, (int) ceil(strlen($contents) / 512) * 512, "\0");
    }

    /**
     * @param  array<mixed>  $value
     * @return array<mixed>
     */
    private static function sorted(array $value): array
    {
        ksort($value);

        return array_map(fn ($item) => is_array($item) ? self::sorted($item) : $item, $value);
    }

    private static function remove(string $path): void
    {
        if (is_dir($path) && ! is_link($path)) {
            foreach (scandir($path) ?: [] as $entry) {
                if ($entry !== '.' && $entry !== '..') {
                    self::remove($path.'/'.$entry);
                }
            }
            rmdir($path);
        } elseif (file_exists($path) || is_link($path)) {
            unlink($path);
        }
    }
}
