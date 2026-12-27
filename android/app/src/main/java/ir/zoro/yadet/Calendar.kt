package ir.zoro.yadet

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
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
import androidx.compose.material3.Card
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.json.JSONObject
import kotlin.math.abs

private val Seasons = listOf(
    listOf(Color(0xFF2F9E6E), Color(0xFF8AC44A)),
    listOf(Color(0xFFE8890C), Color(0xFFE8505B)),
    listOf(Color(0xFFC2552D), Color(0xFF8A3B6B)),
    listOf(Color(0xFF2F7FD0), Color(0xFF6A55C9)),
)

@Composable
fun CalendarScreen(version: Int, edit: (JSONObject) -> Unit) {
    val context = LocalContext.current
    var gregorian by rememberSaveable { mutableStateOf(false) }
    // Zero means "the current month"; the core resolves it.
    var year by rememberSaveable { mutableIntStateOf(0) }
    var month by rememberSaveable { mutableIntStateOf(0) }
    var selected by rememberSaveable { mutableIntStateOf(0) }
    val result = remember(version, gregorian, year, month, Lang.english) {
        runCatching {
            Core.run(context, "month") {
                put("system", if (gregorian) "gregorian" else "jalali").put("year", year).put("month", month)
            } as JSONObject
        }
    }
    val view = result.getOrNull()
    if (view == null) {
        Text(result.exceptionOrNull()?.message ?: tr("خطا", "Error"), Modifier.padding(20.dp))
        return
    }
    val blanks = view.getInt("blanks")
    val days = view.getJSONArray("days").let { a -> List(a.length()) { a.getJSONObject(it) } }
    val weekdays = view.getJSONArray("weekdays").let { a -> List(a.length()) { a.getString(it) } }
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

    fun show(system: Boolean) {
        gregorian = system
        year = 0
        month = 0
        selected = 0
    }

    // The gesture handler outlives recompositions, so it must see the latest month.
    val currentMove by rememberUpdatedState(::move)
    val english = Lang.english

    Page {
        // Header, tinted by the season.
        Row(
            Modifier.fillMaxWidth().clip(RoundedCornerShape(20.dp))
                .background(Brush.linearGradient(Seasons[view.getInt("season") % 4]))
                .padding(start = 16.dp, end = 4.dp, top = 12.dp, bottom = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f)) {
                Text(view.getString("title"), color = Color.White, style = MaterialTheme.typography.titleLarge, fontSize = 24.sp)
                Text(view.getString("other_title"), color = Color(0xD0FFFFFF), fontSize = 12.sp)
                val count = view.getInt("birthdays")
                Text(
                    if (english) "$count birthdays" else "${persian(count)} تولد",
                    color = Color(0xD0FFFFFF), fontSize = 12.sp,
                )
            }
            IconButton(onClick = { move(-1) }) {
                Icon(
                    painterResource(if (english) R.drawable.ic_chevron_left else R.drawable.ic_chevron_right),
                    tr("ماه قبل", "Previous month"), tint = Color.White,
                )
            }
            IconButton(onClick = { move(1) }) {
                Icon(
                    painterResource(if (english) R.drawable.ic_chevron_right else R.drawable.ic_chevron_left),
                    tr("ماه بعد", "Next month"), tint = Color.White,
                )
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            FilterChip(selected = !gregorian, onClick = { show(false) }, label = { Text(tr("شمسی", "Jalali")) })
            FilterChip(selected = gregorian, onClick = { show(true) }, label = { Text(tr("میلادی", "Gregorian")) })
            Spacer(Modifier.weight(1f))
            TextButton(onClick = { show(gregorian) }) { Text(tr("امروز", "Today")) }
        }
        Column(
            Modifier.pointerInput(english) {
                var dragged = 0f
                detectHorizontalDragGestures(
                    onDragStart = { dragged = 0f },
                    onDragEnd = {
                        // Pages turn the way the language reads.
                        if (abs(dragged) > 60.dp.toPx()) currentMove(if ((dragged > 0) != english) 1 else -1)
                    },
                ) { _, amount -> dragged += amount }
            },
        ) {
            Row {
                weekdays.forEach {
                    Text(it, Modifier.weight(1f), color = colors.onSurfaceVariant, textAlign = TextAlign.Center, fontSize = 12.sp)
                }
            }
            for (week in 0 until 6) {
                Row {
                    for (column in 0 until 7) {
                        val cell = days.getOrNull(week * 7 + column - blanks)
                        Box(Modifier.weight(1f).aspectRatio(0.72f).padding(2.dp)) {
                            if (cell != null) DayBox(cell, cell.getInt("day") == day) { selected = cell.getInt("day") }
                        }
                    }
                }
            }
        }
        val cell = days.getOrNull(day - 1)
        if (cell != null) {
            Text(
                "${cell.getString("label")} ${months(gregorian)[shownMonth - 1]}",
                style = MaterialTheme.typography.titleMedium,
            )
            val people = cell.getJSONArray("people")
            for (i in 0 until people.length()) {
                val p = people.getJSONObject(i)
                Card(onClick = { edit(p) }, shape = RoundedCornerShape(16.dp), modifier = Modifier.fillMaxWidth()) {
                    Row(
                        Modifier.padding(12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        Avatar(p.getString("name"), p.optString("photo"), 56.dp, highlight = true)
                        Text(p.getString("name"), Modifier.weight(1f), style = MaterialTheme.typography.titleMedium)
                        GreetButton(p.getString("id"), p.getString("name"))
                    }
                }
            }
            if (people.length() == 0) Text(tr("تو این روز تولدی نیست", "No birthdays on this day"), color = colors.onSurfaceVariant)
            Button(onClick = {
                edit(
                    JSONObject().put("month", shownMonth).put("day", day)
                        .put("calendar", if (gregorian) "gregorian" else "jalali"),
                )
            }) {
                Icon(painterResource(R.drawable.ic_plus), null)
                Spacer(Modifier.width(8.dp))
                Text(tr("افزودن در این روز", "Add on this day"))
            }
        }
    }
}

@Composable
private fun DayBox(cell: JSONObject, selected: Boolean, select: () -> Unit) {
    val colors = MaterialTheme.colorScheme
    val people = cell.getJSONArray("people")
    val shape = RoundedCornerShape(12.dp)
    val today = cell.getBoolean("today")
    Column(
        Modifier.fillMaxSize().clip(shape)
            .background(if (people.length() > 0) colors.primaryContainer else colors.surfaceContainer)
            .border(if (selected) 2.dp else 1.dp, if (selected) colors.primary else Color.Transparent, shape)
            .clickable(onClick = select),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.SpaceEvenly,
    ) {
        Box(
            Modifier.size(20.dp).background(if (today) colors.primary else Color.Transparent, CircleShape),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                cell.getString("label"),
                fontSize = 12.sp,
                color = when {
                    today -> colors.onPrimary
                    cell.getBoolean("weekend") -> colors.primary
                    else -> colors.onSurface
                },
            )
        }
        if (people.length() > 0) {
            val first = people.getJSONObject(0)
            Avatar(first.getString("name"), first.optString("photo"), 26.dp, highlight = true)
        }
        Text(
            cell.getString("other") + if (people.length() > 1) "  +" + (people.length() - 1) else "",
            fontSize = 9.sp,
            color = colors.onSurfaceVariant,
        )
    }
}

private fun persian(n: Int) = n.toString().map { '۰' + (it - '0') }.joinToString("")
