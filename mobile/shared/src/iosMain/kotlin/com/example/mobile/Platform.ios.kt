package com.example.mobile

import platform.Foundation.NSCalendar
import platform.Foundation.NSCalendarUnitHour
import platform.Foundation.NSCalendarUnitMinute
import platform.Foundation.NSDate

actual fun minutesOfDay(): Int {
    val cal = NSCalendar.currentCalendar
    val now = NSDate()
    return (cal.component(NSCalendarUnitHour, fromDate = now) * 60 + cal.component(NSCalendarUnitMinute, fromDate = now)).toInt()
}
