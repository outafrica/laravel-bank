<?php

namespace Outafrica\Bank;

/**
 * Which fields a form needs to send money to a country, from data/requirements.json, and the check
 * each field goes through.
 */
final class Requirements
{
    /** @var array{iban_territories: array<string, string>, sepa: list<string>, national: array<string, list<array{field: string, scheme: string, required: bool}>>}|null */
    private static ?array $data = null;

    /**
     * The fields needed to send money to the country from abroad: an IBAN (and a BIC outside SEPA)
     * where the country has IBANs, otherwise a BIC, an account number and any national bank code.
     *
     * @return list<Requirement>|null null if there is no such country
     */
    public static function international(string $country): ?array
    {
        // Country codes come from a list the app shows, so only a missing shift is forgiven.
        $code = strtoupper($country);
        if (strlen($code) !== 2 || ! Countries::exists($code)) {
            return null;
        }
        $data = self::data();

        // A territory that uses another country's IBANs, such as Jersey's GB IBANs, needs an IBAN too.
        if (Iban::hasCountry($code) || isset($data['iban_territories'][$code])) {
            return [
                new Requirement('iban', 'iban', true),
                // Within SEPA the IBAN alone is enough to send money; elsewhere banks also want the BIC.
                new Requirement('bic', 'bic', ! in_array($code, $data['sepa'], true)),
            ];
        }

        $fields = [new Requirement('bic', 'bic', true)];
        $account = new Requirement('account_number', null, true);
        foreach ($data['national'][$code] ?? [] as $national) {
            if ($national['field'] === 'account_number') {
                // Where the national number is the account number, such as Mexico's CLABE, it takes its place.
                $account = new Requirement('account_number', $national['scheme'], true);
            } else {
                $fields[] = new Requirement($national['field'], $national['scheme'], $national['required']);
            }
        }
        $fields[] = $account;

        return $fields;
    }

    /**
     * @return array{iban_territories: array<string, string>, sepa: list<string>, national: array<string, list<array{field: string, scheme: string, required: bool}>>}
     */
    private static function data(): array
    {
        /** @var array{iban_territories: array<string, string>, sepa: list<string>, national: array<string, list<array{field: string, scheme: string, required: bool}>>} */
        return self::$data ??= json_decode((string) file_get_contents(__DIR__.'/../data/requirements.json'), true);
    }
}
