package com.example.mobile

import io.ktor.client.HttpClient
import io.ktor.client.request.get
import io.ktor.client.statement.bodyAsText
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long

// Radar data, same sources as web/src/lib/RadarMap.svelte. The client asks RainViewer and NASA directly (no key).

const val STYLE_LIGHT = "https://tiles.openfreemap.org/styles/liberty"
const val STYLE_DARK = "https://tiles.openfreemap.org/styles/fiord"
const val SATELLITE_TILES =
    "https://gibs.earthdata.nasa.gov/wmts/epsg3857/best/GOES-East_ABI_GeoColor/default/default/GoogleMapsCompatible_Level7/{z}/{y}/{x}.png"
const val RAINVIEWER_URL = "https://api.rainviewer.com/public/weather-maps.json"

data class RadarFrame(val time: Long, val path: String)
data class RadarFrames(val host: String, val frames: List<RadarFrame>)

// Free tier: radar.past only (~2 h, 10-minute frames); nowcast comes back empty.
fun parseRainViewer(json: String): RadarFrames {
    val root = Json.parseToJsonElement(json).jsonObject
    val past = root["radar"]?.jsonObject?.get("past")?.jsonArray.orEmpty()
    return RadarFrames(
        host = root.getValue("host").jsonPrimitive.content,
        frames = past.map { val f = it.jsonObject; RadarFrame(f.getValue("time").jsonPrimitive.long, f.getValue("path").jsonPrimitive.content) },
    )
}

// RainViewer free tier: color scheme 2 (Universal Blue) only, smoothed, snow shown; tiles exist up to zoom 7.
// `size` 512 doubles the detail at the same zoom: what phones need, since zoom 8+ is not on the free tier.
fun radarTileUrl(host: String, f: RadarFrame, size: Int = 256) = "$host${f.path}/$size/{z}/{x}/{y}/2/1_1.png"

suspend fun fetchRadarFrames(http: HttpClient): RadarFrames = parseRainViewer(http.get(RAINVIEWER_URL).bodyAsText())

// What the native map draws; the Compose controls own it.
/** Zoom the radar opens at and the recenter button flies back to: close enough for streets (radar tiles
 * overzoom past 7). Same value in every port. */
const val HOME_ZOOM = 9.0

data class RadarState(
    val dark: Boolean,
    val host: String,
    val frames: List<RadarFrame>,
    val current: Int,
    val radar: Boolean,
    val satellite: Boolean,
    val owm: Set<String> = emptySet(), // visible OpenWeather layers (via the backend tile proxy)
    val recenter: Int = 0, // bumped by the "my location" button; each change flies back to the user
    // Same idea for the zoom buttons and the compass: each bump is one step / one turn back to north.
    val zoomIn: Int = 0,
    val zoomOut: Int = 0,
    val north: Int = 0,
)

// RainViewer "Universal Blue" from 10 to 65 dBZ (web/src/lib/legend.ts RAIN_GRADIENT).
val RAIN_GRADIENT = listOf(
    0xFFCEC087, 0xFF88DDEE, 0xFF00A3E0, 0xFF0077AA, 0xFF005588, 0xFFFFEE00,
    0xFFFFAA00, 0xFFFF4400, 0xFFC10000, 0xFFFFAAFF, 0xFFFF77FF, 0xFFFFFFFF,
)
