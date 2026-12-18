package com.example.mobile

import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp

@Composable
actual fun MascotScene(m: Mascot, modifier: Modifier) {
    val t = rememberInfiniteTransition(label = "mascot")
    // A slow bob, and the brief pose (wave or blink) for the last 15 % of every 4 s.
    val bob by t.animateFloat(0f, 1f, infiniteRepeatable(tween(1600), RepeatMode.Reverse), label = "bob")
    val cycle by t.animateFloat(0f, 1f, infiniteRepeatable(tween(4000, easing = LinearEasing)), label = "pose")
    val label = mascotLabel(m)
    Canvas(modifier.semantics { contentDescription = label }) {
        drawIntoCanvas {
            Art.scene(it.nativeCanvas, size.width, size.height, m, frame = if (cycle > 0.85f) 1 else 0, radius = 16.dp.toPx(), lift = bob * 1.5f)
        }
    }
}
