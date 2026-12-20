package com.example.mobile

import androidx.compose.animation.animateContentSize
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.wrapContentSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import io.ktor.client.HttpClient
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay
import kotlin.math.max
import kotlin.math.roundToInt

enum class Tab(val label: String, val icon: ImageVector) {
    Ahora("Ahora", Lucide.House),
    Horas("Por horas", Lucide.Clock),
    Dias("Por días", Lucide.CalendarDays),
    Sol("Sol y luna", Lucide.SunMoon),
    Radar("Radar", Lucide.Radar),
}

// Window width, read once at the root so list items don't each need a BoxWithConstraints (a costly subcomposition).
val LocalScreenWidth = staticCompositionLocalOf { 360.dp }

enum class ThemeMode(val label: String) { Auto("automático"), Light("claro"), Dark("oscuro") }

data class NotifySettings(
    val startEnd: Boolean = false, val umbrella: Boolean = false, val radius: Boolean = false, val km: Int = 25, val extreme: Boolean = false, val storms: Boolean = false,
    val health: Set<String> = emptySet(), // HEALTH_IDS switched on
) {
    val any get() = startEnd || umbrella || radius || extreme || storms || health.isNotEmpty()
}

private const val REFRESH_MS = 10 * 60_000L

// Loads from the backend and refreshes every 10 min (the backend caches for 10 min, so faster would return the same).
// Data lives here, above the tabs, so switching tabs never refetches. `coords` is null until the location arrives.
// `onTheme` lets the host adjust system bar icons (Android) to the resolved theme.
// `startTab` opens a tab on request (a widget tap); a new value switches to it.
@Composable
fun App(coords: Coords? = null, startTab: Tab? = null, onTheme: (Theme) -> Unit = {}) {
    // Without a fix yet, the last place shown beats the default city.
    val place = coords ?: remember { loadCoords() } ?: DEFAULT_COORDS
    val http = remember { HttpClient() }
    DisposableEffect(Unit) { onDispose { http.close() } }
    var settings by remember { mutableStateOf(Settings.decode(loadText("settings"))) }
    LaunchedEffect(place) { saveCoords(place) }
    // Server push follows the switches, the consent and the ~25 km cell. The pause lets a burst of taps cost one
    // request (the backend flags 6 changes in 30 s, push.rs BURST).
    val cell = pushCell(place)
    LaunchedEffect(settings.notify, PushConsent.accepted, cell) {
        delay(3_000)
        setServerPush(syncPush(http, place, settings.notify))
    }
    var forecast by remember { mutableStateOf<Forecast?>(null) }
    var astro by remember { mutableStateOf<Astro?>(null) }
    var storms by remember { mutableStateOf(emptyList<Storm>()) }
    var failed by remember { mutableStateOf(false) }
    var retry by remember { mutableIntStateOf(0) }
    LaunchedEffect(place, retry) {
        while (true) {
            runCatching { fetchWeather(http, place) }
                .onSuccess { f ->
                    forecast = f
                    failed = false
                    // Sun/moon and cyclones are optional: if they fail, the rest of the screen still works.
                    astro = runCatching { fetchAstro(http, place, f.timezone) }.getOrNull() ?: astro
                    storms = runCatching { fetchStorms(http, place) }.getOrDefault(storms)
                    weatherUpdated()
                }
                .onFailure { failed = true }
            delay(REFRESH_MS)
        }
    }
    AppContent(
        forecast, astro, storms, place, failed, settings = settings, startTab = startTab,
        onSettings = { settings = it; saveText("settings", it.encode()); weatherUpdated() },
        onRetry = { retry++ }, onTheme = onTheme,
    )
}

