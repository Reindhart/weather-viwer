package com.example.mobile

// What to notify for a forecast and the user's switches, and which of it already went out.
// Same rules and wording as the web (checkAlerts in +page.svelte) and desktop (main.rs).

data class Notice(val key: String, val text: String, val ttlMs: Long)

const val HOUR_MS = 3_600_000L
private const val DAY_MS = 24 * HOUR_MS
private const val ALERT_TTL = 12 * HOUR_MS // forecast rules are keyed per day, cyclones per name

// Rain start/end at the user's location, only within the next hour (web: rainAlert).
fun rainAlert(nc: Nowcast?): String? = when {
    nc == null -> null
    nc.inMinutes == 0 -> "Está lloviendo (${nc.intensity}). Debería terminar en ~${nc.durationMinutes} min."
    nc.inMinutes <= 60 -> "Lluvia ${nc.intensity} en ~${nc.inMinutes} min, durante ~${nc.durationMinutes} min."
    else -> null
}

// "Take an umbrella": first of the next 12 hours (from `start`) with a ≥ 50 % chance of ≥ 0.2 mm, keyed per
// rain day so it goes out once (web: umbrellaAlert).
fun umbrellaAlert(h: Hourly, start: Int, now: String): Notice? {
    val i = (start until minOf(start + 12, h.time.size)).firstOrNull { h.precipitationProbability[it] >= 50 && h.precipitation[it] >= 0.2 }
        ?: return null
    val at = h.time[i]
    val chance = h.precipitationProbability[i]
    val text = if (at.take(13) == now.take(13)) {
        "Lleva paraguas: es probable que llueva en tu zona en esta hora ($chance %)."
    } else {
        "Lleva paraguas: es probable que llueva en tu zona ${if (at.take(10) == now.take(10)) "hoy" else "mañana"} hacia las ${at.substring(11, 16)} ($chance %)."
    }
    return Notice("umbrella@${at.take(10)}", text, DAY_MS)
}

// Rain on the ring of points around the user, as (bearing°, mm) pairs from /api/nearby (web: nearbyAlert).
fun nearbyAlert(points: List<Pair<Double, Double>>, km: Int): String? {
    val wet = points.filter { it.second >= 0.1 }
    if (wet.isEmpty()) return null
    return "Lluvia a $km km al ${wet.joinToString(", ") { windDir(it.first) }} de tu ubicación."
}

// "2026-12-16T18:00" → "ahora" / "hoy 18:00" / "mañana 18:00", relative to the forecast's current time.
fun whenLabel(at: String, now: String) = when {
    at.take(13) == now.take(13) -> "ahora"
    at.take(10) == now.take(10) -> "hoy ${at.drop(11)}"
    else -> "mañana ${at.drop(11)}"
}

fun notices(f: Forecast, start: Int, storms: List<Storm>, nearby: String?, n: NotifySettings): List<Notice> = buildList {
    fun alert(a: ExtremeAlert) = "${a.title}, ${whenLabel(a.at, f.current.time)}. ${a.detail}"
    if (n.startEnd) rainAlert(nowcast(f.minutely.time, f.minutely.precipitation, f.current.time))?.let { add(Notice(it, it, HOUR_MS)) }
    if (n.umbrella) umbrellaAlert(f.hourly, start, f.current.time)?.let { add(it) }
    if (n.radius) nearby?.let { add(Notice(it, it, HOUR_MS)) }
    if (n.extreme) extremeAlerts(f.hourly, start).forEach { add(Notice(it.id, alert(it), ALERT_TTL)) }
    if (n.storms) storms.forEach { add(Notice("storm:${it.name}", stormAlert(it), ALERT_TTL)) }
    healthAlerts(f.hourly, start, f.air?.usAqi).filter { it.kind in n.health }.forEach { add(Notice("health:${it.id}", alert(it), ALERT_TTL)) }
}

// Whether `key` may show now; records it if so and forgets entries older than a day (web: send()).
fun due(sent: MutableMap<String, Long>, key: String, now: Long, ttl: Long): Boolean {
    if (sent[key]?.let { now - it < ttl } == true) return false
    sent.entries.removeAll { now - it.value > DAY_MS }
    sent[key] = now
    return true
}

// Sent keys persist as "ms<TAB>key" lines (keys are free text).
fun decodeSent(s: String?): MutableMap<String, Long> = s.orEmpty().lines()
    .mapNotNull { l -> l.split('\t', limit = 2).takeIf { it.size == 2 }?.let { (ms, k) -> ms.toLongOrNull()?.let { k to it } } }
    .toMap(mutableMapOf())

fun encodeSent(m: Map<String, Long>) = m.entries.joinToString("\n") { "${it.value}\t${it.key}" }
