package com.example.mobile

import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ComponentName
import android.content.Context
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch

// Checks for weather notices every ~15 min with the app closed (the system batches it, more so in Doze).
// The platform JobScheduler instead of WorkManager: no extra dependency for one periodic task.
class NotifyJob : JobService() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private var running: Job? = null

    override fun onStartJob(params: JobParameters): Boolean {
        initPlatform(this)
        running = scope.launch {
            runCatching { checkNotifications() }
            jobFinished(params, false)
        }
        return true
    }

    override fun onStopJob(params: JobParameters): Boolean {
        running?.cancel()
        return true // try again later
    }

    companion object {
        private const val ID = 1001

        // The server sends the notices now (Push.kt): checking here too would show each one twice.
        fun cancel(c: Context) = c.getSystemService(JobScheduler::class.java).cancel(ID)

        // Idempotent: an already scheduled job with the same id and period is kept.
        fun schedule(c: Context) {
            val js = c.getSystemService(JobScheduler::class.java)
            if (js.getPendingJob(ID) != null) return
            js.schedule(
                JobInfo.Builder(ID, ComponentName(c, NotifyJob::class.java))
                    .setPeriodic(15 * 60_000L)
                    .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
                    .setPersisted(true) // survives reboots (RECEIVE_BOOT_COMPLETED)
                    .build(),
            )
        }
    }
}
