package ir.zoro.yadet

import android.content.Context
import org.json.JSONObject
import java.time.LocalDateTime
import java.time.format.DateTimeFormatter
import java.util.Locale

/** The Rust core. Every command is JSON in, JSON out. */
object Core {
    init {
        System.loadLibrary("yadet_core")
    }

    private val format = DateTimeFormatter.ofPattern("yyyy-MM-dd'T'HH:mm:ss", Locale.US)

    @JvmStatic
    private external fun call(dataDir: String, request: String): String

    fun now(): String = LocalDateTime.now().format(format)

    /** Returns the "ok" value, or throws with the core's message. */
    fun run(context: Context, cmd: String, args: JSONObject.() -> Unit = {}): Any? {
        val request = JSONObject().put("cmd", cmd).put("now", now()).apply(args)
        val reply = JSONObject(call(context.filesDir.absolutePath, request.toString()))
        if (reply.has("error")) throw IllegalStateException(reply.getString("error"))
        return reply.opt("ok")
    }
}
