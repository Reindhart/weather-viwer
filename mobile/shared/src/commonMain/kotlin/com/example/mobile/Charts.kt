package com.example.mobile

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.min
import kotlin.math.roundToInt

data class HourItem(val time: String, val temp: Int, val sky: Sky, val prob: Int, val windDeg: Double, val windKmh: Int)

@Composable
fun HourlyStrip(hours: List<HourItem>) {
    val p = LocalPalette.current
    LazyRow {
        items(hours, key = { it.time }) { h ->
            Column(
                Modifier.width(64.dp).semantics(mergeDescendants = true) {},
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                Text(h.time, style = MaterialTheme.typography.labelMedium, color = p.muted)
                Text("${h.temp}°", style = MaterialTheme.typography.titleMedium)
                WeatherIcon(h.sky.icon, h.sky.label, Modifier.size(40.dp))
                Row(verticalAlignment = Alignment.CenterVertically) {
                    WeatherIcon("raindrop", "Probabilidad de lluvia", Modifier.size(16.dp))
                    Text("${h.prob}%", style = MaterialTheme.typography.labelMedium, color = if (h.prob > 0) p.accent else p.fg.copy(alpha = 0.4f))
                }
                // Arrow points where the wind blows to (direction + 180°), like the web.
                Icon(Lucide.Navigation, "Viento del ${windDir(h.windDeg)}", Modifier.size(16.dp).rotate((h.windDeg + 180).toFloat()), tint = p.muted)
                Text("${h.windKmh} km/h", style = MaterialTheme.typography.labelSmall, color = p.muted)
            }
        }
    }
}

data class DayItem(
    val name: String, val date: String, val sky: Sky, val night: Sky, val max: Int, val min: Int, val prob: Int,
)

// Ten columns with a shared temperature scale: max line on top, min line below (port of DailyChart.svelte).
@Composable
fun DailyChart(days: List<DayItem>) {
    val p = LocalPalette.current
    val measurer = rememberTextMeasurer()
    val col = 64.dp
    val label = TextStyle(fontSize = 14.sp, fontWeight = FontWeight.Medium)
    Column(Modifier.horizontalScroll(rememberScrollState())) {
        Row {
            days.forEach { d ->
                Column(Modifier.width(col), horizontalAlignment = Alignment.CenterHorizontally) {
                    Text(d.name, style = MaterialTheme.typography.labelLarge)
                    Text(d.date, style = MaterialTheme.typography.labelSmall, color = p.muted)
                    WeatherIcon(d.sky.icon, d.sky.label, Modifier.size(40.dp))
                }
            }
        }
        val hi = days.maxOf { it.max }
        val lo = days.minOf { it.min }
        Canvas(
            Modifier.width(col * days.size).height(150.dp).semantics {
                contentDescription = days.joinToString { "${it.name}: máxima ${it.max}°, mínima ${it.min}°" }
            },
        ) {
            val top = 26.dp.toPx()
            val span = size.height - 2 * top
            fun x(i: Int) = (i + 0.5f) * col.toPx()
            fun y(t: Int) = top + (hi - t).toFloat() / (hi - lo).coerceAtLeast(1) * span
            fun line(values: List<Int>, color: androidx.compose.ui.graphics.Color, above: Boolean) {
                val path = Path().apply {
                    values.forEachIndexed { i, t -> if (i == 0) moveTo(x(i), y(t)) else lineTo(x(i), y(t)) }
                }
                drawPath(path, color, style = Stroke(2.5.dp.toPx(), cap = StrokeCap.Round))
                values.forEachIndexed { i, t ->
                    drawCircle(color, 3.5.dp.toPx(), Offset(x(i), y(t)))
                    val text = measurer.measure("$t°", label.copy(color = p.fg))
                    val ty = if (above) y(t) - text.size.height - 6.dp.toPx() else y(t) + 6.dp.toPx()
                    drawText(text, topLeft = Offset(x(i) - text.size.width / 2f, ty))
                }
            }
            line(days.map { it.max }, p.max, above = true)
            line(days.map { it.min }, p.min, above = false)
        }
        Row {
            days.forEach { d ->
                Column(Modifier.width(col), horizontalAlignment = Alignment.CenterHorizontally) {
                    WeatherIcon(d.night.icon, "Noche: ${d.night.label}", Modifier.size(36.dp))
                    Text(
                        if (d.prob >= 10) "${d.prob}%" else " ",
                        style = MaterialTheme.typography.labelMedium, color = p.accent,
                    )
                }
            }
        }
    }
}

