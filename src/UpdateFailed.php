<?php

namespace Outafrica\Bank;

use RuntimeException;

/**
 * An update that couldn't fetch or check the newest data. The data held before is still in use.
 */
final class UpdateFailed extends RuntimeException {}
