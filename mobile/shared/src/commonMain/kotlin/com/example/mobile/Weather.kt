package com.example.mobile

import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

// 1:1 port of the pure helpers in web/src/lib/weather.ts. Keep both in sync.

data class Sky(val label: String, val icon: String)

// WMO code → label + Meteocons icon (day variant). Night swaps "-day" for "-night".
private val WMO = mapOf(
    0 to Sky("Despejado", "clear-day"),
    1 to Sky("Mayormente despejado", "partly-cloudy-day"),
    2 to Sky("Parcialmente nublado", "overcast-day"),
    3 to Sky("Nublado", "cloudy"),
    45 to Sky("Niebla", "fog-day"),
    48 to Sky("Niebla con escarcha", "fog-day"),
    51 to Sky("Llovizna ligera", "partly-cloudy-day-drizzle"),
    53 to Sky("Llovizna", "drizzle"),
    55 to Sky("Llovizna intensa", "drizzle"),
    56 to Sky("Llovizna helada", "sleet"),
    57 to Sky("Llovizna helada intensa", "sleet"),
    61 to Sky("Lluvia ligera", "partly-cloudy-day-rain"),
    63 to Sky("Lluvia", "rain"),
    65 to Sky("Lluvia fuerte", "rain"),
    66 to Sky("Lluvia helada", "sleet"),
    67 to Sky("Lluvia helada fuerte", "sleet"),
    71 to Sky("Nevada ligera", "partly-cloudy-day-snow"),
    73 to Sky("Nevada", "snow"),
    75 to Sky("Nevada fuerte", "snow"),
    77 to Sky("Granizo fino", "hail"),
    80 to Sky("Chubascos ligeros", "partly-cloudy-day-rain"),
    81 to Sky("Chubascos", "rain"),
    82 to Sky("Chubascos violentos", "thunderstorms-rain"),
    85 to Sky("Chubascos de nieve", "partly-cloudy-day-snow"),
    86 to Sky("Chubascos de nieve fuertes", "snow"),
    95 to Sky("Tormenta", "thunderstorms-day"),
    96 to Sky("Tormenta con granizo", "hail"),
    99 to Sky("Tormenta con granizo fuerte", "hail"),
)

fun sky(code: Int, isDay: Boolean = true): Sky {
    val s = WMO[code] ?: Sky("—", "not-available")
    return if (isDay) s else s.copy(icon = s.icon.replace("-day", "-night"))
}

private val DIRS = listOf("N", "NNE", "NE", "ENE", "E", "ESE", "SE", "SSE", "S", "SSO", "SO", "OSO", "O", "ONO", "NO", "NNO")
fun windDir(deg: Double): String = DIRS[(deg / 22.5).roundToInt() % 16]

fun uvLabel(uv: Double) = when {
    uv < 3 -> "Bajo"
    uv < 6 -> "Moderado"
    uv < 8 -> "Alto"
    uv < 11 -> "Muy alto"
    else -> "Extremo"
}
fun uvIcon(uv: Double) = if (uv < 0.5) "uv-index" else "uv-index-${min(11, uv.roundToInt())}"

data class AqiLevel(val label: String, val color: Long)

// US AQI scale.
fun aqiLevel(aqi: Int) = when {
    aqi <= 50 -> AqiLevel("Bueno", 0xFF4ADE80)
    aqi <= 100 -> AqiLevel("Moderado", 0xFFFACC15)
    aqi <= 150 -> AqiLevel("Dañino para grupos sensibles", 0xFFFB923C)
    aqi <= 200 -> AqiLevel("Dañino", 0xFFF87171)
    aqi <= 300 -> AqiLevel("Muy dañino", 0xFFC084FC)
    else -> AqiLevel("Peligroso", 0xFF9F1239)
}

// Moon phase ids from the backend (/api/astro, Solunatus) → label + Meteocons icon.
val MOON_PHASES = mapOf(
    "new_moon" to Sky("Luna nueva", "moon-new"),
    "waxing_crescent" to Sky("Luna creciente", "moon-waxing-crescent"),
    "first_quarter" to Sky("Cuarto creciente", "moon-first-quarter"),
    "waxing_gibbous" to Sky("Gibosa creciente", "moon-waxing-gibbous"),
    "full_moon" to Sky("Luna llena", "moon-full"),
    "waning_gibbous" to Sky("Gibosa menguante", "moon-waning-gibbous"),
    "last_quarter" to Sky("Cuarto menguante", "moon-last-quarter"),
    "waning_crescent" to Sky("Luna menguante", "moon-waning-crescent"),
)

enum class Theme { Light, Dark }

// Light from 07:00 to 18:29 local time (same rule as themeAt() on the web).
fun themeAt(minutesOfDay: Int) = if (minutesOfDay in 7 * 60 until 18 * 60 + 30) Theme.Light else Theme.Dark

