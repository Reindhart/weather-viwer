package com.example.mobile

import kotlinx.serialization.json.jsonObject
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
    fun parsesRainViewerPastFramesAndBuildsTileUrls() {
        val json = """{"version":"2.0","generated":1797450000,"host":"https://tilecache.rainviewer.com",
            "radar":{"past":[{"time":1797449400,"path":"/v2/radar/1797449400"},{"time":1797450000,"path":"/v2/radar/1797450000"}],"nowcast":[]},
            "satellite":{"infrared":[]}}"""
        val r = parseRainViewer(json)
        assertEquals(listOf(1797449400L, 1797450000L), r.frames.map { it.time })
        assertEquals("https://tilecache.rainviewer.com/v2/radar/1797450000/256/{z}/{x}/{y}/2/1_1.png", radarTileUrl(r.host, r.frames[1]))
        assertEquals(emptyList(), parseRainViewer("""{"host":"h","radar":{"past":[]}}""").frames)
    }

    @Test
    fun parsesTheRainGridAndColoursItLikeTheLegend() {
        val g = parseRainGrid(
            """{"n":2,"lat0":20.3,"lon0":-103.97,"dlat":0.15,"dlon":0.16,"times":[1797715800,1797716700],"mm":[[0.0,0.2,0.0,0.0],[0.7,null,0.0,3.0]]}""",
        )
        assertEquals(listOf(1797715800L, 1797716700L), g.times)
        assertEquals(listOf(0.7, 0.0, 0.0, 3.0), g.mm[1])
        assertEquals(null, rainColor(0.05))
        assertEquals(0xFFCEC087, rainColor(0.4)) // drizzle
        assertEquals(0xFF005588, rainColor(2.8)) // moderate
        assertEquals(0xFFFF77FF, rainColor(300.0))
    }

    @Test
    fun parsesBackendWeatherWithNullsAndMissingOptionals() {
        val json = kotlinx.serialization.json.Json.parseToJsonElement(
            """{"place":null,"air_quality":null,"forecast":{"timezone":"America/Mexico_City",
            "current":{"time":"2026-12-16T14:00","temperature_2m":25.4,"apparent_temperature":24.6,"relative_humidity_2m":39,"is_day":1,
              "precipitation":0,"weather_code":1,"cloud_cover":22,"pressure_msl":1015,"wind_speed_10m":11,"wind_direction_10m":250,
              "wind_gusts_10m":24,"visibility":24000,"dew_point_2m":10.2,"uv_index":5.8},
            "hourly":{"time":["2026-12-16T14:00","2026-12-16T15:00"],"temperature_2m":[25.4,null],"weather_code":[1,95],"is_day":[1,0]},
            "daily":{"time":["2026-12-16"],"temperature_2m_max":[26.1],"sunrise":["2026-12-16T07:22"]}}}""",
        ).jsonObject
        val f = parseWeather(json, DEFAULT_COORDS)
        assertEquals("Guadalajara (predeterminada)", f.place)
        assertEquals(null, f.air)
        assertEquals(listOf(25.4, 0.0), f.hourly.temperature)
        assertEquals(listOf(true, false), f.hourly.isDay)
        assertEquals(39, f.current.humidity)
        assertEquals(emptyList(), f.minutely.time)
    }

    @Test
    fun parsesStormsAndAstro() {
        val s = parseStorms(kotlinx.serialization.json.Json.parseToJsonElement("""{"storms":[{"name":"ERICK","alert":"Orange","wind_kmh":180,"km":420}]}""").jsonObject)
        assertEquals("Huracán categoría 3 ERICK a 420 km de tu ubicación.", stormAlert(s[0]))
        val a = parseAstro(kotlinx.serialization.json.Json.parseToJsonElement(
            """{"sunrise":"07:22","sunset":"18:15","moonrise":"12:00","moonset":null,"now":{"min":null,"sun_altitude":-10.5,"moon_altitude":3},
            "moon":{"phase":"waxing_crescent","illumination":0.3},"next_full":"2026-12-23","next_new":null,"curve":[{"min":0,"sun":-60,"moon":10}]}""",
        ).jsonObject)
        assertEquals(null, a.moonset)
        assertEquals(0, a.nowMin)
        assertEquals("", a.nextNew)
        assertEquals(Triple(0, -60.0, 10.0), a.curve[0])
    }

    @Test
    fun mockAlertsShowTheEveningStorm() {
        val f = MOCK_FORECAST
        val start = f.hourly.time.indexOf(f.current.time)
        assertEquals(listOf("storm", "rain"), extremeAlerts(f.hourly, start).map { it.kind })
    }
}
