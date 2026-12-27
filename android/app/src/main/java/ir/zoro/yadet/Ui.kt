package ir.zoro.yadet

import android.widget.Toast
import java.util.UUID
import com.journeyapps.barcodescanner.ScanOptions
import com.journeyapps.barcodescanner.ScanContract
import androidx.compose.runtime.saveable.rememberSaveable
import android.net.Uri
import androidx.core.view.WindowCompat
import androidx.core.app.NotificationManagerCompat
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.platform.LocalView
import androidx.compose.runtime.SideEffect
import androidx.compose.material3.lightColorScheme
import androidx.compose.material3.IconButton
import androidx.compose.material3.Icon
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.Spacer
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.compose.rememberLauncherForActivityResult
import android.app.Activity
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.ExtendedFloatingActionButton
import androidx.compose.material3.FilterChip
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject

internal class Palette(
    val id: String, val name: String, val bg: Long, val panel: Long, val card: Long,
    val text: Long, val dim: Long, val accent: Long, val soft: Long, val onAccent: Long,
)

internal val Palettes = listOf(
    Palette("coral", "مرجانی", 0xFF14121A, 0xFF1D1A26, 0xFF353044, 0xFFF4F1FA, 0xFF9D96B0, 0xFFFF7A70, 0xFF3D2730, 0xFF241016),
    Palette("ocean", "اقیانوسی", 0xFF0D141F, 0xFF131E2E, 0xFF283A56, 0xFFEEF5FF, 0xFF8EA3BF, 0xFF4FB6FF, 0xFF17334D, 0xFF04182A),
    Palette("forest", "جنگلی", 0xFF0F1613, 0xFF16211C, 0xFF2D4237, 0xFFEEF7F1, 0xFF8FAB9B, 0xFF5FD08A, 0xFF1D3D2B, 0xFF062012),
    Palette("violet", "بنفش", 0xFF15101F, 0xFF1F172E, 0xFF3A2D57, 0xFFF6F0FF, 0xFFA797C2, 0xFFB78BFF, 0xFF35235A, 0xFF1C0B36),
    Palette("light", "روشن", 0xFFF6F3F8, 0xFFFFFFFF, 0xFFDBD3E2, 0xFF231D2E, 0xFF6F667F, 0xFFE0486B, 0xFFFBDFE6, 0xFFFFFFFF),
)

private fun Palette.scheme() =
    (if (id == "light") lightColorScheme() else darkColorScheme()).copy(
        primary = Color(accent), onPrimary = Color(onAccent),
        primaryContainer = Color(soft), onPrimaryContainer = Color(text),
        secondaryContainer = Color(soft), onSecondaryContainer = Color(text),
        background = Color(bg), onBackground = Color(text),
        surface = Color(bg), onSurface = Color(text),
        surfaceVariant = Color(card), onSurfaceVariant = Color(dim),
        surfaceContainer = Color(panel), surfaceContainerLow = Color(panel),
        surfaceContainerHigh = Color(panel), surfaceContainerHighest = Color(panel),
        outlineVariant = Color(card),
    )

private val Accent: Color @Composable get() = MaterialTheme.colorScheme.primary
private val Dim: Color @Composable get() = MaterialTheme.colorScheme.onSurfaceVariant

private val Vazir = FontFamily(
    Font(R.font.vazir_regular, FontWeight.Normal),
    Font(R.font.vazir_bold, FontWeight.Bold),
)

private fun typography(): Typography {
    val t = Typography()
    return Typography(
        titleLarge = t.titleLarge.copy(fontFamily = Vazir, fontWeight = FontWeight.Bold),
        titleMedium = t.titleMedium.copy(fontFamily = Vazir, fontWeight = FontWeight.Bold),
        bodyLarge = t.bodyLarge.copy(fontFamily = Vazir),
        bodyMedium = t.bodyMedium.copy(fontFamily = Vazir),
        bodySmall = t.bodySmall.copy(fontFamily = Vazir),
        labelLarge = t.labelLarge.copy(fontFamily = Vazir),
        labelMedium = t.labelMedium.copy(fontFamily = Vazir),
    )
}

