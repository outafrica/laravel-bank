<?php

namespace Outafrica\Bank;

/**
 * Which fields a form needs to send money to a country, or to collect money from an account there,
 * from data/requirements.json, and the check each field goes through.
 */
final class Requirements
{
    /** @var array{iban_territories: array<string, string>, sepa: list<string>, national: array<string, list<array{field: string, scheme: string, required: bool}>>, collection: array<string, list<array{field: string, scheme: string|null, required: bool, values?: list<string>}>>}|null */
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
     * The fields needed to collect money from a payer's account in the country, such as by direct
     * debit: the name on the account, then the IBAN where the country's debits use IBANs, otherwise
     * its national bank code, the account number and, where the debit needs it, the account type.
     * Mandate and compliance details are left to the rail the app uses.
     *
     * @return list<Requirement>|null null if there is no such country, or this package has no data for it
     */
    public static function collection(string $country): ?array
    {
        // Country codes come from a list the app shows, so only a missing shift is forgiven.
        $code = strtoupper($country);
        if (strlen($code) !== 2 || ! Countries::exists($code)) {
            return null;
        }
        $data = self::data();

        // Every debit names the account's holder, whatever the rail.
        $fields = [new Requirement('account_holder', null, true)];
        if (isset($data['collection'][$code])) {
            // Countries whose debits ask for national details, such as the UK's sort code, even where IBANs exist.
            foreach ($data['collection'][$code] as $field) {
                $fields[] = new Requirement($field['field'], $field['scheme'], $field['required'], $field['values'] ?? null);
            }

            return $fields;
        }
        if (Iban::hasCountry($code) || isset($data['iban_territories'][$code])) {
            $fields[] = new Requirement('iban', 'iban', true);

            return $fields;
        }

        return null;
    }

    /**
     * @return array{iban_territories: array<string, string>, sepa: list<string>, national: array<string, list<array{field: string, scheme: string, required: bool}>>, collection: array<string, list<array{field: string, scheme: string|null, required: bool, values?: list<string>}>>}
     */
    private static function data(): array
    {
        /** @var array{iban_territories: array<string, string>, sepa: list<string>, national: array<string, list<array{field: string, scheme: string, required: bool}>>, collection: array<string, list<array{field: string, scheme: string|null, required: bool, values?: list<string>}>>} */
        return self::$data ??= json_decode((string) file_get_contents(__DIR__.'/../data/requirements.json'), true);
    }
}
