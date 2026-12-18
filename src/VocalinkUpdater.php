<?php

namespace Outafrica\Bank;

use Closure;

/**
 * Fetches Vocalink's modulus checking files from Vocalink's own site into the bank data directory,
 * as docs/uk-modulus.md says. On any failure the copy held before stays as it was.
 */
final class VocalinkUpdater
{
    public const PAGE = 'https://www.vocalink.com/tools/modulus-checking/';

    private const SITE = 'https://www.vocalink.com';

    /** The share of the copy's lines a new weight table must keep. */
    private const KEEP = 0.9;

    /** @var Closure(string): string */
    private Closure $fetch;

    /**
     * @param  (Closure(string): string)|null  $fetch  gets a URL's body, or throws; for tests
     */
    public function __construct(private readonly string $directory, ?Closure $fetch = null)
    {
        $this->fetch = $fetch ?? fn (string $url) => Updater::download($url, Modulus::MAX_FILE);
    }

    /**
     * @throws UpdateFailed
     */
    public function run(): VocalinkUpdated
    {
        $page = $this->get(self::PAGE);
        $tableUrl = self::link($page, 'valacdos.txt');
        $substitutesUrl = self::link($page, 'scsubtab.txt');
        $table = $this->get($tableUrl);
        $substitutes = $this->get($substitutesUrl);
        $rules = Modulus::parseRules($table) ?? throw new UpdateFailed("{$tableUrl} doesn't read as a weight table");
        Modulus::parseSubstitutes($substitutes) ?? throw new UpdateFailed("{$substitutesUrl} doesn't read as a substitution table");

        $held = Modulus::downloaded($this->directory);
        if ($held !== null && count($rules) < self::KEEP * count($held['rules'])) {
            throw new UpdateFailed('The new weight table has '.count($rules).' lines, under 90% of the copy\'s');
        }

        $date = Data::today()->format('Y-m-d');
        $json = json_encode([
            'format' => 1,
            'date' => $date,
            'valacdos_url' => $tableUrl,
            'scsubtab_url' => $substitutesUrl,
            'valacdos' => $table,
            'scsubtab' => $substitutes,
        ], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR)."\n";
        if (! is_dir($this->directory) && ! @mkdir($this->directory, 0o755, true) && ! is_dir($this->directory)) {
            throw new UpdateFailed("Can't make {$this->directory}");
        }
        $temp = $this->directory.'/.vocalink-'.bin2hex(random_bytes(6)).'.json';
        if (@file_put_contents($temp, $json) !== strlen($json) || ! @rename($temp, $this->directory.'/vocalink.json')) {
            @unlink($temp);
            throw new UpdateFailed("Can't write {$this->directory}/vocalink.json");
        }
        Modulus::forget();

        return new VocalinkUpdated(
            updated: $held === null || $held['valacdos'] !== $table || $held['scsubtab'] !== $substitutes,
            date: $date,
            previous: $held['date'] ?? null,
        );
    }

    /**
     * The one link on the page to a file of this name, on Vocalink's own site.
     *
     * @throws UpdateFailed
     */
    private static function link(string $page, string $name): string
    {
        preg_match_all('/href\s*=\s*(?:"([^"]*)"|\'([^\']*)\')/i', $page, $matches, PREG_SET_ORDER);
        $links = [];
        foreach ($matches as $match) {
            $href = html_entity_decode(($match[1] ?? '') !== '' ? $match[1] : ($match[2] ?? ''), ENT_QUOTES | ENT_HTML5);
            $path = (string) parse_url($href, PHP_URL_PATH);
            if (strtolower(basename($path)) !== $name) {
                continue;
            }
            if (str_starts_with($href, '/') && ! str_starts_with($href, '//')) {
                $href = self::SITE.$href;
            }
            if (! str_starts_with($href, self::SITE.'/') || ! preg_match('/^[\x21-\x7e]+\z/', $href)) {
                throw new UpdateFailed("The link to {$name} isn't on ".self::SITE.": {$href}");
            }
            $links[$href] = true;
        }
        if (count($links) !== 1) {
            throw new UpdateFailed('The page has '.count($links)." links to {$name}, not one");
        }

        return (string) array_key_first($links);
    }

    /**
     * @throws UpdateFailed
     */
    private function get(string $url): string
    {
        try {
            return ($this->fetch)($url);
        } catch (UpdateFailed $e) {
            throw $e;
        } catch (\Throwable $e) {
            throw new UpdateFailed("Can't fetch {$url}: {$e->getMessage()}");
        }
    }
}