/** Accepts Persian and Arabic digits as well as Latin ones. */
private fun latin(s: String) = s.trim().map { c ->
    when (c) {
        in '۰'..'۹' -> '0' + (c - '۰')
        in '٠'..'٩' -> '0' + (c - '٠')
        else -> c
    }
}.joinToString("")

/** Empty means `empty`; anything that is not a number becomes -1 and is rejected. */
private fun number(s: String, empty: Int = 0): Int =
    latin(s).let { if (it.isEmpty()) empty else it.toIntOrNull() ?: -1 }

@Composable
fun YadetApp(version: Int, onChanged: () -> Unit, openBattery: () -> Unit) {
    val context = LocalContext.current
    val view = LocalView.current
    val ui = remember(version) {
        runCatching { (Core.run(context, "get_config") as JSONObject).getJSONObject("ui") }.getOrNull()
    }
    val palette = Palettes.firstOrNull { it.id == ui?.optString("theme") } ?: Palettes[0]
    val sound = ui?.optBoolean("sound", true) ?: true
    Lang.english = ui?.optString("lang") == "en"
    SideEffect {
        val window = (context as Activity).window
        // Still needed below Android 15, where the bars are not transparent.
        @Suppress("DEPRECATION")
        run {
            window.statusBarColor = palette.bg.toInt()
            window.navigationBarColor = palette.panel.toInt()
        }
        WindowCompat.getInsetsController(window, view).apply {
            isAppearanceLightStatusBars = palette.id == "light"
            isAppearanceLightNavigationBars = palette.id == "light"
        }
    }
    MaterialTheme(colorScheme = palette.scheme(), typography = typography()) {
        val direction = if (Lang.english) LayoutDirection.Ltr else LayoutDirection.Rtl
        CompositionLocalProvider(LocalLayoutDirection provides direction) {
            var tab by rememberSaveable { mutableIntStateOf(0) }
            // null = list; an object without an id = a new person.
            var editing by remember { mutableStateOf<JSONObject?>(null) }
            var testing by remember { mutableStateOf(false) }
            var dismissed by remember { mutableStateOf(setOf<String>()) }
            val birthday = remember(version, dismissed, Lang.english) {
                runCatching {
                    val a = (Core.run(context, "list") as JSONObject).getJSONArray("people")
                    List(a.length()) { a.getJSONObject(it) }.firstOrNull {
                        it.getInt("days_left") == 0 && !it.getBoolean("acked") && it.getString("id") !in dismissed
                    }
                }.getOrNull()
            }
            Box(Modifier.fillMaxSize()) {
                val person = editing
                if (person != null) {
                    BackHandler { editing = null }
                    Scaffold { pad ->
                        Editor(person, Modifier.padding(pad)) { saved ->
                            editing = null
                            if (saved) onChanged()
                        }
                    }
                } else {
                    Scaffold(
                        bottomBar = {
                            NavigationBar {
                                listOf(
                                    R.drawable.ic_gift to tr("تولدها", "Birthdays"),
                                    R.drawable.ic_calendar_days to tr("تقویم", "Calendar"),
                                    R.drawable.ic_bell to tr("اعلان", "Alerts"),
                                    R.drawable.ic_refresh_cw to tr("همگام", "Sync"),
                                    R.drawable.ic_palette to tr("ظاهر", "Look"),
                                ).forEachIndexed { i, (icon, label) ->
                                    NavigationBarItem(
                                        selected = tab == i,
                                        onClick = { tab = i },
                                        icon = { Icon(painterResource(icon), null) },
                                        label = { Text(label) },
                                    )
                                }
                            }
                        },
                        floatingActionButton = {
                            if (tab == 0) ExtendedFloatingActionButton(onClick = { editing = JSONObject() }) {
                                Icon(painterResource(R.drawable.ic_plus), null)
                                Spacer(Modifier.width(8.dp))
                                Text(tr("تولد جدید", "New birthday"))
                            }
                        },
                    ) { pad ->
                        Box(Modifier.padding(pad)) {
                            when (tab) {
                                0 -> People(version, onChanged) { editing = it }
                                1 -> CalendarScreen(version) { editing = it }
                                2 -> NotificationSettings(onChanged, openBattery)
                                3 -> SyncScreen(onChanged)
                                else -> Appearance(palette.id, sound, onChanged) { testing = true }
                            }
                        }
                    }
                }
                if (testing) {
                    Party(tr("دوست عزیزت", "your friend"), "", "", sound) { testing = false }
                } else if (birthday != null && editing == null) {
                    val id = birthday.getString("id")
                    Party(birthday.getString("name"), id, birthday.optString("photo"), sound) {
                        runCatching { Core.run(context, "ack") { put("id", id) } }
                        NotificationManagerCompat.from(context).cancel(id.hashCode())
                        dismissed = dismissed + id
                        onChanged()
                    }
                }
            }
        }
    }
}

