<?php

namespace Outafrica\Bank\Tests;

use Orchestra\Testbench\TestCase as Orchestra;
use Outafrica\Bank\BankServiceProvider;

abstract class TestCase extends Orchestra
{
    protected function getPackageProviders($app): array
    {
        return [BankServiceProvider::class];
    }
}
