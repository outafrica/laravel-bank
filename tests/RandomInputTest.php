<?php

namespace Outafrica\Bank\Tests;

use ErrorException;
use Outafrica\Bank\Answer;
use Outafrica\Bank\Bic;
use Outafrica\Bank\Data;
use Outafrica\Bank\Iban;
use Outafrica\Bank\Modulus;
use Outafrica\Bank\Requirements;
use Outafrica\Bank\Routing;
use Outafrica\Bank\Tar;
use Outafrica\Bank\UpdateFailed;
use Outafrica\Bank\VocalinkUpdater;
use PHPUnit\Framework\Attributes\Test;
use Random\Engine\Xoshiro256StarStar;
use Random\Randomizer;
use RuntimeException;
use Throwable;

/**
 * Damages inputs at random: what users type, data archives, manifests and Vocalink's files. Whatever
 * comes in, nothing fails or warns, answers keep their promises, and nothing unsafe gets through.
 *
 * Set FUZZ_SECONDS to run for longer (each test runs that long), and FUZZ_SEED to repeat a run.
 */
class RandomInputTest extends TestCase
{
    private const E2E = __DIR__.'/../e2e';

    private Randomizer $random;

    private int $seed;

    protected function setUp(): void
    {
        parent::setUp();
        $this->seed = (int) (getenv('FUZZ_SEED') ?: random_int(1, PHP_INT_MAX));
        $this->random = new Randomizer(new Xoshiro256StarStar($this->seed));
        // Laravel turns every warning into an exception, so a warning here is a failed request there.
        // Like Laravel's handler, it leaves alone what @ silences.
        set_error_handler(fn ($level, $message, $file, $line) => (error_reporting() & $level) === 0 ? false : throw new ErrorException($message, 0, $level, $file, $line));
    }

    protected function tearDown(): void
    {
        restore_error_handler();
        Data::testWith();
        Data::useDirectory(null);
        parent::tearDown();
    }

    #[Test]
    public function typed_input_never_fails_and_answers_keep_their_promises(): void
    {
        $samples = [];
        foreach (glob(self::E2E.'/cases/*.json') ?: [] as $file) {
            $cases = json_decode((string) file_get_contents($file), true);
            foreach (is_array($cases) && array_is_list($cases) ? $cases : [] as $case) {
                if (is_string($case['input'] ?? null)) {
                    $samples[] = $case['input'];
                }
            }
        }
        $this->assertGreaterThan(100, count($samples));
        $schemes = Routing::schemes();
        $kinds = ['iban', 'bic', ...$schemes];

        $valid = $this->repeat(function () use ($samples, $kinds) {
            $input = $this->damageText($this->pick($samples));
            $kind = $this->pick($kinds);

            return [$input, $kind];
        }, function (array $try): bool {
            [$input, $kind] = $try;
            $answer = $this->check($kind, $input);
            $this->assertPromises($kind, $input, $answer);
            Requirements::international(substr($input, 0, 2));
            Requirements::collection(substr($input, 0, 2));

            return $answer->valid;
        });
        $this->assertGreaterThan(0, $valid, 'no damaged input was valid, so the checks above proved little');
    }

    #[Test]
    public function a_damaged_archive_is_read_or_refused_and_never_gives_an_unsafe_name(): void
    {
        $good = (string) gzdecode((string) file_get_contents(self::E2E.'/data/releases/data-2027.01.03/bank-data.tar.gz'));
        $read = $this->repeat(fn () => $this->damageBytes($good), function (string $tar): bool {
            try {
                $files = Tar::files($tar);
            } catch (UpdateFailed) {
                return false;
            }
            foreach (array_keys($files) as $name) {
                if (! Data::safePath((string) $name) || str_starts_with((string) $name, './')) {
                    throw new RuntimeException("unsafe name {$name}");
                }
            }

            return true;
        });
        $this->assertGreaterThan(0, $read);
    }