@Composable
private fun People(version: Int, onChanged: () -> Unit, edit: (JSONObject) -> Unit) {
    val context = LocalContext.current
    val result = remember(version, Lang.english) { runCatching { Core.run(context, "list") as JSONObject } }
    val data = result.getOrNull()
    if (data == null) {
        Text(result.exceptionOrNull()?.message ?: tr("خطا", "Error"), Modifier.padding(20.dp))
        return
    }
    val array = data.getJSONArray("people")
    val people = List(array.length()) { array.getJSONObject(it) }
    LazyColumn(
        Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 16.dp, bottom = 96.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        item {
            Text(tr("تولدهای پیش رو", "Upcoming birthdays"), style = MaterialTheme.typography.titleLarge)
            Text(tr("امروز ", "Today: ") + data.getString("today"), color = Dim)
        }
        if (people.isEmpty()) item { Text(tr("هنوز کسی ثبت نشده. اولین تولد رو اضافه کن.", "No one here yet. Add the first birthday."), color = Dim) }
        items(people, key = { it.getString("id") }) { p ->
            val days = p.getInt("days_left")
            Card(onClick = { edit(p) }, shape = RoundedCornerShape(16.dp), modifier = Modifier.fillMaxWidth()) {
                Row(
                    Modifier.padding(12.dp),
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Avatar(p.getString("name"), p.optString("photo"), 48.dp, highlight = days <= 7)
                    Column(Modifier.weight(1f)) {
                        Text(p.getString("name"), style = MaterialTheme.typography.titleMedium)
                        Text(
                            p.getString("subtitle") + " · " + p.getString("weekday") + " · " + p.getString("sign"),
                            color = Dim, style = MaterialTheme.typography.bodySmall,
                        )
                    }
                    Column(horizontalAlignment = Alignment.End) {
                        Text(p.getString("countdown"), color = if (days <= 7) Accent else Dim)
                        if (days == 0 && !p.getBoolean("acked")) TextButton(onClick = {
                            runCatching { Core.run(context, "ack") { put("id", p.getString("id")) } }
                            onChanged()
                        }) { Text(tr("دیدم", "Got it")) }
                    }
                    GreetButton(p.getString("id"), p.getString("name"))
                }
            }
        }
    }
}

@Composable
internal fun Page(modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) {
    Column(
        modifier.fillMaxSize().imePadding().verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
        content = content,
    )
}

