<?php

return [
    // Where `php artisan bank:update` keeps the bank data it fetches. Until it has run, the data
    // shipped with the package is used.
    'path' => env('BANK_DATA_PATH', storage_path('app/bank')),
];
