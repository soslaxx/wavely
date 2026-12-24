package ru.soslaxx.wavely

import android.content.*
import android.graphics.drawable.BitmapDrawable
import androidx.activity.compose.*
import androidx.compose.animation.*
import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.gestures.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.*
import androidx.compose.foundation.shape.*
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.*
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.*
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.*
import androidx.compose.ui.text.*
import androidx.compose.ui.text.font.*
import androidx.compose.ui.text.style.*
import androidx.compose.ui.unit.*
import androidx.compose.ui.zIndex
import coil.compose.AsyncImage
import coil.imageLoader
import coil.request.ImageRequest
import kotlin.math.*
import kotlinx.coroutines.*
import org.json.*

@Composable
fun Mini() {
    val m = M
    val t = Deck.current ?: return
    Box(
        Modifier.padding(horizontal = 7.dp, vertical = 3.dp)
            .clip(round(15))
            .background(lerp(bg, W, 0.10f))
            .clickable { m.pane = 0; m.full = true }
            .pointerInput(t.key) {
                var x = 0f
                var y = 0f
                detectDragGestures(
                    onDragStart = {
                        x = 0f
                        y = 0f
                    },
                    onDragEnd = {
                        if (y < -48) m.full = true
                        else if (x < -100) Deck.engine?.seekToNextMediaItem()
                        else if (x > 100) Deck.engine?.seekToPreviousMediaItem()
                    },
                ) { _, p ->
                    x += p.x
                    y += p.y
                }
            }
    ) {
        Row(Modifier.fillMaxWidth().padding(7.dp), verticalAlignment = Alignment.CenterVertically) {
            Art(t.art, Modifier.size(46.dp))
            Column(Modifier.weight(1f).padding(horizontal = 11.dp)) {
                T(t.title, 15, true)
                T(t.artist, 13, color = dim, m = Modifier.padding(top = 2.dp))
            }
            if (!m.local) Heart(t)
            Play(false)
            if (m.flag("miniNext", true))
                Btn(I.SkipNext, "Дальше") { Deck.engine?.seekToNextMediaItem() }
        }
        Box(Modifier.align(Alignment.BottomStart).fillMaxWidth().height(2.dp).background(glass)) {
            Box(
                Modifier.fillMaxWidth(
                        (Deck.pos.toFloat() / Deck.length.coerceAtLeast(1)).coerceIn(0f, 1f)
                    )
                    .fillMaxHeight()
                    .background(accent)
            )
        }
    }
}

@Composable
fun Play(big: Boolean) {
    val icon = if (Deck.playing) I.Pause else I.PlayArrow
    val size = if (big) 62 else 44
    val speed = ms
    Box(
        Modifier.size(size.dp)
            .clip(CircleShape)
            .background(if (big) W else Color.Transparent)
            .clickable { Deck.toggle() },
        contentAlignment = Alignment.Center,
    ) {
        if (big && Deck.loading)
            OrbitLoader(Modifier.size(25.dp), if (big) Color.Black else W)
        else
            Crossfade(icon, animationSpec = tween(speed)) {
                Icon(
                    it,
                    if (Deck.playing) "Пауза" else "Играть",
                    Modifier.size(if (big) 39.dp else 30.dp),
                    if (big) Color.Black else W,
                )
            }
    }
}

@Composable
fun Heart(t: Song) {
    val m = M
    val saved = remember(t, m.library) { m.library.any { it.matches(t) } }
    Btn(
        if (saved) I.CheckCircle else I.AddCircleOutline,
        "В мою музыку",
        if (saved) accent else W,
        size = 31,
        mod = Modifier.background(glass, CircleShape),
    ) {
        m.heart(t)
    }
}

