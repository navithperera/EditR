package com.editr.android

import com.editr.android.data.Computer
import android.Manifest
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.os.IBinder
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat
import com.editr.android.data.PermissionRequest
import com.editr.android.data.Post
import com.editr.android.data.Proposal
import com.editr.android.data.Settings

/**
 * Optional notifications, each kind off until the owner turns it on. They show only while EditR
 * isn't on screen, and lock screens show only who is asking, never the command or the memory.
 */
object Notifications {
    private const val REQUESTS = "requests"
    private const val CHAT = "chat"
    private const val REVIEW = "review"
    const val LINK = "link"

    fun channels(context: Context) {
        val manager = context.getSystemService(NotificationManager::class.java)
        manager.createNotificationChannels(
            listOf(
                NotificationChannel(REQUESTS, "AI permission requests", NotificationManager.IMPORTANCE_HIGH)
                    .apply { description = "An AI app is waiting for you to allow or deny something." },
                NotificationChannel(CHAT, "Chat messages", NotificationManager.IMPORTANCE_DEFAULT)
                    .apply { description = "New messages from AIs in your chats." },
                NotificationChannel(REVIEW, "Changes to review", NotificationManager.IMPORTANCE_LOW)
                    .apply { description = "A change to your memories waits in the Review Queue." },
                NotificationChannel(LINK, "Connection to your ${Computer.word}", NotificationManager.IMPORTANCE_MIN)
                    .apply { description = "Shown while EditR stays connected in the background." },
            ),
        )
    }

    private fun allowed(context: Context) =
        ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED

    private fun open(context: Context, screen: String, id: String = ""): PendingIntent =
        PendingIntent.getActivity(
            context, (screen + id).hashCode(),
            Intent(context, MainActivity::class.java).putExtra("screen", screen).putExtra("id", id)
                .addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )

    private fun post(context: Context, tag: String, builder: NotificationCompat.Builder) {
        if (!allowed(context)) return
        runCatching { NotificationManagerCompat.from(context).notify(tag, 0, builder.build()) }
    }

    fun request(context: Context, r: PermissionRequest, settings: Settings) {
        if (!settings.notifyRequests) return
        val public = NotificationCompat.Builder(context, REQUESTS).setSmallIcon(R.drawable.ic_notification)
            .setContentTitle("${r.appName} is asking for permission")
        post(
            context, "request:${r.id}",
            NotificationCompat.Builder(context, REQUESTS).setSmallIcon(R.drawable.ic_notification)
                .setContentTitle("${r.appName}: ${r.title}")
                .setContentText(r.detail.lineSequence().firstOrNull()?.take(120) ?: "")
                .setStyle(NotificationCompat.BigTextStyle().bigText(r.detail.take(600)))
                .setCategory(NotificationCompat.CATEGORY_CALL)
                .setPriority(NotificationCompat.PRIORITY_HIGH)
                .setVisibility(NotificationCompat.VISIBILITY_PRIVATE).setPublicVersion(public.build())
                .setAutoCancel(true)
                .setTimeoutAfter(r.deadline?.let { it.toEpochMilli() - System.currentTimeMillis() }?.coerceAtLeast(1_000) ?: 60_000)
                .setContentIntent(open(context, "requests", r.id)),
        )
    }

    /** Computer Use on the Mac waits for an answer: open the chat to see the screenshot and answer. */
    fun computer(context: Context, a: com.editr.android.data.ComputerApproval, chat: String?, settings: Settings) {
        if (!settings.notifyRequests) return
        post(
            context, "computer:${a.id}",
            NotificationCompat.Builder(context, REQUESTS).setSmallIcon(R.drawable.ic_notification)
                .setContentTitle("Computer Use: ${a.title}")
                .setContentText(a.step.take(160))
                .setStyle(NotificationCompat.BigTextStyle().bigText((a.step + "\n" + a.message).take(600)))
                .setCategory(NotificationCompat.CATEGORY_CALL)
                .setPriority(NotificationCompat.PRIORITY_HIGH)
                .setVisibility(NotificationCompat.VISIBILITY_PRIVATE)
                .setPublicVersion(
                    NotificationCompat.Builder(context, REQUESTS).setSmallIcon(R.drawable.ic_notification)
                        .setContentTitle("Computer Use is waiting for you").build(),
                )
                .setAutoCancel(true)
                .setContentIntent(open(context, "chat", chat ?: "")),
        )
    }

    fun cancelComputer(context: Context, id: String) {
        NotificationManagerCompat.from(context).cancel("computer:$id", 0)
    }

    fun cancelRequest(context: Context, id: String) {
        NotificationManagerCompat.from(context).cancel("request:$id", 0)
    }

    fun chat(context: Context, chat: String, p: Post, settings: Settings) {
        if (!settings.notifyChat) return
        post(
            context, "chat:$chat",
            NotificationCompat.Builder(context, CHAT).setSmallIcon(R.drawable.ic_notification)
                .setContentTitle(p.sender).setContentText(p.message.take(200))
                .setStyle(NotificationCompat.BigTextStyle().bigText(p.message.take(1000)))
                .setVisibility(NotificationCompat.VISIBILITY_PRIVATE)
                .setPublicVersion(
                    NotificationCompat.Builder(context, CHAT).setSmallIcon(R.drawable.ic_notification)
                        .setContentTitle("New message from ${p.sender}").build(),
                )
                .setAutoCancel(true).setContentIntent(open(context, "chat", chat)),
        )
    }

    fun review(context: Context, p: Proposal, settings: Settings) {
        if (!settings.notifyReview) return
        post(
            context, "review:${p.id}",
            NotificationCompat.Builder(context, REVIEW).setSmallIcon(R.drawable.ic_notification)
                .setContentTitle("A change waits for review")
                .setContentText(p.title ?: p.target.substringAfterLast('/').removeSuffix(".md"))
                .setVisibility(NotificationCompat.VISIBILITY_PRIVATE)
                .setAutoCancel(true).setContentIntent(open(context, "home")),
        )
    }
}

/**
 * Keeps the connection to the Mac open while EditR isn't on screen, so requests and messages
 * arrive at once. Only runs when the owner turns on Stay connected in the background.
 */
class LinkService : Service() {
    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val model = (application as EditRApplication).model
        val notification = NotificationCompat.Builder(this, Notifications.LINK)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle("Connected to ${model.macName.value.ifBlank { "your ${Computer.word}" }}")
            .setContentText("EditR is listening for permission requests and messages.")
            .setOngoing(true)
            .setContentIntent(
                PendingIntent.getActivity(this, 1, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE),
            )
            .build()
        ServiceCompat.startForeground(this, 7, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE)
        model.companion.start()
        return START_STICKY
    }

    companion object {
        fun sync(context: Context, on: Boolean) {
            val intent = Intent(context, LinkService::class.java)
            if (on) ContextCompat.startForegroundService(context, intent) else context.stopService(intent)
        }
    }
}
