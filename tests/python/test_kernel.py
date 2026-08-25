from __future__ import annotations

import json
import os

import pytest

from universal_ui import Kernel


def test_python_contract_tracks_the_kernel_state() -> None:
    kernel = Kernel()

    assert kernel.increment(4) == 4
    kernel.select(12)

    snapshot = json.loads(kernel.snapshot_json())
    assert snapshot["counter"] == 4
    assert snapshot["selected_id"] == 12
    assert snapshot["revision"] == 2


def test_reset_preserves_reduced_motion() -> None:
    kernel = Kernel()

    assert kernel.toggle_motion() is True
    kernel.increment(8)
    kernel.reset()

    assert kernel.reduced_motion is True
    assert kernel.counter == 0
    assert kernel.revision == 3


def test_counter_saturates_at_the_i64_boundary() -> None:
    kernel = Kernel()

    assert kernel.increment(2**63 - 1) == 2**63 - 1
    assert kernel.increment(1) == 2**63 - 1


def test_invalid_ffi_ranges_do_not_mutate_state() -> None:
    kernel = Kernel()

    with pytest.raises(OverflowError):
        kernel.increment(2**63)
    with pytest.raises(OverflowError):
        kernel.select(-1)

    assert kernel.revision == 0


def test_bool_ids_normalize_like_the_native_boundary() -> None:
    kernel = Kernel()

    kernel.select(True)

    assert kernel.selected_id == 1
    assert not isinstance(kernel.selected_id, bool)
    assert '"selected_id":1' in kernel.snapshot_json()


def test_backend_identity_is_explicit_not_silent() -> None:
    import universal_ui

    assert universal_ui.BACKEND in {"native", "fallback"}
    expected = os.environ.get("UNIVERSAL_UI_EXPECT_BACKEND")
    if expected is not None:
        assert expected == universal_ui.BACKEND
    assert universal_ui.PROTOCOL_VERSION == 1
    if universal_ui.BACKEND == "native":
        assert Kernel.__module__ == "universal_ui._native"


def test_dispatch_batch_crosses_the_boundary_once() -> None:
    kernel = Kernel()

    snapshot = json.loads(
        kernel.dispatch_batch(
            '[{"type":"increment","amount":3},{"type":"select","id":7},{"type":"toggle_motion"}]'
        )
    )

    assert snapshot["counter"] == 3
    assert snapshot["selected_id"] == 7
    assert snapshot["reduced_motion"] is True
    assert snapshot["revision"] == 3


def test_dispatch_batch_rejects_bad_payloads_without_mutation() -> None:
    kernel = Kernel()

    with pytest.raises(ValueError):
        kernel.dispatch_batch('[{"type":"increment","amount":1},{"type":"warp"}]')
    with pytest.raises(ValueError):
        kernel.dispatch_batch("not json")

    assert kernel.revision == 0