data class Nowcast(val inMinutes: Int, val durationMinutes: Int, val peakMmH: Double, val intensity: String)

// Next rain episode in 15-minute slots (mm per slot).
fun nowcast(times: List<String>, mm: List<Double>, now: String): Nowcast? {
    val start = max(0, times.indexOfFirst { it >= now.take(16) })
    val slots = mm.drop(start)
    val first = slots.indexOfFirst { it >= 0.1 }
    if (first < 0) return null
    var end = first
    while (end < slots.size && slots[end] >= 0.1) end++
    val peak = slots.subList(first, end).max() * 4
    val intensity = if (peak < 2.5) "ligera" else if (peak < 7.6) "moderada" else "fuerte"
    return Nowcast(first * 15, (end - first) * 15, peak, intensity)
}

data class ExtremeAlert(val kind: String, val id: String, val title: String, val detail: String, val at: String)

// Alert kind → Meteocons icon.
val ALERT_ICONS = mapOf(
    "hail" to "hail", "storm" to "thunderstorms", "rain" to "rain", "wind" to "wind",
    "heat" to "thermometer-warmer", "frost" to "thermometer-colder", "uv" to "uv-index-11", "cyclone" to "hurricane",
)

// Extreme-weather thresholds over the next `hours` of forecast from index `start`.
// Each rule reports its first hour and its worst value. Derived from the model, not an official warning.
fun extremeAlerts(h: Hourly, start: Int, hours: Int = 24): List<ExtremeAlert> {
    val idx = (start until min(start + hours, h.time.size)).toList()
    fun rule(
        id: String, title: String, hit: (Int) -> Boolean, detail: (Double) -> String,
        value: (Int) -> Double, worst: (List<Double>) -> Double = { it.max() },
    ): List<ExtremeAlert> {
        val hits = idx.filter(hit)
        if (hits.isEmpty()) return emptyList()
        val at = h.time[hits[0]]
        return listOf(ExtremeAlert(id, "$id@${at.take(10)}", title, detail(worst(hits.map(value))), at))
    }
    val code = { i: Int -> h.weatherCode[i] }
    val hail = rule("hail", "Tormenta con granizo", { code(it) == 96 || code(it) == 99 }, { "Posible granizo y actividad eléctrica." }, { code(it).toDouble() })
    val storm = if (hail.isNotEmpty()) emptyList() else
        rule("storm", "Tormenta eléctrica", { code(it) == 95 }, { "Rayos y lluvia fuerte posibles." }, { code(it).toDouble() })
    return hail + storm +
        rule("rain", "Lluvia intensa", { h.precipitation[it] >= 15 }, { "Hasta ${it.roundToInt()} mm en una hora." }, { h.precipitation[it] }) +
        rule("wind", "Rachas fuertes", { h.windGusts[it] >= 70 }, { "Rachas de hasta ${it.roundToInt()} km/h." }, { h.windGusts[it] }) +
        rule("heat", "Calor extremo", { h.apparentTemperature[it] >= 40 }, { "Sensación térmica de hasta ${it.roundToInt()}°C." }, { h.apparentTemperature[it] }) +
        rule("frost", "Helada", { h.temperature[it] <= 0 }, { "Temperatura de hasta ${it.roundToInt()}°C." }, { h.temperature[it] }, { it.min() }) +
        rule("uv", "Radiación UV extrema", { h.uvIndex[it] >= 11 }, { "Índice UV de hasta ${it.roundToInt()}. Evita el sol al mediodía." }, { h.uvIndex[it] })
}

// Saffir-Simpson class from maximum sustained wind (km/h).
fun cycloneClass(windKmh: Double): String = when {
    windKmh < 63 -> "Depresión tropical"
    windKmh < 119 -> "Tormenta tropical"
    else -> "Huracán categoría ${listOf(154, 178, 209, 252).count { windKmh >= it } + 1}"
}

data class Storm(val name: String?, val alert: String, val windKmh: Double?, val km: Int)

fun stormAlert(s: Storm) =
    "${s.windKmh?.let(::cycloneClass) ?: "Ciclón tropical"} ${s.name ?: ""} a ${s.km} km de tu ubicación.".replace(Regex("\\s+"), " ")

// "2026-12-16" → "mié" (Sakamoto's day-of-week, no date library needed).
fun weekdayShort(iso: String): String {
    val t = intArrayOf(0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4)
    val (y0, m, d) = iso.take(10).split("-").map { it.toInt() }
    val y = if (m < 3) y0 - 1 else y0
    val dow = (y + y / 4 - y / 100 + y / 400 + t[m - 1] + d) % 7
    return listOf("dom", "lun", "mar", "mié", "jue", "vie", "sáb")[dow]
}