@Composable
fun AppContent(
    forecast: Forecast?, astro: Astro?, storms: List<Storm>, place: Coords, failed: Boolean,
    settings: Settings = Settings(), startTab: Tab? = null, onSettings: (Settings) -> Unit = {},
    onRetry: () -> Unit = {}, onTheme: (Theme) -> Unit = {},
) {
    val mode = settings.theme
    var clock by remember { mutableIntStateOf(minutesOfDay()) }
    LaunchedEffect(Unit) {
        while (true) {
            delay(60_000)
            clock = minutesOfDay()
        }
    }
    val theme = when (mode) {
        ThemeMode.Auto -> themeAt(clock)
        ThemeMode.Light -> Theme.Light
        ThemeMode.Dark -> Theme.Dark
    }
    LaunchedEffect(theme) { onTheme(theme) }

    var tab by rememberSaveable { mutableStateOf(startTab ?: Tab.Ahora) }
    LaunchedEffect(startTab) { if (startTab != null) tab = startTab }
    val notify = settings.notify
    var showSettings by remember { mutableStateOf(false) }

    WeatherTheme(theme) {
        val p = LocalPalette.current
        BoxWithConstraints(Modifier.fillMaxSize().background(Brush.verticalGradient(p.gradient))) {
          CompositionLocalProvider(LocalScreenWidth provides maxWidth) {
            Scaffold(
                containerColor = Color.Transparent,
                contentColor = p.fg,
                topBar = {
                    Header(
                        forecast, place, settings, notify.any,
                        onTheme = { onSettings(settings.copy(theme = ThemeMode.entries[(mode.ordinal + 1) % 3])) },
                        onSettings = { showSettings = true },
                    )
                },
                bottomBar = {
                    // Near-opaque: content scrolls underneath and must not show through the labels.
                    NavigationBar(containerColor = p.gradient.last().copy(alpha = 0.96f)) {
                        Tab.entries.forEach { t ->
                            NavigationBarItem(
                                selected = tab == t, onClick = { tab = t },
                                icon = { Icon(t.icon, null, Modifier.size(22.dp)) },
                                label = { Text(t.label, maxLines = 1, fontSize = 11.sp) },
                                colors = NavigationBarItemDefaults.colors(
                                    selectedIconColor = p.fg, selectedTextColor = p.fg, indicatorColor = p.fg.copy(alpha = 0.14f),
                                    unselectedIconColor = p.muted, unselectedTextColor = p.muted,
                                ),
                            )
                        }
                    }
                },
            ) { pad ->
                if (tab == Tab.Radar) {
                    // Full height, outside the list: vertical drags must pan the map, not scroll.
                    RadarScreen(
                        place.lat, place.lon, theme == Theme.Dark,
                        Modifier.fillMaxSize().padding(start = 16.dp, end = 16.dp, top = pad.calculateTopPadding() + 8.dp, bottom = pad.calculateBottomPadding() + 12.dp),
                    )
                } else
                // One list state per tab: each tab opens at its top.
                androidx.compose.runtime.key(tab) {
                LazyColumn(
                    contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = pad.calculateTopPadding() + 8.dp, bottom = pad.calculateBottomPadding() + 16.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    if (forecast == null) item("state") { LoadState(failed, onRetry) }
                    else when (tab) {
                        Tab.Ahora -> now(forecast, storms, settings, onAllDays = { tab = Tab.Dias })
                        Tab.Horas -> hours(forecast, settings)
                        Tab.Dias -> days(forecast, settings)
                        Tab.Sol -> if (astro != null) sunMoon(astro) else item("astro") {
                            Card { Text("Los datos de sol y luna no están disponibles por ahora.", color = LocalPalette.current.muted) }
                        }
                        Tab.Radar -> Unit
                    }
                }
                }
            }
            if (showSettings) SettingsSheet(settings, onSettings) { showSettings = false }
          }
        }
    }
}

