package ir.zoro.yadet

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.ImageDecoder
import android.net.Uri
import android.os.Build
import android.util.Base64
import org.json.JSONObject
import java.io.ByteArrayOutputStream
import kotlin.math.min

/** Photos are stored as small square JPEGs, base64, so they travel with sync. */
object Photos {
    private const val SIZE = 256

    fun encode(context: Context, uri: Uri): String {
        val bitmap = load(context, uri)
        val side = min(bitmap.width, bitmap.height)
        val square = Bitmap.createBitmap(bitmap, (bitmap.width - side) / 2, (bitmap.height - side) / 2, side, side)
        val out = ByteArrayOutputStream()
        Bitmap.createScaledBitmap(square, SIZE, SIZE, true).compress(Bitmap.CompressFormat.JPEG, 82, out)
        return Base64.encodeToString(out.toByteArray(), Base64.NO_WRAP)
    }

    /** Decodes a picked file, shrinking large ones so they fit in memory. */
    private fun load(context: Context, uri: Uri): Bitmap {
        if (Build.VERSION.SDK_INT >= 28) {
            // ImageDecoder also applies the EXIF rotation.
            return ImageDecoder.decodeBitmap(ImageDecoder.createSource(context.contentResolver, uri)) { d, info, _ ->
                d.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
                val sample = min(info.size.width, info.size.height) / (SIZE * 2)
                if (sample > 1) d.setTargetSampleSize(sample)
            }
        }
        val options = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        context.contentResolver.openInputStream(uri)!!.use { BitmapFactory.decodeStream(it, null, options) }
        options.inSampleSize = (min(options.outWidth, options.outHeight) / (SIZE * 2)).coerceAtLeast(1)
        options.inJustDecodeBounds = false
        return context.contentResolver.openInputStream(uri)!!.use { BitmapFactory.decodeStream(it, null, options)!! }
    }

    fun decode(encoded: String): Bitmap? {
        if (encoded.isEmpty()) return null
        return runCatching {
            val bytes = Base64.decode(encoded, Base64.DEFAULT)
            // Synced data is untrusted: refuse absurd dimensions.
            val options = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeByteArray(bytes, 0, bytes.size, options)
            if (options.outWidth > 2048 || options.outHeight > 2048) return null
            BitmapFactory.decodeByteArray(bytes, 0, bytes.size)
        }.getOrNull()
    }

    /** The photo of one person, for notifications. */
    fun of(context: Context, id: String): Bitmap? = runCatching {
        val people = (Core.run(context, "list") as JSONObject).getJSONArray("people")
        (0 until people.length()).map { people.getJSONObject(it) }
            .firstOrNull { it.getString("id") == id }
            ?.let { decode(it.optString("photo")) }
    }.getOrNull()
}
