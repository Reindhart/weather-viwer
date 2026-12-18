package com.example.mobile

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.util.LruCache
import io.ktor.client.HttpClient
import io.ktor.client.call.body
import io.ktor.client.request.get
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import org.maplibre.android.MapLibre
import org.maplibre.android.camera.CameraPosition
import org.maplibre.android.geometry.LatLng
import org.maplibre.android.maps.Style
import org.maplibre.android.snapshotter.MapSnapshot
import org.maplibre.android.snapshotter.MapSnapshotter
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import kotlin.coroutines.resume
import kotlin.math.PI
import kotlin.math.floor
import kotlin.math.ln
import kotlin.math.log2
import kotlin.math.pow
import kotlin.math.tan

// What every home-screen widget draws: the forecast for the app's last place, plus sun and moon when available.
data class WidgetData(val forecast: Forecast, val astro: Astro?, val settings: Settings, val start: Int, val coords: Coords)

object WidgetRepo {
    private val lock = Mutex()
    private var cached: Pair<Long, WidgetData>? = null

    /**
     * Fresh data from the backend, else the last good answer saved on the device (null only before the first one).
     * All widgets refresh together, so one fetch serves them for a minute.
     */
    suspend fun load(): WidgetData? = lock.withLock {
        cached?.let { (at, d) -> if (System.currentTimeMillis() - at < 60_000) return d }
        val settings = Settings.decode(loadText("settings"))
        val c = loadCoords() ?: DEFAULT_COORDS
        val night = minutesOfDay().let { it >= 23 * 60 || it < 7 * 60 }
        val online = settings.nightRefresh || !night
        val http = HttpClient()
        try {
            suspend fun fetch(path: String, cache: String): String? =
                (if (online) withTimeoutOrNull(8_000) { runCatching { fetchText(http, path) }.getOrNull() } else null)
                    ?.also { saveText(cache, it) } ?: loadText(cache)
            val f = fetch(weatherPath(c), "cache-weather")
                ?.let { runCatching { parseWeather(Json.parseToJsonElement(it).jsonObject, c) }.getOrNull() } ?: return null
            val astro = fetch(astroPath(c, f.timezone), "cache-astro")
                ?.let { runCatching { parseAstro(Json.parseToJsonElement(it).jsonObject) }.getOrNull() }
            WidgetData(f, astro, settings, hourIndex(f), c).also { cached = System.currentTimeMillis() to it }
        } finally {
            http.close()
        }
    }

    // The hour on the device's clock, so a cached forecast still starts at "now" (the device and the place share a time zone).
    fun hourIndex(f: Forecast): Int {
        val now = SimpleDateFormat("yyyy-MM-dd'T'HH", Locale.ROOT).format(Date())
        return f.hourly.time.indexOfFirst { it.startsWith(now) }.takeIf { it >= 0 }
            ?: f.hourly.time.indexOfFirst { it.take(13) == f.current.time.take(13) }.coerceAtLeast(0)
    }
}

// Radar picture for the widget: an OpenFreeMap snapshot with RainViewer tiles laid on top, as one opaque bitmap.
object RadarRender {
    // One client for the process: tiles and frame lists come and go with every button press.
    private val http by lazy { HttpClient() }
    private var frames: Pair<Long, RadarFrames>? = null
    private var base: Pair<String, Bitmap>? = null
    private val tiles = LruCache<String, Bitmap>(96)

    suspend fun frames(): RadarFrames? {
        frames?.let { (at, f) -> if (System.currentTimeMillis() - at < 5 * 60_000) return f }
        return runCatching { fetchRadarFrames(http) }.getOrNull()?.also { frames = System.currentTimeMillis() to it } ?: frames?.second
    }

