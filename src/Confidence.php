<?php

namespace Outafrica\Bank;

/**
 * How far a valid answer is confirmed.
 */
enum Confidence: string
{
    /** The format and every check digit are right. No open list confirms the bank. */
    case Format = 'format';

    /** The bank was found in a list. */
    case Bank = 'bank';

    /** The branch was found in a list. */
    case Branch = 'branch';
}