@Composable
fun Timeline() {
    val max = Deck.length.coerceAtLeast(1)
    var drag by remember(Deck.current) { mutableStateOf<Float?>(null) }
    val now = drag ?: Deck.pos.toFloat()
    Box(Modifier.fillMaxWidth().height(36.dp), contentAlignment = Alignment.Center) {
        val ratio = (now / max).coerceIn(0f, 1f)
        Canvas(Modifier.fillMaxSize().padding(horizontal = 9.dp)) {
            val y = size.height / 2
            drawLine(
                W.copy(0.27f),
                Offset(0f, y),
                Offset(size.width, y),
                4.dp.toPx(),
                StrokeCap.Round,
            )
            drawLine(W, Offset(0f, y), Offset(size.width * ratio, y), 4.dp.toPx(), StrokeCap.Round)
            drawCircle(W, (if (drag == null) 6 else 9).dp.toPx(), Offset(size.width * ratio, y))
        }
        Slider(
            now.coerceIn(0f, max.toFloat()),
            { drag = it },
            Modifier.fillMaxSize().alpha(0f),
            valueRange = 0f..max.toFloat(),
            onValueChangeFinished = {
                drag?.let { Deck.seek(it.toLong()) }
                drag = null
            },
        )
    }
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
        T(seconds(now.toLong() / 1000), 12, color = dim)
        T(
            if (M.flag("remaining")) "−" + seconds((max - now.toLong()).coerceAtLeast(0) / 1000)
            else seconds(max / 1000),
            12,
            color = dim,
        )
    }
}

@Composable
fun PlayerScreen() {
    PlayerBody(M.pane)
}