@Composable
internal fun Field(
    label: String,
    value: String,
    onChange: (String) -> Unit,
    ltr: Boolean = false,
    numeric: Boolean = false,
    secret: Boolean = false,
    lines: Int = 1,
) {
    OutlinedTextField(
        value = value,
        onValueChange = onChange,
        label = { Text(label) },
        modifier = Modifier.fillMaxWidth(),
        singleLine = lines == 1,
        minLines = lines,
        textStyle = if (ltr) LocalTextStyle.current.copy(textDirection = TextDirection.Ltr)
        else LocalTextStyle.current,
        keyboardOptions = KeyboardOptions(
            keyboardType = when {
                numeric -> KeyboardType.Number
                secret -> KeyboardType.Password
                else -> KeyboardType.Text
            }
        ),
        visualTransformation = if (secret) PasswordVisualTransformation() else VisualTransformation.None,
    )
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Editor(person: JSONObject, modifier: Modifier, done: (Boolean) -> Unit) {
    val context = LocalContext.current
    val id = person.optString("id")
    fun initial(key: String) = person.optInt(key).let { if (it == 0) "" else it.toString() }
    var name by remember { mutableStateOf(person.optString("name")) }
    var gregorian by remember { mutableStateOf(person.optString("calendar") == "gregorian") }
    var month by remember { mutableIntStateOf(person.optInt("month", 1)) }
    var day by remember { mutableStateOf(initial("day")) }
    var year by remember { mutableStateOf(initial("year")) }
    var note by remember { mutableStateOf(person.optString("note")) }
    var photo by remember { mutableStateOf(person.optString("photo")) }
    var phone by remember { mutableStateOf(person.optString("phone")) }
    var telegram by remember { mutableStateOf(person.optString("telegram")) }
    var song by remember {
        mutableStateOf(
            if (id.isEmpty()) "" else runCatching {
                (Core.run(context, "sound_path") { put("id", id) } as String).substringAfterLast('/')
            }.getOrDefault(""),
        )
    }
    var newSong by remember { mutableStateOf<Uri?>(null) }
    var songChanged by remember { mutableStateOf(false) }
    val songPicker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) {
            newSong = uri
            song = Files.name(context, uri)
            songChanged = true
        }
    }
    val scope = rememberCoroutineScope()
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri ->
        if (uri != null) scope.launch {
            val encoded = withContext(Dispatchers.IO) { runCatching { Photos.encode(context, uri) } }
            encoded.onSuccess { photo = it }
                .onFailure { Toast.makeText(context, tr("این عکس باز نشد", "Could not open this photo"), Toast.LENGTH_LONG).show() }
        }
    }
    var confirmDelete by remember { mutableStateOf(false) }

    fun attempt(action: () -> Unit) {
        runCatching(action)
            .onSuccess { done(true) }
            .onFailure { Toast.makeText(context, it.message, Toast.LENGTH_LONG).show() }
    }

    Page(modifier) {
        Text(if (id.isEmpty()) tr("تولد جدید", "New birthday") else tr("ویرایش", "Edit"), style = MaterialTheme.typography.titleLarge)
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Avatar(name, photo, 80.dp, highlight = true)
            OutlinedButton(onClick = {
                picker.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly))
            }) {
                Icon(painterResource(R.drawable.ic_image_plus), null)
                Spacer(Modifier.width(8.dp))
                Text(tr("انتخاب عکس", "Choose photo"))
            }
            if (photo.isNotEmpty()) TextButton(onClick = { photo = "" }) { Text(tr("حذف", "Delete")) }
        }
        Field(tr("اسم", "Name"), name, { name = it })
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            listOf(false to tr("شمسی", "Jalali"), true to tr("میلادی", "Gregorian")).forEach { (value, label) ->
                FilterChip(
                    selected = gregorian == value,
                    onClick = {
                        if (gregorian != value) {
                            gregorian = value
                            day = ""
                            year = ""
                        }
                    },
                    label = { Text(label) },
                )
            }
        }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            months(gregorian).forEachIndexed { i, m ->
                FilterChip(selected = month == i + 1, onClick = { month = i + 1 }, label = { Text(m) })
            }
        }
        Field(tr("روز", "Day"), day, { day = it }, numeric = true)
        Field(tr("سال تولد (اختیاری)", "Birth year (optional)"), year, { year = it }, numeric = true)
        Field(tr("یادداشت (مثلاً ایده‌ی کادو)", "Note (e.g. gift ideas)"), note, { note = it }, lines = 2)
        Field(tr("یوزرنیم تلگرام (برای تبریک)", "Telegram username (for greetings)"), telegram, { telegram = it }, ltr = true)
        Field(tr("شماره موبایل", "Mobile number"), phone, { phone = it }, ltr = true)
        Text(if (song.isEmpty()) tr("آهنگ روز تولد: پیش‌فرض", "Birthday song: default") else tr("آهنگ روز تولد: ", "Birthday song: ") + song)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(onClick = { songPicker.launch(arrayOf("audio/*")) }) { Text(tr("انتخاب آهنگ", "Choose song")) }
            if (song.isNotEmpty()) TextButton(onClick = {
                song = ""
                newSong = null
                songChanged = true
            }) { Text(tr("حذف آهنگ", "Remove song")) }
        }
        Button(
            onClick = {
                attempt {
                    // The song is filed under the id, so new people get one up front.
                    val key = id.ifEmpty { UUID.randomUUID().toString().replace("-", "") }
                    val p = JSONObject()
                        .put("id", key)
                        .put("phone", phone.trim())
                        .put("telegram", telegram.trim())
                        .put("name", name)
                        .put("calendar", if (gregorian) "gregorian" else "jalali")
                        .put("month", month)
                        // -1 would not fit the core's unsigned field; 0 is rejected there.
                        .put("day", number(day).coerceAtLeast(0))
                        .put("year", number(year))
                        .put("note", note)
                        .put("photo", photo)
                    Core.run(context, "save_person") { put("person", p) }
                    if (songChanged) {
                        // The person is saved already; a bad song only warns.
                        runCatching {
                            val uri = newSong
                            if (uri == null) Core.run(context, "remove_sound") { put("id", key) }
                            else Files.setSong(context, key, uri)
                        }.onFailure { Toast.makeText(context, it.message, Toast.LENGTH_LONG).show() }
                    }
                }
            },
            modifier = Modifier.fillMaxWidth(),
        ) { Text(tr("ذخیره", "Save")) }
        if (id.isNotEmpty()) TextButton(onClick = {
            if (confirmDelete) attempt { Core.run(context, "delete_person") { put("id", id) } }
            else confirmDelete = true
        }) { Text(if (confirmDelete) tr("مطمئنی؟ دوباره بزن", "Sure? Tap again") else tr("حذف", "Delete")) }
        TextButton(onClick = { done(false) }) { Text(tr("انصراف", "Cancel")) }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun NotificationSettings(onChanged: () -> Unit, openBattery: () -> Unit) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val loaded = remember {
        runCatching { (Core.run(context, "get_config") as JSONObject).getJSONObject("settings") }
    }
    val s = loaded.getOrNull()
    if (s == null) {
        Text(loaded.exceptionOrNull()?.message ?: tr("خطا", "Error"), Modifier.padding(20.dp))
        return
    }
    val tg = s.getJSONObject("telegram")
    val sms = s.getJSONObject("sms")

    var offsets by remember {
        val a = s.getJSONArray("offsets")
        mutableStateOf(List(a.length()) { a.getInt(it) }.toSet())
    }
    var time by remember { mutableStateOf("%02d:%02d".format(java.util.Locale.US, s.getInt("hour"), s.getInt("minute"))) }
    var nag by remember { mutableStateOf(s.getInt("nag_hours").toString()) }
    var tgOn by remember { mutableStateOf(tg.getBoolean("enabled")) }
    var token by remember { mutableStateOf(tg.getString("token")) }
    var chat by remember { mutableStateOf(tg.getString("chat_id")) }
    var proxy by remember { mutableStateOf(tg.getString("proxy")) }
    var smsOn by remember { mutableStateOf(sms.getBoolean("enabled")) }
    var post by remember { mutableStateOf(sms.getBoolean("post")) }
    var url by remember { mutableStateOf(sms.getString("url")) }
    var headers by remember { mutableStateOf(sms.getString("headers")) }
    var body by remember { mutableStateOf(sms.getString("body")) }
    var to by remember { mutableStateOf(sms.getString("to")) }
    var busy by remember { mutableStateOf(false) }

    fun toast(text: String?) = Toast.makeText(context, text, Toast.LENGTH_LONG).show()
    fun telegram() = JSONObject()
        .put("enabled", tgOn).put("token", token.trim()).put("chat_id", latin(chat)).put("proxy", proxy.trim())
    fun panel() = JSONObject()
        .put("enabled", smsOn).put("post", post).put("url", url.trim())
        .put("headers", headers).put("body", body).put("to", latin(to))

    fun online(cmd: String, key: String, value: JSONObject, success: (Any?) -> Unit) {
        busy = true
        scope.launch {
            val r = withContext(Dispatchers.IO) { runCatching { Core.run(context, cmd) { put(key, value) } } }
            busy = false
            r.onSuccess(success).onFailure { toast(it.message) }
        }
    }

    fun save() {
        val parts = latin(time).split(":")
        val hour = parts.getOrNull(0)?.toIntOrNull()
        val minute = parts.getOrNull(1)?.toIntOrNull()
        if (hour !in 0..23 || minute !in 0..59) return toast(tr("ساعت رو مثل 09:00 وارد کن", "Enter the time like 09:00"))
        val every = number(nag)
        if (every < 0) return toast(tr("فاصله‌ی تکرار نامعتبره", "Invalid repeat interval"))
        val settings = JSONObject()
            .put("offsets", JSONArray(offsets.sorted()))
            .put("hour", hour).put("minute", minute).put("nag_hours", every)
            .put("telegram", telegram()).put("sms", panel())
        runCatching { Core.run(context, "save_settings") { put("settings", settings) } }
            .onSuccess { toast(tr("ذخیره شد", "Saved")); onChanged() }
            .onFailure { toast(it.message) }
    }

    Page {
        Text(tr("اطلاع‌رسانی", "Notifications"), style = MaterialTheme.typography.titleLarge)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            listOf(30 to tr("۳۰ روز قبل", "30 days"), 14 to tr("۱۴ روز قبل", "14 days"), 7 to tr("یک هفته قبل", "1 week"), 3 to tr("۳ روز قبل", "3 days"), 1 to tr("روز قبل", "1 day"), 0 to tr("روز تولد", "On the day"))
                .forEach { (n, label) ->
                    FilterChip(
                        selected = n in offsets,
                        onClick = { offsets = if (n in offsets) offsets - n else offsets + n },
                        label = { Text(label) },
                    )
                }
        }
        Field(tr("ساعت اعلان", "Reminder time"), time, { time = it }, ltr = true)
        Field(tr("تکرار روز تولد، هر چند ساعت (۰ = خاموش)", "Repeat on the day every N hours (0 = off)"), nag, { nag = it }, numeric = true)
        OutlinedButton(onClick = openBattery) { Text(tr("برداشتن محدودیت باتری برای این برنامه", "Remove battery limits for this app")) }

        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(tr("بات تلگرام", "Telegram bot"), Modifier.weight(1f), style = MaterialTheme.typography.titleMedium)
            Switch(checked = tgOn, onCheckedChange = { tgOn = it })
        }
        Text(tr("از BotFather@ یه بات بساز، توکنش رو بذار، به بات پیام بده و chat id رو پیدا کن.", "Create a bot with @BotFather, paste its token, message the bot, then find the chat id."), color = Dim, fontSize = 12.sp)
        Field(tr("توکن", "Token"), token, { token = it }, ltr = true, secret = true)
        Field("chat id", chat, { chat = it }, ltr = true)
        Field(tr("پروکسی (اختیاری)", "Proxy (optional)"), proxy, { proxy = it }, ltr = true)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(enabled = !busy, onClick = {
                online("find_chat_id", "telegram", telegram()) { chat = it as String; toast(tr("پیدا شد", "Found")) }
            }) { Text(tr("پیدا کردن chat id", "Find chat id")) }
            OutlinedButton(enabled = !busy, onClick = {
                online("test_telegram", "telegram", telegram()) { toast(tr("پیام رفت", "Message sent")) }
            }) { Text(tr("پیام آزمایشی", "Test message")) }
        }

        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(tr("پنل پیامکی", "SMS panel"), Modifier.weight(1f), style = MaterialTheme.typography.titleMedium)
            Switch(checked = smsOn, onCheckedChange = { smsOn = it })
        }
        Text(tr("آدرس API پنل خودت. {to} شماره‌ی تو و {message} متن یادآوریه.", "Your panel's API address. {to} is your number and {message} the reminder text."), color = Dim, fontSize = 12.sp)
        TextButton(onClick = {
            post = false
            url = "https://api.kavenegar.com/v1/API_KEY/sms/send.json?receptor={to}&message={message}"
            toast(tr("به جای API_KEY کلید پنلت رو بذار", "Replace API_KEY with your panel key"))
        }) { Text(tr("نمونه‌ی کاوه‌نگار", "Kavenegar sample")) }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            FilterChip(selected = !post, onClick = { post = false }, label = { Text("GET") })
            FilterChip(selected = post, onClick = { post = true }, label = { Text("POST") })
        }
        Field(tr("آدرس (URL)", "URL"), url, { url = it }, ltr = true)
        Field(tr("شماره‌ی خودت", "Your number"), to, { to = it }, ltr = true)
        Field(tr("هدرها (هر خط یکی)", "Headers (one per line)"), headers, { headers = it }, ltr = true, lines = 2)
        if (post) Field(tr("بدنه‌ی درخواست", "Request body"), body, { body = it }, ltr = true, lines = 3)
        OutlinedButton(enabled = !busy, onClick = {
            online("test_sms", "sms", panel()) { toast(tr("پنل درخواست رو قبول کرد", "The panel accepted the request")) }
        }) { Text(tr("پیامک آزمایشی", "Test SMS")) }

        Text(tr("تلگرام و پیامک رو فقط روی یکی از دستگاه‌ها روشن کن، وگرنه دوبار میاد.", "Turn Telegram and SMS on for one device only, or messages arrive twice."), color = Dim, fontSize = 12.sp)
        Button(onClick = { save() }, modifier = Modifier.fillMaxWidth()) { Text(tr("ذخیره‌ی تنظیمات", "Save settings")) }
    }
}

