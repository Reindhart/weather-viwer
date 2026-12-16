package com.example.mobile

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

// Same cases as web/src/lib/weather.test.ts, so both ports stay in step.
class SharedCommonTest {

    @Test
    fun nowcastFindsNextRainEpisode() {
        val t = listOf("2026-12-15T22:00", "2026-12-15T22:15", "2026-12-15T22:30", "2026-12-15T22:45", "2026-12-15T23:00")
        assertNull(nowcast(t, listOf(0.0, 0.0, 0.0, 0.0, 0.0), t[0]))
        assertEquals(Nowcast(15, 30, 4.0, "moderada"), nowcast(t, listOf(0.0, 0.0, 0.5, 1.0, 0.0), "2026-12-15T22:10"))
    }

    @Test
    fun nightIconsSwapDayForNight() {
        assertEquals(Sky("Despejado", "clear-night"), sky(0, false))
        assertEquals("partly-cloudy-night-rain", sky(61, false).icon)
        assertEquals("cloudy", sky(3, false).icon)
    }

    @Test
    fun themeSwitchesAt0700And1830() {
        assertEquals(Theme.Dark, themeAt(6 * 60 + 59))
        assertEquals(Theme.Light, themeAt(7 * 60))
        assertEquals(Theme.Light, themeAt(18 * 60 + 29))
        assertEquals(Theme.Dark, themeAt(18 * 60 + 30))
    }

    @Test
    fun windDirWraps() {
        assertEquals("N", windDir(0.0))
        assertEquals("N", windDir(359.0))
        assertEquals("SSO", windDir(202.0))
    }

    @Test
    fun extremeAlertsReportFirstHourAndWorstValue() {
        val n = 4
        val h = Hourly(
            time = listOf("2026-12-16T12:00", "2026-12-16T13:00", "2026-12-16T14:00", "2026-12-16T15:00"),
            temperature = listOf(5.0, 2.0, -1.0, -3.0), apparentTemperature = listOf(38.0, 41.0, 43.0, 30.0),
            humidity = List(n) { 50 }, precipitationProbability = List(n) { 0 }, precipitation = listOf(0.0, 20.0, 30.0, 0.0),
            weatherCode = listOf(95, 96, 3, 0), visibility = List(n) { 1e4 }, pressure = List(n) { 1013.0 },
            windSpeed = List(n) { 10.0 }, windDirection = List(n) { 0.0 }, windGusts = List(n) { 20.0 },
            uvIndex = List(n) { 2.0 }, dewPoint = List(n) { 0.0 }, isDay = List(n) { true },
        )
        val a = extremeAlerts(h, 0)
        assertEquals(
            listOf("Tormenta con granizo" to "2026-12-16T13:00", "Lluvia intensa" to "2026-12-16T13:00", "Calor extremo" to "2026-12-16T13:00", "Helada" to "2026-12-16T14:00"),
            a.map { it.title to it.at },
        )
        assertEquals("Hasta 30 mm en una hora.", a[1].detail)
        assertEquals("Temperatura de hasta -3°C.", a[3].detail)
        assertEquals(listOf("Helada"), extremeAlerts(h, 3).map { it.title })
    }

    @Test
    fun cycloneClasses() {
        assertEquals("Depresión tropical", cycloneClass(50.0))
        assertEquals("Tormenta tropical", cycloneClass(100.0))
        assertEquals("Huracán categoría 1", cycloneClass(130.0))
        assertEquals("Huracán categoría 5", cycloneClass(260.0))
    }

    @Test
    fun weekdayShortMatchesCalendar() {
        assertEquals("mié", weekdayShort("2026-12-16"))
        assertEquals("vie", weekdayShort("2027-01-01"))
        assertEquals("dom", weekdayShort("2024-03-03"))
    }

    @Test
    fun mockAlertsShowTheEveningStorm() {
        val f = MOCK_FORECAST
        val start = f.hourly.time.indexOf(f.current.time)
        assertEquals(listOf("storm", "rain"), extremeAlerts(f.hourly, start).map { it.kind })
    }
}
