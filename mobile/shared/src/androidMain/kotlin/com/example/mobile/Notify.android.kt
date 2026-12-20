package com.example.mobile

import android.Manifest
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import io.ktor.client.HttpClient
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.double
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

private const val CHANNEL = "alerts"

// Set by the activity: launches the POST_NOTIFICATIONS request (it needs an ActivityResult launcher) and
// calls back with the answer.
var notificationPermissionHook: ((onResult: (Boolean) -> Unit) -> Unit)? = null

actual fun requestNotifications(onGranted: () -> Unit) {
    if (appContext()?.allowed() == true) return onGranted()
    notificationPermissionHook?.invoke { granted -> if (granted) onGranted() }
}

// Set by :androidApp (the shared module can't see Firebase or NotifyJob), see installPush.
var pushTokenHook: (suspend () -> String?)? = null
var serverPushHook: ((Boolean) -> Unit)? = null

actual suspend fun pushToken(): String? = runCatching { pushTokenHook?.invoke() }.getOrNull()

actual fun setServerPush(active: Boolean) {
    serverPushHook?.invoke(active)
}

private fun Context.allowed() =
    Build.VERSION.SDK_INT < 33 || checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED

actual fun postNotification(key: String, text: String) {
    val c = appContext() ?: return
    if (!c.allowed()) return
    val nm = c.getSystemService(NotificationManager::class.java)
    if (Build.VERSION.SDK_INT >= 26) nm.createNotificationChannel(NotificationChannel(CHANNEL, "Avisos del clima", NotificationManager.IMPORTANCE_DEFAULT))
    // The app's monochrome status-bar icon lives in :androidApp, which this module can't reference by R.
    val icon = c.resources.getIdentifier("ic_stat_weather", "drawable", c.packageName).takeIf { it != 0 } ?: c.applicationInfo.icon
    val open = c.packageManager.getLaunchIntentForPackage(c.packageName)
        ?.let { PendingIntent.getActivity(c, 0, it, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT) }
    @Suppress("DEPRECATION") // the channel-less constructor is the only one below API 26
    val b = if (Build.VERSION.SDK_INT >= 26) Notification.Builder(c, CHANNEL) else Notification.Builder(c)
    val n = b.setSmallIcon(icon)
        .setContentTitle("Clima")
        .setContentText(text)
        .setStyle(Notification.BigTextStyle().bigText(text))
        .setContentIntent(open)
        .setAutoCancel(true)
        .build()
    nm.notify(key.hashCode(), n)
}

/**
 * One background check (the app's periodic job): the forecast the widgets use, plus cyclones and the rain
 * ring when those switches are on, then every notice not shown recently. Does nothing with all switches off.
 */
suspend fun checkNotifications() {
    // Without the permission nothing would show, and marking notices as sent would hide them once it's granted.
    if (appContext()?.allowed() != true) return
    val d = WidgetRepo.load() ?: return
    // From disk, not d.settings: load() may hand back a copy cached up to a minute before a switch changed.
    val n = Settings.decode(loadText("settings")).notify
    if (!n.any) return
    val http = HttpClient()
    val (storms, nearby) = try {
        suspend fun <T> opt(on: Boolean, f: suspend () -> T): T? = if (on) withTimeoutOrNull(8_000) { runCatching { f() }.getOrNull() } else null
        val storms = opt(n.storms) { fetchStorms(http, d.coords) }.orEmpty()
        val nearby = opt(n.radius) {
            val o = Json.parseToJsonElement(fetchText(http, "/api/nearby?lat=${d.coords.lat}&lon=${d.coords.lon}&km=${n.km}")).jsonObject
            val points = o.getValue("points").jsonArray.map { p ->
                p.jsonObject.let { it.getValue("bearing").jsonPrimitive.double to it.getValue("mm").jsonPrimitive.double }
            }
            nearbyAlert(points, o.getValue("km").jsonPrimitive.int)
        }
        storms to nearby
    } finally {
        http.close()
    }
    val sent = decodeSent(loadText("notify-sent"))
    val now = System.currentTimeMillis()
    notices(d.forecast, d.start, storms, nearby, n).filter { due(sent, it.key, now, it.ttlMs) }.forEach { postNotification(it.key, it.text) }
    saveText("notify-sent", encodeSent(sent))
}
