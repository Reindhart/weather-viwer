package com.example.mobile

// Local wall-clock time, for the automatic light/dark theme (themeAt).
expect fun minutesOfDay(): Int

// Unix seconds → "HH:mm" in the device's time zone (radar frame times).
expect fun hhmm(epochSeconds: Long): String