@Composable
private fun Header(f: Forecast?, place: Coords, s: Settings, notifyOn: Boolean, onTheme: () -> Unit, onSettings: () -> Unit) {
    val p = LocalPalette.current
    val mode = s.theme
    Row(
        Modifier.fillMaxWidth().background(p.gradient.first().copy(alpha = 0.96f)).statusBarsPadding().padding(start = 16.dp, end = 4.dp, top = 8.dp, bottom = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Icon(Lucide.MapPin, null, Modifier.size(16.dp), tint = Color(0xFFEF4444))
                Spacer(Modifier.width(4.dp))
                Text(f?.place ?: place.label, style = MaterialTheme.typography.titleMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
            Text("${place.lat}, ${place.lon}${f?.let { " · ${it.timezone}" } ?: ""}", style = MaterialTheme.typography.bodySmall, color = p.muted, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        if (f != null) {
            val k = sky(f.current.weatherCode, f.current.isDay)
            WeatherIcon(k.icon, k.label, Modifier.size(32.dp))
            Text("${s.t(f.current.temperature)}${s.temp.label}", style = MaterialTheme.typography.bodyMedium)
        }
        IconButton(onClick = onTheme) {
            Icon(
                when (mode) { ThemeMode.Light -> Lucide.Sun; ThemeMode.Dark -> Lucide.Moon; ThemeMode.Auto -> Lucide.SunMoon },
                "Tema: ${mode.label}", Modifier.size(20.dp),
            )
        }
        IconButton(onClick = onSettings) {
            Box {
                Icon(Lucide.Sliders, "Ajustes", Modifier.size(20.dp))
                if (notifyOn) Box(Modifier.size(8.dp).align(Alignment.TopEnd).clip(CircleShape).background(Color(0xFF0EA5E9)))
            }
        }
    }
}

// Rounded translucent panel, the native counterpart of the web's .card.
@Composable
private fun Card(
    modifier: Modifier = Modifier,
    title: String? = null,
    tint: Color? = null,
    info: Pair<String, Double?>? = null, // glossary topic and reading for an "i" next to the title
    content: @Composable ColumnScope.() -> Unit,
) {
    val p = LocalPalette.current
    val shape = RoundedCornerShape(20.dp)
    Column(
        modifier.fillMaxWidth().clip(shape).background(tint ?: p.card)
            .border(1.dp, if (tint != null) tint.copy(alpha = 0.5f) else p.faint, shape).padding(16.dp),
    ) {
        if (title != null) Row(Modifier.padding(bottom = 10.dp).height(20.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(title, style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f).semantics { heading() })
            info?.let { (topic, value) -> InfoButton(topic, value, Modifier.wrapContentSize(unbounded = true).offset(x = 8.dp)) }
        }
        content()
    }
}

// Loading / error state for the list tabs before the first forecast arrives.
@Composable
private fun LoadState(failed: Boolean, onRetry: () -> Unit) {
    val p = LocalPalette.current
    Card(tint = if (failed) Color(0xFFEF4444).copy(alpha = 0.15f) else null) {
        if (failed) {
            Text("No se pudo cargar el clima.", fontWeight = FontWeight.SemiBold)
            Text("Revisa tu conexión e inténtalo de nuevo.", style = MaterialTheme.typography.bodyMedium, color = p.muted)
            TextButton(onClick = onRetry, modifier = Modifier.padding(top = 4.dp)) { Text("Reintentar") }
        } else {
            Text("Cargando pronóstico…", color = p.muted)
        }
    }
}

private fun LazyListScope.now(f: Forecast, storms: List<Storm>, st: Settings, onAllDays: () -> Unit) {
    val cur = f.current
    val h = f.hourly
    val start = max(0, h.time.indexOfFirst { it.take(13) == cur.time.take(13) })
    val alerts = extremeAlerts(h, start)
    val rain = nowcast(f.minutely.time, f.minutely.precipitation, cur.time)
    val today = f.daily

    if (alerts.isNotEmpty() || storms.isNotEmpty()) item("alerts") {
        Card(title = "Clima extremo", tint = Color(0xFFEF4444).copy(alpha = 0.15f)) {
            storms.forEach { s ->
                Row(Modifier.padding(vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                    WeatherIcon(ALERT_ICONS.getValue("cyclone"), null, Modifier.size(40.dp))
                    Spacer(Modifier.width(12.dp))
                    Text(stormAlert(s), fontWeight = FontWeight.Medium)
                }
                HorizontalDivider(color = LocalPalette.current.faint)
            }
            alerts.forEachIndexed { i, a ->
                if (i > 0) HorizontalDivider(color = LocalPalette.current.faint)
                Row(Modifier.padding(vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                    WeatherIcon(ALERT_ICONS[a.kind] ?: "not-available", null, Modifier.size(40.dp))
                    Spacer(Modifier.width(12.dp))
                    Column {
                        Text("${a.title} · ${whenLabel(a.at, cur.time)}", fontWeight = FontWeight.Medium)
                        Text(a.detail, style = MaterialTheme.typography.bodySmall, color = LocalPalette.current.muted)
                    }
                }
            }
            Text("Estimado con el pronóstico, no es un aviso oficial.", style = MaterialTheme.typography.labelSmall, color = LocalPalette.current.muted)
        }
    }

    item("nowcast") {
        Card(tint = if (rain != null) Color(0xFFF59E0B).copy(alpha = 0.2f) else null) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                WeatherIcon(if (rain != null) "raindrops" else "umbrella", null, Modifier.size(48.dp))
                Spacer(Modifier.width(12.dp))
                Column {
                    if (rain != null) {
                        Text(
                            if (rain.inMinutes == 0) "Lluvia ${rain.intensity} ahora" else "Lluvia ${rain.intensity} en ~${rain.inMinutes} min",
                            fontWeight = FontWeight.SemiBold,
                        )
                        Text("Duración estimada ~${rain.durationMinutes} min · máx. ${rain.peakMmH.f1()} mm/h", style = MaterialTheme.typography.bodySmall, color = LocalPalette.current.muted)
                    } else {
                        Text("Sin lluvia prevista en las próximas 3 horas", fontWeight = FontWeight.SemiBold)
                        Text("Alerta de precipitación cada 15 min", style = MaterialTheme.typography.bodySmall, color = LocalPalette.current.muted)
                    }
                }
            }
        }
    }

    item("current") {
        val p = LocalPalette.current
        val s = sky(cur.weatherCode, cur.isDay)
        Card {
            Row {
                Text("Tiempo actual", style = MaterialTheme.typography.bodySmall, color = p.muted, modifier = Modifier.weight(1f))
                Text(cur.time.drop(11), style = MaterialTheme.typography.bodySmall, color = p.muted)
            }
            Row(Modifier.fillMaxWidth().padding(vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally) {
                    MascotScene(mascot(cur.weatherCode, cur.isDay, cur.temperature, f.air?.usAqi), Modifier.size(120.dp))
                    Text(s.label, style = MaterialTheme.typography.titleMedium, textAlign = TextAlign.Center, modifier = Modifier.padding(top = 6.dp))
                }
                Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally) {
                    Row {
                        Text("${st.t(cur.temperature)}", fontSize = 64.sp, fontWeight = FontWeight.Light, lineHeight = 64.sp, maxLines = 1, softWrap = false)
                        Text(st.temp.label, fontSize = 24.sp, fontWeight = FontWeight.Light, modifier = Modifier.padding(top = 6.dp), maxLines = 1)
                    }
                    Row {
                        Text("↑ ${st.deg(today.max[0])}", color = p.max, style = MaterialTheme.typography.titleMedium)
                        Spacer(Modifier.width(10.dp))
                        Text("↓ ${st.deg(today.min[0])}", color = p.min, style = MaterialTheme.typography.titleMedium)
                    }
                    f.air?.let { aq ->
                        Text(
                            "ICA ${aq.usAqi} · ${aqiShort(aq.usAqi)}", style = MaterialTheme.typography.labelLarge,
                            modifier = Modifier.padding(top = 8.dp).clip(CircleShape).background(Color(aqiLevel(aq.usAqi).color).copy(alpha = 0.3f))
                                .padding(horizontal = 10.dp, vertical = 4.dp),
                        )
                    }
                }
            }
            Text("Sensación térmica ${st.deg(cur.apparentTemperature)}", style = MaterialTheme.typography.bodyMedium, color = p.muted, modifier = Modifier.align(Alignment.CenterHorizontally))
        }
    }

    item("hourly") {
        Card(title = "Próximas 24 horas") {
            HourlyStrip(
                (start until minOf(start + 24, h.time.size)).map { i ->
                    HourItem(
                        if (i == start) "Ahora" else h.time[i].drop(11), st.t(h.temperature[i]), sky(h.weatherCode[i], h.isDay[i]),
                        h.precipitationProbability[i], h.windDirection[i], st.windText(h.windSpeed[i]),
                    )
                },
            )
        }
    }

    item("daily") {
        val days = dayItems(f, st)
        Card(title = "Pronóstico de 5 días") {
            DayRanges(days.take(5), st.t(cur.temperature))
            if (days.size > 5) TextButton(onClick = onAllDays, modifier = Modifier.align(Alignment.End)) { Text("Ver los ${days.size} días") }
        }
    }

    item("gauges") {
        GaugeGrid(
            GaugeData(
                uv = cur.uvIndex, humidity = cur.humidity, dewPointC = cur.dewPoint, feelsC = cur.apparentTemperature, tempC = cur.temperature,
                windKmh = cur.windSpeed, gustsKmh = cur.windGusts, windDeg = cur.windDirection, pressureHpa = cur.pressure,
                pressureIn3hHpa = h.pressure.getOrNull(start + 3),
                sunrise = today.sunrise[0].drop(11).ifEmpty { null }, sunset = today.sunset[0].drop(11).ifEmpty { null },
                nowMin = cur.time.drop(11).let { (it.take(2).toIntOrNull() ?: 0) * 60 + (it.drop(3).take(2).toIntOrNull() ?: 0) },
            ),
            st,
        )
    }

    item("conditions") {
        Card(title = "Más condiciones") {
            val rows = listOf(
                Cond("cloudy", "Nubosidad", "${cur.cloudCover}%", "clouds", cur.cloudCover.toDouble()),
                Cond("eye", "Visibilidad", "${(cur.visibility / 1000).f0()} km", "visibility", cur.visibility / 1000),
                Cond("raindrop", "Precipitación (últimos 15 min)", "${cur.precipitation} mm", "precipitation", cur.precipitation),
                Cond("thermometer-colder", "Punto de rocío", st.deg(cur.dewPoint), "dew", cur.dewPoint),
            )
            // Two columns need ~280 dp of card, or values like "6 Moderado" break mid-word; narrow phones get one.
            val cols = if (LocalScreenWidth.current < 344.dp) 1 else 2
            run {
            Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
                rows.chunked(cols).forEach { pair ->
                    Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        pair.forEach { Condition(it, Modifier.weight(1f)) }
                    }
                }
            }
            }
        }
    }

    f.air?.let { aq ->
        item("aqi") {
            val lvl = aqiLevel(aq.usAqi)
            Card(title = "Calidad del aire", info = "aqi" to aq.usAqi.toDouble()) {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(16.dp, Alignment.CenterHorizontally), verticalAlignment = Alignment.CenterVertically) {
                    AqiRing(aq.usAqi, lvl)
                    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            WeatherIcon("smoke-particles", null, Modifier.size(28.dp))
                            Text(lvl.label, color = Color(lvl.color), fontWeight = FontWeight.SemiBold)
                        }
                        listOf("PM2.5" to aq.pm25, "PM10" to aq.pm10, "Ozono" to aq.ozone, "NO₂" to aq.no2).forEach { (k, v) ->
                            Text("$k ${v.f1()} µg/m³", style = MaterialTheme.typography.bodyMedium)
                        }
                    }
                }
            }
        }
    }
}


