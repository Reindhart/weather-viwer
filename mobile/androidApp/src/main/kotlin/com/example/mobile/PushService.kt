package com.example.mobile

import android.content.Context
import android.util.Log
import com.google.firebase.messaging.FirebaseMessaging
import com.google.firebase.messaging.FirebaseMessagingService
import com.google.firebase.messaging.RemoteMessage
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlin.coroutines.resume

// Wires the shared module to Firebase (it can't see it): the device token, and stepping the periodic local check
// aside while the server sends the notices. Called by the activity and the service, before anything syncs.
fun installPush(c: Context) {
    initPlatform(c)
    pushTokenHook = {
        suspendCancellableCoroutine { k ->
            // Fails without Google Play services: null keeps the local check running.
            FirebaseMessaging.getInstance().token.addOnCompleteListener {
                // `result` throws on failure, so read it only after checking.
                if (!it.isSuccessful) Log.w("Push", "sin token de FCM", it.exception)
                k.resume(if (it.isSuccessful) it.result else null)
            }
        }
    }
    serverPushHook = { on -> if (on) NotifyJob.cancel(c) else NotifyJob.schedule(c) }
}

// The server's notices arrive as data messages (backend push.rs deliver_fcm), so they look like the local ones.
class PushService : FirebaseMessagingService() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    override fun onMessageReceived(message: RemoteMessage) {
        val body = message.data["body"] ?: return
        initPlatform(this)
        postNotification(message.data["tag"] ?: body, body)
    }

    // Tokens rotate now and then: register the new one with what the app last knew, even with the app closed.
    override fun onNewToken(token: String) {
        installPush(this)
        scope.launch { runCatching { syncPushFromStore() } }
    }
}
