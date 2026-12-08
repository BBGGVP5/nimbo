#!/usr/bin/env python3
"""Portable Apple regression runner; never starts a system VPN."""
from pathlib import Path
import subprocess
import tempfile
ROOT = Path(__file__).resolve().parents[2]
with tempfile.TemporaryDirectory(prefix="nimbo-reconnect-") as directory:
    for name, sources in [
        ("start", ["Nimbo/NimboVpnStartAttempt.swift", "Tests/VpnStartAttemptTests.swift"]),
        ("commands", ["Shared/NimboVpnCommandQueue.swift", "Tests/VpnCommandQueueTests.swift"]),
        ("observation", ["Shared/NimboVpnObservation.swift", "Tests/VpnObservationTests.swift"]),
        ("subscription", ["Shared/NimboVpnCommandQueue.swift", "Shared/NimboSubscriptionOperationGate.swift",
                          "Shared/NimboSelectedServerRecovery.swift", "Tests/SubscriptionOperationTests.swift"]),
        ("cache", ["Nimbo/NimboSubscriptionModels.swift", "Tests/SubscriptionCacheTests.swift"]),
        ("presentation", ["Shared/NimboProfilePresentationJSON.swift", "Tests/ProfilePresentationTests.swift"]),
        ("retirement", ["Shared/NimboWorkerActivity.swift", "Tests/WorkerActivityTests.swift"]),
        ("validation-worker", ["Shared/NimboPingCompletion.swift", "Shared/NimboCoreValidationWorker.swift",
                               "Tests/CoreValidationWorkerTests.swift"]),
        ("profile-preparation", ["Shared/NimboAWGConfiguration.swift", "Shared/NimboNaiveConfiguration.swift", "Shared/NimboTrustTunnelConfiguration.swift",
                  "Nimbo/NimboCoreSelection.swift", "Nimbo/NimboFullConfiguration.swift",
                  "Nimbo/NimboSubscriptionModels.swift", "Nimbo/NimboStagingPayload.swift", "Shared/NimboPingPolicy.swift",
                  "Shared/NimboAutoSelectionPolicy.swift", "Nimbo/NimboAutoPingCache.swift",
                  "Nimbo/NimboVpnProfilePreparation.swift", "Tests/ProviderAutoBypassTests.swift", "Tests/VpnProfilePreparationTests.swift"]),
        ("core", ["Shared/NimboAWGConfiguration.swift", "Shared/NimboNaiveConfiguration.swift", "Shared/NimboTrustTunnelConfiguration.swift",
                  "Nimbo/NimboCoreSelection.swift", "Tests/CoreSelectionTests.swift"]),
    ]:
        exe = str(Path(directory) / name)
        subprocess.run(["xcrun", "swiftc", "-parse-as-library", *[str(ROOT / "iosApp" / p) for p in sources], "-o", exe], check=True, timeout=120)
        subprocess.run([exe], check=True, timeout=30)
print("Portable startup cancellation/admission policies passed; no iPhone runtime claimed")