// One "Más condiciones" item; `topic`/`reading` feed its "i" sheet (reading in metric units).
private class Cond(val icon: String, val label: String, val value: String, val topic: String, val reading: Double)

@Composable
private fun Condition(c: Cond, modifier: Modifier) {
    val p = LocalPalette.current
    Row(modifier.semantics(mergeDescendants = true) {}, verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.size(44.dp).clip(CircleShape).background(p.fg.copy(alpha = 0.05f)), contentAlignment = Alignment.Center) {
            if (c.icon == "eye") Icon(Lucide.Eye, null, Modifier.size(22.dp), tint = Color(0xFF0EA5E9))
            else WeatherIcon(c.icon, null, Modifier.size(36.dp))
        }
        Spacer(Modifier.width(10.dp))
        Column(Modifier.weight(1f, fill = false)) {
            Text(c.label, style = MaterialTheme.typography.labelSmall, color = p.muted)
            Text(c.value, fontWeight = FontWeight.Medium)
        }
        InfoButton(c.topic, c.reading)
    }
}

@Composable
private fun SunTime(icon: String, label: String, time: String?, modifier: Modifier, end: Boolean = false) {
    val p = LocalPalette.current
    Row(modifier.semantics(mergeDescendants = true) {}, verticalAlignment = Alignment.CenterVertically, horizontalArrangement = if (end) Arrangement.End else Arrangement.Start) {
        if (!end) WeatherIcon(icon, null, Modifier.size(40.dp))
        Column(horizontalAlignment = if (end) Alignment.End else Alignment.Start, modifier = Modifier.padding(horizontal = 6.dp)) {
            Text(label, style = MaterialTheme.typography.bodySmall, color = p.muted)
            Text(time ?: "—", style = MaterialTheme.typography.titleLarge)
        }
        if (end) WeatherIcon(icon, null, Modifier.size(40.dp))
    }
}

