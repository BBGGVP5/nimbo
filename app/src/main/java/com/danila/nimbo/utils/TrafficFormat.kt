package com.danila.nimbo.utils

import java.util.Locale

private val SIZE_UNITS_RU = listOf("Б", "КБ", "МБ", "ГБ", "ТБ")
private val SIZE_UNITS_EN = listOf("B", "KB", "MB", "GB", "TB")

/**
 * Форматирует объём трафика для интерфейса.
 *
 * Значение приходит из заголовка подписки, то есть контролируется панелью, и
 * может быть сколь угодно большим. Выбор единицы ограничен последней известной
 * единицей: раньше индекс считался через log10 без верхней границы и значение
 * от 1 ПиБ роняло экран с ArrayIndexOutOfBoundsException.
 */
internal fun formatTrafficSize(bytes: Long, isEnglish: Boolean): String {
    val units = if (isEnglish) SIZE_UNITS_EN else SIZE_UNITS_RU
    if (bytes <= 0L) return "0 ${units.first()}"

    var value = bytes.toDouble()
    var unit = 0
    while (value >= 1024.0 && unit < units.lastIndex) {
        value /= 1024.0
        unit += 1
    }

    val number = when {
        unit == 0 || value >= 100.0 -> value.toLong().toString()
        else -> String.format(Locale.US, "%.1f", value)
            .removeSuffix(".0")
            .let { formatted -> if (isEnglish) formatted else formatted.replace('.', ',') }
    }
    return "$number ${units[unit]}"
}
