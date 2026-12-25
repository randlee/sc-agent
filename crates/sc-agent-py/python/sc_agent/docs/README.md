# sc-agent user guide

`decidr` runs decision models that return structured answers to Jev requests. The shared runtime also has an LLM path for text generation; the current CLI focuses on decision models.

## Decision models

- [Decision models](decision-models.md): choose a configured decision model and send requests.
- [Local models](local-llm.md): configure local Laya and decider servers.
- [Models and timeouts](models-and-timeouts.md): add provider/model rows and set send timeouts.
- [Cache](cache.md): understand or disable decision-result caching.

## LLMs

- [LLMs](llms.md): how text generation differs from decision requests and the current interface.
- [Local LLMs and decision models](local-llm.md): run local model servers.

[Proxy configuration](proxy.md) is pending an approved requirement.