    #[Test]
    public function a_damaged_manifest_signed_by_the_key_is_read_or_refused_and_never_gives_an_unsafe_path(): void
    {
        $pair = sodium_crypto_sign_keypair();
        $keys = ['monthly' => base64_encode(sodium_crypto_sign_publickey($pair)), 'offline' => base64_encode(random_bytes(32))];
        $secret = sodium_crypto_sign_secretkey($pair);
        $good = (string) file_get_contents(self::E2E.'/data/releases/data-2027.01.03/manifest.json');

        $read = $this->repeat(fn () => $this->damageBytes($good), function (string $manifest) use ($keys, $secret): bool {
            $signature = sodium_crypto_sign_detached($manifest, $secret);
            $other = $this->random->getInt(0, 9) === 0 ? $this->damageBytes($signature) : $signature;
            $checked = Data::checkManifest($manifest, $other, $this->random->getInt(0, 4) === 0 ? [$manifest, $other] : null, $keys);
            if ($checked === null) {
                return false;
            }
            if ($other !== $signature) {
                throw new RuntimeException('a damaged signature was taken');
            }
            if (! preg_match('/^\d{4}-\d{2}-\d{2}\z/', $checked['date'])) {
                throw new RuntimeException("a bad date {$checked['date']}");
            }
            foreach ($checked['files'] as $path => $digest) {
                if (! Data::safePath((string) $path) || ! is_string($digest)) {
                    throw new RuntimeException("an unsafe path {$path}");
                }
            }

            return true;
        });
        $this->assertGreaterThan(0, $read);
    }

    #[Test]
    public function damaged_vocalink_files_are_read_or_refused_and_any_rules_check_without_failing(): void
    {
        $table = (string) file_get_contents(self::E2E.'/data/modulus/valacdos.txt');
        $substitutes = (string) file_get_contents(self::E2E.'/data/modulus/scsubtab.txt');

        $read = $this->repeat(fn () => [$this->damageText($table), $this->damageText($substitutes)], function (array $files): bool {
            $rules = Modulus::parseRules($files[0]);
            $subs = Modulus::parseSubstitutes($files[1]);
            if ($rules === null || $subs === null) {
                return false;
            }
            foreach ($rules as [$first, $last, $method, $weights, $exception]) {
                if ($first > $last || $first > 999999 || count($weights) !== 14 || $exception < 0 || $exception > 14 || ! in_array($method, ['MOD10', 'MOD11', 'DBLAL'], true)) {
                    throw new RuntimeException('a bad rule was read');
                }
            }
            // Any rules, any substitutes, any digits: an answer, never a failure.
            for ($i = 0; $i < 20; $i++) {
                $sort = $this->random->getInt(0, 9) < 7 ? sprintf('%06d', $this->pick($rules)[0]) : sprintf('%06d', $this->random->getInt(0, 999999));
                Modulus::apply($rules, $subs, $sort, sprintf('%08d', $this->random->getInt(0, 99999999)));
            }

            return true;
        });
        $this->assertGreaterThan(0, $read);
    }

    #[Test]
    public function any_vocalink_page_gives_links_on_vocalinks_site_or_none(): void
    {
        $directory = sys_get_temp_dir().'/bank-random-'.bin2hex(random_bytes(6));
        mkdir($directory);
        $good = '<html><a href="/media/a/valacdos.txt">w</a> <A HREF=\'/media/b/SCSUBTAB.txt\'>s</A><a href="https://www.vocalink.com/x.pdf">p</a></html>';
        $files = [(string) file_get_contents(self::E2E.'/data/modulus/valacdos.txt'), (string) file_get_contents(self::E2E.'/data/modulus/scsubtab.txt')];
        try {
            $read = $this->repeat(fn () => $this->damageText($good), function (string $page) use ($directory, $files): bool {
                $fetched = [];
                $updater = new VocalinkUpdater($directory, function (string $url) use ($page, $files, &$fetched): string {
                    $fetched[] = $url;
                    if ($url === VocalinkUpdater::PAGE) {
                        return $page;
                    }
                    if (! str_starts_with($url, 'https://www.vocalink.com/')) {
                        throw new RuntimeException("fetched {$url}");
                    }

                    return str_contains(strtolower($url), 'valacdos') ? $files[0] : $files[1];
                });
                @unlink($directory.'/vocalink.json');
                try {
                    $updater->run();
                } catch (UpdateFailed) {
                    return false;
                }

                return true;
            });
        } finally {
            array_map(unlink(...), glob($directory.'/{,.}*.json', GLOB_BRACE) ?: []);
            rmdir($directory);
        }
        $this->assertGreaterThan(0, $read);
    }

    private function check(string $kind, string $input): Answer
    {
        return match ($kind) {
            'iban' => Iban::check($input),
            'bic' => Bic::check($input),
            default => Routing::check($kind, $input),
        };
    }

