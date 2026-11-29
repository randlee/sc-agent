Passing example: The retry helper takes its waits, limits and busy and quota rules as parameters from the provider crate and contains no provider name, host or status-code table.
Failing example: The retry helper hard-codes 429 and 529 handling for api.anthropic.com.
