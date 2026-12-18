package com.example.mobile

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class SettingsTest {

    @Test
    fun unitsConvertFromBackendUnits() {
        val s = Settings(temp = TempUnit.F, wind = WindUnit.Ms, pressure = PressureUnit.InHg)
        assertEquals(63, s.t(17.0))
        assertEquals("2.5 m/s", s.windText(9.0))
        assertEquals("30.18 inHg", s.pressureText(1022.0))
        assertEquals("17°", Settings().deg(17.2))
    }

    @Test
    fun settingsRoundTripAndTolerateJunk() {
        val s = Settings(temp = TempUnit.F, theme = ThemeMode.Dark, nightRefresh = false, notify = NotifySettings(radius = true, km = 50))
        assertEquals(s, Settings.decode(s.encode()))
        assertEquals(Settings(), Settings.decode("temp=K\nwind\nn.km=7"))
        assertEquals(Settings(), Settings.decode(null))
    }

    @Test
    fun windNamesUseEightPoints() {
        assertEquals("Oeste", windName(270.0))
        assertEquals("Norte", windName(350.0))
        assertEquals("Noreste", windName(40.0))
    }

    @Test
    fun mascotDressesForTheWeather() {
        // Cloudy, mild, bad air (the 181 AQI case): mask on a grey sky.
        val smog = mascot(3, isDay = true, tempC = 17.0, aqi = 181)
        assertEquals(Backdrop.Cloudy, smog.backdrop)
        assertTrue(smog.mask && !smog.umbrella && !smog.sunglasses && !smog.beanie)

        val sunny = mascot(0, isDay = true, tempC = 25.0, aqi = 40)
        assertTrue(sunny.sunglasses && !sunny.mask && !sunny.sleepy)

        val storm = mascot(95, isDay = false, tempC = 20.0, aqi = null)
        assertTrue(storm.umbrella && !storm.sleepy)
        assertEquals(Backdrop.Storm, storm.backdrop)

        val coldNight = mascot(1, isDay = false, tempC = 5.0, aqi = null)
        assertTrue(coldNight.beanie && coldNight.sleepy)
        assertFalse(coldNight.sunglasses)
    }
}
