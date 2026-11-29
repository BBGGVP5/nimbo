package com.danila.nimbo.network

/**
 * Перевод абсолютного времени истечения подписки в дни для интерфейса.
 *
 * Подписка может истечь, а `expireTime` при этом остаётся положительным.
 * Старое вычисление `(expire - now) / 86400` усекало результат к нулю, поэтому
 * просроченная подписка выглядела как «истекает сегодня», а спустя сутки
 * превращалась в отрицательное число, которое все экраны трактовали как
 * «бессрочная» (∞). Здесь три состояния разведены явно.
 */
object SubscriptionExpiry {
    /** Панель не прислала дату истечения: срок не ограничен. */
    const val UNKNOWN_DAYS: Long = -1L

    /** Срок уже истёк. Любое значение меньше этого тоже считается истёкшим. */
    const val EXPIRED_DAYS: Long = -2L

    private const val SECONDS_PER_DAY = 24L * 60 * 60

    /**
     * @param expireTime абсолютное время истечения в секундах эпохи, 0/отрицательное = без срока
     * @param now текущее время в секундах эпохи
     */
    fun daysUntilExpiry(expireTime: Long, now: Long = System.currentTimeMillis() / 1000): Long {
        if (expireTime <= 0L) return UNKNOWN_DAYS
        val secondsLeft = expireTime - now
        if (secondsLeft <= 0L) return EXPIRED_DAYS
        return secondsLeft / SECONDS_PER_DAY
    }

    fun isExpired(daysUntilExpiry: Long): Boolean = daysUntilExpiry <= EXPIRED_DAYS

    fun isUnknown(daysUntilExpiry: Long): Boolean = daysUntilExpiry == UNKNOWN_DAYS
}
