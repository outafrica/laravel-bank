<?php

namespace Outafrica\Bank;

/**
 * Reads the regular files of a tar archive (ustar or GNU), and refuses anything else.
 *
 * @internal
 */
final class Tar
{
    /**
     * @return array<string, string> each file's contents by its path, without a leading ./
     *
     * @throws UpdateFailed
     */
    public static function files(string $tar): array
    {
        $files = [];
        $offset = 0;
        $length = strlen($tar);
        while ($offset + 512 <= $length) {
            $header = substr($tar, $offset, 512);
            if (trim($header, "\0") === '') {
                break;
            }
            $sum = self::octal(substr($header, 148, 8));
            $computed = array_sum(array_map(ord(...), str_split(substr($header, 0, 148).'        '.substr($header, 156))));
            if ($sum !== $computed) {
                throw new UpdateFailed('The archive has a damaged header');
            }
            $name = rtrim(substr($header, 0, 100), "\0");
            if (substr($header, 257, 5) === 'ustar') {
                $prefix = rtrim(substr($header, 345, 155), "\0");
                $name = $prefix === '' ? $name : $prefix.'/'.$name;
            }
            $size = self::octal(substr($header, 124, 12));
            $type = $header[156];
            $offset += 512;
            if ($size < 0 || $offset + $size > $length) {
                throw new UpdateFailed('The archive is cut short');
            }
            $path = str_starts_with($name, './') ? substr($name, 2) : $name;
            if ($type === '5') {
                $path = rtrim($path, '/');
                if ($path !== '.' && $path !== '' && ! Data::safePath($path)) {
                    throw new UpdateFailed("The archive has a folder named {$name}");
                }
            } elseif ($type === '0' || $type === "\0") {
                if (! Data::safePath($path) || isset($files[$path])) {
                    throw new UpdateFailed("The archive has a file named {$name}");
                }
                $files[$path] = substr($tar, $offset, $size);
            } else {
                throw new UpdateFailed("The archive has {$name}, which is not a file or a folder");
            }
            $offset += (int) ceil($size / 512) * 512;
        }

        return $files;
    }

    /**
     * A header's octal number, or -1 when the field holds anything else.
     */
    private static function octal(string $field): int
    {
        $digits = trim($field, " \0");

        return preg_match('/^[0-7]{1,11}\z/', $digits) ? (int) octdec($digits) : -1;
    }
}
