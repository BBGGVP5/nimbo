package com.danila.nimbo.network

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class SubscriptionExpiryTest {

    private val day = 24L * 60 * 60
    private val now = 1_800_000_000L

    @Test
    fun `expired subscription is never reported as unlimited`() {
        assertEquals(SubscriptionExpiry.EXPIRED_DAYS, SubscriptionExpiry.daysUntilExpiry(now - 1, now))
        assertEquals(SubscriptionExpiry.EXPIRED_DAYS, SubscriptionExpiry.daysUntilExpiry(now - day / 2, now))
        assertEquals(SubscriptionExpiry.EXPIRED_DAYS, SubscriptionExpiry.daysUntilExpiry(now - 30 * day, now))
        assertTrue(SubscriptionExpiry.isExpired(SubscriptionExpiry.EXPIRED_DAYS))
        assertFalse(SubscriptionExpiry.isUnknown(SubscriptionExpiry.EXPIRED_DAYS))
    }

    @Test
    fun `expiry exactly now counts as expired`() {
        assertEquals(SubscriptionExpiry.EXPIRED_DAYS, SubscriptionExpiry.daysUntilExpiry(now, now))
    }

    @Test
    fun `missing expiry stays unknown`() {
        assertEquals(SubscriptionExpiry.UNKNOWN_DAYS, SubscriptionExpiry.daysUntilExpiry(0, now))
        assertEquals(SubscriptionExpiry.UNKNOWN_DAYS, SubscriptionExpiry.daysUntilExpiry(-5, now))
        assertTrue(SubscriptionExpiry.isUnknown(SubscriptionExpiry.UNKNOWN_DAYS))
        assertFalse(SubscriptionExpiry.isExpired(SubscriptionExpiry.UNKNOWN_DAYS))
    }

    @Test
    fun `remaining time keeps whole days without rounding up`() {
        assertEquals(0L, SubscriptionExpiry.daysUntilExpiry(now + day / 2, now))
        assertEquals(1L, SubscriptionExpiry.daysUntilExpiry(now + day, now))
        assertEquals(6L, SubscriptionExpiry.daysUntilExpiry(now + 6 * day + 23 * 60 * 60, now))
    }

    @Test
    fun `legacy stored expired values are still classified as expired`() {
        assertTrue(SubscriptionExpiry.isExpired(-2L))
        assertTrue(SubscriptionExpiry.isExpired(-40L))
        assertFalse(SubscriptionExpiry.isExpired(0L))
        assertFalse(SubscriptionExpiry.isExpired(5L))
    }
}
