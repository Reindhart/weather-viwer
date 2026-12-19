package com.example.mobile.widget

import android.app.Activity
import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.content.Context
import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import com.example.mobile.IndicatorPicker
import com.example.mobile.Settings
import com.example.mobile.Theme
import com.example.mobile.ThemeMode
import com.example.mobile.WeatherTheme
import com.example.mobile.initPlatform
import com.example.mobile.loadIndicators
import com.example.mobile.loadText
import com.example.mobile.minutesOfDay
import com.example.mobile.saveIndicators
import com.example.mobile.themeAt
import com.example.mobile.weatherUpdated

// Picks the readings of one "Indicadores" widget: opened by the launcher when the widget is added
// (and, on Android 12+, to reconfigure it), and by the widget's own sliders button.
class IndicatorsConfigActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        initPlatform(this)
        val id = intent.getIntExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, AppWidgetManager.INVALID_APPWIDGET_ID)
        if (id == AppWidgetManager.INVALID_APPWIDGET_ID) return finish()
        // Backing out of the first configuration cancels adding the widget.
        setResult(Activity.RESULT_CANCELED, Intent().putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, id))
        val mode = Settings.decode(loadText("settings")).theme
        val theme = when (mode) {
            ThemeMode.Auto -> themeAt(minutesOfDay())
            ThemeMode.Light -> Theme.Light
            ThemeMode.Dark -> Theme.Dark
        }
        setContent {
            WeatherTheme(theme) {
                IndicatorPicker(
                    initial = loadIndicators(id),
                    onSave = { ids ->
                        saveIndicators(id, ids)
                        weatherUpdated() // redraws every widget with the new picks
                        setResult(Activity.RESULT_OK, Intent().putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, id))
                        finish()
                    },
                    onCancel = ::finish,
                )
            }
        }
    }

    companion object {
        fun open(context: Context, widgetId: Int): PendingIntent = PendingIntent.getActivity(
            context, widgetId,
            Intent(context, IndicatorsConfigActivity::class.java)
                .putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, widgetId)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TASK),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
    }
}
