package com.example.mobile

import io.ktor.client.HttpClient
import io.ktor.client.request.get
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.bodyAsText
import io.ktor.http.isSuccess
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlin.math.roundToInt

// Debug builds talk to the PC's backend (`adb reverse tcp:8000 tcp:8000` maps the phone's localhost to it);
// release builds to the deployed one.
const val API_LOCAL = "http://localhost:8000"
const val API_PROD = "https://limited-clarine-penguinapple-6c2982b8.cloud.mistral.run"
val API_BASE: String get() = if (isDebugBuild()) API_LOCAL else API_PROD

data class Coords(val lat: Double, val lon: Double, val label: String)

val DEFAULT_COORDS = Coords(20.7517, -103.39, "Guadalajara (predeterminada)")

class ApiException(message: String) : Exception(message)

// Raw body, for callers that keep a copy (the widgets cache the last good answer).
suspend fun fetchText(http: HttpClient, path: String): String {
    val res: HttpResponse = http.get("$API_BASE$path")
    if (!res.status.isSuccess()) throw ApiException("HTTP ${res.status.value}")
    return res.bodyAsText()
}

private suspend fun HttpClient.getJson(path: String): JsonObject = Json.parseToJsonElement(fetchText(this, path)).jsonObject

fun weatherPath(c: Coords) = "/api/weather?lat=${c.lat}&lon=${c.lon}"
fun astroPath(c: Coords, tz: String) = "/api/astro?lat=${c.lat}&lon=${c.lon}&tz=$tz"

// Open-Meteo arrays may hold nulls (missing hours); they read as 0 so the screens never crash on a gap.
private fun JsonObject.num(k: String) = this[k]?.jsonPrimitive?.doubleOrNull ?: 0.0
private fun JsonObject.str(k: String) = this[k]?.jsonPrimitive?.contentOrNull ?: ""
private fun JsonObject.arr(k: String): JsonArray = this[k] as? JsonArray ?: JsonArray(emptyList())
private fun JsonObject.nums(k: String) = arr(k).map { it.jsonPrimitive.doubleOrNull ?: 0.0 }
private fun JsonObject.ints(k: String) = nums(k).map { it.roundToInt() }
private fun JsonObject.strs(k: String) = arr(k).map { it.jsonPrimitive.contentOrNull ?: "" }

// /api/weather → { forecast, air_quality, place } (Open-Meteo JSON passed through by the backend).
fun parseWeather(root: JsonObject, coords: Coords): Forecast {
    val f = root.getValue("forecast").jsonObject
    val c = f.getValue("current").jsonObject
    val h = f.getValue("hourly").jsonObject
    val d = f.getValue("daily").jsonObject
    val m = f["minutely_15"]?.jsonObject ?: JsonObject(emptyMap())
    val aq = (root["air_quality"] as? JsonObject)?.get("current")?.let { it as? JsonObject }
    return Forecast(
        place = root["place"]?.takeIf { it !is JsonNull }?.jsonPrimitive?.contentOrNull ?: coords.label,
        lat = coords.lat, lon = coords.lon, timezone = f.str("timezone"),
        current = Current(
            time = c.str("time"), temperature = c.num("temperature_2m"), apparentTemperature = c.num("apparent_temperature"),
            humidity = c.num("relative_humidity_2m").roundToInt(), isDay = c.num("is_day") == 1.0,
            precipitation = c.num("precipitation"), weatherCode = c.num("weather_code").toInt(),
            cloudCover = c.num("cloud_cover").roundToInt(), pressure = c.num("pressure_msl"),
            windSpeed = c.num("wind_speed_10m"), windDirection = c.num("wind_direction_10m"), windGusts = c.num("wind_gusts_10m"),
            visibility = c.num("visibility"), dewPoint = c.num("dew_point_2m"), uvIndex = c.num("uv_index"),
        ),
        hourly = Hourly(
            time = h.strs("time"), temperature = h.nums("temperature_2m"), apparentTemperature = h.nums("apparent_temperature"),
            humidity = h.ints("relative_humidity_2m"), precipitationProbability = h.ints("precipitation_probability"),
            precipitation = h.nums("precipitation"), weatherCode = h.ints("weather_code"), visibility = h.nums("visibility"),
            pressure = h.nums("pressure_msl"), windSpeed = h.nums("wind_speed_10m"), windDirection = h.nums("wind_direction_10m"),
            windGusts = h.nums("wind_gusts_10m"), uvIndex = h.nums("uv_index"), dewPoint = h.nums("dew_point_2m"),
            isDay = h.ints("is_day").map { it == 1 },
        ),
        daily = Daily(
            time = d.strs("time"), weatherCode = d.ints("weather_code"), max = d.nums("temperature_2m_max"), min = d.nums("temperature_2m_min"),
            precipitationProbability = d.ints("precipitation_probability_max"), precipitationSum = d.nums("precipitation_sum"),
            sunrise = d.strs("sunrise"), sunset = d.strs("sunset"), uvIndexMax = d.nums("uv_index_max"),
            windSpeedMax = d.nums("wind_speed_10m_max"), windGustsMax = d.nums("wind_gusts_10m_max"),
            windDirection = d.nums("wind_direction_10m_dominant"), humidityMean = d.ints("relative_humidity_2m_mean"),
        ),
        minutely = Minutely(m.strs("time"), m.nums("precipitation")),
        air = aq?.let { Air(it.num("us_aqi").roundToInt(), it.num("pm2_5"), it.num("pm10"), it.num("ozone"), it.num("nitrogen_dioxide")) },
    )
}

