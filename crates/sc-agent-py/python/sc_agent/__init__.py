"""Python bindings for sc-agent."""
from importlib import import_module as _import_module
from importlib.metadata import version as _version

__version__ = _version("sc-agent")
__all__ = ["agent", "decidr", "sitr"]

def __getattr__(name: str):
    if name in __all__:
        return _import_module(f".{name}", __name__)
    raise AttributeError(f"module {__name__!r} has no attribute {name!r}")