    private function assertPromises(string $kind, string $input, Answer $answer): void
    {
        $broken = fn (string $why) => throw new RuntimeException("{$why}: ".json_encode($answer->toArray()));
        json_encode($answer, JSON_THROW_ON_ERROR);
        if ($answer->valid && (! $answer->complete || ! $answer->canComplete || $answer->reason !== null || $answer->confidence === null)) {
            $broken('valid, but not complete, or with a reason');
        }
        if (! $answer->canComplete && $answer->reason === null) {
            $broken("can't complete, without a reason");
        }
        if ($answer->complete && ! $answer->valid && $answer->canComplete) {
            $broken('complete and not valid, but can still complete');
        }
        if (preg_match('/\s/u', $answer->electronic)) {
            $broken('white space in the electronic form');
        }
        if (! $answer->valid) {
            return;
        }
        // The formatted and electronic forms check the same, and every start of a valid input can
        // still complete.
        foreach ([$answer->formatted, $answer->electronic] as $again) {
            $other = $this->check($kind, $again);
            if (! $other->valid || $other->electronic !== $answer->electronic) {
                $broken("{$again} doesn't check the same");
            }
        }
        for ($n = 1; $n < strlen($answer->electronic); $n++) {
            $start = $this->check($kind, substr($answer->electronic, 0, $n));
            if (! $start->canComplete) {
                $broken("the first {$n} characters can't complete");
            }
        }
    }

    /**
     * Runs $try on damaged inputs for FUZZ_SECONDS (1 by default).
     *
     * @template T
     *
     * @param  callable(): T  $make
     * @param  callable(T): bool  $try
     * @return int how many inputs $try said were good
     */
    private function repeat(callable $make, callable $try): int
    {
        $end = microtime(true) + (float) (getenv('FUZZ_SECONDS') ?: 1);
        $runs = $good = 0;
        while (microtime(true) < $end) {
            $input = $make();
            try {
                $good += (int) $try($input);
            } catch (Throwable $e) {
                $this->fail("{$e->getMessage()} at {$e->getFile()}:{$e->getLine()}\nFUZZ_SEED={$this->seed}, input {$runs}: ".substr(var_export($input, true), 0, 400));
            }
            $runs++;
        }
        if (getenv('FUZZ_SECONDS')) {
            fwrite(STDERR, "\n{$this->name()}: ".number_format($runs).' inputs, '.number_format($good)." good, FUZZ_SEED={$this->seed}\n");
        }

        return $good;
    }

    /**
     * Text a user might type, or a file might hold: a few characters changed, added or taken out.
     */
    private function damageText(string $text): string
    {
        $pieces = [' ', '-', "\u{a0}", "\u{2028}", "\t", "\n", "\r\n", '0', '9', 'A', 'z', 'é', 'ß', 'İ', "\u{ff10}", '٣', "\0", '.', '/', '..', '"', "'", '<', '>', '&amp;', '=', 'href=', '//', 'https://', 'www.vocalink.com', 'MOD11', 'DBLAL', '-1', '999', '15', '  ', '9999999', '%2e'];
        for ($i = $this->random->getInt(0, 4); $i > 0; $i--) {
            $at = $text === '' ? 0 : $this->random->getInt(0, strlen($text));
            $text = match ($this->random->getInt(0, 5)) {
                0 => substr($text, 0, $at),
                1 => substr_replace($text, $this->pick($pieces), $at, 0),
                2 => substr_replace($text, $this->pick($pieces), $at, 1),
                3 => substr_replace($text, '', $at, $this->random->getInt(1, 6)),
                4 => substr_replace($text, $this->random->getBytes(1), $at, 1),
                5 => substr_replace($text, (string) $this->random->getInt(0, 9), $at, 1),
            };
        }

        return $text;
    }

    /**
     * Bytes with a few changed, added or cut, as a damaged download would be.
     */
    private function damageBytes(string $bytes): string
    {
        for ($i = $this->random->getInt(1, 4); $i > 0 && $bytes !== ''; $i--) {
            $at = $this->random->getInt(0, strlen($bytes) - 1);
            $bytes = match ($this->random->getInt(0, 4)) {
                0 => substr($bytes, 0, $at),
                1 => substr_replace($bytes, $this->random->getBytes($this->random->getInt(1, 8)), $at, 0),
                2 => substr_replace($bytes, $this->random->getBytes(1), $at, 1),
                3 => substr_replace($bytes, '', $at, $this->random->getInt(1, 600)),
                4 => substr_replace($bytes, $this->pick(['/', '..', './', '../', '7', '0', '5', "\0", '"', '{', '}', '-', '9']), $at, 1),
            };
        }

        return $bytes;
    }

    /**
     * @template T
     *
     * @param  list<T>  $choices
     * @return T
     */
    private function pick(array $choices): mixed
    {
        return $choices[$this->random->getInt(0, count($choices) - 1)];
    }
}
