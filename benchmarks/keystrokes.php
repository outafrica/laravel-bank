<?php

// How long a check takes, so a form can run one on every keystroke. Run it from the package:
//
//     php benchmarks/keystrokes.php

require __DIR__.'/../vendor/autoload.php';

use Outafrica\Bank\Bic;
use Outafrica\Bank\Iban;
use Outafrica\Bank\Routing;

$iban = 'GB82WEST12345698765432';
$runs = [
    'an IBAN' => fn () => Iban::check($iban),
    'an IBAN typed a key at a time (22 checks)' => function () use ($iban) {
        for ($n = 1; $n <= strlen($iban); $n++) {
            Iban::check(substr($iban, 0, $n));
        }
    },
    'a BIC' => fn () => Bic::check('DEUTDEFF500'),
    'a US routing number' => fn () => Routing::check('us_aba', '011000015'),
];

foreach ($runs as $name => $run) {
    $run();
    $times = 20_000;
    $start = hrtime(true);
    for ($i = 0; $i < $times; $i++) {
        $run();
    }
    printf("%-44s %8.2f µs\n", $name, (hrtime(true) - $start) / $times / 1000);
}
