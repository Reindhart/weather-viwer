package com.example.mobile

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Color
import android.location.Location
import android.location.LocationManager
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.tooling.preview.Preview

class MainActivity : ComponentActivity() {
    private var coords by mutableStateOf<Coords?>(null)
    private var tab by mutableStateOf<Tab?>(null)

    private val askLocation = registerForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        if (granted) readLocation()
    }

    private var onNotifyAnswer: ((Boolean) -> Unit)? = null
    private val askNotifications = registerForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        onNotifyAnswer?.invoke(granted)
        onNotifyAnswer = null
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        installPush(this)
        tab = tabOf(intent)
        // Until the server confirms it sends the notices (App's syncPush), the phone checks every 15 min.
        if (loadText("push-token").isNullOrBlank()) NotifyJob.schedule(this)
        // Asked only when the user turns a notification on (Android 13+ needs it at run time).
        notificationPermissionHook = { onResult ->
            if (Build.VERSION.SDK_INT >= 33) {
                onNotifyAnswer = onResult
                askNotifications.launch(Manifest.permission.POST_NOTIFICATIONS)
            } else onResult(true)
        }

        // Coarse is enough: the backend rounds coordinates to ~1 km. Without permission the app uses the default city.
        if (checkSelfPermission(Manifest.permission.ACCESS_COARSE_LOCATION) == PackageManager.PERMISSION_GRANTED) readLocation()
        else askLocation.launch(Manifest.permission.ACCESS_COARSE_LOCATION)

        setContent {
            // The app picks light/dark by clock or by the user's choice, not the system's, so the bar icons follow it.
            App(coords, tab, onTheme = { theme ->
                val style = if (theme == Theme.Dark) SystemBarStyle.dark(Color.TRANSPARENT)
                else SystemBarStyle.light(Color.TRANSPARENT, Color.TRANSPARENT)
                enableEdgeToEdge(statusBarStyle = style, navigationBarStyle = style)
            })
        }
    }

    // A widget tap while the app is open (singleTop): switch to the tab it asks for.
    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        tabOf(intent)?.let { tab = it }
    }

    private fun tabOf(intent: Intent?) = intent?.getStringExtra(EXTRA_TAB)?.let { name -> Tab.entries.firstOrNull { it.name == name } }

    // Last known fix first (instant); a fresh one when there is none (e.g. after a reboot).
    @Suppress("MissingPermission") // only called once ACCESS_COARSE_LOCATION is granted
    private fun readLocation() {
        val lm = getSystemService(LocationManager::class.java)
        val providers = lm.getProviders(true)
        providers.mapNotNull { lm.getLastKnownLocation(it) }.maxByOrNull { it.time }?.let { return use(it) }
        val provider = providers.firstOrNull { it != LocationManager.PASSIVE_PROVIDER } ?: return
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            lm.getCurrentLocation(provider, null, mainExecutor) { it?.let(::use) }
        } else {
            @Suppress("DEPRECATION")
            lm.requestSingleUpdate(provider, { use(it) }, mainLooper)
        }
    }

    private fun use(l: Location) {
        fun r(v: Double) = Math.round(v * 10_000) / 10_000.0
        coords = Coords(r(l.latitude), r(l.longitude), "Mi ubicación")
    }

    companion object {
        const val EXTRA_TAB = "tab"
    }
}

@Preview
@Composable
fun AppAndroidPreview() {
    AppContent(MOCK_FORECAST, MOCK_ASTRO, emptyList(), DEFAULT_COORDS, failed = false)
}
