package com.example.mobile

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color

// Same palette as the web (Tailwind sky / slate / amber / indigo in layout.css and +page.svelte).
data class Palette(
    val gradient: List<Color>,
    val fg: Color,
    val card: Color,
    val accent: Color,
    val max: Color,
    val min: Color,
    val sun: Color = Color(0xFFFBBF24),
    val moon: Color = Color(0xFF60A5FA),
) {
    val muted get() = fg.copy(alpha = 0.62f)
    val faint get() = fg.copy(alpha = 0.1f)
}

private val LightPalette = Palette(
    gradient = listOf(Color(0xFF7DD3FC), Color(0xFFE0F2FE), Color(0xFFF8FAFC)),
    fg = Color(0xFF0F172A), card = Color.White.copy(alpha = 0.55f), accent = Color(0xFF0369A1),
    max = Color(0xFFD97706), min = Color(0xFF4F46E5),
)
private val DarkPalette = Palette(
    gradient = listOf(Color(0xFF0B1D45), Color(0xFF06122E), Color(0xFF020617)),
    fg = Color.White, card = Color.White.copy(alpha = 0.1f), accent = Color(0xFF7DD3FC),
    max = Color(0xFFFBBF24), min = Color(0xFFA5B4FC),
)

val LocalPalette = staticCompositionLocalOf { LightPalette }

@Composable
fun WeatherTheme(theme: Theme, content: @Composable () -> Unit) {
    val p = if (theme == Theme.Dark) DarkPalette else LightPalette
    val scheme = if (theme == Theme.Dark) {
        darkColorScheme(primary = p.accent, onSurface = p.fg, onSurfaceVariant = p.muted, surface = Color(0xFF0B1D45), surfaceContainer = Color(0xFF0B1D45))
    } else {
        lightColorScheme(primary = Color(0xFF0284C7), onSurface = p.fg, onSurfaceVariant = p.muted, surface = Color(0xFFF0F9FF), surfaceContainer = Color(0xFFF0F9FF))
    }
    CompositionLocalProvider(LocalPalette provides p) {
        MaterialTheme(colorScheme = scheme, content = content)
    }
}
