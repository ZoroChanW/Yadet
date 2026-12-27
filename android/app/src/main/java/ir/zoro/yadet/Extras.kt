package ir.zoro.yadet

import android.content.Context
import kotlinx.coroutines.withContext
import kotlinx.coroutines.launch
import kotlinx.coroutines.Dispatchers
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.DropdownMenu
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.compose.rememberLauncherForActivityResult
import android.widget.Toast
import android.media.MediaPlayer
import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.scale
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.json.JSONObject
import kotlin.math.sin

/** The photo in a circle, or the first letter of the name. */
@Composable
fun Avatar(name: String, photo: String, size: Dp, highlight: Boolean = false) {
    val bitmap = remember(photo) { Photos.decode(photo)?.asImageBitmap() }
    val colors = MaterialTheme.colorScheme
    Box(
        Modifier.size(size).clip(CircleShape).background(if (highlight) colors.primary else colors.surfaceVariant),
        contentAlignment = Alignment.Center,
    ) {
        if (bitmap != null) Image(bitmap, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
        else Text(
            name.take(1),
            color = if (highlight) colors.onPrimary else colors.onSurface,
            fontSize = (size.value * 0.4f).sp,
        )
    }
}

/** Telegram, SMS or any app, with a ready-made greeting. */
@Composable
fun GreetButton(id: String, name: String) {
    val context = LocalContext.current
    var links by remember { mutableStateOf<JSONObject?>(null) }
    Box {
        IconButton(onClick = { links = runCatching { Greet.links(context, id, name) }.getOrNull() }) {
            Icon(painterResource(R.drawable.ic_send), tr("ارسال تبریک", "Send greeting"), tint = MaterialTheme.colorScheme.primary)
        }
        val current = links
        DropdownMenu(expanded = current != null, onDismissRequest = { links = null }) {
            if (current != null) {
                listOfNotNull(
                    Greet.telegram(current)?.let { tr("تلگرام", "Telegram") to it },
                    Greet.sms(current)?.let { tr("پیامک", "SMS") to it },
                    tr("برنامه‌های دیگه", "Other apps") to Greet.share(current),
                ).forEach { (label, intent) ->
                    DropdownMenuItem(text = { Text(label) }, onClick = {
                        links = null
                        Greet.open(context, intent)
                    })
                }
            }
        }
    }
}

private val Confetti = listOf(
    Color(0xFFFF7A70), Color(0xFFFFD166), Color(0xFF4FB6FF), Color(0xFF5FD08A), Color(0xFFB78BFF), Color.White,
)

/** The person's own song, or the built-in jingle. */
private fun partyPlayer(context: Context, id: String): MediaPlayer? {
    val custom = runCatching {
        val path = Core.run(context, "sound_path") { put("id", id) } as String
        MediaPlayer().apply {
            setDataSource(path)
            prepare()
        }
    }.getOrNull()
    return custom ?: MediaPlayer.create(context, R.raw.party)
}

/** The full-screen birthday celebration. */
@Composable
fun Party(name: String, id: String, photo: String, sound: Boolean, done: () -> Unit) {
    val context = LocalContext.current
    BackHandler(onBack = done)
    DisposableEffect(name) {
        val player = if (sound) partyPlayer(context, id) else null
        player?.start()
        onDispose { player?.release() }
    }
    var time by remember { mutableFloatStateOf(0f) }
    LaunchedEffect(Unit) {
        val start = withFrameNanos { it }
        while (true) withFrameNanos { time = (it - start) / 1_000_000_000f }
    }
    val pulse by rememberInfiniteTransition(label = "pulse").animateFloat(
        initialValue = 0.95f, targetValue = 1.07f,
        animationSpec = infiniteRepeatable(tween(600), RepeatMode.Reverse), label = "scale",
    )
    Box(
        // Swallows taps so the screen underneath stays untouched.
        Modifier.fillMaxSize().background(Color(0xE6000000)).pointerInput(Unit) { detectTapGestures { } },
        contentAlignment = Alignment.Center,
    ) {
        Canvas(Modifier.fillMaxSize()) {
            val unit = density
            for (i in 0 until 90) {
                val w = (6 + (i * 7) % 7) * unit
                val x = (i * 137 % 1000) / 1000f * size.width + sin(time * 1.6f + i * 0.7f) * 24 * unit
                val y = (i * 71 + time * (70 + i * 29 % 110)) % 700 / 700f * (size.height + 40 * unit) - 20 * unit
                val color = Confetti[i % Confetti.size]
                if (i % 3 == 0) drawCircle(color, w / 2, Offset(x, y))
                else drawRect(color, Offset(x, y), Size(w, w * 1.7f))
            }
        }
        Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(20.dp)) {
            Box(Modifier.scale(pulse)) { Avatar(name, photo, 160.dp, highlight = true) }
            Text(
                tr("امروز تولد $name است!", "It's $name's birthday today!"),
                color = Color.White, fontSize = 26.sp, textAlign = TextAlign.Center,
                style = MaterialTheme.typography.titleLarge, modifier = Modifier.padding(horizontal = 24.dp),
            )
            Button(onClick = done) {
                Icon(painterResource(R.drawable.ic_check), null)
                Spacer(Modifier.width(8.dp))
                Text(tr("دیدم", "Got it"))
            }
            GreetButton(id, name)
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun Appearance(theme: String, sound: Boolean, onChanged: () -> Unit, testParty: () -> Unit) {
    val context = LocalContext.current
    fun save(theme: String, sound: Boolean, english: Boolean = Lang.english) {
        runCatching {
            val ui = JSONObject().put("theme", theme).put("sound", sound).put("lang", if (english) "en" else "fa")
            Core.run(context, "set_ui") { put("ui", ui) }
            Lang.english = english
        }
        onChanged()
    }
    Page {
        Text(tr("ظاهر و صدا", "Appearance and sound"), style = MaterialTheme.typography.titleLarge)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Palettes.forEach { p ->
                FilterChip(
                    selected = theme == p.id,
                    onClick = { save(p.id, sound) },
                    label = { Text(tr(p.name, p.id.replaceFirstChar { it.uppercase() })) },
                    leadingIcon = { Box(Modifier.size(16.dp).background(Color(p.accent), CircleShape)) },
                )
            }
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(tr("صدای اعلان و جشن تولد", "Notification and party sounds"), Modifier.weight(1f))
            Switch(checked = sound, onCheckedChange = { save(theme, it) })
        }
        OutlinedButton(onClick = testParty) {
            Icon(painterResource(R.drawable.ic_party_popper), null)
            Spacer(Modifier.width(8.dp))
            Text(tr("امتحان جشن تولد", "Try the party"))
        }
        Text("زبان / Language", style = MaterialTheme.typography.titleMedium)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            FilterChip(selected = !Lang.english, onClick = { save(theme, sound, false) }, label = { Text("فارسی") })
            FilterChip(selected = Lang.english, onClick = { save(theme, sound, true) }, label = { Text("English") })
        }
        BackupSection(onChanged)
    }
}

@Composable
private fun BackupSection(onChanged: () -> Unit) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var password by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }

    fun run(job: () -> String) {
        busy = true
        scope.launch {
            val r = withContext(Dispatchers.IO) { runCatching(job) }
            busy = false
            Toast.makeText(context, r.getOrElse { it.message }, Toast.LENGTH_LONG).show()
            if (r.isSuccess) onChanged()
        }
    }

    val export = rememberLauncherForActivityResult(
        ActivityResultContracts.CreateDocument("application/octet-stream"),
    ) { uri ->
        if (uri != null) run {
            Files.exportBackup(context, uri, password)
            tr("بکاپ ساخته شد", "Backup created")
        }
    }
    val restore = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) run {
            val count = Files.importBackup(context, uri, password)
            tr("بازیابی شد: $count", "Restored: $count")
        }
    }

    Text(tr("بکاپ و بازیابی", "Backup and restore"), style = MaterialTheme.typography.titleMedium)
    Text(
        tr(
            "تولدها، عکس‌ها، آهنگ‌ها و تنظیمات توی یه فایل رمزدار ذخیره می‌شن.",
            "Birthdays, photos, songs and settings go into one encrypted file.",
        ),
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
    Field(tr("رمز بکاپ (حداقل ۶ حرف)", "Backup password (6+ characters)"), password, { password = it }, ltr = true, secret = true)
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Button(enabled = !busy && password.length >= 6, onClick = { export.launch("backup.yadet") }) {
            Text(tr("ساخت بکاپ", "Create backup"))
        }
        OutlinedButton(enabled = !busy && password.length >= 6, onClick = { restore.launch(arrayOf("*/*")) }) {
            Text(tr("بازیابی از فایل", "Restore from file"))
        }
    }
}
