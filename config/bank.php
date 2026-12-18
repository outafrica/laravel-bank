<?php

return [
    // Where `php artisan bank:update` keeps the bank data it fetches. Until it has run, the data
    // shipped with the package is used.
    'path' => env('BANK_DATA_PATH', storage_path('app/bank')),

    'sources' => [
        // Vocalink's UK modulus checking files, which this package may not pass on. `bank:update`
        // fetches them from Vocalink into `path`. You can also keep your own copy: a folder with
        // valacdos.txt and scsubtab.txt as Vocalink publishes them. The newer copy is used.
        'vocalink' => [
            'path' => env('BANK_VOCALINK_PATH'),
        ],
    ],
];
