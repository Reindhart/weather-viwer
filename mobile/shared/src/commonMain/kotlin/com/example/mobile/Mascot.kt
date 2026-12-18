package com.example.mobile

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier

// The penguin on its weather backdrop, gently animated (Android draws it with Art.scene).
@Composable
expect fun MascotScene(m: Mascot, modifier: Modifier = Modifier)

// What a screen reader says for the mascot, e.g. "Pingüino con cubrebocas y gorro, cielo nublado".
fun mascotLabel(m: Mascot): String {
    val wears = listOfNotNull(
        "cubrebocas".takeIf { m.mask }, "paraguas".takeIf { m.umbrella },
        "lentes de sol".takeIf { m.sunglasses }, "gorro".takeIf { m.beanie },
    )
    val sky = when (m.backdrop) {
        Backdrop.ClearDay -> "cielo despejado"
        Backdrop.ClearNight -> "noche despejada"
        Backdrop.Cloudy -> "cielo nublado"
        Backdrop.Fog -> "niebla"
        Backdrop.Rain -> "lluvia"
        Backdrop.Storm -> "tormenta"
        Backdrop.Snow -> "nieve"
    }
    val who = if (m.sleepy) "Pingüino dormido" else "Pingüino"
    val with = when (wears.size) {
        0 -> ""
        1 -> " con ${wears[0]}"
        else -> " con ${wears.dropLast(1).joinToString(", ")} y ${wears.last()}"
    }
    return "$who$with, $sky"
}