// Sun (amber, solid above the horizon) and moon (blue, dashed) altitude over the local day.
@Composable
fun SunMoonChart(astro: Astro) {
    val p = LocalPalette.current
    val measurer = rememberTextMeasurer()
    BoxWithConstraints(Modifier.fillMaxWidth().aspectRatio(3f)) {
        val w = maxWidth
        val h = maxHeight
        // Plot area leaves room for hour labels at the bottom.
        fun fx(min: Int) = 0.06f + min / 1440f * 0.88f
        fun fy(alt: Double) = (0.5f - alt.toFloat() / 90f * 0.42f)
        Canvas(Modifier.matchParentSize().semantics { contentDescription = "Altura del sol y la luna durante el día" }) {
            val horizon = fy(0.0) * size.height
            drawLine(p.fg.copy(alpha = 0.35f), Offset(fx(0) * size.width, horizon), Offset(fx(1440) * size.width, horizon), 1.dp.toPx())
            val dash = PathEffect.dashPathEffect(floatArrayOf(6.dp.toPx(), 5.dp.toPx()))
            val pts = astro.curve
            for (k in 1 until pts.size) {
                val (m0, s0, l0) = pts[k - 1]
                val (m1, s1, l1) = pts[k]
                val a = Offset(fx(m0) * size.width, fy(s0) * size.height)
                val b = Offset(fx(m1) * size.width, fy(s1) * size.height)
                val up = s0 > 0 && s1 > 0
                drawLine(p.sun.copy(alpha = if (up) 1f else 0.7f), a, b, (if (up) 3 else 2).dp.toPx(), StrokeCap.Round, if (up) null else dash)
                drawLine(
                    p.moon, Offset(fx(m0) * size.width, fy(l0) * size.height), Offset(fx(m1) * size.width, fy(l1) * size.height),
                    2.dp.toPx(), StrokeCap.Round, dash,
                )
            }
            for (hr in 0 until 24 step 2) {
                val t = measurer.measure(hr.toString().padStart(2, '0'), TextStyle(fontSize = 11.sp, color = p.muted))
                drawText(t, topLeft = Offset(fx(hr * 60) * size.width - t.size.width / 2f, size.height - t.size.height))
            }
        }
        // Marker at "now": the sun while it is up, otherwise the moon phase.
        val sunUp = astro.sunAltitude > 0
        val alt = if (sunUp) astro.sunAltitude else astro.moonAltitude
        val icon = if (sunUp) "clear-day" else MOON_PHASES[astro.phase]?.icon ?: "moon-full"
        WeatherIcon(
            icon, if (sunUp) "Sol ahora" else "Luna ahora",
            Modifier.size(28.dp).offset(w * fx(astro.nowMin) - 14.dp, h * fy(alt) - 14.dp),
        )
    }
}

@Composable
fun AqiRing(aqi: Int, level: AqiLevel, maxAqi: Int = 300) {
    val p = LocalPalette.current
    Box(Modifier.size(116.dp).semantics(mergeDescendants = true) { contentDescription = "ICA $aqi, ${level.label}" }, contentAlignment = Alignment.Center) {
        Canvas(Modifier.matchParentSize()) {
            val s = Stroke(10.dp.toPx(), cap = StrokeCap.Round)
            val inset = 5.dp.toPx()
            val arcSize = androidx.compose.ui.geometry.Size(size.width - 2 * inset, size.height - 2 * inset)
            drawArc(p.fg.copy(alpha = 0.15f), 0f, 360f, false, Offset(inset, inset), arcSize, style = s)
            drawArc(androidx.compose.ui.graphics.Color(level.color), -90f, 360f * min(aqi.toFloat() / maxAqi, 1f), false, Offset(inset, inset), arcSize, style = s)
        }
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            Text("$aqi", style = MaterialTheme.typography.headlineMedium)
            Text("ICA (EE. UU.)", style = MaterialTheme.typography.labelSmall, color = p.muted, textAlign = TextAlign.Center)
        }
    }
}

fun Double.f0() = roundToInt().toString()
fun Double.f1() = ((this * 10).roundToInt() / 10.0).toString()
