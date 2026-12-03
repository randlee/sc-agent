# LLMs

An LLM generates text from a prompt. A decision model answers a structured Jev request and returns typed decision results. The shared Rust runtime includes an LLM interface, while the current `decidr` command is the decision-model client.

Use a decision model with `decidr send`. Local model server setup for the current decision-model workflow is in [Local models](local-llm.md). That guide also records the local endpoints that can support later LLM use; it does not make an LLM command available in `decidr`.
