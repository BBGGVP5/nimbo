package com.danila.nimbo.network

import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive

/**
 * [probe] replaces the Xray diagnostic for protocols whose transport lives in
 * a sidecar (TrustTunnel's authenticated health check).
 */
internal data class NimboPingTarget(
    val key: String,
    val config: String?,
    val probe: (suspend () -> Int)? = null
)

/** Immutable node/config pairing; equal endpoints never merge different row results. */
internal object NimboPingSweep {
    const val BATCH_SIZE = 8

    suspend fun run(
        targets: List<NimboPingTarget>,
        measure: suspend (String) -> Int,
        publish: (String, Int) -> Unit,
        measureBatch: (suspend (List<Pair<String, String>>, (String, Int) -> Unit) -> Boolean)? = null
    ) {
        val snapshot = targets.toList()
        if (measureBatch == null) {
            for (target in snapshot) {
                currentCoroutineContext().ensureActive()
                val value = target.probe?.invoke() ?: target.config?.let { measure(it) } ?: -1
                currentCoroutineContext().ensureActive()
                publish(target.key, value)
            }
            return
        }

        val xrayTargets = ArrayList<NimboPingTarget>()
        val otherTargets = ArrayList<NimboPingTarget>()
        for (target in snapshot) {
            if (target.probe == null && !target.config.isNullOrBlank()) {
                xrayTargets += target
            } else {
                otherTargets += target
            }
        }

        for (chunk in xrayTargets.chunked(BATCH_SIZE)) {
            currentCoroutineContext().ensureActive()
            val settled = HashSet<String>()
            val batchOk = if (chunk.size >= 2) {
                measureBatch(chunk.map { it.key to requireNotNull(it.config) }) { key, value ->
                    if (settled.add(key)) {
                        publish(key, value)
                    }
                }
            } else {
                false
            }
            for (target in chunk) {
                if (batchOk && target.key in settled) continue
                currentCoroutineContext().ensureActive()
                val value = target.config?.let { measure(it) } ?: -1
                currentCoroutineContext().ensureActive()
                publish(target.key, value)
            }
        }

        for (target in otherTargets) {
            currentCoroutineContext().ensureActive()
            val value = target.probe?.invoke() ?: target.config?.let { measure(it) } ?: -1
            currentCoroutineContext().ensureActive()
            publish(target.key, value)
        }
    }
}
