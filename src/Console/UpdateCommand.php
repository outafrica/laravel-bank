<?php

namespace Outafrica\Bank\Console;

use Illuminate\Console\Command;
use Outafrica\Bank\Data;
use Outafrica\Bank\Updated;
use Outafrica\Bank\UpdateFailed;
use Outafrica\Bank\Updater;
use Outafrica\Bank\VocalinkUpdated;
use Outafrica\Bank\VocalinkUpdater;

class UpdateCommand extends Command
{
    protected $signature = 'bank:update';

    protected $description = 'Fetch the newest signed bank data and Vocalink\'s UK modulus files, keeping what is held now if anything fails';

    public function handle(): int
    {
        $directory = Data::directory();
        if ($directory === null) {
            $this->error('Set bank.path to the directory to keep the data in.');

            return self::FAILURE;
        }
        $ok = true;
        try {
            // Tests bind updaters that fetch from test data.
            $updater = $this->laravel->bound(Updater::class) ? $this->laravel->make(Updater::class) : new Updater($directory);
            $this->info(self::describe($updater->run()));
        } catch (UpdateFailed $e) {
            $this->error("The bank data was not updated: {$e->getMessage()}");
            $ok = false;
        }
        try {
            $vocalink = $this->laravel->bound(VocalinkUpdater::class) ? $this->laravel->make(VocalinkUpdater::class) : new VocalinkUpdater($directory);
            $this->info(self::describeVocalink($vocalink->run()));
        } catch (UpdateFailed $e) {
            $this->error("Vocalink's modulus files were not updated: {$e->getMessage()}");
            $ok = false;
        }

        return $ok ? self::SUCCESS : self::FAILURE;
    }

    private static function describe(Updated $updated): string
    {
        if ($updated->updated) {
            return "Updated the bank data to {$updated->date}".($updated->previous !== null ? " from {$updated->previous}." : '.');
        }

        return "The bank data of {$updated->date} is the newest.";
    }

    private static function describeVocalink(VocalinkUpdated $updated): string
    {
        return $updated->updated
            ? "Fetched new Vocalink modulus files on {$updated->date}."
            : "Vocalink's modulus files are unchanged; checked on {$updated->date}.";
    }
}