@Composable
fun PlayerBody(paneView: Int) {
    val m = M
    val t = Deck.current ?: return
    val tablet =
        wide || LocalConfiguration.current.screenWidthDp > LocalConfiguration.current.screenHeightDp
    val ctx = LocalContext.current
    val speed = ms
    val dynamic = m.flag("dynamic")
    val seed = accent
    val tone by
        produceState(seed, t.art, dynamic, seed) {
            value = seed
            if (dynamic && t.art != "")
                withContext(Dispatchers.IO) {
                    val b =
                        (ctx.imageLoader
                                .execute(
                                    ImageRequest.Builder(ctx)
                                        .data(t.art)
                                        .size(24)
                                        .allowHardware(false)
                                        .build()
                                )
                                .drawable as? BitmapDrawable)
                            ?.bitmap
                    if (b != null) {
                        val pixels = IntArray(b.width * b.height)
                        b.getPixels(pixels, 0, b.width, 0, 0, b.width, b.height)
                        val c = pixels.map { Color(it) }.filter { it.luminance() in 0.06f..0.85f }
                        if (c.isNotEmpty())
                            value =
                                Color(
                                    c.map { it.red }.average().toFloat(),
                                    c.map { it.green }.average().toFloat(),
                                    c.map { it.blue }.average().toFloat(),
                                )
                    }
                }
        }
    val palette by animateColorAsState(tone, tween(speed * 2))
    Box(
        Modifier.fillMaxSize().background(bg).pointerInput(m.pane) {
            var dy = 0f
            detectVerticalDragGestures(
                onDragStart = { dy = 0f },
                onDragEnd = { if (dy > 150) m.back() else if (dy < -150) m.pane = 2 },
            ) { _, d ->
                dy += d
            }
        }
    ) {
        if (m.flag("blur") && m.theme != 3 && dynamic && t.art.isNotBlank())
            AsyncImage(
                t.art,
                null,
                Modifier.fillMaxSize().blur(m.value("radius", 48f).dp).alpha(0.42f),
                contentScale = ContentScale.Crop,
            )
        Box(
            Modifier.fillMaxSize()
                .background(
                    Brush.verticalGradient(
                        listOf(palette.copy(m.value("tint", 0.72f)), bg.copy(0.64f), bg)
                    )
                )
                .background(Color.Black.copy(m.value("dark", 0.18f)))
        )
        Column(Modifier.fillMaxSize().safeDrawingPadding()) {
            Row(
                Modifier.fillMaxWidth().padding(horizontal = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Btn(I.KeyboardArrowDown, "Свернуть", size = 32) { m.full = false }
                T(
                    if (paneView == 0) Deck.source else t.title,
                    15,
                    true,
                    m = Modifier.weight(1f),
                    center = true,
                )
                Btn(I.Share, "Поделиться") {
                    if (t.local) ctx.share(t.artist + " – " + t.title)
                    else ctx.share("https://vk.ru/audio" + t.key)
                }
            }
            Box(Modifier.weight(1f)) {
                AnimatedContent(
                    targetState = paneView,
                    transitionSpec = {
                        val duration = speed
                        if (tablet) fadeIn(tween(duration)) togetherWith fadeOut(tween(duration))
                        else if (targetState == 0)
                            slideInVertically(tween(duration)) { -it } togetherWith slideOutVertically(tween(duration)) { it }
                        else if (initialState == 0)
                            slideInVertically(tween(duration)) { it } togetherWith slideOutVertically(tween(duration)) { -it }
                        else fadeIn(tween(duration)) togetherWith fadeOut(tween(duration))
                    },
                    label = "player content",
                ) { paneView ->
            Row(Modifier.fillMaxSize()) {
                if (tablet || paneView == 0)
                    Column(
                        Modifier.weight(1f).fillMaxHeight().padding(horizontal = 19.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        BoxWithConstraints(
                            Modifier.weight(1f).fillMaxWidth(),
                            contentAlignment = Alignment.Center,
                        ) {
                            val side =
                                minOf(maxHeight, maxWidth, 510.dp) * m.value("coverSize", .98f)
                            Crossfade(t, animationSpec = tween(speed)) { song ->
                                Box(
                                    Modifier.size(side)
                                        .offset(y = -(minOf(10.dp, (maxHeight - side) / 2)))
                                        .clip(round(m.value("playerCorner", 22f).toInt()))
                                        .background(glass),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    if (song.art != "")
                                        AsyncImage(
                                            song.art,
                                            null,
                                            Modifier.fillMaxSize(),
                                            contentScale = ContentScale.Crop,
                                        )
                                    else {
                                        Wave(Modifier.fillMaxSize())
                                        Icon(I.MusicNote, null, Modifier.size(side * 0.38f), W)
                                    }
                                }
                            }
                        }
                        Row(
                            Modifier.padding(vertical = 7.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Column(Modifier.weight(1f)) {
                                T(t.title, 22, true)
                                T(
                                    t.artist,
                                    15,
                                    color = dim,
                                    m =
                                        Modifier.clickable {
                                                m.artist(t.raw.s("artist_id"), t.artist)
                                            }
                                            .padding(top = 3.dp),
                                )
                            }
                            if (!m.local) { Heart(t); Spacer(Modifier.width(6.dp)) }
                            Btn(I.MoreVert, "Ещё", mod = Modifier.background(glass, CircleShape)) {
                                m.focus = t
                                m.modal = "track"
                            }
                        }
                        Row(
                            Modifier.horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            if (!m.local) {
                                if (m.offline.any { it.key == t.key })
                                    Chip("Скачано", I.DownloadDone) { m.go("Скачанное") }
                                else Chip("Скачать", I.Download) { m.download(t) }
                                Chip("В плейлист", I.PlaylistAdd) {
                                    m.focus = t
                                    m.modal = "add"
                                }
                                Chip("Микс по треку", I.GraphicEq) { m.mix(t) }
                            }
                            Chip("Таймер", I.Bedtime) { m.modal = "timer" }
                            Chip("Эквалайзер", I.Equalizer) { m.modal = "eq" }
                        }
                        Spacer(Modifier.height(8.dp))
                        Timeline()
                        Row(
                            Modifier.fillMaxWidth()
                                .padding(top = 8.dp, bottom = if (tablet) 10.dp else 32.dp),
                            horizontalArrangement = Arrangement.SpaceEvenly,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Btn(I.Shuffle, "Перемешать", if (Deck.shuffle) accent else dim) {
                                Deck.shuffle = !Deck.shuffle
                                Deck.engine?.shuffleModeEnabled = Deck.shuffle
                            }
                            Btn(I.SkipPrevious, "Назад", size = 34) {
                                Deck.engine?.seekToPrevious()
                            }
                            Play(true)
                            Btn(I.SkipNext, "Дальше", size = 34) {
                                Deck.engine?.seekToNextMediaItem()
                            }
                            Btn(
                                if (Deck.repeat == 1) I.RepeatOne else I.Repeat,
                                "Повтор",
                                if (Deck.repeat == 0) dim else accent,
                            ) {
                                Deck.repeat = (Deck.repeat + 1) % 3
                                Deck.engine?.repeatMode = Deck.repeat
                            }
                        }
                    }
                if (tablet || paneView != 0)
                    Column(Modifier.weight(1f).fillMaxHeight().clip(round(22)).background(glass)) {
                        Tabs()
                        Box(Modifier.weight(1f)) {
                            AnimatedContent(
                                paneView,
                                transitionSpec = {
                                    fadeIn(tween(speed)) togetherWith fadeOut(tween(speed))
                                },
                            ) { pane ->
                                when (pane) {
                                    1 -> {
                                        QueuePanel()
                                    }
                                    3 -> Related(t)
                                    else -> Lyrics(t)
                                }
                            }
                        }
                        if (!tablet) {
                            Box(Modifier.padding(horizontal = 18.dp)) { Timeline() }
                            Row(
                                Modifier.fillMaxWidth().padding(top = 6.dp, bottom = 12.dp),
                                horizontalArrangement =
                                    Arrangement.spacedBy(26.dp, Alignment.CenterHorizontally),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Btn(I.SkipPrevious, "Назад", size = 36) {
                                    Deck.engine?.seekToPrevious()
                                }
                                Play(true)
                                Btn(I.SkipNext, "Вперёд", size = 36) {
                                    Deck.engine?.seekToNextMediaItem()
                                }
                            }
                        }
                    }
            }
                }
            }
            if (!tablet && paneView == 0) Tabs()
        }
    }
}

@Composable
fun Tabs() {
    val m = M
    Row(Modifier.fillMaxWidth().background(glass).padding(vertical = 4.dp)) {
        listOf("Очередь", "Текст", "Похожее").forEachIndexed { i, title ->
            val c by
                animateColorAsState(
                    if (m.pane == i + 1 || wide && m.pane == 0 && i == 1) glass
                    else Color.Transparent,
                    tween(ms),
                )
            T(
                title,
                15,
                true,
                m =
                    Modifier.weight(1f)
                        .clip(round(12))
                        .background(c)
                        .clickable { m.pane = i + 1 }
                        .padding(vertical = 13.dp),
                center = true,
            )
        }
    }
}

@Composable
fun Related(t: Song) {
    val m = M
    val songs by
        produceState(listOf<Song>(), t.key) {
            value =
                if (t.local) m.library.filter { it.artist == t.artist }
                else
                    runCatching { m.request("related", "key" to t.key).songs() }
                        .getOrDefault(emptyList())
        }
    LazyColumn {
        itemsIndexed(songs) { i, s -> TrackRow(s) { Deck.play(songs, i, "Похожие треки") } }
    }
}

data class Line(
    val text: String,
    val start: Long,
    val end: Long = 0,
    val gap: Boolean = false,
    val marks: Map<Int, Long> = emptyMap(),
) {
    val boundaries by lazy {
        val split = java.text.BreakIterator.getCharacterInstance(java.util.Locale.ROOT)
        split.setText(text)
        buildList {
            var i = split.first()
            while (i != java.text.BreakIterator.DONE) {
                add(i)
                i = split.next()
            }
        }
    }

    fun progress(at: Long, until: Long): Float {
        val n = boundaries.lastIndex
        if (n == 0 || at <= start) return 0f
        if (at >= until) return 1f
        var a = 0
        var b = n
        var left = start
        var right = until
        for ((pos, t) in marks) {
            if (pos !in 0..n || t !in start..until) continue
            if (t <= at && t >= left) {
                left = t
                a = pos
            }
            if (t > at && t < right) {
                right = t
                b = pos
            }
        }
        return ((a + (b - a) * ((at - left).toFloat() / (right - left).coerceAtLeast(1))) / n)
            .coerceIn(0f, 1f)
    }
}

// A provider may return several physical lines in a single timed cue.
fun splitLyricLines(rows: List<Line>): List<Line> = rows.flatMapIndexed { index, line ->
    val parts = line.text.split(Regex("\r?\n"))
    if (parts.size == 1) listOf(line) else {
        val total = parts.sumOf { it.length }.coerceAtLeast(1)
        val end = line.end.takeIf { it > line.start }
            ?: rows.getOrNull(index + 1)?.start?.takeIf { it > line.start }
            ?: (line.start + 4000)
        var consumed = 0
        parts.mapNotNull { part ->
            val start = line.start + (end - line.start) * consumed / total
            consumed += part.length
            val stop = line.start + (end - line.start) * consumed / total
            if (part.isBlank()) null
            else Line(part, if (line.start < 0) -1 else start, if (line.start < 0) 0 else stop)
        }
    }
}

fun withGaps(rows: List<Line>): List<Line> = buildList {
    rows.forEachIndexed { i, line ->
        val prev = rows.getOrNull(i - 1)
        val start =
            when {
                prev == null -> 0
                prev.end > prev.start -> prev.end
                else -> prev.start + 4500
            }
        if (line.start - start >= 4200) add(Line("", start, line.start, true))
        add(line)
    }
}

fun estimateTiming(rows: List<Line>, durationMs: Long): List<Line> {
    if (rows.size < 2 || rows.first().start >= 0 || durationMs <= 0) return rows
    val weights = rows.map { max(1f, it.text.length.toFloat()) + 3f }
    val total = weights.sum()
    val startMs = (durationMs * 0.035).toLong().coerceAtMost(5000)
    val endMs = (durationMs * 0.965).toLong()
    var acc = 0f
    return rows.mapIndexed { i, line ->
        val from = startMs + ((endMs - startMs) * acc / total).toLong()
        acc += weights[i]
        val to = startMs + ((endMs - startMs) * acc / total).toLong()
        Line(line.text, from, to, line.gap, line.marks)
    }
}

val sources = listOf("Авто", "VK", "LRCLIB", "NetEase", "QQ Music", "Genius", "Lyrics.ovh")

@Composable
fun Lyrics(t: Song) {
    val m = M
    var source by remember(t.key) { mutableIntStateOf(0) }
    var found by remember(t.key) { mutableStateOf("") }
    var offset by remember(t.key) { mutableFloatStateOf(m.value("offset" + t.key, 0f)) }
    val lyricKey = "lrc" + t.key
    var raw by remember(t.key) { mutableStateOf(m.prefs.getString(lyricKey, "").orEmpty()) }
    var menu by remember { mutableStateOf(false) }
    var busy by remember { mutableStateOf(true) }
    var rows by remember(t.key) { mutableStateOf(listOf<Line>()) }
    LaunchedEffect(t.key, source, raw) {
        busy = true
        rows = emptyList()
        found = ""
        try {
            if (raw.isBlank() && source <= 1 && !t.local) {
                val data = runCatching { m.request("lyrics", "key" to t.ref) }.getOrNull()
                if (data != null) {
                    val timed =
                        data
                            .rows("timestamps")
                            .map {
                                Line(it.s("line"), it.optLong("begin_ms"), it.optLong("end_ms"))
                            }
                            .filter { it.text.isNotBlank() }
                    val text = data.optJSONArray("text")
                    rows =
                        if (timed.size >= 2) withGaps(splitLyricLines(timed))
                        else
                            estimateTiming(
                                List(text?.length() ?: 0) { Line(text!!.optString(it), -1) }
                                    .filter { it.text.isNotBlank() },
                                t.duration * 1000L,
                            )
                    if (rows.isNotEmpty()) found = "VK"
                    if (timed.size >= 2 || source == 1) return@LaunchedEffect
                }
            }
            if (raw.isBlank() && (source == 1 || source == 0 && (t.local || !m.flag("providers"))))
                return@LaunchedEffect
            val result =
                if (raw != "") null
                else
                    m.request(
                            "words",
                            "choice" to source,
                            "artist" to t.artist,
                            "title" to t.title,
                            "length" to t.duration,
                            "plain" to rows.isNotEmpty(),
                        )
                        .optJSONArray("found")
            val text = if (raw != "") raw else result?.optString(1) ?: return@LaunchedEffect
            found = if (result != null) sources[result.getInt(0)] else "Файл"
            val cues =
                m.request("parse", "text" to text)
                    .rows("lines")
                    .map {
                        Line(
                            it.s("text"),
                            if (it.isNull("start")) -1 else (it.optDouble("start") * 1000).toLong(),
                            (it.optDouble("end", 0.0) * 1000).toLong(),
                            marks =
                                it.optJSONObject("anchors")
                                    ?.let { anchors ->
                                        anchors.keys().asSequence().associate { key ->
                                            key.toInt() to (anchors.getDouble(key) * 1000).toLong()
                                        }
                                    }
                                    .orEmpty(),
                        )
                    }
                    .filter { it.text.isNotBlank() }
            rows =
                if (cues.count { it.start >= 0 } > 1) withGaps(splitLyricLines(cues.filter { it.start >= 0 }))
                else estimateTiming(cues, t.duration * 1000L)
        } catch (_: ApiError) {} finally {
            busy = false
        }
    }
    val list = rememberLazyListState()
    val focus = m.value("lyricsFocus", .36f)
    val timed = rows.size > 1 && rows.first().start >= 0
    val index by
        remember(rows, timed) {
            derivedStateOf {
                val time = Deck.pos + (offset * 1000).toLong()
                if (timed) rows.indexOfLast { it.start <= time }.coerceAtLeast(0) else -1
            }
        }
    val speed = ms
    var height by remember { mutableIntStateOf(0) }
    LaunchedEffect(index, height, rows, focus) {
        if (index >= 0 && height > 0) {
            if (speed > 0) list.animateScrollToItem(index, -(height * focus).toInt())
            else list.scrollToItem(index, -(height * focus).toInt())
        }
    }
    Column(Modifier.fillMaxSize()) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            TextButton({ menu = true }) { T(found.ifEmpty { "Источник" } + "  ⌄", 14, true) }
            DropdownMenu(
                menu, { menu = false },
                containerColor = panelColor,
                shape = round(18),
            ) {
                T("Источник текста", 13, true, dim, Modifier.padding(horizontal = 16.dp, vertical = 8.dp))
                sources.forEachIndexed { i, s ->
                    DropdownMenuItem(
                        text = { T(s, color = if (i == source) accent else W) },
                        trailingIcon = { if (i == source) Icon(I.Check, null, tint = accent) },
                        onClick = {
                            menu = false
                            raw = ""
                            m.prefs.edit().remove(lyricKey).apply()
                            source = i
                        },
                    )
                }
            }
            Spacer(Modifier.weight(1f))
            if (timed) {
                Btn(I.Remove, "Раньше", size = 18) {
                    offset = (offset - 0.1f).coerceAtLeast(-99f)
                    m.set("offset" + t.key, offset)
                }
                T(
                    "%+.1f".format(offset),
                    13,
                    m =
                        Modifier.clickable {
                            offset = 0f
                            m.set("offset" + t.key, 0f)
                        },
                )
                Btn(I.Add, "Позже", size = 18) {
                    offset = (offset + 0.1f).coerceAtMost(99f)
                    m.set("offset" + t.key, offset)
                }
            }
        }
        if (rows.isEmpty())
            Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                if (busy) OrbitLoader(Modifier.size(34.dp)) else T("Текст не найден", color = dim)
            }
        else
            LazyColumn(
                Modifier.fillMaxSize().onSizeChanged { height = it.height },
                state = list,
                contentPadding = PaddingValues(bottom = 260.dp),
            ) {
                itemsIndexed(rows) { i, line ->
                    val distance = if (!timed) 0 else abs(i - index)
                    val opacity =
                        animateFloatAsState(
                            if (!timed || distance == 0) 1f
                            else if (distance == 1) 0.64f else 0.39f,
                            tween(speed),
                        )
                    val blur by
                        animateFloatAsState(
                            if (motion && wide && m.flag("lyricsBlur", false)) min(distance, 3) * 0.65f
                            else 0f,
                            tween(speed),
                        )
                    val size = m.value("lyricsSize", 25f).toInt()
                    androidx.compose.animation.AnimatedVisibility(
                        !line.gap || i == index,
                        enter = fadeIn(tween(speed)),
                        exit = fadeOut(tween(speed)),
                    ) {
                        Box(
                            Modifier.fillMaxWidth()
                                .graphicsLayer { alpha = opacity.value }
                                .blur(blur.dp)
                                .clickable(enabled = timed) {
                                    Deck.seek(line.start - (offset * 1000).toLong())
                                }
                                .padding(horizontal = 10.dp, vertical = 11.dp)
                                .heightIn(min = (size * 1.25f).dp),
                            contentAlignment = Alignment.CenterStart,
                        ) {
                            if (line.gap) {

                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                                ) {
                                    repeat(3) { k ->
                                        val pulse =
                                            animateFloatAsState(
                                                if (motion)
                                                    (1 + .35 * sin(Deck.pos / 180.0 - k)).toFloat()
                                                else 1f,
                                                tween(if (motion) 125 else 0, easing = LinearEasing),
                                            )
                                        Box(
                                            Modifier.size(7.dp)
                                                .graphicsLayer {
                                                    scaleX = pulse.value
                                                    scaleY = pulse.value
                                                }
                                                .background(W, CircleShape)
                                        )
                                    }
                                }
                            } else {
                                val next =
                                    line.end.takeIf { it > line.start }
                                        ?: rows.getOrNull(i + 1)?.start
                                        ?: Deck.length
                                SingingLine(line, i == index, next, offset, size)
                            }
                        }
                    }
                }
            }
    }
}

