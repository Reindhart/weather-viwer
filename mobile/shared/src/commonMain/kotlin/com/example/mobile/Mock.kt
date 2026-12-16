package com.example.mobile

import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.roundToInt
import kotlin.math.sin

// Subset of the backend's /api/weather response (Open-Meteo fields) that the screens use.
// shortcut: hand-written sample data; replace with the backend client once the mock is approved.

data class Current(
    val time: String, val temperature: Double, val apparentTemperature: Double, val humidity: Int,
    val isDay: Boolean, val precipitation: Double, val weatherCode: Int, val cloudCover: Int,
    val pressure: Double, val windSpeed: Double, val windDirection: Double, val windGusts: Double,
    val visibility: Double, val dewPoint: Double, val uvIndex: Double,
)

data class Hourly(
    val time: List<String>, val temperature: List<Double>, val apparentTemperature: List<Double>,
    val humidity: List<Int>, val precipitationProbability: List<Int>, val precipitation: List<Double>,
    val weatherCode: List<Int>, val visibility: List<Double>, val pressure: List<Double>,
    val windSpeed: List<Double>, val windDirection: List<Double>, val windGusts: List<Double>,
    val uvIndex: List<Double>, val dewPoint: List<Double>, val isDay: List<Boolean>,
)

data class Daily(
    val time: List<String>, val weatherCode: List<Int>, val max: List<Double>, val min: List<Double>,
    val precipitationProbability: List<Int>, val precipitationSum: List<Double>, val sunrise: List<String>,
    val sunset: List<String>, val uvIndexMax: List<Double>, val windSpeedMax: List<Double>,
    val windGustsMax: List<Double>, val windDirection: List<Double>, val humidityMean: List<Int>,
)

data class Minutely(val time: List<String>, val precipitation: List<Double>)

data class Air(val usAqi: Int, val pm25: Double, val pm10: Double, val ozone: Double, val no2: Double)

data class Forecast(
    val place: String, val lat: Double, val lon: Double, val timezone: String,
    val current: Current, val hourly: Hourly, val daily: Daily, val minutely: Minutely, val air: Air?,
)

// /api/astro: times "HH:MM" (null when the event doesn't happen that day), altitudes in degrees.
data class Astro(
    val sunrise: String?, val sunset: String?, val moonrise: String?, val moonset: String?,
    val nowMin: Int, val sunAltitude: Double, val moonAltitude: Double,
    val phase: String, val illumination: Double, val nextFull: String, val nextNew: String,
    val curve: List<Triple<Int, Double, Double>>, // (minute of day, sun alt, moon alt)
)

private fun pad(n: Int) = n.toString().padStart(2, '0')

private val DAYS = listOf("2026-12-16", "2026-12-17", "2026-12-18", "2026-12-19", "2026-12-20",
    "2026-12-21", "2026-12-22", "2026-12-23", "2026-12-24", "2026-12-25")

// Two days of hours for Zapopan in December: mild nights, warm afternoons, a storm cell this evening.
private val hourly: Hourly = run {
    val n = 48
    val time = (0 until n).map { "${DAYS[it / 24]}T${pad(it % 24)}:00" }
    val hod = (0 until n).map { it % 24 }
    // Daily cycle: minimum near 07:00, maximum near 15:00.
    val temp = hod.map { 17.5 - 8.5 * cos((it - 3) * PI / 12) }.map { (it * 10).roundToInt() / 10.0 }
    val code = (0 until n).map {
        when (it) {
            in 17..18 -> 95
            19 -> 63
            in 15..16, 20 -> 3
            in 10..14 -> 1
            else -> if (hod[it] in 7..17) 2 else 0
        }
    }
    val precip = (0 until n).map { mapOf(17 to 6.0, 18 to 16.0, 19 to 3.5, 20 to 0.4)[it] ?: 0.0 }
    val prob = (0 until n).map { i -> max(0, (precip[i] * 6).roundToInt() + if (i in 15..21) 35 else 2).coerceAtMost(95) }
    val gusts = hod.map { 12.0 + 14 * sin(max(0, it - 9) * PI / 12) }
    Hourly(
        time = time, temperature = temp,
        apparentTemperature = temp.map { it - 0.6 },
        humidity = temp.map { (95 - it * 2.2).roundToInt() },
        precipitationProbability = prob, precipitation = precip, weatherCode = code,
        visibility = code.map { if (it >= 61) 8000.0 else 24000.0 },
        pressure = hod.map { 1017 - 2 * sin(it * PI / 12) },
        windSpeed = gusts.map { it * 0.55 },
        windDirection = hod.map { 200.0 + it * 4 },
        windGusts = gusts.mapIndexed { i, g -> if (i == 17) 52.0 else g },
        uvIndex = hod.map { max(0.0, 7.5 * sin((it - 7) * PI / 11)) },
        dewPoint = temp.map { it - 9 },
        isDay = hod.map { it in 7..18 },
    )
}

