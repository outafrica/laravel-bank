<?php

namespace Outafrica\Bank;

use Illuminate\Support\ServiceProvider;
use Illuminate\Validation\Factory;
use Illuminate\Validation\Validator;
use InvalidArgumentException;
use Outafrica\Bank\Console\UpdateCommand;
use Outafrica\Bank\Rules\Routing as RoutingRule;

class BankServiceProvider extends ServiceProvider
{
    public function register(): void
    {
        $this->mergeConfigFrom(__DIR__.'/../config/bank.php', 'bank');
        $this->app->singleton(Bank::class);
    }

    public function boot(): void
    {
        $path = config('bank.path');
        Data::useDirectory(is_string($path) && $path !== '' ? $path : null);
        $vocalink = config('bank.sources.vocalink.path');
        Modulus::useCopy(is_string($vocalink) && $vocalink !== '' ? $vocalink : null);

        $this->loadTranslationsFrom(__DIR__.'/../lang', 'bank');
        $this->callAfterResolving('validator', fn (Factory $validator) => $this->rules($validator));

        if ($this->app->runningInConsole()) {
            $this->commands([UpdateCommand::class]);
            $this->publishes([__DIR__.'/../config/bank.php' => config_path('bank.php')], 'bank-config');
            $this->publishes([__DIR__.'/../lang' => $this->app->langPath('vendor/bank')], 'bank-lang');
        }
    }

    /**
     * The rules 'iban', 'bic' and 'routing:<scheme>'. Each fails only when the check says the
     * value isn't valid. An app's own validation.iban message, or a custom one, wins over ours.
     */
    private function rules(Factory $factory): void
    {
        $rule = fn (string $name, callable $valid, callable $message) => $factory->extend(
            $name,
            function (string $attribute, mixed $value, array $parameters, Validator $validator) use ($name, $valid, $message): bool {
                if (is_string($value) && $valid($value, $parameters)) {
                    return true;
                }
                $validator->fallbackMessages["{$attribute}.{$name}"] = trans($message($parameters));

                return false;
            },
        );

        $rule('iban', fn (string $value) => Iban::check($value)->valid, fn () => 'bank::validation.iban');
        $rule('bic', fn (string $value) => Bic::check($value)->valid, fn () => 'bank::validation.bic');
        $rule(
            'routing',
            function (string $value, array $parameters): bool {
                $scheme = $parameters[0] ?? throw new InvalidArgumentException('The routing rule needs a scheme, such as routing:us_aba');

                return Routing::check($scheme, $value)->valid;
            },
            fn (array $parameters) => RoutingRule::messageFor((string) ($parameters[0] ?? '')),
        );
    }
}
