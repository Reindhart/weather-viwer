package com.example.mobile.widget

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.res.Configuration
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.RectF
import android.os.Bundle
import android.util.LruCache
import android.view.View
import android.widget.RemoteViews
import com.example.mobile.ACTION_REFRESH_WIDGETS
import com.example.mobile.Art
import com.example.mobile.Backdrop
import com.example.mobile.backdrop
import com.example.mobile.MOON_PHASES
import com.example.mobile.MainActivity
import com.example.mobile.R
import com.example.mobile.WidgetData
import com.example.mobile.WidgetRepo
import com.example.mobile.aqiLevel
import com.example.mobile.aqiShort
import com.example.mobile.initPlatform
import com.example.mobile.loadIndicators
import com.example.mobile.reading
import com.example.mobile.mascot
import com.example.mobile.mascotLabel
import com.example.mobile.minutesOfDay
import com.example.mobile.sky
import com.example.mobile.weekdayShort
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import kotlin.math.min
import kotlin.math.roundToInt

// Home-screen widgets with plain RemoteViews (no extra library). Every provider shares the data load in WidgetRepo;
// each one only draws its own layout. Updates come from the system every 30 min and from the app after each forecast.

enum class Kind(val layout: Int) {
    Forecast(R.layout.widget_forecast), Summary(R.layout.widget_summary), Compact(R.layout.widget_compact),
    Hours(R.layout.widget_hours), Days(R.layout.widget_days), Clear(R.layout.widget_clear), ClearSmall(R.layout.widget_clear_small),
    Moon(R.layout.widget_moon), Sun(R.layout.widget_sun), Penguin(R.layout.widget_penguin), PenguinHours(R.layout.widget_penguin_hours),
    Glacier(R.layout.widget_glacier), GlacierHours(R.layout.widget_glacier_hours), Radar(R.layout.widget_radar),
    Indicators(R.layout.widget_indicators),
}

// Widgets whose background is the weather's sky (SkyRoot layouts).
private val SKY_KINDS = setOf(Kind.Forecast, Kind.Summary, Kind.Compact, Kind.Hours, Kind.Days, Kind.PenguinHours, Kind.Glacier, Kind.GlacierHours, Kind.Indicators)

internal val widgetScope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

abstract class WeatherWidget(private val kind: Kind) : AppWidgetProvider() {
    override fun onReceive(context: Context, intent: Intent) {
        initPlatform(context)
        if (intent.action == ACTION_REFRESH_WIDGETS) refresh(context) else super.onReceive(context, intent)
    }

    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) = refresh(context)

    // Resized: bitmaps are drawn to the widget's size, so redraw.
    override fun onAppWidgetOptionsChanged(context: Context, manager: AppWidgetManager, id: Int, options: Bundle) = refresh(context)

    protected fun ids(context: Context): IntArray =
        AppWidgetManager.getInstance(context).getAppWidgetIds(ComponentName(context, this::class.java))

    // goAsync keeps the receiver alive up to ~10 s; the work stops before that.
    protected fun async(block: suspend () -> Unit) {
        val pending = goAsync()
        widgetScope.launch {
            try {
                withTimeoutOrNull(9_000) { block() }
            } finally {
                pending.finish()
            }
        }
    }

    private fun refresh(context: Context) {
        val ids = ids(context)
        if (ids.isEmpty()) return
        async {
            val manager = AppWidgetManager.getInstance(context)
            val data = WidgetRepo.load()
            if (data != null && this is RadarWidget) return@async drawRadar(context, ids, data)
            ids.forEach { id ->
                val views = if (data == null) Render.message(context) else Render.views(context, kind, data, manager.getAppWidgetOptions(id), id)
                manager.updateAppWidget(id, views)
            }
        }
    }
}

class ForecastWidget : WeatherWidget(Kind.Forecast)
class SummaryWidget : WeatherWidget(Kind.Summary)
class CompactWidget : WeatherWidget(Kind.Compact)
class HoursWidget : WeatherWidget(Kind.Hours)
class DaysWidget : WeatherWidget(Kind.Days)
class ClearWidget : WeatherWidget(Kind.Clear)
class ClearSmallWidget : WeatherWidget(Kind.ClearSmall)
class MoonWidget : WeatherWidget(Kind.Moon)
class SunWidget : WeatherWidget(Kind.Sun)
class PenguinWidget : WeatherWidget(Kind.Penguin)
class PenguinHoursWidget : WeatherWidget(Kind.PenguinHours)
class GlacierWidget : WeatherWidget(Kind.Glacier)
class GlacierHoursWidget : WeatherWidget(Kind.GlacierHours)
class IndicatorsWidget : WeatherWidget(Kind.Indicators)

