package com.example.mobile

// Local wall-clock time, for the automatic light/dark theme (themeAt).
expect fun minutesOfDay(): Int

// Unix seconds → "HH:mm" in the device's time zone (radar frame times).
expect fun hhmm(epochSeconds: Long): String

// Small text values kept on the device (settings, last place), shared with the home-screen widgets.
expect fun loadText(name: String): String?
expect fun saveText(name: String, text: String)

// Fresh weather reached the app: home-screen widgets redraw (Android).
expect fun weatherUpdated()

// Debug build (local backend) or release (deployed backend); see API_BASE.
expect fun isDebugBuild(): Boolean

// Last place the app showed, so the widgets forecast the same spot.
fun saveCoords(c: Coords) = saveText("coords", "${c.lat};${c.lon};${c.label}")

fun loadCoords(): Coords? = loadText("coords")?.split(';', limit = 3)?.let { p ->
    val lat = p.getOrNull(0)?.toDoubleOrNull()
    val lon = p.getOrNull(1)?.toDoubleOrNull()
    if (lat == null || lon == null) null else Coords(lat, lon, p.getOrElse(2) { "" })
}

// System notifications (Android: NotificationManager; iOS: not yet). Asking is a no-op once granted.
expect fun requestNotifications(onGranted: () -> Unit = {})
expect fun postNotification(key: String, text: String)

// Server push (Push.kt): this device's FCM token, null without Google Play services; and whether the server now
// sends the notices, so the periodic local check can stop (Android: NotifyJob).
expect suspend fun pushToken(): String?
expect fun setServerPush(active: Boolean)
