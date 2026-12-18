package com.example.mobile

import android.graphics.Canvas
import android.graphics.DashPathEffect
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.graphics.Shader
import kotlin.math.abs
import kotlin.math.min

// Original illustrations drawn in code, shared by the app (Compose's native canvas) and the home-screen widgets (bitmaps).
// Pure android.graphics, a new Paint per call: widgets draw on a background thread while the app draws on the main one.
object Art {
    private const val NAVY = 0xFF1E293B.toInt()
    private const val INK = 0xFF0F172A.toInt()
    private const val SNOW = 0xFFF8FAFC.toInt()
    private const val ORANGE = 0xFFF97316.toInt()

    // Top and bottom of each sky, in the web palette (Tailwind sky / slate / indigo).
    private val SKY = mapOf(
        Backdrop.ClearDay to (0xFF38BDF8 to 0xFFBAE6FD),
        Backdrop.ClearNight to (0xFF1E1B4B to 0xFF3730A3),
        Backdrop.Cloudy to (0xFF64748B to 0xFF94A3B8),
        Backdrop.Fog to (0xFF94A3B8 to 0xFFCBD5E1),
        Backdrop.Rain to (0xFF334155 to 0xFF475569),
        Backdrop.Storm to (0xFF0F172A to 0xFF334155),
        Backdrop.Snow to (0xFF93C5FD to 0xFFE0F2FE),
    )

    /**
     * The mascot on its weather backdrop, filling w×h px with corners of `radius` px.
     * `frame` 1 is the brief pose (a wave, or a blink while holding the umbrella); `lift` raises the penguin, in its 0–100 units.
     * `penguin` places the penguin's square (px); by default it stands bottom-center at almost full height.
     */
    fun scene(c: Canvas, w: Float, h: Float, m: Mascot, frame: Int = 0, radius: Float = 0f, lift: Float = 0f, penguin: RectF? = null) {
        val p = Paint(Paint.ANTI_ALIAS_FLAG or Paint.DITHER_FLAG) // dither: widgets draw the sky into 16-bit bitmaps
        val (top, bottom) = SKY.getValue(m.backdrop)
        c.save()
        c.clipPath(Path().apply { addRoundRect(RectF(0f, 0f, w, h), radius, radius, Path.Direction.CW) })
        p.shader = LinearGradient(0f, 0f, 0f, h, top.toInt(), bottom.toInt(), Shader.TileMode.CLAMP)
        c.drawRect(0f, 0f, w, h, p)
        p.shader = null
        decorations(c, w, h, m.backdrop, frame, p, textCorner = penguin != null)
        val s = penguin?.width() ?: (min(w, h) * 0.94f)
        c.translate(penguin?.left ?: ((w - s) / 2), (penguin?.top ?: (h - s)) - lift * s / 100)
        c.scale(s / 100, s / 100)
        penguin(c, m, frame, p)
        c.restore()
    }

    private fun cloud(c: Canvas, cx: Float, cy: Float, r: Float, color: Int, p: Paint) {
        p.color = color
        c.drawCircle(cx - r * 0.9f, cy + r * 0.25f, r * 0.7f, p)
        c.drawCircle(cx, cy - r * 0.1f, r, p)
        c.drawCircle(cx + r * 0.95f, cy + r * 0.3f, r * 0.62f, p)
        c.drawRoundRect(RectF(cx - r * 1.55f, cy + r * 0.2f, cx + r * 1.55f, cy + r * 0.92f), r * 0.36f, r * 0.36f, p)
    }

