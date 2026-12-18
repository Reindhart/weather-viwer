package com.example.mobile.widget

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.view.View
import android.widget.RemoteViews
import com.example.mobile.R
import com.example.mobile.RadarRender
import com.example.mobile.WidgetData
import com.example.mobile.WidgetRepo
import com.example.mobile.hhmm
import com.example.mobile.initPlatform
import com.example.mobile.loadText
import com.example.mobile.saveText
import kotlinx.coroutines.delay
import kotlin.math.sqrt

// Radar widget: a picture, not a live map (launchers can't host one), so the buttons redraw it.
// Zoom changes the snapshot, play steps through the last frames, refresh fetches the newest one.
class RadarWidget : WeatherWidget(Kind.Radar) {
    override fun onReceive(context: Context, intent: Intent) {
        initPlatform(context)
        val id = intent.getIntExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, AppWidgetManager.INVALID_APPWIDGET_ID)
        when (intent.action) {
            ZOOM_IN, ZOOM_OUT -> {
                saveText(zoomKey(id), (zoom(id) + if (intent.action == ZOOM_IN) 1 else -1).coerceIn(3, 9).toString())
                async { WidgetRepo.load()?.let { drawRadar(context, intArrayOf(id), it) } }
            }
            PLAY -> async { WidgetRepo.load()?.let { play(context, id, it) } }
            REFRESH -> async { WidgetRepo.load()?.let { drawRadar(context, intArrayOf(id), it) } }
            else -> super.onReceive(context, intent)
        }
    }

    private fun zoomKey(id: Int) = "radar-zoom-$id"
    private fun zoom(id: Int) = loadText(zoomKey(id))?.toIntOrNull() ?: 6

    private fun action(context: Context, id: Int, action: String) = PendingIntent.getBroadcast(
        context, id * 10 + ACTIONS.indexOf(action),
        Intent(context, RadarWidget::class.java).setAction(action).putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, id),
        PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
    )

    // Snapshot size: the widget's dp size at screen density, capped so a frame stays small enough to send.
    private fun geometry(context: Context, id: Int): Triple<Int, Int, Float> {
        val o = AppWidgetManager.getInstance(context).getAppWidgetOptions(id)
        val w = o.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH).takeIf { it > 0 } ?: 250
        val h = o.getInt(AppWidgetManager.OPTION_APPWIDGET_MAX_HEIGHT).takeIf { it > 0 } ?: 180
        val density = context.resources.displayMetrics.density
        val ratio = minOf(density, sqrt(240_000f / (w * h))).coerceAtLeast(1f)
        return Triple(w, h, ratio)
    }

    private fun frameViews(context: Context, id: Int, bmp: Bitmap?, time: Long?): RemoteViews =
        RemoteViews(context.packageName, R.layout.widget_radar).apply {
            setOnClickPendingIntent(R.id.zoom_in, action(context, id, ZOOM_IN))
            setOnClickPendingIntent(R.id.zoom_out, action(context, id, ZOOM_OUT))
            setOnClickPendingIntent(R.id.play, action(context, id, PLAY))
            setOnClickPendingIntent(R.id.refresh, action(context, id, REFRESH))
            setOnClickPendingIntent(R.id.map, Render.openApp(context, "Radar"))
            if (bmp != null) {
                setImageViewBitmap(R.id.map, bmp)
                setViewVisibility(R.id.message, View.GONE)
            } else {
                setTextViewText(R.id.message, "El radar no está disponible ahora. Toca actualizar para reintentar.")
                setViewVisibility(R.id.message, View.VISIBLE)
            }
            if (time != null) {
                setTextViewText(R.id.time, hhmm(time))
                setContentDescription(R.id.time, "Radar de las ${hhmm(time)}")
                setViewVisibility(R.id.time, View.VISIBLE)
            }
        }

    suspend fun drawRadar(context: Context, ids: IntArray, d: WidgetData) {
        val manager = AppWidgetManager.getInstance(context)
        val frames = RadarRender.frames()
        val last = frames?.frames?.lastOrNull()
        ids.forEach { id ->
                val (w, h, ratio) = geometry(context, id)
                val bmp = RadarRender.render(context, d.coords, zoom(id).toDouble(), w, h, ratio, Render.dark(context), frames?.host.orEmpty(), last)
                manager.updateAppWidget(id, frameViews(context, id, bmp, last?.time.takeIf { bmp != null }))
        }
    }

    // Draws the last six frames first (tiles are cached), then shows them in order, ending on the newest.
    private suspend fun play(context: Context, id: Int, d: WidgetData) {
        val manager = AppWidgetManager.getInstance(context)
        val frames = RadarRender.frames() ?: return
        val (w, h, ratio) = geometry(context, id)
        val shots = frames.frames.takeLast(6).mapNotNull { f ->
                RadarRender.render(context, d.coords, zoom(id).toDouble(), w, h, ratio, Render.dark(context), frames.host, f)?.let { f.time to it }
            }
        shots.forEach { (time, bmp) ->
            manager.updateAppWidget(id, frameViews(context, id, bmp, time))
            delay(FRAME_MS)
        }
    }

    private companion object {
        const val ZOOM_IN = "com.example.mobile.widget.RADAR_ZOOM_IN"
        const val ZOOM_OUT = "com.example.mobile.widget.RADAR_ZOOM_OUT"
        const val PLAY = "com.example.mobile.widget.RADAR_PLAY"
        const val REFRESH = "com.example.mobile.widget.RADAR_REFRESH"
        val ACTIONS = listOf(ZOOM_IN, ZOOM_OUT, PLAY, REFRESH)
        const val FRAME_MS = 550L
    }
}