private fun dayItems(f: Forecast, st: Settings) = f.daily.time.mapIndexed { i, t ->
    val d = f.daily
    DayItem(
        name = if (i == 0) "Hoy" else weekdayShort(t),
        date = "${t.substring(8, 10)}/${t.substring(5, 7)}",
        sky = sky(d.weatherCode[i]), night = sky(d.weatherCode[i], false),
        max = st.t(d.max[i]), min = st.t(d.min[i]), prob = d.precipitationProbability[i],
    )
}

// Expandable row: summary line, then a 3-column grid of stats (Por horas / Por días).
@Composable
private fun Expandable(initiallyOpen: Boolean, detail: String, summary: @Composable RowScope.(wide: Boolean) -> Unit, stats: List<Triple<String, String, String>>) {
    var open by rememberSaveable { mutableStateOf(initiallyOpen) }
    val p = LocalPalette.current
    Card(Modifier.animateContentSize()) {
        // The sky label only fits in the summary line on wider screens; otherwise it opens the details.
        val wide = LocalScreenWidth.current >= 404.dp
        run {
        Row(
            Modifier.fillMaxWidth().clickable(role = Role.Button, onClickLabel = if (open) "Ocultar detalles" else "Ver detalles") { open = !open },
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            summary(wide)
            Icon(Lucide.ChevronDown, null, Modifier.size(18.dp).rotate(if (open) 180f else 0f), tint = p.muted)
        }
        if (open && !wide) Text(detail, style = MaterialTheme.typography.bodyMedium, modifier = Modifier.padding(top = 10.dp))
        if (open) {
            Column(Modifier.padding(top = 14.dp).clip(RoundedCornerShape(12.dp)), verticalArrangement = Arrangement.spacedBy(1.dp)) {
                stats.chunked(3).forEach { row ->
                    Row(horizontalArrangement = Arrangement.spacedBy(1.dp)) {
                        row.forEach { (icon, label, value) ->
                            Column(
                                Modifier.weight(1f).background(p.fg.copy(alpha = 0.05f)).padding(vertical = 12.dp, horizontal = 4.dp).semantics(mergeDescendants = true) {},
                                horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(4.dp),
                            ) {
                                if (icon == "eye") Icon(Lucide.Eye, null, Modifier.size(28.dp).padding(vertical = 2.dp), tint = Color(0xFF0EA5E9))
                                else WeatherIcon(icon, null, Modifier.size(40.dp))
                                Text(label, style = MaterialTheme.typography.labelSmall, color = p.muted)
                                Text(value, style = MaterialTheme.typography.bodyMedium, fontWeight = FontWeight.Medium)
                            }
                        }
                        repeat(3 - row.size) { Spacer(Modifier.weight(1f)) }
                    }
                }
            }
        }
        }
    }
}

@Composable
private fun RowScope.Prob(prob: Int) {
    val p = LocalPalette.current
    Row(verticalAlignment = Alignment.CenterVertically) {
        WeatherIcon("raindrop", "Probabilidad de lluvia", Modifier.size(22.dp))
        Text("$prob%", style = MaterialTheme.typography.bodyMedium, color = if (prob > 0) p.accent else p.fg.copy(alpha = 0.4f))
    }
}

