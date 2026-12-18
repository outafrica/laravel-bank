<?php

namespace Outafrica\Bank\Tests;

use Illuminate\Support\Facades\Validator;
use InvalidArgumentException;
use Outafrica\Bank\Facades\Bank;
use Outafrica\Bank\Routing;
use Outafrica\Bank\Rules\Bic as BicRule;
use Outafrica\Bank\Rules\Iban as IbanRule;
use Outafrica\Bank\Rules\Routing as RoutingRule;
use PHPUnit\Framework\Attributes\Test;

/**
 * The facade and the validation rules, through Laravel itself.
 */
class LaravelTest extends TestCase
{
    #[Test]
    public function the_facade_gives_every_check(): void
    {
        $this->assertTrue(Bank::iban('GB82 WEST 1234 5698 7654 32')->valid);
        $this->assertTrue(Bank::bic('DEUTDEFF')->valid);
        $this->assertTrue(Bank::routing('us_aba', '011000015')->valid);
        $this->assertSame(Routing::schemes(), Bank::schemes());
        $this->assertSame('bic', Bank::requirements('KE')[0]->field ?? null);
        $this->assertSame(app(\Outafrica\Bank\Bank::class), app(\Outafrica\Bank\Bank::class));
    }

    #[Test]
    public function the_string_rules_pass_valid_values_and_fail_the_rest(): void
    {
        $rules = ['iban' => 'iban', 'bic' => 'bic', 'aba' => 'routing:us_aba', 'clabe' => 'routing:mx_clabe'];
        $this->assertTrue(Validator::make([
            'iban' => 'GB82 WEST 1234 5698 7654 32', 'bic' => 'DEUTDEFF', 'aba' => '011000015', 'clabe' => '032180000118359719',
        ], $rules)->passes());

        $validator = Validator::make([
            'iban' => 'GB82 WEST 1234', 'bic' => 'DEUT1EFF', 'aba' => '011000016', 'clabe' => 12345,
        ], $rules);
        $this->assertSame([
            'iban' => ['The iban must be a valid IBAN.'],
            'bic' => ['The bic must be a valid BIC (SWIFT code).'],
            'aba' => ['The aba must be a valid routing number.'],
            'clabe' => ['The clabe must be a valid CLABE.'],
        ], $validator->errors()->toArray());
    }

    #[Test]
    public function the_rule_objects_do_the_same(): void
    {
        $rules = ['iban' => [new IbanRule], 'bic' => [new BicRule], 'sort' => [new RoutingRule('gb_sort_code')]];
        $this->assertTrue(Validator::make(['iban' => 'DE89 3704 0044 0532 0130 00', 'bic' => 'COBADEFFXXX', 'sort' => '20-00-00'], $rules)->passes());
        $this->assertSame([
            'iban' => ['The iban must be a valid IBAN.'],
            'bic' => ['The bic must be a valid BIC (SWIFT code).'],
            'sort' => ['The sort must be a valid sort code.'],
        ], Validator::make(['iban' => 'DE00', 'bic' => ['an array'], 'sort' => '20-00'], $rules)->errors()->toArray());
    }

    #[Test]
    public function an_empty_optional_value_is_left_alone(): void
    {
        $this->assertTrue(Validator::make(['iban' => ''], ['iban' => 'nullable|iban'])->passes());
        $this->assertFalse(Validator::make([], ['iban' => 'required|iban'])->passes());
    }

    #[Test]
    public function an_apps_own_messages_win(): void
    {
        $this->assertSame(['Bad IBAN'], Validator::make(['iban' => 'x'], ['iban' => 'iban'], ['iban.iban' => 'Bad IBAN'])->errors()->get('iban'));
        app('translator')->addLines(['validation.bic' => 'Not a BIC: :attribute'], 'en');
        $this->assertSame(['Not a BIC: bic'], Validator::make(['bic' => 'x'], ['bic' => 'bic'])->errors()->get('bic'));
    }

    #[Test]
    public function the_messages_are_translated(): void
    {
        app('translator')->addLines(['validation.iban' => 'Das Feld :attribute muss eine gültige IBAN sein.'], 'de', 'bank');
        app()->setLocale('de');
        $this->assertSame(['Das Feld iban muss eine gültige IBAN sein.'], Validator::make(['iban' => 'x'], ['iban' => 'iban'])->errors()->get('iban'));
        $this->assertSame(['Das Feld iban muss eine gültige IBAN sein.'], Validator::make(['iban' => 'x'], ['iban' => [new IbanRule]])->errors()->get('iban'));
    }

    #[Test]
    public function every_scheme_has_its_own_message(): void
    {
        foreach (Routing::schemes() as $scheme) {
            $this->assertNotSame('bank::validation.bank_number', RoutingRule::messageFor($scheme), $scheme);
        }
        $this->assertSame('bank::validation.bank_number', RoutingRule::messageFor('xx_new'));
    }

    #[Test]
    public function an_unknown_scheme_is_a_mistake_in_the_app(): void
    {
        $this->expectException(InvalidArgumentException::class);
        new RoutingRule('xx_nothing');
    }

    #[Test]
    public function the_routing_rule_needs_a_scheme(): void
    {
        $this->expectException(InvalidArgumentException::class);
        Validator::make(['n' => '1'], ['n' => 'routing'])->passes();
    }
}
