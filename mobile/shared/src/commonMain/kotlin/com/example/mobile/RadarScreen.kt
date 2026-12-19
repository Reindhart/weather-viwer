package com.example.mobile

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.ui.semantics.heading
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableDoubleStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import io.ktor.client.HttpClient
import kotlinx.coroutines.delay
import kotlin.math.abs

// Native map per platform (MapLibre Native on Android). It only draws `state`; the controls live here.
@Composable
expect fun RadarMap(lat: Double, lon: Double, state: RadarState, modifier: Modifier, onBearing: (Double) -> Unit = {})

private const val REFRESH_MS = 5 * 60_000L
private const val FRAME_MS = 700L

@Composable
fun RadarScreen(lat: Double, lon: Double, dark: Boolean, modifier: Modifier = Modifier) {
    val p = LocalPalette.current
    val http = remember { HttpClient() }
    DisposableEffect(Unit) { onDispose { http.close() } }

    var data by remember { mutableStateOf<RadarFrames?>(null) }
    var failed by remember { mutableStateOf(false) }
    var current by remember { mutableIntStateOf(0) }
    var playing by remember { mutableStateOf(false) }
    var radarOn by remember { mutableStateOf(true) }
    var satelliteOn by remember { mutableStateOf(true) }
    var owmOn by remember { mutableStateOf(emptySet<String>()) }
    var owmDown by remember { mutableStateOf(false) }
    var showLegend by remember { mutableStateOf(false) }
    var recenter by remember { mutableIntStateOf(0) }
    var zoomIn by remember { mutableIntStateOf(0) }
    var zoomOut by remember { mutableIntStateOf(0) }
    var north by remember { mutableIntStateOf(0) }
    var bearing by remember { mutableDoubleStateOf(0.0) }
    // The compass shows only while the map is turned; after a tap it stays 1.5 s, so the turn back to north
    // has visible feedback, then fades (web: RadarMap.svelte).
    var holdCompass by remember { mutableStateOf(false) }
    LaunchedEffect(north) {
        if (north == 0) return@LaunchedEffect
        holdCompass = true
        delay(1_500)
        holdCompass = false
    }
    LaunchedEffect(Unit) { owmDown = !owmAvailable(http) }
    var grid by remember { mutableStateOf<RainGrid?>(null) }
    val last = (data?.frames?.size ?: 1) - 1
    val live = !playing && current == last
    // Past the newest radar frame the timeline goes on with the model's forecast (web: RadarMap.svelte).
    val newest = data?.frames?.lastOrNull()?.time ?: 0L
    val future = grid?.times?.withIndex()?.filter { it.value > newest }.orEmpty()
    val end = last + future.size
    val ahead = future.getOrNull(current - last - 1)

    // RainViewer publishes a frame every 10 min; while live, jump to the newest one.
    LaunchedEffect(Unit) {
        while (true) {
            runCatching { fetchRadarFrames(http) }
                .onSuccess { fresh ->
                    val oldLast = (data?.frames?.size ?: 1) - 1
                    val wasLive = data == null || (!playing && current == oldLast)
                    data = fresh
                    failed = false
                    val newLast = fresh.frames.lastIndex.coerceAtLeast(0)
                    // Live follows the newest frame; a forecast moment keeps its distance from it.
                    if (wasLive) current = newLast else if (current > oldLast) current = newLast + (current - oldLast)
                }
                .onFailure { failed = data == null }
            delay(REFRESH_MS)
        }
    }
    LaunchedEffect(lat, lon) {
        while (true) {
            fetchRainGrid(http, lat, lon)?.let { grid = it }
            delay(REFRESH_MS)
        }
    }
    LaunchedEffect(playing) {
        while (playing) {
            delay(FRAME_MS)
            current = if (current >= end) 0 else current + 1
        }
    }

    val frames = data?.frames.orEmpty()
    Column(modifier, verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Box(Modifier.weight(1f).fillMaxWidth().clip(RoundedCornerShape(20.dp))) {
            RadarMap(
                lat, lon,
                RadarState(dark, data?.host.orEmpty(), frames, current.coerceIn(0, last.coerceAtLeast(0)), radarOn, satelliteOn, if (owmDown) emptySet() else owmOn, recenter, zoomIn, zoomOut, north, grid, ahead?.index),
                Modifier.matchParentSize(),
                onBearing = { bearing = it },
            )
            Row(Modifier.horizontalScroll(rememberScrollState()).padding(8.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                LayerChip("Lluvia", radarOn) { radarOn = it }
                LayerChip("Nubes (satélite)", satelliteOn) { satelliteOn = it }
                // OpenWeather layers come through the backend; without it (or its key) the chips are disabled.
                OWM_SCALES.forEach { s ->
                    LayerChip(s.title, s.id in owmOn && !owmDown, enabled = !owmDown) { on -> owmOn = if (on) owmOn + s.id else owmOn - s.id }
                }
            }
            // Above MapLibre's logo, which sits in the bottom-left corner.
            val activeScales = OWM_SCALES.filter { it.id in owmOn && !owmDown }
            if (radarOn || activeScales.isNotEmpty()) {
                CompactLegend(radarOn, activeScales, Modifier.align(Alignment.BottomStart).padding(start = 8.dp, bottom = 36.dp)) { showLegend = true }
            }
            val container = p.gradient.last().copy(alpha = 0.92f)
            val controlColors = IconButtonDefaults.filledIconButtonColors(containerColor = container, contentColor = p.fg)
            // Bottom-anchored, so the compass fading in on top never moves the buttons under it.
            Column(
                Modifier.align(Alignment.BottomEnd).padding(12.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                AnimatedVisibility(abs(bearing) > 0.5 || holdCompass, enter = fadeIn(tween(250)), exit = fadeOut(tween(250))) {
                    FilledIconButton(
                        onClick = { north++ },
                        modifier = Modifier.size(48.dp).semantics { contentDescription = "Orientar el mapa al norte" },
                        colors = controlColors,
                    ) {
                        CompassNeedle(bearing, p.fg, Modifier.size(26.dp))
                    }
                }
                Column(Modifier.clip(RoundedCornerShape(24.dp)).background(container), horizontalAlignment = Alignment.CenterHorizontally) {
                    IconButton(onClick = { zoomIn++ }, modifier = Modifier.size(48.dp)) {
                        Icon(Lucide.Plus, "Acercar", Modifier.size(22.dp), tint = p.fg)
                    }
                    Box(Modifier.width(24.dp).height(1.dp).background(p.fg.copy(alpha = 0.15f)))
                    IconButton(onClick = { zoomOut++ }, modifier = Modifier.size(48.dp)) {
                        Icon(Lucide.Minus, "Alejar", Modifier.size(22.dp), tint = p.fg)
                    }
                }
                FilledIconButton(onClick = { recenter++ }, modifier = Modifier.size(48.dp), colors = controlColors) {
                    Icon(Lucide.LocateFixed, "Centrar en mi ubicación", Modifier.size(22.dp))
                }
            }
            if (failed) {
                Text(
                    "No se pudo cargar el radar. Revisa tu conexión.",
                    Modifier.align(Alignment.Center).clip(RoundedCornerShape(12.dp)).background(p.gradient.last().copy(alpha = 0.9f)).padding(12.dp),
                )
            }
        }
        if (showLegend) LegendSheet { showLegend = false }
        Timeline(frames, current, last, end, ahead?.value, playing, live,
            dryAhead = future.isNotEmpty() && future.all { (i, _) -> grid!!.mm[i].all { rainColor(it * 4) == null } },
            onPlay = { playing = !playing },
            onLive = { playing = false; current = last },
            onPrediction = { playing = false; current = if (current > last) last else last + 1 },
            onSeek = { playing = false; current = it },
        )
    }
}

// Needle with a red north half, turned so it always points at the map's north (web: the compass SVG).
@Composable
private fun CompassNeedle(bearing: Double, fg: Color, modifier: Modifier) {
    Canvas(modifier) {
        rotate(-bearing.toFloat()) {
            val c = center
            val half = size.width * 0.14f
            val northHalf = Path().apply { moveTo(c.x, size.height * 0.08f); lineTo(c.x + half, c.y); lineTo(c.x - half, c.y); close() }
            val southHalf = Path().apply { moveTo(c.x, size.height * 0.92f); lineTo(c.x - half, c.y); lineTo(c.x + half, c.y); close() }
            drawPath(northHalf, Color(0xFFEF4444))
            drawPath(southHalf, fg.copy(alpha = 0.45f))
        }
    }
}

@Composable
private fun LayerChip(label: String, selected: Boolean, enabled: Boolean = true, onChange: (Boolean) -> Unit) {
    val p = LocalPalette.current
    FilterChip(
        selected = selected, onClick = { onChange(!selected) }, label = { Text(label) }, enabled = enabled,
        colors = FilterChipDefaults.filterChipColors(
            containerColor = p.gradient.last().copy(alpha = 0.9f), labelColor = p.fg,
            selectedContainerColor = Color(0xFFFBBF24), selectedLabelColor = Color(0xFF0F172A),
        ),
    )
}

private fun stopsBrush(colors: List<Long>, vertical: Boolean = false) =
    if (vertical) Brush.verticalGradient(colors.map { Color(it) }) else Brush.horizontalGradient(colors.map { Color(it) })

// Compact bars over the map; tapping opens the detailed legend (web: MapLegend.svelte).
@Composable
private fun CompactLegend(radar: Boolean, scales: List<LegendScale>, modifier: Modifier, onOpen: () -> Unit) {
    val p = LocalPalette.current
    val rows = buildList {
        if (radar) { add("Lluvia" to RAIN_GRADIENT); add("Nieve" to SNOW_LEVELS.map { it.color }) }
        scales.forEach { add(it.title to it.stops.map { s -> s.second }) }
    }
    Column(
        modifier.clip(RoundedCornerShape(10.dp)).background(p.gradient.last().copy(alpha = 0.88f))
            .clickable(onClickLabel = "Ver leyenda detallada", onClick = onOpen).padding(horizontal = 8.dp, vertical = 6.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        rows.forEach { (label, colors) ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(label, style = MaterialTheme.typography.labelSmall, color = p.fg, modifier = Modifier.width(84.dp))
                Box(Modifier.width(88.dp).height(7.dp).clip(CircleShape).background(stopsBrush(colors)))
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun LegendSheet(onDismiss: () -> Unit) {
    val p = LocalPalette.current
    ModalBottomSheet(onDismissRequest = onDismiss) {
        Column(
            Modifier.verticalScroll(rememberScrollState()).padding(horizontal = 20.dp).padding(bottom = 24.dp),
            verticalArrangement = Arrangement.spacedBy(20.dp),
        ) {
            Text("Leyenda", style = MaterialTheme.typography.titleLarge, modifier = Modifier.semantics { heading() })
            Levels("Lluvia", RAIN_GRADIENT, RAIN_LEVELS)
            Levels("Nieve", SNOW_LEVELS.map { it.color }, SNOW_LEVELS)
            OWM_SCALES.forEach { s ->
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Row {
                        SectionTitle(s.title)
                        Text(" · OpenWeather", style = MaterialTheme.typography.titleSmall, color = p.muted)
                    }
                    Box(Modifier.fillMaxWidth().height(12.dp).clip(CircleShape).border(1.dp, p.faint, CircleShape).background(stopsBrush(s.stops.map { it.second })))
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                        s.stops.forEach { Text("${it.first}", style = MaterialTheme.typography.labelSmall, color = p.muted) }
                    }
                    Text(s.unit, style = MaterialTheme.typography.labelSmall, color = p.muted)
                }
            }
            HorizontalDivider(color = p.faint)
            Text(
                "Radar: RainViewer, esquema «Universal Blue» (el único del plan gratuito, que no distingue granizo ni lluvia helada). " +
                    "Nubes reales: satélite NOAA GOES-East vía NASA GIBS (color real, sin escala).",
                style = MaterialTheme.typography.bodySmall, color = p.muted,
            )
        }
    }
}

@Composable
private fun SectionTitle(text: String) =
    Text(text, style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.primary, modifier = Modifier.semantics { heading() })

@Composable
private fun Levels(title: String, gradient: List<Long>, levels: List<LegendLevel>) {
    val p = LocalPalette.current
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        SectionTitle(title)
        Row(Modifier.height(IntrinsicSize.Min)) {
            Box(Modifier.width(8.dp).fillMaxHeight().clip(CircleShape).background(stopsBrush(gradient, vertical = true)))
            Spacer(Modifier.width(12.dp))
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                levels.forEach { l ->
                    Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.semantics(mergeDescendants = true) {}) {
                        Box(Modifier.size(12.dp).clip(CircleShape).background(Color(l.color)).border(1.dp, p.faint, CircleShape))
                        Spacer(Modifier.width(10.dp))
                        Column {
                            Text(l.label, style = MaterialTheme.typography.bodyMedium)
                            Text(l.detail, style = MaterialTheme.typography.bodySmall, color = p.muted)
                        }
                    }
                }
            }
        }
    }
}
@Composable
private fun Timeline(
    frames: List<RadarFrame>, current: Int, last: Int, end: Int, aheadTime: Long?, playing: Boolean, live: Boolean, dryAhead: Boolean,
    onPlay: () -> Unit, onLive: () -> Unit, onPrediction: () -> Unit, onSeek: (Int) -> Unit,
) {
    val p = LocalPalette.current
    val frame = frames.getOrNull(current)
    val forecast = aheadTime != null
    Column(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(20.dp)).background(p.card).padding(horizontal = 12.dp, vertical = 8.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            FilledIconButton(
                onClick = onPlay, enabled = end > 0,
                colors = IconButtonDefaults.filledIconButtonColors(containerColor = p.fg.copy(alpha = 0.12f), contentColor = p.fg),
            ) {
                Icon(if (playing) Lucide.Pause else Lucide.Play, if (playing) "Pausar" else "Reproducir las últimas 2 horas y la predicción", Modifier.size(20.dp))
            }
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f)) {
                Text((aheadTime ?: frame?.time)?.let { hhmm(it) } ?: "—", style = MaterialTheme.typography.titleMedium)
                val newest = frames.lastOrNull()?.time ?: 0L
                val minutes = ((aheadTime ?: frame?.time ?: newest) - newest) / 60
                Text(
                    when {
                        forecast -> "en $minutes min (predicción)"
                        minutes < 0 -> "hace ${-minutes} min"
                        else -> "Último radar"
                    },
                    style = MaterialTheme.typography.bodySmall, color = if (forecast) p.accent else p.muted,
                )
            }
            FilterChip(
                selected = forecast, onClick = onPrediction, enabled = end > last, label = { Text("Predicción") },
                colors = FilterChipDefaults.filterChipColors(selectedContainerColor = Color(0xFFFBBF24), selectedLabelColor = Color(0xFF0F172A)),
            )
            Spacer(Modifier.width(4.dp))
            TextButton(onClick = onLive) {
                if (live) Box(Modifier.size(8.dp).clip(CircleShape).background(Color(0xFFEF4444)))
                Spacer(Modifier.width(6.dp))
                Text(if (live) "EN VIVO" else "Ir a en vivo", fontWeight = FontWeight.SemiBold, color = if (live) Color(0xFFEF4444) else p.fg)
            }
        }
        Slider(
            value = current.toFloat(), onValueChange = { onSeek(it.toInt()) },
            valueRange = 0f..end.coerceAtLeast(1).toFloat(), steps = (end - 1).coerceAtLeast(0),
            enabled = end > 0,
            colors = SliderDefaults.colors(thumbColor = p.accent, activeTrackColor = p.accent),
        )
        if (end > last) {
            Text(
                if (dryAhead) "Sin lluvia prevista en la zona las próximas horas."
                else "Tras «Ahora», lluvia prevista por el modelo Open-Meteo, no por el radar: cuadros de ~15 km cada 15 min.",
                style = MaterialTheme.typography.bodySmall, color = p.muted,
            )
        }
    }
}
