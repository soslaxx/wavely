package ru.soslaxx.wavely

import android.content.*
import androidx.activity.compose.*
import androidx.compose.animation.*
import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.*
import androidx.compose.foundation.lazy.grid.*
import androidx.compose.foundation.shape.*
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.*
import androidx.compose.ui.graphics.*
import androidx.compose.ui.platform.*
import androidx.compose.ui.text.*
import androidx.compose.ui.text.font.*
import androidx.compose.ui.text.style.*
import androidx.compose.ui.unit.*
import kotlin.math.*
import kotlinx.coroutines.*
import org.json.*

val genreNames =
    mapOf(
        0 to "Все",
        1 to "Рок",
        2 to "Поп",
        3 to "Рэп и хип-хоп",
        4 to "Лёгкая музыка",
        5 to "Хаус и танцевальная",
        6 to "Инструментальная",
        7 to "Метал",
        8 to "Дабстеп",
        10 to "Драм-н-бейс",
        11 to "Транс",
        12 to "Шансон",
        13 to "Этническая",
        14 to "Акустика и вокал",
        15 to "Регги",
        16 to "Классика",
        17 to "Инди-поп",
        18 to "Другое",
        19 to "Речь",
        21 to "Альтернатива",
        22 to "Электропоп и диско",
        1001 to "Джаз и блюз",
    )

fun countLabel(n: Int): String {
    val word =
        when {
            n % 100 in 11..14 -> "треков"
            n % 10 == 1 -> "трек"
            n % 10 in 2..4 -> "трека"
            else -> "треков"
        }
    return "$n $word"
}

