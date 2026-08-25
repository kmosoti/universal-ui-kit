"""Contract-compatible development fallback for the native extension."""

from __future__ import annotations

import json
from collections.abc import Callable
from dataclasses import dataclass

_I64_MIN = -(2**63)
_I64_MAX = 2**63 - 1
_U64_MAX = 2**64 - 1

BACKEND = "fallback"
PROTOCOL_VERSION = 1


def _require_i64(value: int) -> int:
    if not isinstance(value, int):
        raise TypeError("amount must be an integer")
    if not _I64_MIN <= value <= _I64_MAX:
        raise OverflowError("amount does not fit in a signed 64-bit integer")
    return int(value)


def _require_optional_u64(value: int | None) -> int | None:
    if value is None:
        return None
    if not isinstance(value, int):
        raise TypeError("id must be an integer or None")
    if not 0 <= value <= _U64_MAX:
        raise OverflowError("id does not fit in an unsigned 64-bit integer")
    return int(value)


@dataclass(slots=True)
class Kernel:
    _counter: int = 0
    _reduced_motion: bool = False
    _revision: int = 0
    _selected_id: int | None = None

    @property
    def counter(self) -> int:
        return self._counter

    @property
    def reduced_motion(self) -> bool:
        return self._reduced_motion

    @property
    def revision(self) -> int:
        return self._revision

    @property
    def selected_id(self) -> int | None:
        return self._selected_id

    def _advance_revision(self) -> None:
        self._revision = min(_U64_MAX, self._revision + 1)

    def increment(self, amount: int) -> int:
        candidate = self._counter + _require_i64(amount)
        self._counter = max(_I64_MIN, min(_I64_MAX, candidate))
        self._advance_revision()
        return self._counter

    def reset(self) -> None:
        self._counter = 0
        self._selected_id = None
        self._advance_revision()

    def select(self, id: int | None) -> None:
        self._selected_id = _require_optional_u64(id)
        self._advance_revision()

    def toggle_motion(self) -> bool:
        self._reduced_motion = not self._reduced_motion
        self._advance_revision()
        return self._reduced_motion

    def dispatch_batch(self, commands_json: str) -> str:
        """Apply a JSON array of tagged protocol commands; return the snapshot JSON."""
        try:
            commands = json.loads(commands_json)
        except json.JSONDecodeError as error:
            raise ValueError(f"bad command payload: {error}") from error
        if not isinstance(commands, list):
            raise ValueError("bad command payload: expected a JSON array of commands")
        # Validate the entire payload before mutating, matching the native
        # boundary, which rejects malformed batches without applying anything.
        ops: list[Callable[[], object]] = []
        for command in commands:
            match command:
                case {"type": "increment", "amount": int() as amount}:
                    ops.append(lambda amount=amount: self.increment(amount))
                case {"type": "reset"}:
                    ops.append(self.reset)
                case {"type": "select", "id": int() | None as id}:
                    ops.append(lambda id=id: self.select(id))
                case {"type": "toggle_motion"}:
                    ops.append(self.toggle_motion)
                case _:
                    raise ValueError(f"bad command payload: unknown command {command!r}")
        for op in ops:
            op()
        return self.snapshot_json()

    def snapshot_json(self) -> str:
        return json.dumps(
            {
                "counter": self._counter,
                "reduced_motion": self._reduced_motion,
                "revision": self._revision,
                "selected_id": self._selected_id,
            },
            separators=(",", ":"),
            sort_keys=True,
        )
