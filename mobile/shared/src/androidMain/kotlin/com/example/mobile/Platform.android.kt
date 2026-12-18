package com.example.mobile

import java.util.Calendar

// java.util.Calendar instead of java.time: minSdk 24 has no java.time without desugaring.
actual fun minutesOfDay(): Int = Calendar.getInstance().run { get(Calendar.HOUR_OF_DAY) * 60 + get(Calendar.MINUTE) }

actual fun hhmm(epochSeconds: Long): String =
    java.text.SimpleDateFormat("HH:mm", java.util.Locale.ROOT).format(java.util.Date(epochSeconds * 1000))