internal object Render {
    private const val ICONS = "composeResources/mobile.shared.generated.resources/drawable"
    private val icons = LruCache<String, Bitmap>(48)

    // Meteocons PNGs from the shared module's resources, scaled down: every bitmap crosses to the launcher.
    fun icon(context: Context, name: String, px: Int): Bitmap? {
        val key = "$name@$px"
        icons.get(key)?.let { return it }
        val file = name.replace('-', '_')
        val raw = runCatching { context.assets.open("$ICONS/$file.png").use(BitmapFactory::decodeStream) }.getOrNull()
            ?: runCatching { context.assets.open("$ICONS/not_available.png").use(BitmapFactory::decodeStream) }.getOrNull() ?: return null
        return Bitmap.createScaledBitmap(raw, px, px, true).also { icons.put(key, it) }
    }

    fun openApp(context: Context, tab: String? = null): PendingIntent {
        val intent = Intent(context, MainActivity::class.java)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP)
        if (tab != null) intent.putExtra(MainActivity.EXTRA_TAB, tab)
        return PendingIntent.getActivity(context, tab.hashCode(), intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
    }

    fun message(context: Context) = RemoteViews(context.packageName, R.layout.widget_message).apply {
        setOnClickPendingIntent(R.id.root, openApp(context))
    }

    fun dark(context: Context) =
        context.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK == Configuration.UI_MODE_NIGHT_YES

