Passing example: The cache is looked up by (request_sha256, model) only.
Failing example: The cache key includes run_id, so a new run never hits the cache.
