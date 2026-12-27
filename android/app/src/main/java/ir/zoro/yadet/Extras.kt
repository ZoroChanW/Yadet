package ir.zoro.yadet

import android.content.Context
import android.content.Intent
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
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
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
import androidx.compose.runtime.mutableIntStateOf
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

/** Opens the share sheet with a ready-made congratulation. */
fun shareGreeting(context: Context, name: String) {
    runCatching {
        val text = Core.run(context, "greeting") { put("name", name) } as String
        val send = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, text)
        context.startActivity(Intent.createChooser(send, "ارسال تبریک"))
    }
}

private val Confetti = listOf(
    Color(0xFFFF7A70), Color(0xFFFFD166), Color(0xFF4FB6FF), Color(0xFF5FD08A), Color(0xFFB78BFF), Color.White,
)

/** The full-screen birthday celebration. */
@Composable
fun Party(name: String, photo: String, sound: Boolean, done: () -> Unit) {
    val context = LocalContext.current
    BackHandler(onBack = done)
    DisposableEffect(name) {
        val player = if (sound) MediaPlayer.create(context, R.raw.party) else null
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
                "امروز تولد $name است!",
                color = Color.White, fontSize = 26.sp, textAlign = TextAlign.Center,
                style = MaterialTheme.typography.titleLarge, modifier = Modifier.padding(horizontal = 24.dp),
            )
            Button(onClick = done) {
                Icon(painterResource(R.drawable.ic_check), null)
                Spacer(Modifier.width(8.dp))
                Text("دیدم")
            }
            OutlinedButton(onClick = { shareGreeting(context, name) }) {
                Icon(painterResource(R.drawable.ic_gift), null)
                Spacer(Modifier.width(8.dp))
                Text("ارسال پیام تبریک")
            }
        }
    }
}

@Composable
fun CalendarScreen(version: Int, edit: (JSONObject) -> Unit) {
    val context = LocalContext.current
    // Zero means "the current month"; the core resolves it.
    var year by remember { mutableIntStateOf(0) }
    var month by remember { mutableIntStateOf(0) }
    var selected by remember { mutableIntStateOf(0) }
    val result = remember(version, year, month) {
        runCatching { Core.run(context, "month") { put("year", year).put("month", month) } as JSONObject }
    }
    val view = result.getOrNull()
    if (view == null) {
        Text(result.exceptionOrNull()?.message ?: "خطا", Modifier.padding(20.dp))
        return
    }
    val blanks = view.getInt("blanks")
    val days = view.getJSONArray("days").let { a -> List(a.length()) { a.getJSONObject(it) } }
    val shownMonth = view.getInt("month")
    val today = days.firstOrNull { it.getBoolean("today") }?.getInt("day") ?: 0
    val day = if (selected != 0) selected else today
    val colors = MaterialTheme.colorScheme

    fun move(step: Int) {
        val n = view.getInt("year") * 12 + shownMonth - 1 + step
        year = n / 12
        month = n % 12 + 1
        selected = 0
    }

    Page {
        // Right to left: the first child sits on the right.
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(view.getString("title"), Modifier.weight(1f), style = MaterialTheme.typography.titleLarge)
            IconButton(onClick = { move(-1) }) { Icon(painterResource(R.drawable.ic_chevron_right), "ماه قبل") }
            IconButton(onClick = { move(1) }) { Icon(painterResource(R.drawable.ic_chevron_left), "ماه بعد") }
        }
        Row {
            listOf("ش", "ی", "د", "س", "چ", "پ", "ج").forEach {
                Text(it, Modifier.weight(1f), color = colors.onSurfaceVariant, textAlign = TextAlign.Center)
            }
        }
        for (week in 0 until 6) {
            Row {
                for (column in 0 until 7) {
                    val index = week * 7 + column - blanks
                    val cell = days.getOrNull(index)
                    Box(Modifier.weight(1f).aspectRatio(0.8f).padding(2.dp)) {
                        if (cell != null) {
                            val number = cell.getInt("day")
                            val people = cell.getJSONArray("people")
                            val shape = RoundedCornerShape(10.dp)
                            Column(
                                Modifier.fillMaxSize().clip(shape)
                                    .background(if (people.length() > 0) colors.primaryContainer else colors.surfaceContainer)
                                    .border(
                                        if (number == day) 2.dp else 0.dp,
                                        if (number == day) colors.primary else Color.Transparent,
                                        shape,
                                    )
                                    .clickable { selected = number },
                                horizontalAlignment = Alignment.CenterHorizontally,
                                verticalArrangement = Arrangement.SpaceEvenly,
                            ) {
                                Text(
                                    persian(number),
                                    color = if (cell.getBoolean("today")) colors.primary else colors.onSurface,
                                    style = MaterialTheme.typography.bodySmall,
                                )
                                if (people.length() > 0) {
                                    val first = people.getJSONObject(0)
                                    Avatar(first.getString("name"), first.optString("photo"), 26.dp, highlight = true)
                                }
                            }
                        }
                    }
                }
            }
        }
        days.getOrNull(day - 1)?.getJSONArray("people")?.let { people ->
            for (i in 0 until people.length()) {
                val p = people.getJSONObject(i)
                Row(
                    Modifier.fillMaxWidth().clickable { edit(p) }.padding(4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Avatar(p.getString("name"), p.optString("photo"), 40.dp)
                    Text(p.getString("name"), Modifier.weight(1f))
                    Icon(painterResource(R.drawable.ic_pencil), "ویرایش")
                }
            }
        }
        if (day != 0) OutlinedButton(onClick = {
            edit(JSONObject().put("month", shownMonth).put("day", day))
        }) {
            Icon(painterResource(R.drawable.ic_plus), null)
            Spacer(Modifier.width(8.dp))
            Text("افزودن تولد در ${persian(day)} ${Jalali[shownMonth - 1]}")
        }
    }
}

private fun persian(n: Int) = n.toString().map { '۰' + (it - '0') }.joinToString("")

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun Appearance(theme: String, sound: Boolean, onChanged: () -> Unit, testParty: () -> Unit) {
    val context = LocalContext.current
    fun save(theme: String, sound: Boolean) {
        runCatching {
            Core.run(context, "set_ui") { put("ui", JSONObject().put("theme", theme).put("sound", sound)) }
        }
        onChanged()
    }
    Page {
        Text("ظاهر و صدا", style = MaterialTheme.typography.titleLarge)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Palettes.forEach { p ->
                FilterChip(
                    selected = theme == p.id,
                    onClick = { save(p.id, sound) },
                    label = { Text(p.name) },
                    leadingIcon = { Box(Modifier.size(16.dp).background(Color(p.accent), CircleShape)) },
                )
            }
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("صدای اعلان و جشن تولد", Modifier.weight(1f))
            Switch(checked = sound, onCheckedChange = { save(theme, it) })
        }
        OutlinedButton(onClick = testParty) {
            Icon(painterResource(R.drawable.ic_party_popper), null)
            Spacer(Modifier.width(8.dp))
            Text("امتحان جشن تولد")
        }
    }
}
