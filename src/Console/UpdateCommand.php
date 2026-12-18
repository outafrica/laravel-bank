<?php

namespace Outafrica\Bank\Console;

use Illuminate\Console\Command;
use Outafrica\Bank\Data;
use Outafrica\Bank\Updated;
use Outafrica\Bank\UpdateFailed;
use Outafrica\Bank\Updater;

class UpdateCommand extends Command
{
    protected $signature = 'bank:update';

    protected $description = 'Fetch the newest signed bank data, keeping the data held now if anything fails';

    public function handle(): int
    {
        $directory = Data::directory();
        if ($directory === null) {
            $this->error('Set bank.path to the directory to keep the data in.');

            return self::FAILURE;
        }
        try {
            // Tests bind an Updater that fetches from the test releases.
            $updater = $this->laravel->bound(Updater::class) ? $this->laravel->make(Updater::class) : new Updater($directory);
            $updated = $updater->run();
        } catch (UpdateFailed $e) {
            $this->error("The bank data was not updated: {$e->getMessage()}");

            return self::FAILURE;
        }
        $this->info(self::describe($updated));

        return self::SUCCESS;
    }

    private static function describe(Updated $updated): string
    {
        if ($updated->updated) {
            return "Updated the bank data to {$updated->date}".($updated->previous !== null ? " from {$updated->previous}." : '.');
        }

        return "The bank data of {$updated->date} is the newest.";
    }
}
