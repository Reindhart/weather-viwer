package com.example.mobile

import platform.Foundation.NSCalendar
import platform.Foundation.NSCalendarUnitHour
import platform.Foundation.NSCalendarUnitMinute
import platform.Foundation.NSDate
import platform.Foundation.NSUserDefaults

actual fun minutesOfDay(): Int {
    val cal = NSCalendar.currentCalendar
    val now = NSDate()
    return (cal.component(NSCalendarUnitHour, fromDate = now) * 60 + cal.component(NSCalendarUnitMinute, fromDate = now)).toInt()
}

actual fun hhmm(epochSeconds: Long): String =
    platform.Foundation.NSDateFormatter().apply { dateFormat = "HH:mm" }
        .stringFromDate(platform.Foundation.NSDate.dateWithTimeIntervalSince1970(epochSeconds.toDouble()))

actual fun loadText(name: String): String? = NSUserDefaults.standardUserDefaults.stringForKey(name)

actual fun saveText(name: String, text: String) = NSUserDefaults.standardUserDefaults.setObject(text, name)

// shortcut: no iOS widgets yet (WidgetKit needs Swift), so nothing to refresh; wire it when iOS is in scope.
actual fun weatherUpdated() = Unit

// shortcut: iOS always uses the deployed backend; read Platform.isDebugBinary when iOS is in scope.
actual fun isDebugBuild(): Boolean = false

// shortcut: iOS has no notifications yet (UNUserNotificationCenter), add them with the iOS app.
actual fun requestNotifications(onGranted: () -> Unit) = Unit
actual fun postNotification(key: String, text: String) = Unit
actual suspend fun pushToken(): String? = null
actual fun setServerPush(active: Boolean) = Unit
