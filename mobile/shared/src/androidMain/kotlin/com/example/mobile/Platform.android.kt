package com.example.mobile

import java.util.Calendar

// java.util.Calendar instead of java.time: minSdk 24 has no java.time without desugaring.
actual fun minutesOfDay(): Int = Calendar.getInstance().run { get(Calendar.HOUR_OF_DAY) * 60 + get(Calendar.MINUTE) }