private fun LazyListScope.hours(f: Forecast, st: Settings) {
    val h = f.hourly
    val start = max(0, h.time.indexOfFirst { it.take(13) == f.current.time.take(13) })
    items((start until start + 24).toList(), key = { h.time[it] }) { i ->
        val s = sky(h.weatherCode[i], h.isDay[i])
        Expandable(
            initiallyOpen = false,
            detail = s.label,
            summary = { wide ->
                Text(if (i == start) "Ahora" else h.time[i].drop(11), style = MaterialTheme.typography.bodyMedium, modifier = Modifier.width(48.dp))
                Text(st.deg(h.temperature[i]), style = MaterialTheme.typography.titleMedium, modifier = Modifier.width(40.dp))
                WeatherIcon(s.icon, s.label, Modifier.size(36.dp))
                if (wide) Text(s.label, style = MaterialTheme.typography.bodyMedium, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
                else Spacer(Modifier.weight(1f))
                Prob(h.precipitationProbability[i])
            },
            stats = listOf(
                Triple("thermometer", "Sensación", st.deg(h.apparentTemperature[i])),
                Triple("eye", "Visibilidad", "${(h.visibility[i] / 1000).f0()} km"),
                Triple("barometer", "Presión", st.pressureText(h.pressure[i])),
                Triple("wind", "Viento", "${windDir(h.windDirection[i])} ${st.windText(h.windSpeed[i])}"),
                Triple("windsock", "Ráfagas", st.windText(h.windGusts[i])),
                Triple(uvIcon(h.uvIndex[i]), "Índice UV", "${h.uvIndex[i].f0()} ${uvLabel(h.uvIndex[i])}"),
                Triple("humidity", "Humedad", "${h.humidity[i]}%"),
                Triple("thermometer-colder", "Punto de rocío", st.deg(h.dewPoint[i])),
                Triple("raindrop", "Precipitación", "${h.precipitation[i]} mm"),
            ),
        )
    }
}

private fun LazyListScope.days(f: Forecast, st: Settings) {
    val d = f.daily
    item("chart") { Card(title = "Máximas y mínimas") { DailyChart(dayItems(f, st)) } }
    itemsIndexed(dayItems(f, st), key = { i, _ -> d.time[i] }) { i, day ->
        Expandable(
            initiallyOpen = i == 0,
            detail = day.sky.label,
            summary = { wide ->
                Column(Modifier.width(52.dp)) {
                    Text(day.name.replaceFirstChar { it.uppercase() }, style = MaterialTheme.typography.bodyMedium)
                    Text(day.date, style = MaterialTheme.typography.bodySmall, color = LocalPalette.current.muted)
                }
                WeatherIcon(day.sky.icon, day.sky.label, Modifier.size(40.dp))
                if (wide) Text(day.sky.label, style = MaterialTheme.typography.bodyMedium, maxLines = 2, modifier = Modifier.weight(1f))
                else Spacer(Modifier.weight(1f))
                Text("${day.max}°/${day.min}°", fontWeight = FontWeight.Medium)
                Prob(day.prob)
            },
            stats = listOf(
                Triple("humidity", "Humedad", "${d.humidityMean[i]}%"),
                Triple("raindrop", "Precipitación", "${d.precipitationSum[i]} mm"),
                Triple("wind", "Viento", "${windDir(d.windDirection[i])} ${st.windText(d.windSpeedMax[i])}"),
                Triple("windsock", "Ráfagas", st.windText(d.windGustsMax[i])),
                Triple(uvIcon(d.uvIndexMax[i]), "Índice UV", "${d.uvIndexMax[i].f0()} ${uvLabel(d.uvIndexMax[i])}"),
                Triple("sunrise", "Amanecer / atardecer", "${d.sunrise[i].drop(11)} / ${d.sunset[i].drop(11)}"),
            ),
        )
    }
}

private fun LazyListScope.sunMoon(a: Astro) {
    item("chart") {
        val p = LocalPalette.current
        Card(title = "Amanecer y atardecer") {
            SunMoonChart(a)
            Spacer(Modifier.size(8.dp))
            Row { SunTime("sunrise", "Amanecer", a.sunrise, Modifier.weight(1f)); SunTime("sunset", "Atardecer", a.sunset, Modifier.weight(1f), end = true) }
            Row { SunTime("moonrise", "Salida de la luna", a.moonrise, Modifier.weight(1f)); SunTime("moonset", "Puesta de la luna", a.moonset, Modifier.weight(1f), end = true) }
            Text("Altitud actual: sol ${a.sunAltitude.f1()}° · luna ${a.moonAltitude.f1()}°", style = MaterialTheme.typography.bodySmall, color = p.muted, modifier = Modifier.padding(top = 6.dp))
        }
    }
    item("phase") {
        val p = LocalPalette.current
        val phase = MOON_PHASES[a.phase] ?: Sky("—", "not-available")
        Card(title = "Fase de la luna") {
            Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
                WeatherIcon(phase.icon, null, Modifier.size(96.dp))
                Text(phase.label, style = MaterialTheme.typography.titleLarge)
                Text("Iluminación ${(a.illumination * 100).roundToInt()}%", style = MaterialTheme.typography.bodyMedium, color = p.muted)
            }
            HorizontalDivider(Modifier.padding(vertical = 12.dp), color = p.faint)
            Row {
                listOf(Triple("moon-full", "Próxima luna llena", a.nextFull), Triple("moon-new", "Próxima luna nueva", a.nextNew)).forEach { (icon, label, date) ->
                    Column(Modifier.weight(1f).semantics(mergeDescendants = true) {}, horizontalAlignment = Alignment.CenterHorizontally) {
                        WeatherIcon(icon, null, Modifier.size(40.dp))
                        Text(label, style = MaterialTheme.typography.bodyMedium)
                        Text(shortDate(date), style = MaterialTheme.typography.bodySmall, color = p.muted)
                    }
                }
            }
        }
    }
}

