package ir.zoro.yadet

import android.widget.Toast
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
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
import androidx.compose.foundation.shape.CircleShape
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

private val Accent = Color(0xFFFF7A70)
private val Dim = Color(0xFF9D96B0)
private val Colors = darkColorScheme(
    primary = Accent, onPrimary = Color(0xFF241016),
    primaryContainer = Color(0xFF3D2730), onPrimaryContainer = Color(0xFFF4F1FA),
    secondaryContainer = Color(0xFF3D2730), onSecondaryContainer = Color(0xFFF4F1FA),
    background = Color(0xFF14121A), onBackground = Color(0xFFF4F1FA),
    surface = Color(0xFF14121A), onSurface = Color(0xFFF4F1FA),
    surfaceVariant = Color(0xFF262232), onSurfaceVariant = Dim,
    surfaceContainer = Color(0xFF1D1A26), surfaceContainerHighest = Color(0xFF1D1A26),
)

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

private val Jalali = listOf(
    "فروردین", "اردیبهشت", "خرداد", "تیر", "مرداد", "شهریور",
    "مهر", "آبان", "آذر", "دی", "بهمن", "اسفند",
)
private val Gregorian = listOf(
    "ژانویه", "فوریه", "مارس", "آوریل", "مه", "ژوئن",
    "ژوئیه", "اوت", "سپتامبر", "اکتبر", "نوامبر", "دسامبر",
)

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
    MaterialTheme(colorScheme = Colors, typography = typography()) {
        CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Rtl) {
            var tab by remember { mutableIntStateOf(0) }
            // null = list; an empty object = a new person.
            var editing by remember { mutableStateOf<JSONObject?>(null) }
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
                            listOf("🎂" to "تولدها", "🔔" to "اطلاع‌رسانی", "🔄" to "همگام‌سازی")
                                .forEachIndexed { i, (icon, label) ->
                                    NavigationBarItem(
                                        selected = tab == i,
                                        onClick = { tab = i },
                                        icon = { Text(icon) },
                                        label = { Text(label) },
                                    )
                                }
                        }
                    },
                    floatingActionButton = {
                        if (tab == 0) ExtendedFloatingActionButton(onClick = { editing = JSONObject() }) {
                            Text("+ تولد جدید")
                        }
                    },
                ) { pad ->
                    Box(Modifier.padding(pad)) {
                        when (tab) {
                            0 -> People(version, onChanged) { editing = it }
                            1 -> NotificationSettings(onChanged, openBattery)
                            else -> SyncScreen(onChanged)
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun People(version: Int, onChanged: () -> Unit, edit: (JSONObject) -> Unit) {
    val context = LocalContext.current
    val result = remember(version) { runCatching { Core.run(context, "list") as JSONObject } }
    val data = result.getOrNull()
    if (data == null) {
        Text(result.exceptionOrNull()?.message ?: "خطا", Modifier.padding(20.dp))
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
            Text("تولدهای پیش رو", style = MaterialTheme.typography.titleLarge)
            Text("امروز " + data.getString("today"), color = Dim)
        }
        if (people.isEmpty()) item { Text("هنوز کسی ثبت نشده. اولین تولد رو اضافه کن 🎂", color = Dim) }
        items(people, key = { it.getString("id") }) { p ->
            val days = p.getInt("days_left")
            Card(onClick = { edit(p) }, shape = RoundedCornerShape(16.dp), modifier = Modifier.fillMaxWidth()) {
                Row(
                    Modifier.padding(12.dp),
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Box(
                        Modifier.size(44.dp).background(if (days <= 7) Accent else Color(0xFF353044), CircleShape),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(p.getString("name").take(1), color = if (days <= 7) Color(0xFF241016) else Color.White)
                    }
                    Column(Modifier.weight(1f)) {
                        Text(p.getString("name"), style = MaterialTheme.typography.titleMedium)
                        Text(p.getString("subtitle"), color = Dim, style = MaterialTheme.typography.bodySmall)
                    }
                    Column(horizontalAlignment = Alignment.End) {
                        Text(p.getString("countdown"), color = if (days <= 7) Accent else Dim)
                        if (days == 0 && !p.getBoolean("acked")) TextButton(onClick = {
                            runCatching { Core.run(context, "ack") { put("id", p.getString("id")) } }
                            onChanged()
                        }) { Text("دیدم ✓") }
                    }
                }
            }
        }
    }
}

@Composable
private fun Page(modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) {
    Column(
        modifier.fillMaxSize().imePadding().verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
        content = content,
    )
}

@Composable
private fun Field(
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
    var confirmDelete by remember { mutableStateOf(false) }

    fun attempt(action: () -> Unit) {
        runCatching(action)
            .onSuccess { done(true) }
            .onFailure { Toast.makeText(context, it.message, Toast.LENGTH_LONG).show() }
    }

    Page(modifier) {
        Text(if (id.isEmpty()) "تولد جدید" else "ویرایش", style = MaterialTheme.typography.titleLarge)
        Field("اسم", name, { name = it })
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            listOf(false to "شمسی", true to "میلادی").forEach { (value, label) ->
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
            (if (gregorian) Gregorian else Jalali).forEachIndexed { i, m ->
                FilterChip(selected = month == i + 1, onClick = { month = i + 1 }, label = { Text(m) })
            }
        }
        Field("روز", day, { day = it }, numeric = true)
        Field("سال تولد (اختیاری)", year, { year = it }, numeric = true)
        Field("یادداشت (مثلاً ایده‌ی کادو)", note, { note = it }, lines = 2)
        Button(
            onClick = {
                attempt {
                    val p = JSONObject()
                        .put("id", id)
                        .put("name", name)
                        .put("calendar", if (gregorian) "gregorian" else "jalali")
                        .put("month", month)
                        // -1 would not fit the core's unsigned field; 0 is rejected there.
                        .put("day", number(day).coerceAtLeast(0))
                        .put("year", number(year))
                        .put("note", note)
                    Core.run(context, "save_person") { put("person", p) }
                }
            },
            modifier = Modifier.fillMaxWidth(),
        ) { Text("ذخیره") }
        if (id.isNotEmpty()) TextButton(onClick = {
            if (confirmDelete) attempt { Core.run(context, "delete_person") { put("id", id) } }
            else confirmDelete = true
        }) { Text(if (confirmDelete) "مطمئنی؟ دوباره بزن" else "حذف") }
        TextButton(onClick = { done(false) }) { Text("انصراف") }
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
        Text(loaded.exceptionOrNull()?.message ?: "خطا", Modifier.padding(20.dp))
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
        if (hour !in 0..23 || minute !in 0..59) return toast("ساعت رو مثل 09:00 وارد کن")
        val every = number(nag)
        if (every < 0) return toast("فاصله‌ی تکرار نامعتبره")
        val settings = JSONObject()
            .put("offsets", JSONArray(offsets.sorted()))
            .put("hour", hour).put("minute", minute).put("nag_hours", every)
            .put("telegram", telegram()).put("sms", panel())
        runCatching { Core.run(context, "save_settings") { put("settings", settings) } }
            .onSuccess { toast("ذخیره شد"); onChanged() }
            .onFailure { toast(it.message) }
    }

    Page {
        Text("اطلاع‌رسانی", style = MaterialTheme.typography.titleLarge)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            listOf(30 to "۳۰ روز قبل", 14 to "۱۴ روز قبل", 7 to "یک هفته قبل", 3 to "۳ روز قبل", 1 to "روز قبل", 0 to "روز تولد")
                .forEach { (n, label) ->
                    FilterChip(
                        selected = n in offsets,
                        onClick = { offsets = if (n in offsets) offsets - n else offsets + n },
                        label = { Text(label) },
                    )
                }
        }
        Field("ساعت اعلان", time, { time = it }, ltr = true)
        Field("تکرار روز تولد، هر چند ساعت (۰ = خاموش)", nag, { nag = it }, numeric = true)
        OutlinedButton(onClick = openBattery) { Text("برداشتن محدودیت باتری برای این برنامه") }

        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("بات تلگرام", Modifier.weight(1f), style = MaterialTheme.typography.titleMedium)
            Switch(checked = tgOn, onCheckedChange = { tgOn = it })
        }
        Text("از BotFather@ یه بات بساز، توکنش رو بذار، به بات پیام بده و chat id رو پیدا کن.", color = Dim, fontSize = 12.sp)
        Field("توکن", token, { token = it }, ltr = true, secret = true)
        Field("chat id", chat, { chat = it }, ltr = true)
        Field("پروکسی (اختیاری)", proxy, { proxy = it }, ltr = true)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(enabled = !busy, onClick = {
                online("find_chat_id", "telegram", telegram()) { chat = it as String; toast("پیدا شد") }
            }) { Text("پیدا کردن chat id") }
            OutlinedButton(enabled = !busy, onClick = {
                online("test_telegram", "telegram", telegram()) { toast("پیام رفت ✅") }
            }) { Text("پیام آزمایشی") }
        }

        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("پنل پیامکی", Modifier.weight(1f), style = MaterialTheme.typography.titleMedium)
            Switch(checked = smsOn, onCheckedChange = { smsOn = it })
        }
        Text("آدرس API پنل خودت. {to} شماره‌ی تو و {message} متن یادآوریه.", color = Dim, fontSize = 12.sp)
        TextButton(onClick = {
            post = false
            url = "https://api.kavenegar.com/v1/API_KEY/sms/send.json?receptor={to}&message={message}"
            toast("به جای API_KEY کلید پنلت رو بذار")
        }) { Text("نمونه‌ی کاوه‌نگار") }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            FilterChip(selected = !post, onClick = { post = false }, label = { Text("GET") })
            FilterChip(selected = post, onClick = { post = true }, label = { Text("POST") })
        }
        Field("آدرس (URL)", url, { url = it }, ltr = true)
        Field("شماره‌ی خودت", to, { to = it }, ltr = true)
        Field("هدرها (هر خط یکی)", headers, { headers = it }, ltr = true, lines = 2)
        if (post) Field("بدنه‌ی درخواست", body, { body = it }, ltr = true, lines = 3)
        OutlinedButton(enabled = !busy, onClick = {
            online("test_sms", "sms", panel()) { toast("پنل درخواست رو قبول کرد") }
        }) { Text("پیامک آزمایشی") }

        Text("تلگرام و پیامک رو فقط روی یکی از دستگاه‌ها روشن کن، وگرنه دوبار میاد.", color = Dim, fontSize = 12.sp)
        Button(onClick = { save() }, modifier = Modifier.fillMaxWidth()) { Text("ذخیره‌ی تنظیمات") }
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

    Page {
        Text("همگام‌سازی با پی‌سی", style = MaterialTheme.typography.titleLarge)
        Text("برنامه رو روی پی‌سی باز کن، کد رو از بخش همگام‌سازی اینجا وارد کن. هر دو روی یه وای‌فای باشن.", color = Dim)
        Field("کد اتصال", code, { code = it }, ltr = true)
        Field("IP پی‌سی (اگه خودکار پیدا نشد)", host, { host = it }, ltr = true)
        Button(enabled = !busy, onClick = {
            busy = true
            status = "در حال همگام‌سازی…"
            scope.launch {
                val r = withContext(Dispatchers.IO) {
                    runCatching { Core.run(context, "sync") { put("code", code.trim()).put("host", latin(host)) } }
                }
                busy = false
                status = r.fold({ "همگام شد ✅" }, { it.message ?: "خطا" })
                if (r.isSuccess) onChanged()
            }
        }, modifier = Modifier.fillMaxWidth()) { Text("همگام‌سازی") }
        Text(status)
    }
}