    // `textCorner`: a widget writes in the top-left, so no cloud goes there.
    private fun decorations(c: Canvas, w: Float, h: Float, b: Backdrop, frame: Int, p: Paint, textCorner: Boolean) {
        val u = min(w, h)
        when (b) {
            Backdrop.ClearDay -> {
                p.color = 0x55FDE68A
                c.drawCircle(w * 0.82f, h * 0.2f, u * 0.2f, p)
                p.color = 0xFFFBBF24.toInt()
                c.drawCircle(w * 0.82f, h * 0.2f, u * 0.12f, p)
            }
            Backdrop.ClearNight -> {
                p.color = 0xFFFDE68A.toInt()
                val moon = Path().apply { addCircle(w * 0.8f, h * 0.2f, u * 0.11f, Path.Direction.CW) }
                moon.op(Path().apply { addCircle(w * 0.8f + u * 0.05f, h * 0.2f - u * 0.03f, u * 0.1f, Path.Direction.CW) }, Path.Op.DIFFERENCE)
                c.drawPath(moon, p)
                STARS.forEachIndexed { i, (x, y) ->
                    p.color = if ((i + frame) % 3 == 0) 0x66FFFFFF else 0xDDFFFFFF.toInt()
                    c.drawCircle(w * x, h * y, u * 0.012f, p)
                }
            }
            Backdrop.Cloudy -> {
                if (!textCorner) cloud(c, w * 0.22f, h * 0.24f, u * 0.1f, 0x8CF1F5F9.toInt(), p)
                cloud(c, w * 0.8f, h * 0.16f, u * 0.08f, 0x66F1F5F9, p)
            }
            Backdrop.Fog -> {
                p.color = 0x59FFFFFF
                listOf(0.18f, 0.32f, 0.46f).forEachIndexed { i, y ->
                    val dx = if ((i + frame) % 2 == 0) 0f else w * 0.04f
                    c.drawRoundRect(RectF(w * 0.08f + dx, h * y, w * 0.92f + dx, h * y + u * 0.045f), u, u, p)
                }
            }
            Backdrop.Rain, Backdrop.Storm -> {
                if (!textCorner) cloud(c, w * 0.24f, h * 0.18f, u * 0.09f, if (b == Backdrop.Storm) 0x99475569.toInt() else 0x59E2E8F0, p)
                p.color = 0xB37DD3FC.toInt()
                p.strokeWidth = u * 0.012f
                p.strokeCap = Paint.Cap.ROUND
                DROPS.forEach { (x, y) ->
                    val yy = (y + frame * 0.06f) % 1f
                    c.drawLine(w * x, h * yy, w * x - u * 0.02f, h * yy + u * 0.06f, p)
                }
                if (b == Backdrop.Storm) {
                    p.color = if (frame == 1) 0xFFFDE047.toInt() else 0xCCFACC15.toInt()
                    val x = w * 0.82f
                    val y = h * 0.1f
                    c.drawPath(Path().apply {
                        moveTo(x, y); lineTo(x - u * 0.08f, y + u * 0.16f); lineTo(x - u * 0.02f, y + u * 0.16f)
                        lineTo(x - u * 0.06f, y + u * 0.3f); lineTo(x + u * 0.06f, y + u * 0.11f); lineTo(x, y + u * 0.11f); close()
                    }, p)
                }
            }
            Backdrop.Snow -> {
                p.color = 0xE6FFFFFF.toInt()
                DROPS.forEachIndexed { i, (x, y) ->
                    val yy = (y + frame * 0.05f) % 1f
                    c.drawCircle(w * x, h * yy, u * (if (i % 2 == 0) 0.016f else 0.011f), p)
                }
            }
        }
    }

    private fun flipper(c: Canvas, p: Paint, px: Float, py: Float, angle: Float) {
        c.save()
        c.rotate(angle, px, py)
        c.drawOval(RectF(px - 5f, py - 2f, px + 5f, py + 26f), p)
        c.restore()
    }

    private fun stroke(p: Paint, color: Int, width: Float) {
        p.style = Paint.Style.STROKE
        p.color = color
        p.strokeWidth = width
        p.strokeCap = Paint.Cap.ROUND
    }

