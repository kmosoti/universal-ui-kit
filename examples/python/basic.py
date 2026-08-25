from __future__ import annotations

from universal_ui import Kernel

kernel = Kernel()
print("counter:", kernel.increment(3))
kernel.select(42)
print("snapshot:", kernel.snapshot_json())