// /api/astro (Solunatus on the backend).
fun parseAstro(a: JsonObject): Astro {
    val now = a.getValue("now").jsonObject
    val moon = a.getValue("moon").jsonObject
    fun opt(k: String) = a[k]?.takeIf { it !is JsonNull }?.jsonPrimitive?.contentOrNull
    return Astro(
        sunrise = opt("sunrise"), sunset = opt("sunset"), moonrise = opt("moonrise"), moonset = opt("moonset"),
        nowMin = now["min"]?.jsonPrimitive?.intOrNull ?: 0,
        sunAltitude = now.num("sun_altitude"), moonAltitude = now.num("moon_altitude"),
        phase = moon.str("phase"), illumination = moon.num("illumination"),
        nextFull = opt("next_full") ?: "", nextNew = opt("next_new") ?: "",
        curve = a.arr("curve").map { val p = it.jsonObject; Triple(p.num("min").toInt(), p.num("sun"), p.num("moon")) },
    )
}

// /api/storms (GDACS): active tropical cyclones near the user.
fun parseStorms(s: JsonObject): List<Storm> = s.arr("storms").map {
    val o = it.jsonObject
    Storm(
        name = o["name"]?.takeIf { n -> n !is JsonNull }?.jsonPrimitive?.contentOrNull,
        alert = o.str("alert"),
        windKmh = o["wind_kmh"]?.jsonPrimitive?.doubleOrNull,
        km = o.num("km").roundToInt(),
    )
}

suspend fun fetchWeather(http: HttpClient, c: Coords) = parseWeather(http.getJson(weatherPath(c)), c)
suspend fun fetchAstro(http: HttpClient, c: Coords, tz: String) = parseAstro(http.getJson(astroPath(c, tz)))
suspend fun fetchStorms(http: HttpClient, c: Coords) = parseStorms(http.getJson("/api/storms?lat=${c.lat}&lon=${c.lon}"))

// One tile tells whether the backend's OpenWeather key works, instead of a map full of failed tiles.
suspend fun owmAvailable(http: HttpClient) = runCatching { http.get("$API_BASE/api/tiles/clouds_new/0/0/0.png").status.isSuccess() }.getOrDefault(false)

fun owmTileUrl(layer: String) = "$API_BASE/api/tiles/$layer/{z}/{x}/{y}.png"
