<?php

namespace Outafrica\Bank\Facades;

use Illuminate\Support\Facades\Facade;

/**
 * @method static \Outafrica\Bank\Answer iban(string $input)
 * @method static \Outafrica\Bank\Answer bic(string $input)
 * @method static \Outafrica\Bank\Answer routing(string $scheme, string $input)
 * @method static list<string> schemes()
 * @method static list<\Outafrica\Bank\Requirement>|null requirements(string $country)
 * @method static list<\Outafrica\Bank\Requirement>|null collectionRequirements(string $country)
 * @method static string|null dataDate()
 *
 * @see \Outafrica\Bank\Bank
 */
class Bank extends Facade
{
    protected static function getFacadeAccessor(): string
    {
        return \Outafrica\Bank\Bank::class;
    }
}