// "2026-12-23" → "23 dic".
private fun shortDate(iso: String): String {
    val months = listOf("ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic")
    return "${iso.substring(8, 10).trimStart('0')} ${months[iso.substring(5, 7).toInt() - 1]}"
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun SettingsSheet(st: Settings, onSettings: (Settings) -> Unit, onDismiss: () -> Unit) {
    val p = LocalPalette.current
    val s = st.notify
    var asking by remember { mutableStateOf(false) }
    fun onChange(n: NotifySettings) {
        // The first switch turned on asks for the system permission (Android 13+); the rest just save.
        if (n.any && !s.any) {
            requestNotifications()
            // Real-time notices need an answer to the privacy notice; "no" keeps them on the phone.
            if (PushConsent.accepted == null) asking = true
        }
        onSettings(st.copy(notify = n))
    }
    if (asking) PrivacyDialog { ok -> PushConsent.set(ok); asking = false }
    ModalBottomSheet(onDismissRequest = onDismiss) {
        Column(Modifier.verticalScroll(rememberScrollState()).padding(horizontal = 20.dp).padding(bottom = 24.dp)) {
            Text("Ajustes", style = MaterialTheme.typography.titleLarge, modifier = Modifier.semantics { heading() })
            Section("Unidades")
            Choice("Temperatura", TempUnit.entries, st.temp, { it.label }) { onSettings(st.copy(temp = it)) }
            Choice("Viento", WindUnit.entries, st.wind, { it.label }) { onSettings(st.copy(wind = it)) }
            Choice("Presión", PressureUnit.entries, st.pressure, { it.label }) { onSettings(st.copy(pressure = it)) }
            Section("Apariencia")
            Choice("Tema", ThemeMode.entries, st.theme, { it.label.replaceFirstChar { c -> c.uppercase() } }) { onSettings(st.copy(theme = it)) }
            Section("Widgets")
            ToggleRow(
                "Actualizar de noche", "Los widgets también se actualizan de 23:00 a 07:00. Apágalo para ahorrar batería.", st.nightRefresh,
            ) { onSettings(st.copy(nightRefresh = it)) }
            Text("Notificaciones", style = MaterialTheme.typography.titleLarge, modifier = Modifier.padding(top = 20.dp).semantics { heading() })
            Section("Lluvia, nieve y granizo")
            ToggleRow("Hora de inicio y fin", "Aviso cuando vaya a empezar o terminar de llover en tu ubicación (próxima hora).", s.startEnd) { onChange(s.copy(startEnd = it)) }
            ToggleRow("¿Llevo paraguas?", "Una vez al día, si es probable que llueva en tu zona en las próximas 12 h, con la hora estimada.", s.umbrella) { onChange(s.copy(umbrella = it)) }
            ToggleRow("Precipitación dentro del radio", "Aviso cuando llueva alrededor de tu ubicación.", s.radius) { onChange(s.copy(radius = it)) }
            if (s.radius) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text("Radio:", color = p.muted, style = MaterialTheme.typography.bodyMedium)
                    listOf(10, 25, 50).forEach { km -> FilterChip(selected = s.km == km, onClick = { onChange(s.copy(km = km)) }, label = { Text("$km km") }) }
                }
            }
            Section("Clima extremo")
            ToggleRow(
                "Condiciones peligrosas",
                "Tormentas, granizo, lluvia intensa, rachas fuertes, calor extremo, heladas o UV extremo en las próximas 24 h, según el pronóstico.",
                s.extreme,
            ) { onChange(s.copy(extreme = it)) }
            ToggleRow("Ciclones tropicales", "Depresiones, tormentas tropicales y huracanes activos a menos de 1000 km.", s.storms) { onChange(s.copy(storms = it)) }
            Section("Salud")
            HEALTH_IDS.forEach { id ->
                val (title, desc) = HEALTH_LABELS.getValue(id)
                ToggleRow(title, desc, id in s.health) { on -> onChange(s.copy(health = if (on) s.health + id else s.health - id)) }
            }
            Section("Tiempo real")
            ToggleRow(
                "Avisos desde el servidor",
                "Te llegan aunque la app esté cerrada, sin esperar la revisión del teléfono. Guarda tu zona aproximada (~25 km) y los avisos que elegiste.",
                PushConsent.accepted == true,
            ) { on -> if (on) asking = true else PushConsent.set(false) }
            Row(Modifier.fillMaxWidth().padding(top = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                Text(if (PushConsent.accepted == true) "Los avisos llegan desde el servidor; si no, el teléfono revisa cada 15 min." else "Se revisa cada 15 min, también con la app cerrada.", style = MaterialTheme.typography.bodySmall, color = p.muted, modifier = Modifier.weight(1f))
                // Test button only in debug builds (the ones that talk to the local backend).
                if (isDebugBuild()) {
                    TextButton(onClick = { requestNotifications { postNotification("test", "Así se verán los avisos del clima.") } }) { Text("Probar") }
                }
            }
            Text(
                "No son avisos oficiales; consulta siempre a Protección Civil y al Servicio Meteorológico Nacional.",
                style = MaterialTheme.typography.bodySmall, color = p.muted, modifier = Modifier.padding(top = 4.dp),
            )
            // Open-Meteo's CC BY 4.0 asks for visible credit (web: page footer; the map shows its own).
            Section("Fuentes de datos")
            Text(
                "Pronóstico y calidad del aire: Open-Meteo (CC BY 4.0). Radar: RainViewer. Satélite: NASA GIBS / NOAA GOES. " +
                    "Capas: OpenWeather (CC BY-SA 4.0). Mapa: OpenFreeMap, © OpenMapTiles, © colaboradores de OpenStreetMap. Íconos: Lucide.",
                style = MaterialTheme.typography.bodySmall, color = p.muted,
            )
        }
    }
}

