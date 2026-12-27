package ir.zoro.yadet

import android.app.AlarmManager
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.media.AudioAttributes
import android.net.Uri
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.work.Constraints
import androidx.work.CoroutineWorker
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.time.LocalDateTime
import java.time.ZoneId
import java.util.concurrent.TimeUnit

private const val CHANNEL = "birthdays"
private const val PARTY = "party"
private const val ACK = "ir.zoro.yadet.ACK"

object Reminders {
    /** Shows what is due now and arms the alarm for the next time. */
    fun check(context: Context) {
        runCatching { showDue(context) }
        runCatching { schedule(context) }
    }

    private fun showDue(context: Context) {
        val manager = NotificationManagerCompat.from(context)
        // Without permission, leave reminders pending instead of losing them.
        if (!manager.areNotificationsEnabled()) return
        val ui = (Core.run(context, "get_config") as JSONObject).getJSONObject("ui")
        val sound = ui.getBoolean("sound")
        Lang.english = ui.optString("lang") == "en"
        createChannels(context)
        val list = Core.run(context, "take_local") as? JSONArray ?: return
        for (i in 0 until list.length()) {
            val r = list.getJSONObject(i)
            val id = r.getString("person_id")
            val open = PendingIntent.getActivity(
                context, 0, Intent(context, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE
            )
            val today = r.getBoolean("today")
            val builder = NotificationCompat.Builder(context, if (today) PARTY else CHANNEL)
                .setSilent(!sound)
                .setLargeIcon(Photos.of(context, id))
                .setColor(0xFFFF7A70.toInt())
                .setSmallIcon(R.drawable.ic_stat)
                .setContentTitle(r.getString("title"))
                .setContentText(r.getString("body"))
                .setStyle(NotificationCompat.BigTextStyle().bigText(r.getString("body")))
                .setPriority(NotificationCompat.PRIORITY_HIGH)
                .setContentIntent(open)
                .setAutoCancel(true)
            if (today) {
                val ack = Intent(context, AlarmReceiver::class.java).setAction(ACK).putExtra("id", id)
                builder.addAction(
                    R.drawable.ic_check, tr("دیدم", "Got it"),
                    PendingIntent.getBroadcast(
                        context, id.hashCode(), ack,
                        PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
                    )
                )
            }
            if (today) {
                runCatching {
                    val links = Greet.links(context, id, r.getString("name"))
                    (Greet.telegram(links) ?: Greet.sms(links) ?: Greet.share(links))
                }.onSuccess { intent ->
                    builder.addAction(
                        R.drawable.ic_send, tr("تبریک", "Congratulate"),
                        PendingIntent.getActivity(
                            context, id.hashCode(), intent,
                            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
                        ),
                    )
                }
            }
            try {
                manager.notify(id.hashCode(), builder.build())
            } catch (_: SecurityException) {
                return
            }
        }
    }

    /** Birthday-day notifications get their own jingle and vibration. */
    private fun createChannels(context: Context) {
        val party = NotificationChannel(PARTY, tr("روز تولد", "Birthday"), NotificationManager.IMPORTANCE_HIGH).apply {
            setSound(
                Uri.parse("android.resource://${context.packageName}/raw/party"),
                AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_NOTIFICATION).build(),
            )
            enableVibration(true)
            vibrationPattern = longArrayOf(0, 200, 100, 200, 100, 500)
        }
        val manager = context.getSystemService(NotificationManager::class.java)
        manager.createNotificationChannel(
            NotificationChannel(CHANNEL, tr("یادآوری تولد", "Birthday reminders"), NotificationManager.IMPORTANCE_HIGH)
        )
        manager.createNotificationChannel(party)
    }

    private fun schedule(context: Context) {
        val next = Core.run(context, "next_wake")?.takeIf { it != JSONObject.NULL } as? String ?: return
        val at = LocalDateTime.parse(next).atZone(ZoneId.systemDefault()).toInstant().toEpochMilli()
        val alarms = context.getSystemService(AlarmManager::class.java)
        val pending = PendingIntent.getBroadcast(
            context, 0, Intent(context, AlarmReceiver::class.java),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        )
        if (Build.VERSION.SDK_INT < 31 || alarms.canScheduleExactAlarms()) {
            alarms.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pending)
        } else {
            alarms.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pending)
        }
    }

    /** Telegram and SMS need a connection, so they wait for one. */
    fun sendRemote(context: Context) {
        val work = OneTimeWorkRequestBuilder<ReminderWorker>()
            .setConstraints(Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build())
            .build()
        WorkManager.getInstance(context)
            .enqueueUniqueWork("send", ExistingWorkPolicy.APPEND_OR_REPLACE, work)
    }

    /** A safety net for phones that drop alarms, and the automatic sync. */
    fun keepAlive(context: Context) {
        val work = PeriodicWorkRequestBuilder<ReminderWorker>(3, TimeUnit.HOURS).build()
        WorkManager.getInstance(context)
            .enqueueUniquePeriodicWork("periodic", ExistingPeriodicWorkPolicy.KEEP, work)
    }

    /** Quietly syncs if the phone was paired before. Returns true on success. */
    fun autoSync(context: Context): Boolean {
        return runCatching {
            val config = Core.run(context, "get_config") as JSONObject
            val code = config.getJSONObject("sync").getString("code")
            if (code.isEmpty()) return false
            Core.run(context, "sync") { put("code", code).put("host", "") }
        }.isSuccess
    }
}

class ReminderWorker(context: Context, params: WorkerParameters) : CoroutineWorker(context, params) {
    override suspend fun doWork(): Result = withContext(Dispatchers.IO) {
        Reminders.autoSync(applicationContext)
        Reminders.check(applicationContext)
        val failed = runCatching {
            (Core.run(applicationContext, "send_remote") as JSONArray).length() > 0
        }.getOrDefault(true)
        if (failed && runAttemptCount < 5) Result.retry() else Result.success()
    }
}

class AlarmReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action == ACK) {
            val id = intent.getStringExtra("id") ?: return
            runCatching { Core.run(context, "ack") { put("id", id) } }
            NotificationManagerCompat.from(context).cancel(id.hashCode())
            Reminders.check(context)
        } else {
            Reminders.check(context)
            Reminders.sendRemote(context)
        }
    }
}

class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        Reminders.check(context)
        Reminders.keepAlive(context)
        Reminders.sendRemote(context)
    }
}