@Composable
private fun SyncScreen(onChanged: () -> Unit) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val saved = remember {
        runCatching { (Core.run(context, "get_config") as JSONObject).getJSONObject("sync") }.getOrNull()
    }
    var code by remember { mutableStateOf(saved?.optString("code") ?: "") }
    var host by remember { mutableStateOf("") }
    var status by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }

    fun sync() {
        busy = true
        status = tr("در حال همگام‌سازی…", "Syncing…")
        scope.launch {
            val r = withContext(Dispatchers.IO) {
                runCatching { Core.run(context, "sync") { put("code", code.trim()).put("host", latin(host)) } }
            }
            busy = false
            status = r.fold({ tr("همگام شد", "Synced") }, { it.message ?: tr("خطا", "Error") })
            if (r.isSuccess) onChanged()
        }
    }

    val scanner = rememberLauncherForActivityResult(ScanContract()) { result ->
        val text = result.contents ?: return@rememberLauncherForActivityResult
        runCatching { Core.run(context, "parse_pairing") { put("uri", text) } as JSONObject }
            .onSuccess {
                code = it.getString("code")
                host = it.getString("host")
                sync()
            }
            .onFailure { status = it.message ?: "" }
    }

    Page {
        Text(tr("همگام‌سازی با پی‌سی", "Sync with PC"), style = MaterialTheme.typography.titleLarge)
        Text(tr("برنامه رو روی پی‌سی باز کن، کد رو از بخش همگام‌سازی اینجا وارد کن. هر دو روی یه وای‌فای باشن.", "Open the app on your PC, then scan its QR code. Both must be on the same Wi-Fi."), color = Dim)
        Button(enabled = !busy, onClick = {
            scanner.launch(
                ScanOptions()
                    .setDesiredBarcodeFormats(ScanOptions.QR_CODE)
                    .setPrompt(tr("QR روی پی‌سی رو اسکن کن", "Scan the QR code on your PC"))
                    .setBeepEnabled(false)
                    .setOrientationLocked(false),
            )
        }, modifier = Modifier.fillMaxWidth()) { Text(tr("اسکن QR", "Scan QR")) }
        Field(tr("کد اتصال", "Pairing code"), code, { code = it }, ltr = true)
        Field(tr("IP پی‌سی (اگه خودکار پیدا نشد)", "PC IP (if not found automatically)"), host, { host = it }, ltr = true)
        OutlinedButton(enabled = !busy, onClick = { sync() }, modifier = Modifier.fillMaxWidth()) { Text(tr("همگام‌سازی", "Sync")) }
        Text(status)
    }
}
