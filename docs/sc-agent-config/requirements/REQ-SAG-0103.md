# Requirement: Provider and model are separate

**Status:** Approved
**Version:** 0.5.0
**Created:** 2026-11-09
**Last Updated:** 2026-11-25
**Owner:** Rand Lee

---

## REQ-SAG-0103: Provider and model are separate

**Status:** Approved

### Requirement Statement

Definitions: sc-agent is this project's client library and command-line tool that sends model requests. A provider is the service a request is sent to, such as OpenRouter, Nous, Together, OpenAI or Anthropic. A model is what that provider runs. A model id is the name a provider uses for a model, such as `anthropic/claude-haiku-5.5` at OpenRouter. A short name is the name a caller uses for a model, such as `haiku`. The model table is the list of models sc-agent can send to, one row per model and provider (REQ-SAG-0102). A key is the secret credential a provider requires before it accepts a request. A run is the context created for sending model requests. A send is one model request submitted through a run. To resolve a value is to determine it from the configured settings and available credentials. A project identifies the work making a request (REQ-SAG-0021). A wire format is the request and response format used to communicate with a provider. The resolve function is the function a run calls to resolve its project, provider, key and wire format. A run’s cancel is its cancellation signal.

**MUST statements:**

- The resolve function MUST receive the run’s cancel.
- At the first send of a run, sc-agent MUST resolve the project.
- At the first send of a run, sc-agent MUST select the provider.
- At the first send of a run, sc-agent MUST resolve the selected provider's key when that provider needs a key.
- At the first send of a run, sc-agent MUST select the selected provider's wire format.
- A model-table row MUST store its provider in a field separate from its model.
- A request MUST carry the model id stored in the selected model-table row.
- When no provider is configured for a model, sc-agent MUST prefer a provider that needs no key over one that needs a key.
- When no provider is configured for a model and every provider serving it needs a key, sc-agent MUST use the first of them whose key is found.

**MUST NOT statements:**

### Rationale

The owner uses OpenRouter, Nous, Together, OpenAI and Anthropic today, and one model can be served by more than one provider.

Owner ruling 2026-11-21: records follow docs/plans/reduction-plan.md.

### Success Criteria

**Acceptance Criteria:**

- [ ] Unit test: every model-table row stores its provider in a field separate from its model.
- [ ] Unit test: a short name served by two providers is the same string for both rows.
- [ ] Unit test: the short name `haiku` selects the same model through two different providers, and each sends its own id: `claude-haiku-5-5` through `anthropic` and `anthropic/claude-haiku-5.5` through `openrouter`.
- [ ] Unit test: with `openrouter` configured for `haiku` and the `anthropic` key also found, a `haiku` request goes to `openrouter`.
