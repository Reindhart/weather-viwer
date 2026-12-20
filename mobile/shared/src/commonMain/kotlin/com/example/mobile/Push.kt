package com.example.mobile

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import io.ktor.client.HttpClient
import io.ktor.client.request.delete
import io.ktor.client.request.post
import io.ktor.client.request.setBody
import io.ktor.http.ContentType
import io.ktor.http.contentType
import io.ktor.http.isSuccess
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlin.math.roundToInt

// Real-time notifications: the server (backend push.rs) checks the weather of this device's ~25 km cell every
// 15 min and sends each notice through Firebase Cloud Messaging, so they arrive with the app closed. Needs the
// user's consent (the notice in the settings sheet). Without it, or without Google Play services, the periodic
// local check keeps working (NotifyJob).

// Bump when what the server stores changes (backend push.rs, migrations/): everyone is asked again.
const val PUSH_PRIVACY_VERSION = 1

// Observable so the settings sheet and the sync in App() see the same answer.
object PushConsent {
    var accepted: Boolean? by mutableStateOf(load())

    fun set(ok: Boolean) {
        saveText("push-consent", "$PUSH_PRIVACY_VERSION:${if (ok) 1 else 0}")
        accepted = ok
    }

    // null: never answered (or answered an older notice).
    private fun load(): Boolean? =
        loadText("push-consent")?.split(':')?.takeIf { it.size == 2 && it[0] == "$PUSH_PRIVACY_VERSION" }?.let { it[1] == "1" }
}

// Every switch as the backend names it (push.rs KINDS); "radius" goes with the km.
fun pushKinds(n: NotifySettings): List<String> = buildList {
    if (n.startEnd) add("start_end")
    if (n.umbrella) add("umbrella")
    if (n.radius) add("radius")
    if (n.extreme) add("extreme")
    if (n.storms) add("storms")
    addAll(HEALTH_IDS.filter { it in n.health })
}

/**
 * Registers this device with `n`'s switches at [c]'s ~25 km cell, or forgets it when consent is off or every
 * switch is off. Returns true when the server will send the notices, so the local periodic check can step aside.
 */
suspend fun syncPush(http: HttpClient, c: Coords, n: NotifySettings): Boolean {
    val consent = PushConsent.accepted ?: return false
    val old = loadText("push-token")?.takeIf { it.isNotBlank() }
    val kinds = pushKinds(n)
    if (!consent || kinds.isEmpty()) {
        // The row is ours to remove: this device registered it.
        if (old != null && runCatching { unregister(http, old) }.getOrDefault(false)) saveText("push-token", "")
        return false
    }
    val token = pushToken() ?: return false
    val ok = runCatching {
        http.post("$API_BASE/api/push/subscribe") {
            contentType(ContentType.Application.Json)
            setBody(buildJsonObject {
                put("platform", "android")
                put("endpoint", token)
                put("lat", c.lat)
                put("lon", c.lon)
                put("kinds", JsonArray(kinds.map(::JsonPrimitive)))
                if (n.radius) put("radius_km", n.km)
            }.toString())
        }.status.isSuccess()
    }.getOrDefault(false)
    if (!ok) return false
    // A rotated token leaves the old row behind: remove it now instead of waiting for the 60-day purge.
    if (old != null && old != token) runCatching { unregister(http, old) }
    saveText("push-token", token)
    return true
}

// The same sync with what the app last saved (place, switches), for when nothing is on screen: a rotated token.
suspend fun syncPushFromStore() {
    val place = loadCoords() ?: return
    val http = HttpClient()
    try {
        setServerPush(syncPush(http, place, Settings.decode(loadText("settings")).notify))
    } finally {
        http.close()
    }
}

private suspend fun unregister(http: HttpClient, token: String): Boolean =
    http.delete("$API_BASE/api/push/subscribe") {
        contentType(ContentType.Application.Json)
        setBody(buildJsonObject { put("endpoint", token) }.toString())
    }.status.isSuccess()

// The 0.25° cell the backend rounds to: the sync only repeats when the device moves to another one.
fun pushCell(c: Coords): Pair<Int, Int> = (c.lat * 4).roundToInt() to (c.lon * 4).roundToInt()
