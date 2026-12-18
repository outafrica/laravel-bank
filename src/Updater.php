<?php

namespace Outafrica\Bank;

use Closure;

/**
 * Fetches the newest signed data release into a directory, as docs/data-file.md says. On any
 * failure the data held before stays as it was.
 */
final class Updater
{
    public const RELEASES = 'https://api.github.com/repos/outafrica/laravel-bank/releases?per_page=30';

    public const DOWNLOADS = 'https://github.com/outafrica/laravel-bank/releases/download/';

    private const MAX_DOWNLOAD = 64 * 1024 * 1024;

    private const MAX_UNPACKED = 512 * 1024 * 1024;

    /** @var Closure(string): string */
    private Closure $fetch;

    /** @var array{monthly: string, offline: string} */
    private array $keys;

    /**
     * @param  (Closure(string): string)|null  $fetch  gets a URL's body, or throws; for tests
     * @param  array{monthly: string, offline: string}|null  $keys  for tests
     */
    public function __construct(private readonly string $directory, ?Closure $fetch = null, ?array $keys = null)
    {
        $this->fetch = $fetch ?? self::download(...);
        $this->keys = $keys ?? Data::keys();
    }

    /**
     * @throws UpdateFailed
     */
    public function run(): Updated
    {
        $previous = $this->dateInUse();
        $tag = $this->newestTag();
        $date = str_replace('.', '-', substr($tag['name'], 5));
        if ($previous !== null && $date <= $previous) {
            return new Updated(false, $previous, $previous);
        }

        $base = self::DOWNLOADS.$tag['name'].'/';
        $manifest = $this->get($base.'manifest.json');
        $signature = $this->get($base.'manifest.json.sig');
        $keyChange = in_array('key-change.json', $tag['assets'], true) && in_array('key-change.json.sig', $tag['assets'], true)
            ? [$this->get($base.'key-change.json'), $this->get($base.'key-change.json.sig')]
            : null;
        $checked = Data::checkManifest($manifest, $signature, $keyChange, $this->keys)
            ?? throw new UpdateFailed("The manifest of {$tag['name']} doesn't verify, or isn't format 2");
        if ($checked['date'] !== $date) {
            throw new UpdateFailed("The manifest of {$tag['name']} is dated {$checked['date']}");
        }

        $files = $this->unpack($this->get($base.'bank-data.tar.gz'), $manifest, $checked['files']);
        $files['manifest.json.sig'] = $signature;
        if ($keyChange !== null) {
            [$files['key-change.json'], $files['key-change.json.sig']] = $keyChange;
        }
        $this->keep('data-'.str_replace('-', '.', $date), $files);
        Data::forget();

        return new Updated(true, $date, $previous);
    }

    /**
     * The newer of the shipped data's date and the directory's.
     */
    private function dateInUse(): ?string
    {
        $dates = [];
        foreach ([Data::shippedFolder(), Data::refreshedFolder($this->directory)] as $folder) {
            if ($folder !== null && ($manifest = Data::verifiedManifest($folder, $this->keys)) !== null) {
                $dates[] = $manifest['date'];
            }
        }

        return $dates === [] ? null : max($dates);
    }

    /**
     * @return array{name: string, assets: list<string>}
     */
    private function newestTag(): array
    {
        $releases = json_decode($this->get(self::RELEASES), true);
        $newest = null;
        foreach (is_array($releases) ? $releases : [] as $release) {
            $name = is_array($release) ? ($release['tag_name'] ?? null) : null;
            if (! is_string($name) || ! preg_match('/^data-\d{4}\.\d{2}\.\d{2}\z/', $name) || ($release['draft'] ?? true) !== false || ($release['prerelease'] ?? true) !== false) {
                continue;
            }
            if ($newest === null || $name > $newest['name']) {
                $assets = [];
                foreach (is_array($release['assets'] ?? null) ? $release['assets'] : [] as $asset) {
                    if (is_array($asset) && is_string($asset['name'] ?? null)) {
                        $assets[] = $asset['name'];
                    }
                }
                $newest = ['name' => $name, 'assets' => $assets];
            }
        }

        return $newest ?? throw new UpdateFailed('There is no data release');
    }

