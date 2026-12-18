<?php

namespace Outafrica\Bank;

use Closure;
use DateTimeImmutable;
use DateTimeZone;

/**
 * The bank data in use: the newer of the data shipped in data/bank and the data an update keeps in
 * the app's directory. Every file is checked against the signed manifest before it is used. See
 * docs/data-file.md.
 */
final class Data
{
    /** Data older than this many days is stale. */
    public const STALE_DAYS = 45;

    /** How often, in seconds, a long-running process looks for data a newer update kept. */
    private const RECHECK = 60;

    private static ?string $directory = null;

    private static ?string $shipped = null;

    /** @var array{monthly: string, offline: string}|null */
    private static ?array $keys = null;

    private static ?Closure $today = null;

    /** @var array{folder: string, manifest: array<string, mixed>, files: array<string, array<string, mixed>|null>}|null */
    private static ?array $current = null;

    private static int $checkedAt = 0;

    private static bool $loaded = false;

    /**
     * Where the app keeps the data an update fetches; null for the shipped data only.
     */
    public static function useDirectory(?string $directory): void
    {
        self::$directory = $directory;
        self::forget();
    }

    public static function directory(): ?string
    {
        return self::$directory;
    }

    /**
     * The date of the data in use, or null if there is none.
     */
    public static function date(): ?string
    {
        $manifest = self::current()['manifest'] ?? null;

        return is_string($manifest['date'] ?? null) ? $manifest['date'] : null;
    }

    /**
     * Adds the bank, the source, the confidence and any warning the data gives to a check's answer.
     *
     * @internal
     */
    public static function fill(Answer $answer): Answer
    {
        if ($answer->scheme === 'bic') {
            return $answer->valid ? self::fillBic($answer) : $answer;
        }
        if (! $answer->canComplete || $answer->country === null || self::current() === null) {
            return $answer;
        }
        $list = self::file("banks/{$answer->country}.json");
        $at = $list['code_at'][$answer->scheme] ?? null;
        if (! is_array($at) || strlen($answer->electronic) < $at[0] + $at[1]) {
            return $answer;
        }
        $entry = $list['banks'][substr($answer->electronic, $at[0], $at[1])] ?? null;
        $source = self::source($list);
        if (is_array($entry)) {
            return self::with($answer, $answer->valid ? Confidence::Bank : null, new BankDetails(
                $entry['name'] ?? null, $entry['bic'] ?? null, null, null, $entry['city'] ?? null,
            ), $source);
        }
        if (! $answer->valid) {
            return $answer;
        }

        // The bank may be newer than the list: still valid, with a warning.
        return self::with($answer, Confidence::Format, null, $source, [...$answer->warnings, Warning::BankNotListed]);
    }

    private static function fillBic(Answer $answer): Answer
    {
        if (self::current() === null) {
            return $answer;
        }
        $bic = str_pad($answer->electronic, 11, 'X');
        $list = self::file('bics/'.substr($bic, 4, 2).'.json');
        $entry = $list['bics'][$bic] ?? null;
        if (! is_array($entry)) {
            // GLEIF lists only BICs that have an LEI, so a missing one says nothing.
            return $answer;
        }

        return self::with($answer, Confidence::Bank, new BankDetails(
            $entry['name'] ?? null, $bic, null, $entry['address'] ?? null, $entry['city'] ?? null,
        ), self::source($list));
    }

    /**
     * @param  list<Warning>|null  $warnings
     */
    private static function with(Answer $answer, ?Confidence $confidence, ?BankDetails $bank, ?Source $source, ?array $warnings = null): Answer
    {
        return new Answer(
            scheme: $answer->scheme,
            valid: $answer->valid,
            complete: $answer->complete,
            canComplete: $answer->canComplete,
            expectedLength: $answer->expectedLength,
            formatted: $answer->formatted,
            electronic: $answer->electronic,
            country: $answer->country,
            confidence: $confidence,
            bank: $bank,
            source: $source,
            stale: $source !== null && self::stale($source->date),
            reason: $answer->reason,
            warnings: $warnings ?? $answer->warnings,
        );
    }