    // The penguin in a 100×100 box: round navy body, white face and belly, orange beak and feet, plus what the weather calls for.
    private fun penguin(c: Canvas, m: Mascot, frame: Int, p: Paint) {
        val wave = frame == 1 && !m.umbrella && !m.sleepy
        p.style = Paint.Style.FILL
        p.color = 0x33000000
        c.drawOval(RectF(28f, 93f, 72f, 99f), p)
        p.color = ORANGE
        c.drawOval(RectF(32f, 89f, 47f, 97f), p)
        c.drawOval(RectF(53f, 89f, 68f, 97f), p)

        if (m.umbrella) umbrella(c, p)
        p.style = Paint.Style.FILL
        p.color = NAVY
        flipper(c, p, 31f, 56f, 18f)
        flipper(c, p, 69f, 56f, when { wave -> -140f; m.umbrella -> -35f; else -> -18f })
        c.drawOval(RectF(26f, 30f, 74f, 94f), p)

        p.color = SNOW
        c.drawOval(RectF(34f, 50f, 66f, 92f), p)
        c.drawCircle(43f, 46f, 9.5f, p)
        c.drawCircle(57f, 46f, 9.5f, p)
        p.color = 0x66FB7185
        c.drawCircle(37.5f, 53.5f, 3f, p)
        c.drawCircle(62.5f, 53.5f, 3f, p)

        when {
            m.sunglasses -> {
                p.color = INK
                c.drawRoundRect(RectF(35.5f, 41f, 47.5f, 49f), 3f, 3f, p)
                c.drawRoundRect(RectF(52.5f, 41f, 64.5f, 49f), 3f, 3f, p)
                stroke(p, INK, 1.5f)
                c.drawLine(47.5f, 43.5f, 52.5f, 43.5f, p)
                stroke(p, 0x99FFFFFF.toInt(), 1.1f)
                c.drawLine(38f, 43f, 41f, 42.5f, p)
                c.drawLine(55f, 43f, 58f, 42.5f, p)
            }
            m.sleepy || frame == 1 -> {
                // Closed: "u" while asleep, "^" for the happy blink.
                stroke(p, INK, 1.6f)
                val (start, sweep) = if (m.sleepy) 0f to 180f else 180f to 180f
                c.drawArc(RectF(40.5f, 42.5f, 47.5f, 48f), start, sweep, false, p)
                c.drawArc(RectF(52.5f, 42.5f, 59.5f, 48f), start, sweep, false, p)
            }
            else -> {
                p.color = INK
                c.drawCircle(44f, 45f, 3.2f, p)
                c.drawCircle(56f, 45f, 3.2f, p)
                p.color = SNOW
                c.drawCircle(45f, 44f, 1.1f, p)
                c.drawCircle(57f, 44f, 1.1f, p)
            }
        }
        p.style = Paint.Style.FILL

        if (m.mask) {
            stroke(p, 0xFFCBD5E1.toInt(), 1.2f)
            c.drawLine(39.5f, 50.5f, 34.5f, 46f, p)
            c.drawLine(60.5f, 50.5f, 65.5f, 46f, p)
            p.style = Paint.Style.FILL
            p.color = 0xFFE0F2FE.toInt()
            c.drawRoundRect(RectF(39f, 48.5f, 61f, 59f), 4f, 4f, p)
            stroke(p, 0xFF93C5FD.toInt(), 0.9f)
            c.drawLine(42f, 52f, 58f, 52f, p)
            c.drawLine(42f, 55.5f, 58f, 55.5f, p)
            p.style = Paint.Style.FILL
        } else {
            p.color = ORANGE
            c.drawPath(Path().apply { moveTo(45.5f, 51f); lineTo(54.5f, 51f); lineTo(50f, 57f); close() }, p)
        }

        if (m.beanie) {
            p.color = 0xFFEF4444.toInt()
            c.drawArc(RectF(29f, 21f, 71f, 51f), 180f, 180f, true, p)
            p.color = 0xFFB91C1C.toInt()
            c.drawRoundRect(RectF(28f, 33f, 72f, 40f), 3f, 3f, p)
            p.color = SNOW
            c.drawCircle(50f, 20.5f, 4.5f, p)
        }

        if (m.sleepy) {
            // Drawn, not typed: the system font may be anything (HyperOS ships a pixel face).
            stroke(p, 0xD9FFFFFF.toInt(), 1.4f)
            // Beside the head on the right, below the sky's top-right cloud or moon.
            listOf(Triple(77f, 46f, 5f), Triple(83f, 36f, 6.5f), Triple(89f, 24f, 8f)).forEach { (x, y, s) ->
                c.drawPath(Path().apply { moveTo(x, y); lineTo(x + s, y); lineTo(x, y + s); lineTo(x + s, y + s) }, p)
            }
            p.style = Paint.Style.FILL
        }
    }

    // Yellow umbrella held in the right flipper; the handle stays clear of the head.
    private fun umbrella(c: Canvas, p: Paint) {
        stroke(p, 0xFF334155.toInt(), 1.8f)
        c.drawLine(80f, 70f, 68f, 14f, p)
        p.style = Paint.Style.FILL
        p.color = 0xFFFACC15.toInt()
        val canopy = Path().apply {
            arcTo(RectF(40f, 1f, 96f, 27f), 180f, 180f)
            var x = 96f
            repeat(4) { quadTo(x - 7f, 9.5f, x - 14f, 14f); x -= 14f }
            close()
        }
        c.drawPath(canopy, p)
        stroke(p, 0xFFCA8A04.toInt(), 0.8f)
        listOf(54f, 68f, 82f).forEach { x -> c.drawLine(68f, 1.5f, x, 13.5f, p) }
        p.style = Paint.Style.FILL
        p.color = 0xFF334155.toInt()
        c.drawCircle(68f, 1.2f, 1.2f, p)
    }

