package com.example.mobile

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

class NoticesTest {
    private val n = 4
    private val h = Hourly(
        time = listOf("2026-07-01T10:00", "2026-07-01T11:00", "2026-07-01T12:00", "2026-07-01T13:00"),
        temperature = List(n) { 25.0 }, apparentTemperature = List(n) { 25.0 },
        humidity = List(n) { 70 }, precipitationProbability = List(n) { 0 }, precipitation = listOf(0.0, 12.0, 3.0, 0.0),
        weatherCode = List(n) { 0 }, visibility = listOf(2e4, 800.0, 420.0, 2e4), pressure = List(n) { 1013.0 },
        windSpeed = listOf(10.0, 10.0, 10.0, 55.0), windDirection = List(n) { 0.0 }, windGusts = List(n) { 10.0 },
        uvIndex = listOf(5.0, 9.0, 10.4, 7.0), dewPoint = List(n) { 18.0 }, isDay = List(n) { true },
    )

    @Test
    fun healthAlertsMatchTheWeb() {
        // Same case as web/src/lib/weather.test.ts.
        val a = healthAlerts(h, 0, 160)
        assertEquals(
            listOf("uv" to "2026-07-01T11:00", "wind" to "2026-07-01T13:00", "visibility" to "2026-07-01T11:00", "rain" to "2026-07-01T11:00", "air" to "2026-07-01T10:00"),
            a.map { it.kind to it.at },
        )
        assertTrue(a[0].detail.startsWith("Hasta 10."))
        assertTrue("menos de 400 m" in a[2].detail)
        assertTrue(a[4].detail.startsWith("ICA 160, dañino."))
        assertFalse(healthAlerts(h, 0, 90).any { it.kind == "air" })
    }

    @Test
    fun noticesFollowTheSwitchesAndShowOncePerTtl() {
        val f = MOCK_FORECAST.copy(hourly = h, current = MOCK_FORECAST.current.copy(time = "2026-07-01T10:00"), air = null)
        assertEquals(emptyList(), notices(f, 0, emptyList(), null, NotifySettings()))
        val only = notices(f, 0, emptyList(), null, NotifySettings(health = setOf("uv", "rain")))
        assertEquals(listOf("health:uv@2026-07-01", "health:rain@2026-07-01"), only.map { it.key })
        assertEquals("Índice UV muy alto, hoy 11:00. Hasta 10. Usa protector solar y evita el sol de 11 a 16 h.", only[0].text)

        val sent = mutableMapOf<String, Long>()
        assertTrue(due(sent, "a", 1_000, HOUR_MS))
        assertFalse(due(sent, "a", 1_000 + HOUR_MS - 1, HOUR_MS))
        assertTrue(due(sent, "a", 1_000 + HOUR_MS, HOUR_MS))
        assertEquals(sent, decodeSent(encodeSent(sent)))
    }

    @Test
    fun umbrellaMatchesTheWeb() {
        // Same case as web/src/lib/weather.test.ts.
        val time = (0 until 48).map { "2026-12-${16 + it / 24}T${(it % 24).toString().padStart(2, '0')}:00" }
        val prob = MutableList(48) { 10 }.apply { this[14] = 40; this[15] = 60; this[17] = 70 }
        val mm = MutableList(48) { 0.0 }.apply { this[14] = 1.0; this[15] = 0.1; this[17] = 0.6 }
        val hh = h.copy(time = time, precipitationProbability = prob, precipitation = mm)
        val u = umbrellaAlert(hh, 10, "2026-12-16T10:15")!!
        assertEquals("umbrella@2026-12-16", u.key)
        assertEquals("Lleva paraguas: es probable que llueva en tu zona hoy hacia las 17:00 (70 %).", u.text)
        assertNull(umbrellaAlert(hh, 0, "2026-12-16T00:00"))
    }

    @Test
    fun widgetReadingsCarryTheGlossaryRange() {
        val f = MOCK_FORECAST
        val uv = reading("uv", f, Settings(), 12 * 60)!!
        assertEquals(GLOSSARY.getValue("uv").let { it.bands[it.bandIndex(f.current.uvIndex)].label }, uv.band)
        assertNull(reading("sun", f, Settings(), 12 * 60)!!.band)
        assertNull(reading("aqi", f.copy(air = null), Settings(), 0))
        assertEquals(INDICATORS.size, INDICATORS.map { it.first }.toSet().size)
    }
}
