<?php

namespace Outafrica\Bank;

/**
 * Something to tell the user without blocking them.
 */
enum Warning: string
{
    /** The bank or branch isn't in the list in use. It may be new since the list's date. */
    case BankNotListed = 'bank_not_listed';

    /** A BIC used only for testing. */
    case TestBic = 'test_bic';

    /** A BIC of a passive participant, which isn't connected to SWIFT directly. */
    case PassiveBic = 'passive_bic';
}