val MOCK_FORECAST = Forecast(
    place = "Praderas del Centinela, Zapopan",
    lat = 20.7651, lon = -103.3929, timezone = "America/Mexico_City",
    current = Current(
        time = "2026-12-16T14:00", temperature = 25.4, apparentTemperature = 24.6, humidity = 39,
        isDay = true, precipitation = 0.0, weatherCode = 1, cloudCover = 22, pressure = 1015.0,
        windSpeed = 11.0, windDirection = 250.0, windGusts = 24.0, visibility = 24000.0,
        dewPoint = 10.2, uvIndex = 5.8,
    ),
    hourly = hourly,
    daily = Daily(
        time = DAYS,
        weatherCode = listOf(95, 2, 1, 61, 80, 3, 2, 0, 0, 1),
        max = listOf(26.0, 25.0, 26.0, 22.0, 21.0, 23.0, 24.0, 25.0, 25.0, 26.0),
        min = listOf(9.0, 10.0, 10.0, 12.0, 11.0, 9.0, 8.0, 8.0, 9.0, 9.0),
        precipitationProbability = listOf(85, 10, 5, 62, 70, 24, 8, 0, 0, 3),
        precipitationSum = listOf(25.9, 0.0, 0.0, 4.2, 6.8, 0.3, 0.0, 0.0, 0.0, 0.0),
        sunrise = DAYS.map { "${it}T07:22" }, sunset = DAYS.map { "${it}T18:15" },
        uvIndexMax = listOf(7.5, 7.8, 7.9, 5.1, 4.6, 6.9, 7.6, 7.9, 8.0, 7.9),
        windSpeedMax = listOf(15.0, 13.0, 12.0, 18.0, 20.0, 14.0, 11.0, 10.0, 11.0, 12.0),
        windGustsMax = listOf(52.0, 28.0, 26.0, 38.0, 41.0, 30.0, 24.0, 22.0, 23.0, 25.0),
        windDirection = listOf(250.0, 240.0, 230.0, 200.0, 190.0, 260.0, 270.0, 260.0, 250.0, 240.0),
        humidityMean = listOf(58, 49, 45, 66, 71, 55, 47, 44, 45, 46),
    ),
    minutely = Minutely(
        time = (0 until 12).map { "2026-12-16T${pad(14 + it / 4)}:${pad(it % 4 * 15)}" },
        precipitation = listOf(0.0, 0.0, 0.0, 0.2, 0.4, 0.3, 0.1, 0.0, 0.0, 0.0, 0.0, 0.0),
    ),
    air = Air(usAqi = 64, pm25 = 18.4, pm10 = 31.0, ozone = 74.0, no2 = 21.5),
)

// Sun and moon curves shaped like the real /api/astro output for Zapopan on 2026-12-16.
val MOCK_ASTRO = Astro(
    sunrise = "07:22", sunset = "18:15", moonrise = "12:33", moonset = "00:27",
    nowMin = 14 * 60, sunAltitude = 43.3, moonAltitude = 25.0,
    phase = "first_quarter", illumination = 0.45, nextFull = "2026-12-23", nextNew = "2027-01-07",
    curve = (0..96).map { i ->
        val m = i * 15
        // Sun crosses 0° at 07:22 / 18:15 and peaks 46°; moon crosses at 12:33 / 00:27 and peaks 67°.
        Triple(m, -9.5 + 55.5 * cos((m - 768) * PI / 720), -1 + 68 * cos((m - 1110) * PI / 720))
    },
)
