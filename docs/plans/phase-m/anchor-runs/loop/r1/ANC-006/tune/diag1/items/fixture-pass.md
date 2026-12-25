sc-agent uses an injected logger exactly as the caller gave it and never changes it: it does not alter its level, sinks or flush policy, wrap it, or close it.
