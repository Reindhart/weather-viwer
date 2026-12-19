package com.example.mobile

import kotlin.math.roundToInt

// User settings (units, theme, night refresh, notifications), stored as "key=value" lines through Prefs.

enum class TempUnit(val label: String) { C("°C"), F("°F") }
enum class WindUnit(val label: String) { Kmh("km/h"), Ms("m/s"), Mph("mph"), Kn("nudos") }
enum class PressureUnit(val label: String) { Hpa("hPa"), Mbar("mbar"), InHg("inHg"), MmHg("mmHg") }

data class Settings(
    val temp: TempUnit = TempUnit.C,
    val wind: WindUnit = WindUnit.Kmh,
    val pressure: PressureUnit = PressureUnit.Hpa,
    val theme: ThemeMode = ThemeMode.Auto,
    val nightRefresh: Boolean = true, // widgets also refresh between 23:00 and 07:00
    val notify: NotifySettings = NotifySettings(),
) {
    // Values from the backend are °C, km/h and hPa.
    fun t(c: Double): Int = (if (temp == TempUnit.F) c * 9 / 5 + 32 else c).roundToInt()
    fun deg(c: Double) = "${t(c)}°"

    fun windValue(kmh: Double): String = when (wind) {
        WindUnit.Kmh -> kmh.f1()
        WindUnit.Ms -> (kmh / 3.6).f1()
        WindUnit.Mph -> (kmh / 1.609344).f1()
        WindUnit.Kn -> (kmh / 1.852).f1()
    }
    fun windText(kmh: Double) = "${windValue(kmh)} ${wind.label}" // no-break space: the unit never wraps alone

    fun pressureValue(hpa: Double): String = when (pressure) {
        PressureUnit.Hpa, PressureUnit.Mbar -> hpa.f0()
        PressureUnit.InHg -> ((hpa * 0.02953 * 100).roundToInt() / 100.0).toString()
        PressureUnit.MmHg -> (hpa * 0.750062).f0()
    }
    fun pressureText(hpa: Double) = "${pressureValue(hpa)} ${pressure.label}"

    fun encode(): String = listOf(
        "temp" to temp.name, "wind" to wind.name, "pressure" to pressure.name, "theme" to theme.name,
        "night" to nightRefresh, "n.startEnd" to notify.startEnd, "n.umbrella" to notify.umbrella, "n.radius" to notify.radius, "n.km" to notify.km,
        "n.extreme" to notify.extreme, "n.storms" to notify.storms, "n.health" to notify.health.joinToString(","),
    ).joinToString("\n") { (k, v) -> "$k=$v" }

    companion object {
        // Unknown or missing keys keep their defaults, so old saved settings never break a newer app.
        fun decode(s: String?): Settings {
            val m = s.orEmpty().lines().mapNotNull { l -> l.split('=', limit = 2).takeIf { it.size == 2 }?.let { it[0] to it[1] } }.toMap()
            val d = Settings()
            fun b(k: String, def: Boolean) = m[k]?.toBooleanStrictOrNull() ?: def
            return Settings(
                temp = TempUnit.entries.firstOrNull { it.name == m["temp"] } ?: d.temp,
                wind = WindUnit.entries.firstOrNull { it.name == m["wind"] } ?: d.wind,
                pressure = PressureUnit.entries.firstOrNull { it.name == m["pressure"] } ?: d.pressure,
                theme = ThemeMode.entries.firstOrNull { it.name == m["theme"] } ?: d.theme,
                nightRefresh = b("night", d.nightRefresh),
                notify = NotifySettings(
                    startEnd = b("n.startEnd", false), umbrella = b("n.umbrella", false), radius = b("n.radius", false),
                    km = m["n.km"]?.toIntOrNull()?.takeIf { it in listOf(10, 25, 50) } ?: 25,
                    extreme = b("n.extreme", false), storms = b("n.storms", false),
                    health = m["n.health"].orEmpty().split(',').filter { it in HEALTH_IDS }.toSet(),
                ),
            )
        }
    }
}

// Eight-point compass name for card titles ("Oeste"), where the 16-point code (windDir) is too terse.
private val DIR_NAMES = listOf("Norte", "Noreste", "Este", "Sureste", "Sur", "Suroeste", "Oeste", "Noroeste")
fun windName(deg: Double): String = DIR_NAMES[((deg / 45).roundToInt() % 8 + 8) % 8]

// Short air-quality word for tight spots (widgets), same US AQI bands as aqiLevel().
fun aqiShort(aqi: Int) = when {
    aqi <= 50 -> "Buena"
    aqi <= 100 -> "Moderada"
    aqi <= 150 -> "Mala"
    aqi <= 200 -> "Dañina"
    aqi <= 300 -> "Muy dañina"
    else -> "Peligrosa"
}

// The mascot's look for the current weather: what the penguin wears and which sky sits behind it.
enum class Backdrop { ClearDay, ClearNight, Cloudy, Fog, Rain, Storm, Snow }

data class Mascot(
    val backdrop: Backdrop,
    val mask: Boolean,       // unhealthy air
    val umbrella: Boolean,   // rain, drizzle, showers, storms
    val sunglasses: Boolean, // clear daytime sky
    val beanie: Boolean,     // cold or snow
    val sleepy: Boolean,     // night without rain
)

fun backdrop(code: Int, isDay: Boolean): Backdrop = when (code) {
    0, 1 -> if (isDay) Backdrop.ClearDay else Backdrop.ClearNight
    2, 3 -> Backdrop.Cloudy
    45, 48 -> Backdrop.Fog
    in 51..67, in 80..82 -> Backdrop.Rain
    in 71..77, 85, 86 -> Backdrop.Snow
    in 95..99 -> Backdrop.Storm
    else -> Backdrop.Cloudy
}

fun mascot(code: Int, isDay: Boolean, tempC: Double, aqi: Int?): Mascot {
    val b = backdrop(code, isDay)
    val wet = b == Backdrop.Rain || b == Backdrop.Storm
    return Mascot(
        backdrop = b,
        mask = (aqi ?: 0) > 150,
        umbrella = wet,
        sunglasses = b == Backdrop.ClearDay,
        beanie = b == Backdrop.Snow || tempC < 12,
        sleepy = !isDay && !wet,
    )
}