// The privacy notice for real-time notices. Keep it true to the backend (push.rs, migrations/); when what it stores
// changes, bump PUSH_PRIVACY_VERSION (Push.kt) so everyone is asked again. Web twin: web/src/lib/PrivacyNotice.svelte.
@Composable
private fun PrivacyDialog(onAnswer: (Boolean) -> Unit) {
    AlertDialog(
        onDismissRequest = { onAnswer(false) },
        title = { Text("Avisos en tiempo real") },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text("Para avisarte aunque la app esté cerrada, el servidor guarda estos datos:", style = MaterialTheme.typography.bodyMedium)
                Text(
                    "• La dirección de notificaciones de tu teléfono (un código de Firebase de Google); no revela quién eres.\n" +
                        "• Tu zona aproximada: coordenadas redondeadas a un cuadro de unos 25 km, nunca tu ubicación exacta.\n" +
                        "• Qué avisos activaste y el radio de lluvia.\n" +
                        "• Fechas de registro y última visita, y cuántas veces cambias los avisos en poco tiempo, para detectar abusos.",
                    style = MaterialTheme.typography.bodyMedium,
                )
                Text(
                    "No pedimos nombre, correo ni teléfono, y no guardamos tu IP. Solo se usan para revisar el pronóstico de tu zona y enviarte " +
                        "lo que activaste: no se venden ni se usan para publicidad. Se guardan con nuestros proveedores (Koyeb y Neon) y los avisos " +
                        "viajan por Firebase Cloud Messaging, de Google.",
                    style = MaterialTheme.typography.bodyMedium,
                )
                Text(
                    "Si no aceptas, no guardamos nada: los avisos siguen llegando, pero el teléfono los revisa cada 15 minutos. Puedes cambiar de " +
                        "decisión en Ajustes; al desactivarlos borramos tu registro, y sin actividad se borra solo a los 60 días.",
                    style = MaterialTheme.typography.bodySmall, color = LocalPalette.current.muted,
                )
            }
        },
        confirmButton = { TextButton(onClick = { onAnswer(true) }) { Text("Aceptar") } },
        dismissButton = { TextButton(onClick = { onAnswer(false) }) { Text("No, solo en el teléfono") } },
    )
}

// A labeled row of chips, one selected (units, theme).
@Composable
private fun <T> Choice(label: String, options: List<T>, selected: T, text: (T) -> String, onSelect: (T) -> Unit) {
    Column(Modifier.padding(vertical = 6.dp)) {
        Text(label, fontWeight = FontWeight.Medium)
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            options.forEach { o -> FilterChip(selected = o == selected, onClick = { onSelect(o) }, label = { Text(text(o)) }) }
        }
    }
}

@Composable
private fun Section(title: String) =
    Text(title, style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.primary, modifier = Modifier.padding(top = 16.dp, bottom = 4.dp).semantics { heading() })

@Composable
private fun ToggleRow(title: String, desc: String, checked: Boolean, onChange: (Boolean) -> Unit) {
    Row(
        Modifier.fillMaxWidth().clickable(role = Role.Switch) { onChange(!checked) }.padding(vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f).padding(end = 16.dp)) {
            Text(title, fontWeight = FontWeight.Medium)
            Text(desc, style = MaterialTheme.typography.bodySmall, color = LocalPalette.current.muted)
        }
        Switch(checked = checked, onCheckedChange = null)
    }
}
