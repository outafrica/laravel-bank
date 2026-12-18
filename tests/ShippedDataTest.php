<?php

namespace Outafrica\Bank\Tests;

use Outafrica\Bank\Data;
use Outafrica\Bank\Iban;
use PHPUnit\Framework\Attributes\Test;

/**
 * Run by the release workflow, with SHIPPED_DATA_DATE set, once it has put the newest data
 * release in data/bank. The repository's data/bank is empty, so elsewhere it is skipped.
 */
class ShippedDataTest extends TestCase
{
    #[Test]
    public function the_shipped_data_verifies_with_the_pinned_keys_and_is_used(): void
    {
        $date = getenv('SHIPPED_DATA_DATE');
        if (! is_string($date) || $date === '') {
            $this->markTestSkipped('Only when a release ships data.');
        }
        Data::testWith();
        Data::useDirectory(null);

        $manifest = Data::verifiedManifest(Data::shippedFolder(), Data::keys());
        $this->assertNotNull($manifest, 'The shipped manifest verifies with the pinned monthly key');
        $this->assertSame($date, $manifest['date']);
        foreach ($manifest['files'] as $path => $digest) {
            $contents = @file_get_contents(Data::shippedFolder().'/'.$path);
            $this->assertIsString($contents, "{$path} is shipped");
            $this->assertTrue(hash_equals($digest, hash('sha256', $contents)), "{$path} matches the manifest");
        }
        $this->assertSame($date, Data::date());
        $this->assertSame('bank', Iban::check('DE89 3704 0044 0532 0130 00')->confidence?->value);
    }
}
