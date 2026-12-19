package com.example.mobile

import kotlin.math.roundToInt

// The "Indicadores" widget: up to six readings the user picks, each with its glossary range (word and color).

const val MAX_INDICATORS = 6

// Order of the picker. Ids match the glossary topics, except "sun" (no ranges).
val INDICATORS = listOf(
    "uv" to "Índice UV", "humidity" to "Humedad", "feels" to "Sensación real", "wind" to "Viento",
    "precipitation" to "Precipitación", "aqi" to "Calidad del aire", "pressure" to "Presión",
    "clouds" to "Nubosidad", "visibility" to "Visibilidad", "dew" to "Punto de rocío", "sun" to "Sol",
)
val DEFAULT_INDICATORS = listOf("uv", "humidity", "feels", "wind", "precipitation", "aqi")

// One widget cell. `band` and `color` come from the glossary range holding the value.
data class Reading(val label: String, val value: String, val band: String?, val color: Long?)

/** The reading for `id`, or null when there is no data for it (air quality is optional). `nowMin` picks sunrise or sunset. */
fun reading(id: String, f: Forecast, s: Settings, nowMin: Int): Reading? {
    val c = f.current
    fun banded(label: String, value: String, metric: Double): Reading {
        val t = GLOSSARY.getValue(id)
        val b = t.bands.getOrNull(t.bandIndex(metric))
        return Reading(label, value, b?.label, b?.color)
    }
    return when (id) {
        "uv" -> banded("Índice UV", c.uvIndex.roundToInt().toString(), c.uvIndex)
        "humidity" -> banded("Humedad", "${c.humidity} %", c.humidity.toDouble())
        "feels" -> banded("Sensación", s.deg(c.apparentTemperature), c.apparentTemperature)
        "wind" -> banded("Viento", s.windText(c.windSpeed), c.windSpeed)
        "precipitation" -> banded("Precipitación", "${c.precipitation} mm", c.precipitation)
        "aqi" -> f.air?.let { banded("Calidad del aire", "ICA ${it.usAqi}", it.usAqi.toDouble()) }
        "pressure" -> banded("Presión", s.pressureText(c.pressure), c.pressure)
        "clouds" -> banded("Nubosidad", "${c.cloudCover} %", c.cloudCover.toDouble())
        "visibility" -> banded("Visibilidad", "${(c.visibility / 1000).roundToInt()} km", c.visibility / 1000)
        "dew" -> banded("Punto de rocío", s.deg(c.dewPoint), c.dewPoint)
        "sun" -> {
            fun min(hm: String) = hm.split(':').let { (h, m) -> h.toInt() * 60 + m.toInt() }
            val rise = f.daily.sunrise[0].drop(11)
            val set = f.daily.sunset[0].drop(11)
            val day = runCatching { nowMin in min(rise) until min(set) }.getOrDefault(true)
            Reading(if (day) "Atardecer" else "Amanecer", if (day) set else rise, null, null)
        }
        else -> null
    }
}

// The picks of each widget instance, saved as "uv,humidity,…" under its app-widget id.
fun loadIndicators(widgetId: Int): List<String> =
    loadText("indicators-$widgetId")?.split(',')?.filter { id -> INDICATORS.any { it.first == id } }?.takeIf { it.isNotEmpty() }
        ?: DEFAULT_INDICATORS

fun saveIndicators(widgetId: Int, ids: List<String>) = saveText("indicators-$widgetId", ids.take(MAX_INDICATORS).joinToString(","))