    // MapSnapshotter lives on the main thread; the bitmap comes back there too.
    private suspend fun baseMap(context: Context, c: Coords, zoom: Double, w: Int, h: Int, ratio: Float, dark: Boolean): Bitmap? {
        val key = "${c.lat},${c.lon},$zoom,$w,$h,$ratio,$dark"
        base?.let { (k, b) -> if (k == key) return b }
        val bmp = withContext(Dispatchers.Main) {
            MapLibre.getInstance(context)
            withTimeoutOrNull(7_000) {
                suspendCancellableCoroutine<Bitmap?> { cont ->
                    // MapLibre 11.5.1 draws its attribution overlay even with withLogo(false) and NPEs on
                    // the missing logo, crashing the app; we draw our own attribution in render().
                    val snap = object : MapSnapshotter(
                        context,
                        MapSnapshotter.Options(w, h).withPixelRatio(ratio).withLogo(false)
                            .withCameraPosition(CameraPosition.Builder().target(LatLng(c.lat, c.lon)).zoom(zoom).build())
                            .withStyleBuilder(Style.Builder().fromUri(if (dark) STYLE_DARK else STYLE_LIGHT)),
                    ) {
                        override fun addOverlay(mapSnapshot: MapSnapshot) = Unit
                    }
                    cont.invokeOnCancellation { snap.cancel() }
                    snap.start({ s -> if (cont.isActive) cont.resume(s.bitmap) }, { if (cont.isActive) cont.resume(null) })
                }
            }
        } ?: return null
        base = key to bmp
        return bmp
    }

    private suspend fun tile(url: String): Bitmap? = tiles.get(url) ?: runCatching {
        val bytes: ByteArray = http.get(url).body()
        BitmapFactory.decodeByteArray(bytes, 0, bytes.size)
    }.getOrNull()?.also { tiles.put(url, it) }

    /**
     * One radar frame over the base map, w×h logical px at `ratio` (the bitmap is w·ratio × h·ratio).
     * Null when the base map can't load; a frame whose tiles fail still shows the map.
     */
    suspend fun render(
        context: Context, c: Coords, zoom: Double, w: Int, h: Int, ratio: Float, dark: Boolean, host: String, frame: RadarFrame?,
    ): Bitmap? {
        val map = baseMap(context, c, zoom, w, h, ratio, dark) ?: return null
        val out = map.copy(Bitmap.Config.ARGB_8888, true)
        val canvas = Canvas(out)
        val paint = Paint(Paint.FILTER_BITMAP_FLAG or Paint.ANTI_ALIAS_FLAG)
        // Web Mercator in bitmap pixels: MapLibre zoom z spans 512·2^z logical px.
        val scale = out.width.toDouble() / w
        val world = 512 * 2.0.pow(zoom) * scale
        val cx = (c.lon + 180) / 360 * world
        val latR = c.lat * PI / 180
        val cy = (1 - ln(tan(latR) + 1 / kotlin.math.cos(latR)) / PI) / 2 * world
        val left = cx - out.width / 2.0
        val top = cy - out.height / 2.0
        if (frame != null) {
            // RainViewer's free tiles stop at zoom 7; past that they are scaled up.
            val z = floor(zoom + 1 + log2(scale)).toInt().coerceIn(0, 7)
            val n = 1 shl z
            val size = world / n
            paint.alpha = 204
            val urlPattern = radarTileUrl(host, frame)
            for (ty in floor(top / size).toInt()..floor((top + out.height) / size).toInt()) {
                if (ty !in 0 until n) continue
                for (tx in floor(left / size).toInt()..floor((left + out.width) / size).toInt()) {
                    val url = urlPattern.replace("{z}", "$z").replace("{x}", "${((tx % n) + n) % n}").replace("{y}", "$ty")
                    val bmp = tile(url) ?: continue
                    val x = (tx * size - left).toFloat()
                    val y = (ty * size - top).toFloat()
                    canvas.drawBitmap(bmp, null, RectF(x, y, x + size.toFloat(), y + size.toFloat()), paint)
                }
            }
        }
        paint.alpha = 255
        paint.color = 0xFFF59E0B.toInt()
        val r = 5f * scale.toFloat()
        canvas.drawCircle(out.width / 2f, out.height / 2f, r + 2 * scale.toFloat(), Paint(Paint.ANTI_ALIAS_FLAG).apply { color = 0xFFFFFFFF.toInt() })
        canvas.drawCircle(out.width / 2f, out.height / 2f, r, paint)
        // Attribution the map and radar sources ask for.
        paint.textSize = 9f * scale.toFloat()
        paint.color = if (dark) 0xB3FFFFFF.toInt() else 0xB3000000.toInt()
        val credit = "© OpenStreetMap · OpenFreeMap · RainViewer"
        // Bottom-left: the widget's buttons sit bottom-right.
        canvas.drawText(credit, 6 * scale.toFloat(), out.height - 4 * scale.toFloat(), paint)
        // Opaque 16-bit halves what crosses to the launcher.
        return out.copy(Bitmap.Config.RGB_565, false).also { out.recycle() }
    }
}
