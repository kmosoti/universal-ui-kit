"""Python command facade for the Universal UI Rust kernel."""

from __future__ import annotations

try:
    from ._native import BACKEND as BACKEND
    from ._native import PROTOCOL_VERSION as PROTOCOL_VERSION
    from ._native import Kernel as Kernel
except ModuleNotFoundError as error:
    if error.name != "universal_ui._native":
        raise
    from ._fallback import BACKEND as BACKEND
    from ._fallback import PROTOCOL_VERSION as PROTOCOL_VERSION
    from ._fallback import Kernel as Kernel

__all__ = ["BACKEND", "PROTOCOL_VERSION", "Kernel"]