@Composable
fun CompactSearch(query: String, hint: String, change: (String) -> Unit) {
    Row(
        Modifier.fillMaxWidth()
            .height(42.dp)
            .clip(round(12))
            .background(W.copy(alpha = 0.11f).compositeOver(bg))
            .padding(horizontal = 11.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(I.Search, null, Modifier.size(20.dp), tint = dim)
        Spacer(Modifier.width(8.dp))
        androidx.compose.foundation.text.BasicTextField(
            query,
            change,
            Modifier.weight(1f),
            singleLine = true,
            textStyle = TextStyle(color = W, fontFamily = font, fontSize = 15.sp),
            cursorBrush = SolidColor(accent),
            decorationBox = { inner ->
                if (query.isEmpty()) T(hint, 15, color = dim)
                inner()
            },
        )
        if (query != "") Btn(I.Close, "Очистить", dim, 18) { change("") }
    }
}

@Composable
fun Strip(names: List<String>, selected: Int, select: (Int) -> Unit) {
    val list = rememberLazyListState()
    val duration = ms
    LaunchedEffect(selected) {
        if (selected >= 0 && names.size > 3) {
            if (duration > 0) list.animateScrollToItem((selected - 1).coerceAtLeast(0))
            else list.scrollToItem(selected)
        }
    }
    LazyRow(
        Modifier.fillMaxWidth().padding(vertical = 4.dp),
        state = list,
        contentPadding = PaddingValues(horizontal = 4.dp),
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        itemsIndexed(names) { i, name ->
            val on = i == selected
            val color by
                animateColorAsState(
                    if (on) accent.copy(.16f) else Color.Transparent,
                    tween(duration),
                )
            T(
                name,
                14,
                true,
                if (on) accent else dim,
                Modifier.clip(round(10))
                    .background(color)
                    .clickable { select(i) }
                    .padding(horizontal = 12.dp, vertical = 10.dp),
            )
        }
    }
}

@Composable
fun GlobalSearch() {
    val m = M
    val c = LocalContext.current
    val query = m.query.trim()
    val cats =
        if (m.local) listOf("Моя музыка")
        else listOf("Всё", "Треки", "Артисты", "Альбомы", "Плейлисты", "Моя музыка", "Клипы")
    var tab by remember { mutableIntStateOf(0) }
    val local = m.local || tab == 5
    val feedKey = "search$query"
    val data = m.feeds[feedKey] ?: J()
    var busy by remember(query) { mutableStateOf(false) }
    var error by remember(query) { mutableStateOf("") }
    val localRows =
        remember(m.library, query) {
            m.library.filter { it.title.contains(query, true) || it.artist.contains(query, true) }
        }
    LaunchedEffect(query, local) {
        if (query.isBlank() || local || m.feeds[feedKey] != null) return@LaunchedEffect
        busy = true
        try {
            delay(340)
            coroutineScope {
                val clips = async {
                    runCatching { m.request("section", "key" to "clips:$query") }.getOrNull()
                }
                val main = m.request("search", "key" to query)
                m.feeds[feedKey] = main
                busy = false
                val v = clips.await()
                if (v != null)
                    m.feeds[feedKey] =
                        J(main.toString())
                            .put("blocks", JSONArray(main.rows("blocks") + v.rows("blocks")))
            }
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            error = e.hint()
        } finally {
            busy = false
        }
    }
    Column(Modifier.fillMaxSize()) {
        Box(Modifier.padding(horizontal = 14.dp, vertical = 6.dp)) {
            CompactSearch(m.query, "Треки, артисты и альбомы") { m.query = it }
        }
        if (!m.local) Strip(cats, tab) { tab = it }
        val rows =
            remember(data, localRows, local) {
                if (local) localRows
                else
                    (data.songs() + data.rows("blocks").flatMap { it.songs() }).distinctBy {
                        it.key
                    }
            }
        if (busy)
            Box(Modifier.fillMaxWidth().padding(vertical = 8.dp), contentAlignment = Alignment.Center) {
                OrbitLoader(Modifier.size(28.dp))
            }
        val groups = listOf("", "audios", "artists", "albums", "playlists", "", "videos")
        val state = key(query, tab) { rememberLazyListState() }
        LazyColumn(Modifier.fillMaxSize(), state = state) {
            if (local)
                itemsIndexed(rows) { i, t -> TrackRow(t) { Deck.play(rows, i, "Моя музыка") } }
            else if (query == "") {
                item { Rail("Недавно слушали", m.history.take(12)) }
                item { Rail("Популярное", m.feeds["Популярное"]?.songs().orEmpty().take(20)) }
            } else {
                if (tab == 0 || tab == 2)
                    feedBlocks(m, data, c, category = "artists", feed = feedKey)
                if ((tab == 0 || tab == 1) && rows.isNotEmpty()) {
                    item { Header("Треки") { tab = 1 } }
                    itemsIndexed(if (tab == 0) rows.take(5) else rows) { i, t ->
                        TrackRow(t) { Deck.play(rows, i, "Поиск · $query") }
                    }
                    if (tab == 1 && rows.size >= 100)
                        item {
                            Chip("Ещё треки") {
                                m.runTask("more:$query") {
                                    val next =
                                        m.request("more", "key" to query, "offset" to rows.size)
                                    m.feeds[feedKey] =
                                        J(data.toString())
                                            .put(
                                                "audios",
                                                JSONArray(data.rows("audios") + next.rows("audios")),
                                            )
                                }
                            }
                        }
                }
                if (tab == 0) feedBlocks(m, data, c, onlyArtists = false, feed = feedKey)
                else if (tab > 2)
                    feedBlocks(m, data, c, category = groups[tab], feed = feedKey)
                if (error != "")
                    item { T(error, color = dim, m = Modifier.padding(18.dp), lines = 3) }
                if (
                    !busy &&
                        data.length() > 0 &&
                        (if (tab == 0)
                            rows.isEmpty() &&
                                data.rows("blocks").isEmpty() &&
                                data.rows("artists").isEmpty()
                        else
                            (data.rows("blocks") + data).all {
                                it.rows(if (tab == 6) "links" else groups[tab]).isEmpty()
                            })
                )
                    item {
                        T(
                            "Ничего не найдено — попробуйте другую орбиту поиска",
                            color = dim,
                            m = Modifier.padding(18.dp),
                            lines = 2,
                        )
                    }
            }
        }
    }
}
