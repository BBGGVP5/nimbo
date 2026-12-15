package com.danila.nimbo.vpn

import com.danila.nimbo.model.Server

/**
 * Политика автоматического переключения при отказе вручную выбранного сервера:
 * сохраняет категорию (AdBlock / Обход LTE), учитывает избранное и минимальный валидный пинг.
 */
internal object SmartFailoverPolicy {
    const val HEALTH_INTERVAL_MS = 25_000L
    const val FAILURE_THRESHOLD = 3
    const val COOLDOWN_MS = 60_000L

    private fun isAdBlock(name: String): Boolean {
        val lower = name.lowercase()
        return listOf("adblock", "ad-block", "ad_block", "ad block", "адблок", "без рекламы", "no ads", "noads")
            .any { lower.contains(it) }
    }

    private fun isBypass(name: String): Boolean {
        val lower = name.lowercase()
        return listOf("обход", "bypass", "whitelist", "white list", "белый список", "lte")
            .any { lower.contains(it) }
    }

    fun pickFailoverCandidate(
        current: Server,
        candidates: List<Server>,
        favoriteKeys: Set<String>,
        failedKeys: Set<String>
    ): Server? {
        val currentMeasKey = current.pingMeasurementKey()
        val curAdBlock = isAdBlock(current.name)
        val curBypass = isBypass(current.name)

        return candidates
            .asSequence()
            .filter { cand ->
                val mKey = cand.pingMeasurementKey()
                mKey != currentMeasKey &&
                    !failedKeys.contains(mKey) &&
                    !failedKeys.contains(cand.pingKey())
            }
            .sortedWith(
                compareBy<Server>(
                    { cand ->
                        val sameCat = (curAdBlock && isAdBlock(cand.name)) ||
                            (curBypass && isBypass(cand.name)) ||
                            (!curAdBlock && !curBypass && !isAdBlock(cand.name) && !isBypass(cand.name))
                        if (sameCat) 0 else 1
                    },
                    { cand -> if (favoriteKeys.contains(cand.pingKey())) 0 else 1 },
                    { cand -> val p = cand.ping; if (p != null && p >= 0) 0 else 1 },
                    { cand -> val p = cand.ping; if (p != null && p >= 0) p else Int.MAX_VALUE }
                )
            )
            .firstOrNull()
    }
}
