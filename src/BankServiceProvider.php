<?php

namespace Outafrica\Bank;

use Illuminate\Support\ServiceProvider;
use Outafrica\Bank\Console\UpdateCommand;

class BankServiceProvider extends ServiceProvider
{
    public function register(): void
    {
        $this->mergeConfigFrom(__DIR__.'/../config/bank.php', 'bank');
    }

    public function boot(): void
    {
        $path = config('bank.path');
        Data::useDirectory(is_string($path) && $path !== '' ? $path : null);

        if ($this->app->runningInConsole()) {
            $this->commands([UpdateCommand::class]);
            $this->publishes([__DIR__.'/../config/bank.php' => config_path('bank.php')], 'bank-config');
        }
    }
}