    /**
     * @param  array<string, mixed>|null  $list
     */
    private static function source(?array $list): ?Source
    {
        if ($list === null || ! is_string($list['source'] ?? null) || ! is_string($list['date'] ?? null)) {
            return null;
        }
        $sources = self::current()['manifest']['sources'] ?? [];
        foreach (is_array($sources) ? $sources : [] as $source) {
            if (is_array($source) && ($source['id'] ?? null) === $list['source'] && is_string($source['name'] ?? null)) {
                return new Source($source['name'], $list['date']);
            }
        }

        return null;
    }

    /**
     * Whether data of this date is stale today.
     *
     * @internal
     */
    public static function stale(string $date): bool
    {
        $today = self::today();
        $then = DateTimeImmutable::createFromFormat('!Y-m-d', $date, new DateTimeZone('UTC'));

        return $then === false || $then->modify('+'.self::STALE_DAYS.' days') < $today;
    }

    /**
     * Today in UTC, or the day a test says.
     *
     * @internal
     */
    public static function today(): DateTimeImmutable
    {
        return self::$today !== null ? (self::$today)() : new DateTimeImmutable('today', new DateTimeZone('UTC'));
    }

    /**
     * A file of the data in use, checked against the manifest; null if the data has no such file.
     *
     * @return array<string, mixed>|null
     */
    private static function file(string $path): ?array
    {
        $current = self::current();
        if ($current === null) {
            return null;
        }
        if (array_key_exists($path, $current['files'])) {
            return $current['files'][$path];
        }
        $files = $current['manifest']['files'] ?? [];
        $digest = is_array($files) ? ($files[$path] ?? null) : null;
        $contents = is_string($digest) ? @file_get_contents($current['folder'].'/'.$path) : false;
        $decoded = is_string($contents) && hash_equals($digest, hash('sha256', $contents)) ? json_decode($contents, true) : null;
        $file = is_array($decoded) ? $decoded : null;
        if (self::$current !== null) {
            self::$current['files'][$path] = $file;
        }

        return $file;
    }

    /**
     * @return array{folder: string, manifest: array<string, mixed>, files: array<string, array<string, mixed>|null>}|null
     */
    private static function current(): ?array
    {
        if (self::$loaded && time() - self::$checkedAt < self::RECHECK) {
            return self::$current;
        }
        $shipped = self::shippedFolder();
        $refreshed = self::$directory !== null ? self::refreshedFolder(self::$directory) : null;
        $best = null;
        foreach ([$shipped, $refreshed] as $folder) {
            $manifest = $folder !== null ? self::verifiedManifest($folder, self::keys()) : null;
            if ($manifest !== null && ($best === null || $manifest['date'] > $best['manifest']['date'])) {
                $best = ['folder' => $folder, 'manifest' => $manifest, 'files' => []];
            }
        }
        if ($best === null || self::$current === null || $best['folder'] !== self::$current['folder'] || $best['manifest'] !== self::$current['manifest']) {
            self::$current = $best;
        }
        self::$loaded = true;
        self::$checkedAt = time();

        return self::$current;
    }

    /**
     * The folder of the data shipped with the package.
     *
     * @internal
     */
    public static function shippedFolder(): string
    {
        return self::$shipped ?? __DIR__.'/../data/bank';
    }

    /**
     * The folder the file `current` names in an update's directory, if it names one.
     *
     * @internal
     */
    public static function refreshedFolder(string $directory): ?string
    {
        $name = @file_get_contents($directory.'/current');

        return is_string($name) && preg_match('/^data-\d{4}\.\d{2}\.\d{2}\z/', trim($name)) ? $directory.'/'.trim($name) : null;
    }

    /**
     * The folder's manifest, if its signature is good (directly, or through a key change in the
     * folder that the offline key signed) and its format is 2.
     *
     * @internal
     *
     * @param  array{monthly: string, offline: string}  $keys
     * @return array{date: string, files: array<string, string>, format: int, sources: list<array<string, mixed>>}|null
     */
    public static function verifiedManifest(string $folder, array $keys): ?array
    {
        $manifest = @file_get_contents($folder.'/manifest.json');
        $signature = @file_get_contents($folder.'/manifest.json.sig');
        if (! is_string($manifest) || ! is_string($signature)) {
            return null;
        }
        $change = @file_get_contents($folder.'/key-change.json');
        $changeSignature = @file_get_contents($folder.'/key-change.json.sig');

        return self::checkManifest($manifest, $signature, is_string($change) && is_string($changeSignature) ? [$change, $changeSignature] : null, $keys);
    }