@Composable
private fun SingingLine(line: Line, active: Boolean, until: Long, offset: Float, size: Int) {
    val follow = active && M.flag("karaoke")
    val glow = active && M.flag("glow")
    val centered = M.flag("lyricsCenter", false)
    val ratio = if (follow) line.progress(Deck.pos + (offset * 1000).toLong(), until) else 1f
    // Start each active line at its own current position. Never animate from the
    // fully lit inactive state when playback enters a new line.
    val progress = key(line, follow) {
        animateFloatAsState(ratio, tween(if (motion && follow) 120 else 0, easing = LinearEasing))
    }
    var layout by remember(line) { mutableStateOf<TextLayoutResult?>(null) }
    val style =
        TextStyle(
            fontFamily = font,
            fontWeight = FontWeight.Bold,
            fontSize = size.sp,
            lineHeight = (size * 1.25f).sp,
            textAlign = if (centered) TextAlign.Center else TextAlign.Start,
        )
    val sung = lerp(accent, W, .25f)
    val highlight = if (glow || active) Shadow(accent.copy(.35f), Offset.Zero, 5f) else null
    Box(Modifier.fillMaxWidth()) {
        Text(
            line.text,
            Modifier.fillMaxWidth(),
            color =
                if (follow) W.copy(.42f)
                else if (active) sung
                else W,
            style = style.copy(shadow = if (!follow) highlight else null),
            onTextLayout = { layout = it },
        )
        if (follow)
            Text(
                line.text,
                Modifier.fillMaxWidth().drawWithContent {
                    val l = layout ?: return@drawWithContent
                    val count = line.boundaries.lastIndex
                    if (count <= 0) return@drawWithContent
                    val amount = progress.value * count
                    val i = amount.toInt().coerceIn(0, count - 1)
                    val char = line.boundaries[i]
                    val row = l.getLineForOffset(char)
                    val bounds = l.getBoundingBox(char)
                    val x = bounds.left + bounds.width * (amount - i)
                    val top = l.getLineTop(row)
                    if (row > 0) clipRect(bottom = top) { this@drawWithContent.drawContent() }
                    clipRect(
                        left = -24f,
                        top = if (row == 0) -24f else top,
                        right = if (amount >= count) this.size.width + 24f else x,
                        bottom = l.getLineBottom(row) + 8f,
                    ) {
                        this@drawWithContent.drawContent()
                    }
                },
                color = sung,
                style = style.copy(shadow = highlight),
            )
    }
}

