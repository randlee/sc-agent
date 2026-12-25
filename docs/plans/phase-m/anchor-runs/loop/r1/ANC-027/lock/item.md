Passing example: A repeated request is stored once in messages by sha256, and each reply is a responses row referencing it.
Failing example: Each session row stores the full request text alongside its single reply.