    /**
     * @internal
     *
     * @param  array{0: string, 1: string}|null  $keyChange  key-change.json and its signature
     * @param  array{monthly: string, offline: string}  $keys
     * @return array{date: string, files: array<string, string>, format: int, sources: list<array<string, mixed>>}|null
     */
    public static function checkManifest(string $manifest, string $signature, ?array $keyChange, array $keys): ?array
    {
        $good = self::verify($manifest, $signature, $keys['monthly']);
        if (! $good && $keyChange !== null) {
            $newKey = self::keyChange($keyChange[0], $keyChange[1], $keys);
            $good = $newKey !== null && self::verify($manifest, $signature, $newKey);
        }
        if (! $good) {
            return null;
        }
        $decoded = json_decode($manifest, true);
        if (! is_array($decoded) || ($decoded['format'] ?? null) !== 2 || ! is_string($decoded['date'] ?? null)
            || ! preg_match('/^(\d{4})-(\d{2})-(\d{2})\z/', $decoded['date'], $day) || ! checkdate((int) $day[2], (int) $day[3], (int) $day[1]) || ! is_array($decoded['files'] ?? null) || ! is_array($decoded['sources'] ?? null)) {
            return null;
        }
        foreach ($decoded['files'] as $path => $digest) {
            if (! is_string($path) || ! is_string($digest) || ! self::safePath($path)) {
                return null;
            }
        }

        /** @var array{date: string, files: array<string, string>, format: int, sources: list<array<string, mixed>>} */
        return $decoded;
    }

    /**
     * The new monthly key a key change names, if the offline key signed it and it retires the
     * monthly key pinned in the package.
     *
     * @param  array{monthly: string, offline: string}  $keys
     */
    private static function keyChange(string $change, string $signature, array $keys): ?string
    {
        if (! self::verify($change, $signature, $keys['offline'])) {
            return null;
        }
        $decoded = json_decode($change, true);

        return is_array($decoded) && ($decoded['format'] ?? null) === 1 && ($decoded['retires'] ?? null) === $keys['monthly'] && is_string($decoded['new'] ?? null)
            ? $decoded['new']
            : null;
    }

    private static function verify(string $message, string $signature, string $key): bool
    {
        $public = base64_decode($key, true);
        if ($public === false || strlen($public) !== SODIUM_CRYPTO_SIGN_PUBLICKEYBYTES || strlen($signature) !== SODIUM_CRYPTO_SIGN_BYTES) {
            return false;
        }

        return sodium_crypto_sign_verify_detached($signature, $message, $public);
    }

    /**
     * A relative path with no empty, '.' or '..' part.
     *
     * @internal
     */
    public static function safePath(string $path): bool
    {
        foreach (explode('/', $path) as $part) {
            if ($part === '' || $part === '.' || $part === '..' || str_contains($part, '\\') || str_contains($part, "\0")) {
                return false;
            }
        }

        return true;
    }

    /**
     * The pinned public keys.
     *
     * @internal
     *
     * @return array{monthly: string, offline: string}
     */
    public static function keys(): array
    {
        if (self::$keys === null) {
            /** @var array{monthly: string, offline: string} $keys */
            $keys = json_decode((string) file_get_contents(__DIR__.'/../data/keys.json'), true);
            self::$keys = $keys;
        }

        return self::$keys;
    }

    /**
     * For tests: other keys, another shipped folder and a fixed today. Null puts each back.
     *
     * @internal
     *
     * @param  array{monthly: string, offline: string}|null  $keys
     */
    public static function testWith(?array $keys = null, ?string $shipped = null, ?string $today = null): void
    {
        self::$keys = $keys;
        self::$shipped = $shipped;
        self::$today = $today === null ? null : fn () => new DateTimeImmutable($today, new DateTimeZone('UTC'));
        self::forget();
    }

    /**
     * Drops what was loaded, so the next check loads the data again.
     *
     * @internal
     */
    public static function forget(): void
    {
        self::$current = null;
        self::$loaded = false;
        self::$checkedAt = 0;
        Modulus::forget();
    }
}
