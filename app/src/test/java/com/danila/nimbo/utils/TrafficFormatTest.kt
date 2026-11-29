package com.danila.nimbo.utils

import org.junit.Assert.assertEquals
import org.junit.Test

class TrafficFormatTest {

    @Test
    fun `huge panel controlled totals do not overflow the unit table`() {
        assertEquals("1024 ТБ", formatTrafficSize(1024L * 1024 * 1024 * 1024 * 1024, false))
        assertEquals("8388608 ТБ", formatTrafficSize(Long.MAX_VALUE, false))
    }

    @Test
    fun `uses localized units and decimal separator`() {
        assertEquals("1,5 КБ", formatTrafficSize(1536, false))
        assertEquals("1.5 KB", formatTrafficSize(1536, true))
        assertEquals("0 Б", formatTrafficSize(0, false))
        assertEquals("0 B", formatTrafficSize(-2048, true))
    }

    @Test
    fun `keeps small byte counts exact`() {
        assertEquals("999 Б", formatTrafficSize(999, false))
        assertEquals("1023 B", formatTrafficSize(1023, true))
        assertEquals("1 МБ", formatTrafficSize(1024L * 1024, false))
    }
}