    /**
     * The archive's files, each checked against the manifest.
     *
     * @param  array<string, string>  $digests
     * @return array<string, string>
     */
    private function unpack(string $archive, string $manifest, array $digests): array
    {
        $tar = @gzdecode($archive, self::MAX_UNPACKED);
        if ($tar === false) {
            throw new UpdateFailed('The archive is not gzip, or unpacks to more than 512 MiB');
        }
        $files = Tar::files($tar);
        if (($files['manifest.json'] ?? null) !== $manifest) {
            throw new UpdateFailed('The manifest in the archive is not the one signed');
        }
        foreach ($files as $path => $contents) {
            if ($path !== 'manifest.json' && ! hash_equals($digests[$path] ?? '', hash('sha256', $contents))) {
                throw new UpdateFailed("{$path} is not in the manifest, or doesn't match its SHA-256");
            }
        }
        foreach (array_keys($digests) as $path) {
            if (! isset($files[$path])) {
                throw new UpdateFailed("{$path} is missing from the archive");
            }
        }

        return $files;
    }

    /**
     * Writes the files to a new folder, renames it into place, then points `current` at it.
     *
     * @param  array<string, string>  $files
     */
    private function keep(string $name, array $files): void
    {
        if (! is_dir($this->directory) && ! @mkdir($this->directory, 0755, true) && ! is_dir($this->directory)) {
            throw new UpdateFailed("Can't make {$this->directory}");
        }
        $incoming = $this->directory.'/.incoming-'.bin2hex(random_bytes(8));
        try {
            foreach ($files as $path => $contents) {
                $target = $incoming.'/'.$path;
                if ((! is_dir(dirname($target)) && ! @mkdir(dirname($target), 0755, true)) || @file_put_contents($target, $contents) !== strlen($contents)) {
                    throw new UpdateFailed("Can't write {$target}");
                }
            }
            $folder = $this->directory.'/'.$name;
            if (is_dir($folder)) {
                self::remove($folder);
            }
            if (! @rename($incoming, $folder)) {
                throw new UpdateFailed("Can't move the data into {$folder}");
            }
            $pointer = $this->directory.'/.current-'.bin2hex(random_bytes(8));
            if (@file_put_contents($pointer, $name."\n") === false || ! @rename($pointer, $this->directory.'/current')) {
                @unlink($pointer);
                throw new UpdateFailed("Can't point {$this->directory}/current at {$name}");
            }
        } finally {
            if (is_dir($incoming)) {
                self::remove($incoming);
            }
        }

        // Keep the folder before, and remove the rest.
        $folders = glob($this->directory.'/data-*', GLOB_ONLYDIR) ?: [];
        rsort($folders);
        foreach (array_slice(array_values(array_filter($folders, fn ($f) => basename($f) !== $name && basename($f) < $name)), 1) as $old) {
            self::remove($old);
        }
    }

    private function get(string $url): string
    {
        try {
            return ($this->fetch)($url);
        } catch (UpdateFailed $e) {
            throw $e;
        } catch (\Throwable $e) {
            throw new UpdateFailed("Can't fetch {$url}: {$e->getMessage()}", previous: $e);
        }
    }

    /**
     * A URL's body, refused when larger than $limit bytes.
     *
     * @internal
     *
     * @throws UpdateFailed
     */
    public static function download(string $url, int $limit = self::MAX_DOWNLOAD): string
    {
        $context = stream_context_create(['http' => [
            'header' => "User-Agent: outafrica-laravel-bank\r\nAccept: application/vnd.github+json, application/octet-stream, */*;q=0.8\r\n",
            'timeout' => 60,
            'follow_location' => 1,
            'ignore_errors' => true,
        ]]);
        $stream = @fopen($url, 'rb', false, $context);
        if ($stream === false) {
            throw new UpdateFailed("Can't fetch {$url}");
        }
        try {
            $body = stream_get_contents($stream, $limit + 1);
            $headers = stream_get_meta_data($stream)['wrapper_data'] ?? [];
        } finally {
            fclose($stream);
        }
        $status = null;
        foreach (is_array($headers) ? $headers : [] as $header) {
            if (is_string($header) && preg_match('#^HTTP/\S+ (\d{3})#', $header, $m)) {
                $status = (int) $m[1];
            }
        }
        if ($status !== 200 || $body === false) {
            throw new UpdateFailed("{$url} answered ".($status ?? 'nothing'));
        }
        if (strlen($body) > $limit) {
            throw new UpdateFailed("{$url} is larger than ".intdiv($limit, 1024 * 1024).' MiB');
        }

        return $body;
    }

    private static function remove(string $path): void
    {
        if (is_dir($path) && ! is_link($path)) {
            foreach (scandir($path) ?: [] as $entry) {
                if ($entry !== '.' && $entry !== '..') {
                    self::remove($path.'/'.$entry);
                }
            }
            @rmdir($path);
        } else {
            @unlink($path);
        }
    }
}