    // Widget size in px from the launcher's options (portrait: min width × max height).
    private fun sizePx(context: Context, options: Bundle, defW: Int, defH: Int): Pair<Int, Int> {
        val d = context.resources.displayMetrics.density
        val w = options.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH).takeIf { it > 0 } ?: defW
        val h = options.getInt(AppWidgetManager.OPTION_APPWIDGET_MAX_HEIGHT).takeIf { it > 0 } ?: defH
        return (w * d).roundToInt() to (h * d).roundToInt()
    }

    fun views(context: Context, kind: Kind, d: WidgetData, options: Bundle, id: Int): RemoteViews {
        val v = RemoteViews(context.packageName, kind.layout)
        val s = d.settings
        val f = d.forecast
        val cur = f.current
        val k = sky(cur.weatherCode, cur.isDay)
        val range = "${s.deg(f.daily.max[0])}/${s.deg(f.daily.min[0])}"
        val aqi = f.air?.usAqi
        v.setOnClickPendingIntent(R.id.root, openApp(context))
        // Fields absent from a layout are skipped by RemoteViews, so the shared ones are set for every kind.
        v.setTextViewText(R.id.temp, s.deg(cur.temperature))
        v.setTextViewText(R.id.place, f.place)
        v.setContentDescription(R.id.temp, "${s.deg(cur.temperature)}, ${k.label}")
        icon(context, k.icon, 144)?.let { v.setImageViewBitmap(R.id.icon, it) }
        aqiChip(v, aqi)
        if (kind in SKY_KINDS) v.setInt(R.id.root, "setBackgroundResource", skyBg(cur.weatherCode, cur.isDay))
        when (kind) {
            Kind.Forecast -> {
                v.setTextViewText(R.id.cond, "${k.label} · $range")
                hours(context, v, d, 6)
                dayRows(context, v, d, 4)
            }
            Kind.Summary -> {
                v.setTextViewText(R.id.cond, k.label)
                v.setTextViewText(R.id.range, "Máx ${s.deg(f.daily.max[0])} · Mín ${s.deg(f.daily.min[0])}")
            }
            Kind.Compact, Kind.Hours, Kind.Days -> {
                v.setTextViewText(R.id.cond, "${k.label} · $range")
                if (kind == Kind.Hours) hours(context, v, d, 6)
                if (kind == Kind.Days) dayCols(context, v, d, 4, R.layout.cell_day_col)
            }
            Kind.Clear, Kind.ClearSmall -> {
                v.setTextViewText(R.id.cond, k.label + (aqi?.let { " | ICA $it" } ?: ""))
                v.setTextViewText(R.id.date, SimpleDateFormat("EEEE, d 'de' MMMM", Locale.forLanguageTag("es")).format(Date()).replaceFirstChar { it.uppercase() })
                if (kind == Kind.Clear) dayCols(context, v, d, 4, R.layout.cell_day_col_clear)
            }
            Kind.Moon -> moon(context, v, d, options)
            Kind.Sun -> sun(context, v, d, options)
            Kind.Penguin, Kind.PenguinHours -> {
                v.setTextViewText(R.id.cond, k.label)
                penguin(context, v, d, options, kind)
                if (kind == Kind.PenguinHours) hours(context, v, d, 4)
            }
            Kind.Glacier, Kind.GlacierHours -> {
                v.setTextViewText(R.id.cond, if (kind == Kind.Glacier) k.label else "${k.label} · $range")
                glacier(context, v, d, options, kind)
                if (kind == Kind.GlacierHours) hours(context, v, d, 6)
            }
            Kind.Radar -> Unit // RadarWidget draws itself
            Kind.Indicators -> indicators(context, v, d, id)
        }
        return v
    }

    // Up to six picked readings, three per row; the second row hides when three or fewer fit in the first.
    private fun indicators(context: Context, v: RemoteViews, d: WidgetData, id: Int) {
        v.setOnClickPendingIntent(R.id.edit, IndicatorsConfigActivity.open(context, id))
        val cells = loadIndicators(id).mapNotNull { reading(it, d.forecast, d.settings, minutesOfDay()) }
        v.removeAllViews(R.id.row1)
        v.removeAllViews(R.id.row2)
        cells.forEachIndexed { i, r ->
            val cell = RemoteViews(context.packageName, R.layout.cell_indicator)
            cell.setTextViewText(R.id.label, r.label)
            cell.setTextViewText(R.id.value, r.value)
            if (r.band == null) cell.setViewVisibility(R.id.band_row, View.GONE)
            else cell.setTextViewText(R.id.band, r.band)
            if (r.color == null) cell.setViewVisibility(R.id.dot, View.GONE)
            else cell.setInt(R.id.dot, "setColorFilter", r.color!!.toInt())
            cell.setContentDescription(R.id.value, listOfNotNull(r.label, r.value, r.band).joinToString(", "))
            v.addView(if (i < 3) R.id.row1 else R.id.row2, cell)
        }
        v.setViewVisibility(R.id.row2, if (cells.size > 3) View.VISIBLE else View.GONE)
    }

    private fun aqiChip(v: RemoteViews, aqi: Int?) {
        if (aqi == null) return v.setViewVisibility(R.id.aqi, View.GONE)
        v.setViewVisibility(R.id.aqi, View.VISIBLE)
        v.setTextViewText(R.id.aqi_text, "ICA $aqi · ${aqiShort(aqi)}")
        v.setInt(R.id.aqi_dot, "setColorFilter", aqiLevel(aqi).color.toInt())
    }

    private fun hours(context: Context, v: RemoteViews, d: WidgetData, n: Int) {
        val h = d.forecast.hourly
        v.removeAllViews(R.id.hours)
        for (i in d.start until min(d.start + n, h.time.size)) {
            val k = sky(h.weatherCode[i], h.isDay[i])
            val cell = RemoteViews(context.packageName, R.layout.cell_hour)
            cell.setTextViewText(R.id.time, if (i == d.start) "Ahora" else h.time[i].drop(11))
            icon(context, k.icon, 72)?.let { cell.setImageViewBitmap(R.id.icon, it) }
            cell.setContentDescription(R.id.icon, k.label)
            cell.setTextViewText(R.id.temp, d.settings.deg(h.temperature[i]))
            v.addView(R.id.hours, cell)
        }
    }

    private fun dayName(i: Int, iso: String, long: Boolean) = when {
        i == 0 -> "Hoy"
        i == 1 && long -> "Mañana"
        else -> weekdayShort(iso).replaceFirstChar { it.uppercase() }
    }

    private fun dayRows(context: Context, v: RemoteViews, d: WidgetData, n: Int) {
        val day = d.forecast.daily
        v.removeAllViews(R.id.days)
        for (i in 0 until min(n, day.time.size)) {
            val k = sky(day.weatherCode[i])
            val cell = RemoteViews(context.packageName, R.layout.cell_day_row)
            cell.setTextViewText(R.id.name, "${dayName(i, day.time[i], true)} · ${k.label}")
            icon(context, k.icon, 64)?.let { cell.setImageViewBitmap(R.id.icon, it) }
            val prob = day.precipitationProbability[i]
            cell.setTextViewText(R.id.prob, if (prob >= 10) "$prob%" else "")
            cell.setTextViewText(R.id.max, d.settings.deg(day.max[i]))
            cell.setTextViewText(R.id.min, d.settings.deg(day.min[i]))
            v.addView(R.id.days, cell)
        }
    }

    private fun dayCols(context: Context, v: RemoteViews, d: WidgetData, n: Int, layout: Int) {
        val day = d.forecast.daily
        v.removeAllViews(R.id.days)
        for (i in 0 until min(n, day.time.size)) {
            val k = sky(day.weatherCode[i])
            val cell = RemoteViews(context.packageName, layout)
            cell.setTextViewText(R.id.name, dayName(i, day.time[i], true))
            icon(context, k.icon, 72)?.let { cell.setImageViewBitmap(R.id.icon, it) }
            cell.setContentDescription(R.id.icon, k.label)
            cell.setTextViewText(R.id.temps, "${d.settings.deg(day.max[i])}/${d.settings.deg(day.min[i])}")
            v.addView(R.id.days, cell)
        }
    }

    private fun moon(context: Context, v: RemoteViews, d: WidgetData, options: Bundle) {
        val a = d.astro ?: return run {
            v.setTextViewText(R.id.phase, "Luna no disponible")
            v.setTextViewText(R.id.illum, "")
            v.setTextViewText(R.id.next, "")
        }
        val px = min(sizePx(context, options, 110, 110).let { min(it.first, it.second) } * 3 / 4, 320)
        val bmp = Bitmap.createBitmap(px, px, Bitmap.Config.ARGB_8888)
        Art.moon(Canvas(bmp), px / 2f, px / 2f, px / 2f - 2, a.illumination, Art.waxing(a.phase))
        v.setImageViewBitmap(R.id.moon, bmp)
        val phase = MOON_PHASES[a.phase]?.label ?: "Luna"
        v.setTextViewText(R.id.phase, phase)
        v.setContentDescription(R.id.moon, phase)
        v.setTextViewText(R.id.illum, "Iluminación ${(a.illumination * 100).roundToInt()} %")
        // The nearer of the next full and new moon.
        val next = listOf("Llena" to a.nextFull, "Nueva" to a.nextNew).filter { it.second.length >= 10 }.minByOrNull { it.second }
        v.setTextViewText(R.id.next, next?.let { (w, iso) -> "$w el ${shortDate(iso)}" } ?: "")
    }

    private fun shortDate(iso: String): String {
        val months = listOf("ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic")
        return "${iso.substring(8, 10).trimStart('0')} ${months[iso.substring(5, 7).toInt() - 1]}"
    }

    private fun hm(s: String?): Int? = s?.split(':')?.takeIf { it.size >= 2 }?.let { (it[0].toIntOrNull() ?: return null) * 60 + (it[1].toIntOrNull() ?: 0) }

    private fun sun(context: Context, v: RemoteViews, d: WidgetData, options: Bundle) {
        v.setTextViewText(R.id.place, d.forecast.place)
        val a = d.astro
        val rise = a?.sunrise ?: d.forecast.daily.sunrise[0].drop(11)
        val set = a?.sunset ?: d.forecast.daily.sunset[0].drop(11)
        v.setTextViewText(R.id.sunrise, "Amanecer ${rise.ifEmpty { "—" }}")
        v.setTextViewText(R.id.sunset, "Atardecer ${set.ifEmpty { "—" }}")
        v.setTextViewText(R.id.moonrise, "Sale la luna ${a?.moonrise ?: "—"}")
        v.setTextViewText(R.id.moonset, "Se pone ${a?.moonset ?: "—"}")
        val now = minutesOfDay()
        fun frac(from: String?, to: String?): Float? {
            val r = hm(from) ?: return null
            var s = hm(to) ?: return null
            if (s <= r) s += 1440 // sets after midnight
            val t = if (now < r && s > 1440) now + 1440 else now
            return (t - r).toFloat() / (s - r)
        }
        val (w, h) = sizePx(context, options, 250, 110)
        val bw = (w - 28 * context.resources.displayMetrics.density).roundToInt().coerceIn(120, 720)
        val bh = (bw / 3.2f).roundToInt()
        val bmp = Bitmap.createBitmap(bw, bh, Bitmap.Config.ARGB_8888)
        Art.skyArcs(Canvas(bmp), bw.toFloat(), bh.toFloat(), frac(rise, set), frac(a?.moonrise, a?.moonset), if (dark(context)) 0x40FFFFFF else 0x400F172A)
        v.setImageViewBitmap(R.id.arc, bmp)
        v.setContentDescription(R.id.arc, "Recorrido del sol y la luna hoy")
    }

    // Same mapping as Art.widgetSky, as drawables: a resource id costs nothing to send, a bitmap does.
    fun skyBg(code: Int, isDay: Boolean): Int = when (backdrop(code, isDay)) {
        Backdrop.ClearDay -> R.drawable.wbg_clear_day
        Backdrop.ClearNight -> R.drawable.wbg_clear_night
        Backdrop.Cloudy -> if (isDay) R.drawable.wbg_cloudy else R.drawable.wbg_cloudy_night
        Backdrop.Fog -> if (isDay) R.drawable.wbg_fog else R.drawable.wbg_cloudy_night
        Backdrop.Rain -> R.drawable.wbg_rain
        Backdrop.Storm -> R.drawable.wbg_storm
        Backdrop.Snow -> if (isDay) R.drawable.wbg_snow else R.drawable.wbg_snow_night
    }

    // One opaque 16-bit picture at up to 720 px on its long side; the layout's outline rounds the corners.
    private fun glacier(context: Context, v: RemoteViews, d: WidgetData, options: Bundle, kind: Kind) {
        val cur = d.forecast.current
        val (w, h) = if (kind == Kind.Glacier) sizePx(context, options, 110, 110) else sizePx(context, options, 250, 110)
        val scale = min(1f, 720f / maxOf(w, h))
        val bw = (w * scale).roundToInt().coerceAtLeast(60)
        val bh = (h * scale).roundToInt().coerceAtLeast(60)
        val bmp = Bitmap.createBitmap(bw, bh, Bitmap.Config.RGB_565)
        Art.glacier(Canvas(bmp), bw.toFloat(), bh.toFloat(), backdrop(cur.weatherCode, cur.isDay), cur.isDay)
        v.setImageViewBitmap(R.id.art, bmp)
    }

    // Two poses for the ViewFlipper. Opaque 16-bit bitmaps: the layout's outline rounds the corners (Android 12+).
    private fun penguin(context: Context, v: RemoteViews, d: WidgetData, options: Bundle, kind: Kind) {
        val f = d.forecast
        val m = mascot(f.current.weatherCode, f.current.isDay, f.current.temperature, f.air?.usAqi)
        val density = context.resources.displayMetrics.density
        val (w, h) = sizePx(context, options, 110, 110)
        val (bw, bh) = if (kind == Kind.Penguin) w to h else (124 * density).roundToInt() to h
        // Keep both frames well under the launcher's transaction limit.
        val scale = min(1f, 340f / maxOf(bw, bh))
        val pw = (bw * scale).roundToInt().coerceAtLeast(60)
        val ph = (bh * scale).roundToInt().coerceAtLeast(60)
        val box = if (kind == Kind.Penguin) {
            val side = min(pw, ph) * 0.68f
            RectF(pw - side - pw * 0.04f, ph - side, pw - pw * 0.04f, ph.toFloat())
        } else null
        listOf(R.id.frame0, R.id.frame1).forEachIndexed { frame, id ->
            val bmp = Bitmap.createBitmap(pw, ph, Bitmap.Config.RGB_565)
            Art.scene(Canvas(bmp), pw.toFloat(), ph.toFloat(), m, frame, 0f, 0f, box)
            v.setImageViewBitmap(id, bmp)
        }
        v.setContentDescription(R.id.frame0, mascotLabel(m))
    }
}