@Composable
fun QueuePanel() {
    val list = rememberLazyListState(Deck.engine?.currentMediaItemIndex?.coerceAtLeast(0) ?: 0)
    var index by remember { mutableIntStateOf(-1) }
    var top by remember { mutableFloatStateOf(0f) }
    var touch by remember { mutableFloatStateOf(0f) }
    fun reorder() {
        if (index < 0) return
        val rows = list.layoutInfo.visibleItemsInfo
        val current = rows.find { it.index == index } ?: return
        val y = top + current.size / 2
        val dest = rows.firstOrNull { y >= it.offset && y < it.offset + it.size } ?: return
        if (dest.index != index) {
            Deck.move(index, dest.index)
            index = dest.index
        }
    }
    LaunchedEffect(index) {
        while (index >= 0) {
            withFrameNanos {}
            val d =
                when {
                    touch < 90f -> -12f
                    touch > list.layoutInfo.viewportEndOffset - 90f -> 12f
                    else -> 0f
                }
            if (d != 0f) {
                list.scrollBy(d)
                reorder()
            }
        }
    }
    LazyColumn(
        Modifier.fillMaxSize().pointerInput(list) {
            detectDragGesturesAfterLongPress(
                onDragStart = { pos ->
                    val r =
                        list.layoutInfo.visibleItemsInfo.find {
                            pos.y >= it.offset && pos.y < it.offset + it.size
                        }
                    if (r != null) {
                        index = r.index
                        top = r.offset.toFloat()
                        touch = pos.y
                    }
                },
                onDragCancel = { index = -1 },
                onDragEnd = { index = -1 },
            ) { change, d ->
                change.consume()
                top += d.y
                touch = change.position.y
                reorder()
            }
        },
        state = list,
    ) {
        itemsIndexed(Deck.queue) { i, t ->
            Box(
                Modifier.zIndex(if (index == i) 1f else 0f)
                    .graphicsLayer {
                        translationY =
                            if (i == index)
                                top -
                                    (list.layoutInfo.visibleItemsInfo
                                        .firstOrNull { it.index == i }
                                        ?.offset ?: 0)
                            else 0f
                    }
                    .background(if (index == i) panelColor else Color.Transparent)
            ) {
                TrackRow(t, i) {
                    Deck.engine?.seekToDefaultPosition(i)
                    Deck.engine?.play()
                }
            }
        }
    }
}
