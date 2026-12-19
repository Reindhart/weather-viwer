package com.example.mobile

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.wrapContentSize
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.min
import kotlin.math.sin

// Everything the six gauge tiles need, read once from the forecast.
data class GaugeData(
    val uv: Double,
    val humidity: Int,
    val dewPointC: Double,
    val feelsC: Double,
    val tempC: Double,
    val windKmh: Double,
    val gustsKmh: Double,
    val windDeg: Double,
    val pressureHpa: Double,
    val pressureIn3hHpa: Double?, // forecast three hours ahead, for the trend
    val sunrise: String?, // "HH:mm"
    val sunset: String?,
    val nowMin: Int,
)

private const val START = 150f // 240° gauges open at the bottom
private const val SWEEP = 240f

private fun hm(s: String?) = s?.split(':')?.takeIf { it.size >= 2 }?.let { it[0].toIntOrNull()?.times(60)?.plus(it[1].toIntOrNull() ?: 0) }

// Two columns of gauge tiles, like the phone's own weather app: UV, humidity, feels-like, wind, sun, pressure.
@Composable
fun GaugeGrid(g: GaugeData, s: Settings) {
    val p = LocalPalette.current
    val rise = hm(g.sunrise)
    val set = hm(g.sunset)
    val daytime = rise != null && set != null && g.nowMin in rise until set
    val trend = g.pressureIn3hHpa?.let { it - g.pressureHpa }
    val measurer = rememberTextMeasurer()
    val tiles: List<@Composable (Modifier) -> Unit> = listOf(
        { m ->
            Gauge(m, "Índice UV", g.uv.f0(), uvLabel(g.uv), "Índice UV ${g.uv.f0()}, ${uvLabel(g.uv)}", "uv", g.uv) {
                bands(listOf(3f / 12 to Color(0xFF4ADE80), 6f / 12 to Color(0xFFFACC15), 8f / 12 to Color(0xFFFB923C), 11f / 12 to Color(0xFFF87171), 1f to Color(0xFFC084FC)))
                marker((g.uv / 12).toFloat(), p.fg)
            }
        },
        { m ->
            Gauge(m, "Humedad", "${g.humidity} %", "Punto de rocío ${s.deg(g.dewPointC)}", "Humedad ${g.humidity} por ciento", "humidity", g.humidity.toDouble()) {
                bands(listOf(1f to p.fg.copy(alpha = 0.12f)))
                bands(listOf(g.humidity / 100f to Color(0xFF38BDF8)))
            }
        },
        { m ->
            val diff = g.feelsC - g.tempC
            val note = when {
                diff <= -2 -> "Se siente más fresco"
                diff >= 2 -> "Se siente más cálido"
                else -> "Igual que la real"
            }
            Gauge(m, "Sensación real", s.deg(g.feelsC), note, "Sensación térmica ${s.deg(g.feelsC)}, $note", "feels", g.feelsC) {
                // -10 °C to 45 °C: cold blue below 10 °C, comfortable green, hot red above 30 °C.
                bands(listOf(20f / 55 to Color(0xFF60A5FA), 40f / 55 to Color(0xFF4ADE80), 1f to Color(0xFFF87171)))
                needle(((g.feelsC + 10) / 55).toFloat(), p.fg)
            }
        },
        { m ->
            Gauge(m, windName(g.windDeg), s.windText(g.windKmh), "Rachas ${s.windText(g.gustsKmh)}", "Viento del ${windName(g.windDeg)}, ${s.windText(g.windKmh)}", "wind", g.windKmh) {
                compass(g.windDeg, p.fg, p.muted, p.max, measurer)
            }
        },
        { m ->
            val title = if (daytime) "Atardecer" else "Amanecer"
            val time = (if (daytime) g.sunset else g.sunrise) ?: "—"
            Gauge(m, title, time, "${g.sunrise ?: "—"} – ${g.sunset ?: "—"}", "$title a las $time", "sun", null) {
                sunArc(if (daytime) (g.nowMin - rise!!).toFloat() / (set!! - rise) else null, p.fg, p.sun)
            }
        },
        { m ->
            val word = when {
                trend == null -> s.pressure.label
                trend > 1 -> "Subiendo · ${s.pressure.label}"
                trend < -1 -> "Bajando · ${s.pressure.label}"
                else -> "Estable · ${s.pressure.label}"
            }
            Gauge(m, "Presión", s.pressureValue(g.pressureHpa), word, "Presión ${s.pressureText(g.pressureHpa)}", "pressure", g.pressureHpa) {
                bands(listOf(1f to p.fg.copy(alpha = 0.12f)))
                marker(((g.pressureHpa - 970) / 80).toFloat(), Color(0xFF818CF8))
            }
        },
    )
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        tiles.chunked(2).forEach { row ->
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) { row.forEach { it(Modifier.weight(1f)) } }
        }
    }
}

