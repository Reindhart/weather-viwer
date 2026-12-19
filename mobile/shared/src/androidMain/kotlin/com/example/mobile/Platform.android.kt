package com.example.mobile

import android.annotation.SuppressLint
import android.content.Context
import android.content.Intent
import android.content.pm.ApplicationInfo
import java.io.File
import java.util.Calendar

// java.util.Calendar instead of java.time: minSdk 24 has no java.time without desugaring.
actual fun minutesOfDay(): Int = Calendar.getInstance().run { get(Calendar.HOUR_OF_DAY) * 60 + get(Calendar.MINUTE) }

actual fun hhmm(epochSeconds: Long): String =
    java.text.SimpleDateFormat("HH:mm", java.util.Locale.ROOT).format(java.util.Date(epochSeconds * 1000))

// Application context, set by the activity and by the widget receivers before anything reads or writes.
@SuppressLint("StaticFieldLeak") // application context only, never an activity
private var appContext: Context? = null

fun initPlatform(context: Context) {
    appContext = context.applicationContext
}

internal fun appContext(): Context? = appContext

private fun file(name: String) = appContext?.let { File(it.filesDir, "$name.txt") }

actual fun loadText(name: String): String? = file(name)?.takeIf { it.exists() }?.readText()

actual fun saveText(name: String, text: String) {
    file(name)?.writeText(text)
}

// The widget receivers (in :androidApp) listen for this action; the shared module can't name their classes.
const val ACTION_REFRESH_WIDGETS = "com.example.mobile.action.REFRESH_WIDGETS"

// The app's own debuggable flag (debug buildType), so the shared module needs no BuildConfig.
// Before initPlatform it answers release: the deployed backend is the safe default.
actual fun isDebugBuild(): Boolean =
    (appContext?.applicationInfo?.flags ?: 0) and ApplicationInfo.FLAG_DEBUGGABLE != 0

actual fun weatherUpdated() {
    val c = appContext ?: return
    c.sendBroadcast(Intent(ACTION_REFRESH_WIDGETS).setPackage(c.packageName))
}