    // Moon with its lit share: lit on the right while waxing (northern-hemisphere view), mirrored while waning.
    fun moon(c: Canvas, cx: Float, cy: Float, r: Float, illumination: Double, waxing: Boolean) {
        val p = Paint(Paint.ANTI_ALIAS_FLAG)
        p.color = 0xFF334155.toInt()
        c.drawCircle(cx, cy, r, p)
        val k = illumination.coerceIn(0.0, 1.0).toFloat()
        val rx = r * abs(1 - 2 * k)
        val lit = Path().apply {
            arcTo(RectF(cx - r, cy - r, cx + r, cy + r), -90f, 180f)
            // Terminator: half an ellipse, bulging into the dark side once more than half is lit.
            arcTo(RectF(cx - rx, cy - r, cx + rx, cy + r), 90f, if (k > 0.5f) 180f else -180f)
            close()
        }
        c.save()
        if (!waxing) c.scale(-1f, 1f, cx, cy)
        p.color = 0xFFF1F5F9.toInt()
        c.drawPath(lit, p)
        c.clipPath(lit)
        p.color = 0x2E475569
        CRATERS.forEach { (x, y, s) -> c.drawCircle(cx + x * r, cy + y * r, s * r, p) }
        c.restore()
    }

    fun waxing(phase: String) = phase.startsWith("waxing") || phase == "first_quarter"

    /**
     * Day arc for the sun (amber) and a lower one for the moon (blue, dashed) over w×h px.
     * Fractions say how far each body is along its arc (0 = rising, 1 = setting); null hides the marker.
     */
    fun skyArcs(c: Canvas, w: Float, h: Float, sun: Float?, moon: Float?, line: Int) {
        val p = Paint(Paint.ANTI_ALIAS_FLAG)
        val pad = h * 0.08f
        val horizon = h - pad
        stroke(p, line, h * 0.012f)
        c.drawLine(0f, horizon, w, horizon, p)
        fun arc(left: Float, right: Float, top: Float, color: Int, dashed: Boolean, frac: Float?, dot: Float, fill: Int) {
            val oval = RectF(left, top, right, horizon + (horizon - top))
            stroke(p, color, h * 0.02f)
            p.pathEffect = if (dashed) DashPathEffect(floatArrayOf(h * 0.05f, h * 0.04f), 0f) else null
            c.drawArc(oval, 180f, 180f, false, p)
            p.pathEffect = null
            if (frac != null && frac in 0f..1f) {
                val a = Math.toRadians((180 + 180 * frac).toDouble())
                val x = oval.centerX() + oval.width() / 2 * Math.cos(a).toFloat()
                val y = oval.centerY() + oval.height() / 2 * Math.sin(a).toFloat()
                p.style = Paint.Style.FILL
                p.color = fill
                c.drawCircle(x, y, dot, p)
            }
        }
        arc(w * 0.06f, w * 0.94f, pad + h * 0.06f, 0xFFFBBF24.toInt(), false, sun, h * 0.08f, 0xFFFBBF24.toInt())
        arc(w * 0.2f, w * 0.8f, h * 0.42f, 0xFF60A5FA.toInt(), true, moon, h * 0.06f, 0xFFE2E8F0.toInt())
    }

    private val STARS = listOf(0.1f to 0.12f, 0.24f to 0.3f, 0.4f to 0.08f, 0.58f to 0.22f, 0.15f to 0.48f, 0.9f to 0.46f, 0.68f to 0.06f)
    private val DROPS = listOf(
        0.08f to 0.1f, 0.2f to 0.42f, 0.33f to 0.2f, 0.12f to 0.7f, 0.86f to 0.3f, 0.92f to 0.62f,
        0.78f to 0.05f, 0.6f to 0.12f, 0.06f to 0.9f, 0.95f to 0.85f,
    )
    private val CRATERS = listOf(Triple(-0.3f, -0.25f, 0.18f), Triple(0.28f, 0.1f, 0.14f), Triple(-0.05f, 0.45f, 0.1f), Triple(0.35f, -0.4f, 0.08f), Triple(-0.5f, 0.2f, 0.07f))
}
