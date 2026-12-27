package ir.zoro.yadet

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.OpenableColumns
import android.widget.Toast
import org.json.JSONObject
import java.io.File

/** The core works with paths, so picked documents pass through the cache. */
object Files {
    private const val MAX_BYTES = 200L * 1024 * 1024

    fun name(context: Context, uri: Uri): String =
        context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
            ?.use { if (it.moveToFirst()) it.getString(0) else null } ?: "file"

    private fun copyIn(context: Context, uri: Uri, target: File) {
        context.contentResolver.openInputStream(uri)!!.use { input ->
            target.outputStream().use { output ->
                val buffer = ByteArray(64 * 1024)
                var total = 0L
                while (true) {
                    val n = input.read(buffer)
                    if (n < 0) break
                    total += n
                    check(total <= MAX_BYTES) { tr("فایل خیلی بزرگه", "The file is too large") }
                    output.write(buffer, 0, n)
                }
            }
        }
    }

    fun setSong(context: Context, id: String, uri: Uri) {
        val ext = name(context, uri).substringAfterLast('.', "").filter { it.isLetterOrDigit() }.take(5)
        val temp = File(context.cacheDir, "song.$ext")
        try {
            copyIn(context, uri, temp)
            Core.run(context, "set_sound") { put("id", id).put("path", temp.absolutePath) }
        } finally {
            temp.delete()
        }
    }

    fun exportBackup(context: Context, uri: Uri, password: String) {
        val temp = File(context.cacheDir, "backup.yadet")
        try {
            Core.run(context, "export_backup") { put("password", password).put("path", temp.absolutePath) }
            context.contentResolver.openOutputStream(uri, "wt")!!.use { out ->
                temp.inputStream().use { it.copyTo(out) }
            }
        } finally {
            temp.delete()
        }
    }

    /** Returns how many birthdays the file held. */
    fun importBackup(context: Context, uri: Uri, password: String): Int {
        val temp = File(context.cacheDir, "restore.yadet")
        try {
            copyIn(context, uri, temp)
            return Core.run(context, "import_backup") {
                put("password", password).put("path", temp.absolutePath)
            } as Int
        } finally {
            temp.delete()
        }
    }
}

/** Ways to congratulate one person, as intents. */
object Greet {
    fun links(context: Context, id: String, name: String): JSONObject =
        Core.run(context, "links") { put("id", id).put("name", name) } as JSONObject

    fun telegram(links: JSONObject): Intent? =
        links.getString("telegram").takeIf { it.isNotEmpty() }?.let { Intent(Intent.ACTION_VIEW, Uri.parse(it)) }

    fun sms(links: JSONObject): Intent? {
        val link = links.getString("sms")
        if (link.isEmpty()) return null
        val number = link.removePrefix("sms:").substringBefore('?')
        return Intent(Intent.ACTION_SENDTO, Uri.fromParts("smsto", number, null))
            .putExtra("sms_body", links.getString("text"))
    }

    fun share(links: JSONObject): Intent {
        val send = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, links.getString("text"))
        return Intent.createChooser(send, tr("ارسال تبریک", "Send greeting"))
    }

    fun open(context: Context, intent: Intent) {
        try {
            context.startActivity(intent)
        } catch (_: ActivityNotFoundException) {
            Toast.makeText(context, tr("برنامه‌ای برای این کار پیدا نشد", "No app can do this"), Toast.LENGTH_LONG).show()
        }
    }
}