@Composable
private fun Gauge(modifier: Modifier, title: String, value: String, caption: String, a11y: String, topic: String, reading: Double?, draw: DrawScope.() -> Unit) {
    val p = LocalPalette.current
    val shape = RoundedCornerShape(20.dp)
    Column(
        modifier.clip(shape).background(p.card).border(1.dp, p.faint, shape).padding(14.dp).semantics(mergeDescendants = true) { contentDescription = a11y },
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Row(Modifier.fillMaxWidth().height(20.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(title, style = MaterialTheme.typography.labelLarge, color = p.muted, maxLines = 1, modifier = Modifier.weight(1f))
            // Overflows the 20 dp row so the title line keeps its height.
            InfoButton(topic, reading, Modifier.wrapContentSize(unbounded = true).offset(x = 8.dp))
        }
        Canvas(Modifier.fillMaxWidth().height(72.dp).padding(top = 8.dp), onDraw = draw)
        Text(value, style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Medium, maxLines = 1, modifier = Modifier.padding(top = 4.dp))
        Text(caption, style = MaterialTheme.typography.bodySmall, color = p.muted, textAlign = TextAlign.Center, maxLines = 1)
    }
}

// The 240° ring, sized to the canvas height.
private class Ring(val center: Offset, val radius: Float, val stroke: Float)

private fun DrawScope.ring(): Ring {
    val stroke = 7.dp.toPx()
    val r = min((size.height - stroke) / 1.5f, size.width / 2 - stroke)
    return Ring(Offset(size.width / 2, stroke / 2 + r), r, stroke)
}

private fun Ring.at(f: Float, r: Float = radius): Offset {
    val a = (START + SWEEP * f.coerceIn(0f, 1f)) * PI.toFloat() / 180
    return Offset(center.x + r * cos(a), center.y + r * sin(a))
}

// Consecutive colored segments ending at the given fractions, with a hairline gap between them.
private fun DrawScope.bands(ends: List<Pair<Float, Color>>) {
    val g = ring()
    var from = 0f
    ends.forEachIndexed { i, (to, color) ->
        val gap = if (i < ends.lastIndex) 2f else 0f
        if (to > from) drawArc(
            color, START + SWEEP * from, (SWEEP * (to - from) - gap).coerceAtLeast(0.5f), false,
            Offset(g.center.x - g.radius, g.center.y - g.radius), Size(2 * g.radius, 2 * g.radius), style = Stroke(g.stroke, cap = StrokeCap.Butt),
        )
        from = to
    }
}

private fun DrawScope.marker(f: Float, color: Color) {
    val g = ring()
    val c = g.at(f)
    drawCircle(Color.White, g.stroke * 0.85f, c)
    drawCircle(color, g.stroke * 0.55f, c)
}

private fun DrawScope.needle(f: Float, color: Color) {
    val g = ring()
    drawLine(color, g.center, g.at(f, g.radius - g.stroke * 1.4f), 2.5.dp.toPx(), StrokeCap.Round)
    drawCircle(color, 4.dp.toPx(), g.center)
}

// Compass with the four cardinal letters; the arrow points where the wind blows to.
private fun DrawScope.compass(deg: Double, fg: Color, muted: Color, accent: Color, measurer: TextMeasurer) {
    val r = size.height / 2 - 2.dp.toPx()
    val c = Offset(size.width / 2, size.height / 2)
    drawCircle(fg.copy(alpha = 0.12f), r, c, style = Stroke(1.5.dp.toPx()))
    for (k in 0 until 24) {
        val a = k * 15 * PI.toFloat() / 180
        val inner = r - 3.dp.toPx()
        if (k % 6 != 0) drawLine(muted.copy(alpha = 0.6f), Offset(c.x + inner * sin(a), c.y - inner * cos(a)), Offset(c.x + r * sin(a), c.y - r * cos(a)), 1.dp.toPx())
    }
    listOf("N", "E", "S", "O").forEachIndexed { k, letter ->
        val a = k * 90 * PI.toFloat() / 180
        val t = measurer.measure(letter, TextStyle(fontSize = 10.sp, fontWeight = FontWeight.SemiBold, color = if (k == 0) fg else muted))
        val at = Offset(c.x + r * sin(a), c.y - r * cos(a))
        drawText(t, topLeft = Offset(at.x - t.size.width / 2f, at.y - t.size.height / 2f))
    }
    rotate((deg + 180).toFloat(), c) {
        val len = r - 9.dp.toPx()
        val head = Path().apply {
            moveTo(c.x, c.y - len); lineTo(c.x - 5.dp.toPx(), c.y - len + 10.dp.toPx()); lineTo(c.x + 5.dp.toPx(), c.y - len + 10.dp.toPx()); close()
        }
        drawLine(accent, Offset(c.x, c.y + len * 0.7f), Offset(c.x, c.y - len + 8.dp.toPx()), 2.5.dp.toPx(), StrokeCap.Round)
        drawPath(head, accent)
    }
}

// Half-circle day arc from sunrise (left) to sunset (right), the sun placed at `f`; outside the day it rests on the horizon.
private fun DrawScope.sunArc(f: Float?, fg: Color, sun: Color) {
    val r = min(size.width / 2 - 10.dp.toPx(), size.height - 8.dp.toPx())
    val c = Offset(size.width / 2, size.height - 4.dp.toPx())
    val tl = Offset(c.x - r, c.y - r)
    val box = Size(2 * r, 2 * r)
    drawLine(fg.copy(alpha = 0.25f), Offset(c.x - r - 8.dp.toPx(), c.y), Offset(c.x + r + 8.dp.toPx(), c.y), 1.dp.toPx())
    val dash = PathEffect.dashPathEffect(floatArrayOf(5.dp.toPx(), 4.dp.toPx()))
    drawArc(fg.copy(alpha = 0.3f), 180f, 180f, false, tl, box, style = Stroke(2.dp.toPx(), pathEffect = dash))
    val k = f?.coerceIn(0f, 1f) ?: return
    drawArc(sun, 180f, 180f * k, false, tl, box, style = Stroke(2.5.dp.toPx(), cap = StrokeCap.Round))
    val a = (180 + 180 * k) * PI.toFloat() / 180
    val at = Offset(c.x + r * cos(a), c.y + r * sin(a))
    drawCircle(sun.copy(alpha = 0.3f), 9.dp.toPx(), at)
    drawCircle(sun, 6.dp.toPx(), at)
}
