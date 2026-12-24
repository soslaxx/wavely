package ru.soslaxx.wavely

import android.content.*
import androidx.activity.compose.*
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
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
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.*
import androidx.compose.ui.text.*
import androidx.compose.ui.text.font.*
import androidx.compose.ui.text.style.*
import androidx.compose.ui.unit.*
import kotlin.math.*
import kotlinx.coroutines.*
import org.json.*

@Composable
fun Header(text: String, action: (() -> Unit)? = null) {
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 18.dp).padding(top = 20.dp, bottom = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        T(text, 21, true, m = Modifier.weight(1f))
        if (action != null)
            Icon(
                I.ChevronRight,
                "Все",
                Modifier.size(28.dp)
                    .clip(CircleShape)
                    .background(glass)
                    .clickable(onClick = action),
                tint = dim,
            )
    }
}

@Composable
fun Top(title: String, root: Boolean = false) {
    val m = M
    Row(
        Modifier.fillMaxWidth().statusBarsPadding().padding(horizontal = 8.dp, vertical = 5.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (root)
            Art(
                m.profile?.s("photo").orEmpty(),
                Modifier.padding(horizontal = 10.dp).size(32.dp).clickable { m.go("Профиль") },
                true,
            )
        else Btn(I.ArrowBack, "Назад") { m.back() }
        T(title, 21, true, m = Modifier.weight(1f).clickable(enabled = root) { m.go("Профиль") })
        if (title != "Поиск") Btn(I.Search, "Поиск") { m.go("Поиск") }
        Btn(if (root) I.QueueMusic else I.Settings, if (root) "Очередь" else "Настройки") {
            if (root && Deck.current != null) {
                m.full = true
                m.pane = 1
            } else m.go("Настройки")
        }
    }
}

@Composable
fun Hero(small: Boolean = false) {
    val m = M
    val isMix = Deck.source.startsWith("VK Микс") && Deck.current != null

    Box(
        Modifier.fillMaxWidth()
            .height(if (small) 182.dp else if (wide) 368.dp else 350.dp)
            .clip(RoundedCornerShape(bottomStart = 22.dp, bottomEnd = 22.dp))
    ) {
        Wave(Modifier.fillMaxSize(), small)
        if (!small) Top(m.profile?.s("first_name").orEmpty().ifEmpty { "Wavely" }, true)
        Column(
            Modifier.align(Alignment.Center).offset(y = if (small) 0.dp else 29.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Box(
                Modifier.size(if (small) 48.dp else 60.dp)
                    .clip(CircleShape)
                    .background(W)
                    .clickable { if (isMix) Deck.toggle() else m.mix() },
                contentAlignment = Alignment.Center,
            ) {
                if (m.loading["mix"] == true) OrbitLoader(Modifier.size(25.dp), Color.Black)
                else
                    Icon(
                        if (isMix && Deck.playing) I.Pause else I.PlayArrow,
                        "Играть",
                        Modifier.size(38.dp),
                        Color.Black,
                    )
            }
            T(
                if (small) "Микс по моей музыке" else "Слушать VK Микс",
                if (small) 21 else 25,
                true,
                m = Modifier.padding(top = 10.dp),
            )
            T(
                "Музыкальные рекомендации для вас",
                14,
                color = W.copy(.84f),
                m = Modifier.padding(top = 3.dp),
            )
            if (!small) {
                Spacer(Modifier.height(12.dp))
                Chip("Настроить", I.Tune) { m.tune() }
            }
        }
    }
}

@Composable
fun TrackRow(t: Song, index: Int = -1, click: () -> Unit) {
    val m = M
    val active = t.key == Deck.current?.key
    val size = if (m.flag("compact", false)) 42 else m.value("rowSize", 48f).toInt()
    Row(
        Modifier.fillMaxWidth()
            .clip(round(10))
            .background(if (active) glass else Color.Transparent)
            .clickable(onClick = click)
            .padding(start = 12.dp, end = 2.dp, top = 6.dp, bottom = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(contentAlignment = Alignment.Center) {
            Art(t.art, Modifier.size(size.dp))
            if (active) Bars()
        }
        Column(Modifier.weight(1f).padding(horizontal = 11.dp)) {
            T(t.title, 15, true, if (active) accent else W)
            T(t.artist, 13, color = dim, m = Modifier.padding(top = 3.dp))
        }
        if (index >= 0) {
            Btn(I.KeyboardArrowUp, "Выше") { Deck.move(index, index - 1) }
            Btn(I.KeyboardArrowDown, "Ниже") { Deck.move(index, index + 1) }
            Btn(I.Close, "Убрать") { Deck.remove(index) }
        } else {
            if (m.flag("showDuration") && t.duration > 0)
                T(seconds(t.duration.toLong()), 12, color = dim)
            Btn(I.MoreVert, "Ещё", dim, 21) {
                m.focus = t
                m.modal = "track"
            }
        }
    }
}

@Composable
fun Bars() {
    val phase =
        if (Deck.playing && motion)
            rememberInfiniteTransition()
                .animateFloat(0f, 6.283f, infiniteRepeatable(tween(1100, easing = LinearEasing)))
                .value
        else 0f
    Row(
        Modifier.size(37.dp).clip(CircleShape).background(Color.Black.copy(.44f)),
        horizontalArrangement = Arrangement.spacedBy(3.dp, Alignment.CenterHorizontally),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        repeat(4) {
            Box(Modifier.width(3.dp).height((12 + 7 * sin(phase + it * 2)).dp).background(W, pill))
        }
    }
}

@Composable
fun CardArt(
    url: String,
    title: String,
    sub: String,
    circle: Boolean = false,
    video: Boolean = false,
    click: () -> Unit,
) {
    val size = M.value("card", if (wide) 158f else 132f)
    Column(Modifier.width(if (video) 235.dp else size.dp).clickable(onClick = click)) {
        Art(url, Modifier.fillMaxWidth().aspectRatio(if (video) 1.78f else 1f), circle)
        T(title, 15, true, m = Modifier.padding(top = 7.dp))
        if (sub.isNotBlank()) T(sub, 13, color = dim, m = Modifier.padding(top = 3.dp))
    }
}

@Composable
fun Rail(title: String, rows: List<Song>, all: (() -> Unit)? = null) {
    if (rows.isEmpty()) return
    Header(title, all)
    val speed = ms
    LazyRow(
        contentPadding = PaddingValues(horizontal = 18.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        itemsIndexed(rows.distinctBy { it.key }, key = { _, t -> t.key }) { i, t ->
            Box(
                Modifier.animateItem(
                    fadeInSpec = tween(speed),
                    placementSpec = tween(speed),
                    fadeOutSpec = tween(speed),
                )
            ) {
                CardArt(t.art, t.title, t.artist) { Deck.play(rows, rows.indexOf(t), title) }
            }
        }
    }
}

fun LazyListScope.feedBlocks(
    m: Model,
    f: J,
    ctx: Context,
    artist: Boolean = false,
    onlyArtists: Boolean? = null,
    category: String? = null,
    feed: String = m.page,
) {
    val blocks = f.rows("blocks").ifEmpty { listOf(f) }
    val audios = f.songs().ifEmpty { blocks.flatMap { it.songs() }.distinctBy { it.key } }
    if (artist) {
        item {
            Rail("Популярное", audios.take(20)) {
                m.feeds["Все треки"] = obj("audios" to JSONArray(audios.map { it.raw }))
                m.go("Все треки")
            }
        }
        val local =
            m.library.filter {
                it.raw.s("artist_id") == m.page.removePrefix("artist") ||
                    it.artist.equals(m.titles[m.page], true)
            }
        item { Rail("Из моей музыки", local) }
    }
    val allBlocks = if (blocks.firstOrNull() === f) blocks else blocks + f
    val moreShown = hashSetOf<String>()
    fun LazyListScope.more(b: J) {
        val bid = b.s("id")
        if (bid.isEmpty() || b.s("next_from").isEmpty() || !moreShown.add(bid)) return
        item(key = "more:$bid") {
            Box(
                Modifier.fillMaxWidth().padding(horizontal = 18.dp, vertical = 6.dp),
                contentAlignment = Alignment.Center,
            ) {
                if (m.loading["more:$bid"] == true) OrbitLoader(Modifier.size(26.dp))
                else Chip("Показать ещё", I.ExpandMore) { m.moreBlock(feed, bid) }
            }
        }
    }
    for (k in listOf("artists", "playlists", "albums", "mixes", "links", "audios", "videos")) {
        if (category != null && k != category) continue
        if (onlyArtists != null && (k == "artists") != onlyArtists) continue
        if (k == "audios" && !artist && (m.page.startsWith("search") || m.page == "Поиск")) continue
        val seen = hashSetOf<String>()
        allBlocks.forEach { b ->
            val rows =
                b.rows(if (k == "videos") "links" else k).filter { v ->
                    (k !in listOf("links", "videos") ||
                        v.s("destination").startsWith("video:") == (k == "videos")) &&
                        seen.add(
                            v.s("owner_id") + ":" + v.s("id") + v.s("destination") + v.s("title")
                        )
                }
            if (rows.isEmpty()) return@forEach
            val title =
                b.s("title").ifEmpty {
                    when (k) {
                        "artists" -> if (artist) "Похожие артисты" else "Артисты"
                        "playlists" -> "Плейлисты"
                        "albums" -> "Альбомы и релизы"
                        "mixes" -> "Миксы"
                        "videos" -> "Музыкальные видео"
                        "audios" -> "Треки"
                        else -> "Быстрый доступ"
                    }
                }
            if (k == "links" && rows.all { it.s("destination").startsWith("friend:") }) {
                items(rows) { v ->
                    Row(
                        Modifier.fillMaxWidth()
                            .clickable { m.link(v, ctx) }
                            .padding(horizontal = 16.dp, vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Art(v.s("image"), Modifier.size(49.dp), true)
                        T(
                            v.s("title"),
                            16,
                            true,
                            m = Modifier.weight(1f).padding(horizontal = 14.dp),
                        )
                        Icon(I.ChevronRight, null, tint = dim)
                    }
                }
            } else if (k == "audios") {
                if (!artist || b !== f) {
                    item {
                        val bid = b.s("id")
                        Rail(
                            title,
                            rows.map(::Song),
                            if (bid.isNotEmpty() && b.s("next_from") != "")
                                ({
                                    m.feed(
                                        "sectionmore:$bid",
                                        "section",
                                        obj("key" to "more:$bid"),
                                        title,
                                    )
                                })
                            else null,
                        )
                    }
                    more(b)
                }
            } else {
                item {
                    Header(title)
                    LazyRow(
                        contentPadding = PaddingValues(horizontal = 18.dp),
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        items(rows) { v ->
                            when (k) {
                                "artists" ->
                                    CardArt(v.s("photo_url"), v.s("name"), "", true) {
                                        m.artist(v.s("id"), v.s("name"))
                                    }
                                "playlists",
                                "albums" -> Album(v)
                                "mixes" ->
                                    Chip(v.s("description").ifEmpty { "VK Микс" }, I.GraphicEq) {
                                        m.mix(key = v.s("id"))
                                    }
                                else ->
                                    CardArt(
                                        v.s("image"),
                                        v.s("title"),
                                        v.s("subtitle"),
                                        video = k == "videos",
                                    ) {
                                        m.link(v, ctx)
                                    }
                            }
                        }
                    }
                }
                more(b)
            }
        }
    }
}

fun Model.link(v: J, c: Context) {
    val url = v.s("destination").removePrefix("video:")
    if (url.startsWith("friend:") || url.startsWith("peer:")) {
        feed("section$url", "section", obj("key" to url), v.s("title"))
        return
    }
    when (v.s("title").lowercase()) {
        "мои треки",
        "моя музыка" -> go("Мои треки")
        "недавнее",
        "недавно слушали" -> go("Недавнее")
        else ->
            runTask("link") {
                val data = request("link", "url" to url)
                when {
                    data.optBoolean("player") -> {
                        Deck.engine?.pause()
                        videoTitle = v.s("title")
                        video = url
                    }
                    data.has("album") && !data.isNull("album") ->
                        playlist(data.getJSONObject("album"))
                    data.s("artist") != "" -> artist(data.s("artist"), v.s("title"))
                    data.s("route").isNotEmpty() ->
                        feed("section$url", "section", obj("key" to data.s("route")), v.s("title"))
                    url.startsWith("https://") -> c.open(url)
                    else -> search(v.s("title"))
                }
            }
    }
}

@Composable
fun Album(v: J) {
    val m = M
    CardArt(
        v.s("cover_url"),
        v.s("title").takeUnless { it == "unnamed" || it.isBlank() }
            ?: v.s("artists").ifBlank { "Плейлист" },
        v.s("artists").ifEmpty {
            if (v.optInt("count") > 0) "${v.optInt("count")} треков" else v.s("description")
        },
    ) {
        m.playlist(v)
    }
}

@Composable
fun GroupRow(icon: ImageVector, text: String, sub: String = "", action: () -> Unit) {
    Row(
        Modifier.fillMaxWidth()
            .clip(round(12))
            .clickable(onClick = action)
            .padding(horizontal = 16.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(icon, null, tint = accent)
        Column(Modifier.padding(horizontal = 15.dp).weight(1f)) {
            T(text, 15, true)
            if (sub != "") T(sub, 13, color = dim)
        }
        Icon(I.ChevronRight, null, tint = dim)
    }
}

@Composable
fun Page(page: String) {
    val m = M
    val ctx = LocalContext.current
    val home = page == "Главная"
    val root = page in m.categories
    val name = m.titles[page] ?: page
    val section = if (page == "Обзор" && m.browseId != "") "tab:" + m.browseId else page
    val f = m.feeds[section] ?: remember(section) { J() }
    val album = f.optJSONObject("playlist")
    val search = page.startsWith("search")
    val artist = page.startsWith("artist")
    val tablet = wide
    val picker =
        rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) {
            m.import(it)
        }
    var filter by remember(page) { mutableStateOf("") }
    var sort by remember(page) { mutableIntStateOf(0) }
    var downloaded by remember(page) { mutableStateOf(false) }
    var genre by remember(page) { mutableIntStateOf(0) }
    val songs =
        remember(page, f, m.library, m.history, m.offline, downloaded) {
            when (page) {
                "Мои треки" ->
                    if (downloaded) m.library.filter { it.key in Deck.offlineKeys } else m.library
                "Недавнее" -> m.history
                "Скачанное" -> m.offline
                else ->
                    if (
                        search ||
                            album != null ||
                            page == "Все треки" ||
                            page == "Для вас" ||
                            f.rows("blocks").isEmpty() && f.rows("audios").isNotEmpty()
                    )
                        f.songs()
                    else emptyList()
            }
        }
    val rows =
        remember(songs, filter, sort, genre) {
            val list =
                songs.filter {
                    (genre == 0 || it.raw.optInt("genre_id") == genre) &&
                        (it.title.contains(filter, true) || it.artist.contains(filter, true))
                }
            when (sort) {
                1 -> list.sortedBy { it.title.lowercase() }
                2 -> list.sortedBy { it.artist.lowercase() }
                else -> list
            }
        }
    Column(Modifier.fillMaxSize()) {
        if (!home) Top(name, root)
        if (page == "Обзор") {
            val tabs =
                (listOf(
                        obj("id" to "", "title" to "Обзор"),
                        obj("id" to "for-you", "title" to "Для вас"),
                    ) + m.sections)
                    .distinctBy { it.s("title").trim().lowercase() }
            Strip(tabs.map { it.s("title") }, tabs.indexOfFirst { it.s("id") == m.browseId }) {
                m.browse(tabs[it].s("id"))
            }
        }
        if (!home && m.loading[section] == true)
            Box(Modifier.fillMaxWidth().padding(vertical = 8.dp), contentAlignment = Alignment.Center) {
                OrbitLoader(Modifier.size(28.dp))
            }
        when (page) {
            "Настройки" -> Settings()
            "Плейлисты",
            "Мои плейлисты",
            "Альбомы",
            "Артисты" -> Collections(page)
            "Поиск" -> GlobalSearch()
            else ->
                LazyColumn(
                    Modifier.fillMaxSize(),
                    state = key(section) { rememberLazyListState() },
                    contentPadding = PaddingValues(bottom = 36.dp),
                ) {
                    if (home) {
                        if (m.flag("hero")) item("hero") { Hero() }
                        else item { Top("Wavely", true) }
                        m.homeOrder.forEach { slot ->
                            if (m.flag("section$slot"))
                                when (slot) {
                                    "Недавнее" ->
                                        item("recent") {
                                            Rail("Недавно слушали", m.history.take(20)) {
                                                m.go("Недавнее")
                                            }
                                        }
                                    "Мои треки" ->
                                        item("tracks") {
                                            Rail("Мои треки", m.library.take(20)) {
                                                m.go("Мои треки")
                                            }
                                        }
                                    "Каталог VK" -> feedBlocks(m, m.home, ctx, feed = section)
                                    "Для вас",
                                    "Популярное" ->
                                        item {
                                            Rail(slot, m.feeds[slot]?.songs().orEmpty().take(18)) {
                                                m.go(slot)
                                            }
                                        }
                                    "Скачанное" ->
                                        item { Rail(slot, m.offline.take(18)) { m.go(slot) } }
                                    "Мои артисты" ->
                                        if (m.library.isNotEmpty())
                                            item {
                                                Header(slot) { m.go("Артисты") }
                                                LazyRow(
                                                    contentPadding =
                                                        PaddingValues(horizontal = 18.dp),
                                                    horizontalArrangement =
                                                        Arrangement.spacedBy(12.dp),
                                                ) {
                                                    items(
                                                        m.library.distinctBy { it.artist }.take(15)
                                                    ) { t ->
                                                        CardArt(t.art, t.artist, "", true) {
                                                            m.artist(t.raw.s("artist_id"), t.artist)
                                                        }
                                                    }
                                                }
                                            }
                                    "Альбомы из истории" -> {
                                        val albums =
                                            m.history
                                                .filter { it.raw.optLong("album_id") != 0L }
                                                .distinctBy { it.raw.s("album_id") }
                                                .take(16)
                                        if (albums.isNotEmpty())
                                            item {
                                                Header(slot)
                                                LazyRow(
                                                    contentPadding =
                                                        PaddingValues(horizontal = 18.dp),
                                                    horizontalArrangement =
                                                        Arrangement.spacedBy(12.dp),
                                                ) {
                                                    items(albums) { t ->
                                                        Album(
                                                            obj(
                                                                "title" to t.raw.s("album_title"),
                                                                "id" to t.raw.optLong("album_id"),
                                                                "owner_id" to
                                                                    t.raw.optLong("album_owner_id"),
                                                                "cover_url" to t.art,
                                                                "artists" to t.artist,
                                                            )
                                                        )
                                                    }
                                                }
                                            }
                                    }
                                    "Плейлисты" ->
                                        if (m.owned.isNotEmpty())
                                            item("playlists") {
                                                Header("Мои плейлисты") { m.go("Мои плейлисты") }
                                                LazyRow(
                                                    contentPadding =
                                                        PaddingValues(horizontal = 18.dp),
                                                    horizontalArrangement =
                                                        Arrangement.spacedBy(12.dp),
                                                ) {
                                                    items(m.owned) { Album(it) }
                                                }
                                            }
                                }
                        }
                    } else if (page == "Профиль" || page == "Моя музыка") {
                        if (page == "Профиль")
                            item {
                                Column(
                                    Modifier.fillMaxWidth()
                                        .background(
                                            Brush.verticalGradient(
                                                listOf(Color.Transparent, accent.copy(.12f))
                                            )
                                        )
                                        .padding(18.dp),
                                    horizontalAlignment = Alignment.CenterHorizontally,
                                ) {
                                    Art(
                                        m.profile?.s("photo").orEmpty(),
                                        Modifier.size(102.dp),
                                        true,
                                    )
                                    T(
                                        if (m.local) "На устройстве"
                                        else
                                            m.profile
                                                ?.let {
                                                    it.s("first_name") + " " + it.s("last_name")
                                                }
                                                .orEmpty(),
                                        22,
                                        true,
                                        m = Modifier.padding(vertical = 12.dp),
                                    )
                                    Chip(
                                        "Сменить аккаунт",
                                        I.SwitchAccount,
                                        mod = Modifier.fillMaxWidth(),
                                    ) {
                                        m.modal = "accounts"
                                    }
                                }
                                GroupRow(
                                    I.Settings,
                                    "Настройки приложения",
                                    "Оформление, звук и тексты",
                                ) {
                                    m.go("Настройки")
                                }
                                if (!m.local) GroupRow(I.Tune, "Настроить VK Микс") { m.tune() }
                            }
                        else {
                            if (m.local)
                                item {
                                    Column(
                                        Modifier.padding(16.dp),
                                        verticalArrangement = Arrangement.spacedBy(10.dp),
                                    ) {
                                        Chip(
                                            "Выбрать музыку",
                                            I.AudioFile,
                                            true,
                                            Modifier.fillMaxWidth(),
                                        ) {
                                            picker.launch(arrayOf("audio/*"))
                                        }
                                        Chip("Войти в VK", I.Login, mod = Modifier.fillMaxWidth()) {
                                            m.login = true
                                        }
                                    }
                                }
                            item {
                                Column(
                                    Modifier.clickable { m.go("Мои треки") }.padding(bottom = 6.dp)
                                ) {
                                    Header("Мои треки") { m.go("Мои треки") }
                                    T(
                                        countLabel(m.library.size),
                                        13,
                                        color = dim,
                                        m = Modifier.padding(start = 18.dp),
                                    )
                                }
                            }
                            item {
                                LazyRow {
                                    items(m.library.take(15).chunked(3)) { batch ->
                                        Column(Modifier.width(if (tablet) 330.dp else 290.dp)) {
                                            batch.forEach { t ->
                                                TrackRow(t) {
                                                    Deck.play(
                                                        m.library,
                                                        m.library.indexOf(t),
                                                        "Мои треки",
                                                    )
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            if (!m.local) item { Hero(true) }
                            item {
                                GroupRow(I.History, "Недавнее") { m.go("Недавнее") }
                                if (!m.local) {
                                    GroupRow(I.LibraryMusic, "Мои плейлисты") {
                                        m.go("Мои плейлисты")
                                    }
                                    GroupRow(I.QueueMusic, "Плейлисты") { m.go("Плейлисты") }
                                    GroupRow(I.Album, "Альбомы") { m.go("Альбомы") }
                                    GroupRow(I.Mic, "Артисты") { m.go("Артисты") }
                                    GroupRow(I.Download, "Скачанное") { m.go("Скачанное") }
                                }
                                GroupRow(I.Settings, "Настройки") { m.go("Настройки") }
                            }
                        }
                    } else {
                        if (album != null || artist)
                            item {
                                val info =
                                    album
                                        ?: f.rows("artists").firstOrNull {
                                            it.s("id") == page.removePrefix("artist")
                                        }
                                        ?: J()
                                Column(
                                    Modifier.fillMaxWidth()
                                        .background(
                                            Brush.verticalGradient(
                                                listOf(accent.copy(.23f), Color.Transparent)
                                            )
                                        )
                                        .padding(18.dp),
                                    horizontalAlignment = Alignment.CenterHorizontally,
                                ) {
                                    Art(
                                        info.s(if (artist) "photo_url" else "cover_url"),
                                        Modifier.size(174.dp),
                                        artist,
                                    )
                                    T(
                                        info.s("title").ifBlank { name },
                                        24,
                                        true,
                                        m = Modifier.padding(top = 12.dp),
                                        lines = 2,
                                        center = true,
                                    )
                                    T(
                                        info.s(if (artist) "bio" else "description"),
                                        14,
                                        color = dim,
                                        lines = 8,
                                        center = true,
                                    )
                                    if (album != null)
                                        Chip("Действия", I.MoreHoriz) {
                                            m.selected = album
                                            m.modal = "album"
                                        }
                                    else if (info.optBoolean("can_follow"))
                                        Chip(
                                            if (info.optBoolean("is_followed")) "Отписаться"
                                            else "Подписаться",
                                            I.PersonAdd,
                                        ) {
                                            m.runTask("follow") {
                                                m.request(
                                                    if (info.optBoolean("is_followed")) "unfollow"
                                                    else "follow",
                                                    "key" to info.s("id"),
                                                )
                                                m.artist(info.s("id"), name)
                                            }
                                        }
                                }
                            }
                        if (search) feedBlocks(m, f, ctx, onlyArtists = true, feed = section)
                        if (songs.isNotEmpty() || page == "Мои треки") {
                            item {
                                Column(
                                    Modifier.padding(14.dp),
                                    verticalArrangement = Arrangement.spacedBy(10.dp),
                                ) {
                                    if (page == "Мои треки" && !m.local)
                                        Strip(
                                            listOf(
                                                "Все  " + m.library.size,
                                                "Скачанные  " + m.offline.size,
                                            ),
                                            if (downloaded) 1 else 0,
                                        ) {
                                            downloaded = it == 1
                                            genre = 0
                                        }
                                    if (page == "Мои треки" && !m.local) {
                                        Row(verticalAlignment = Alignment.CenterVertically) {
                                            Chip(if (m.loading["Мои треки"] == true) "Обновляем…" else "Обновить", I.Refresh) {
                                                m.refreshLibrary()
                                            }
                                        }
                                    }
                                    CompactSearch(filter, "Поиск по трекам") { filter = it }
                                    val tags =
                                        remember(songs) {
                                            listOf(0) +
                                                songs
                                                    .map { it.raw.optInt("genre_id") }
                                                    .filter { it > 0 }
                                                    .distinct()
                                                    .sortedByDescending { id ->
                                                        songs.count {
                                                            it.raw.optInt("genre_id") == id
                                                        }
                                                    }
                                        }
                                    if (tags.size > 1)
                                        Strip(
                                            tags.map { genreNames[it] ?: "Жанр $it" },
                                            tags.indexOf(genre),
                                        ) {
                                            genre = tags[it]
                                        }
                                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                        Chip("Перемешать", I.Shuffle, true) {
                                            Deck.play(rows.shuffled(), 0, name)
                                        }
                                        Chip(
                                            listOf("Порядок", "Название", "Артист")[sort],
                                            I.Sort,
                                        ) {
                                            sort = (sort + 1) % 3
                                        }
                                    }
                                }
                            }
                            itemsIndexed(rows) { i, t -> TrackRow(t) { Deck.play(rows, i, name) } }
                            if (search && songs.size >= 100)
                                item {
                                    Chip("Ещё треки") {
                                        m.runTask(page) {
                                            val next =
                                                m.request(
                                                    "more",
                                                    "key" to name,
                                                    "offset" to songs.size,
                                                )
                                            m.feeds[page] =
                                                J(f.toString())
                                                    .put(
                                                        "audios",
                                                        JSONArray(
                                                            f.rows("audios") + next.rows("audios")
                                                        ),
                                                    )
                                        }
                                    }
                                }
                        }
                        if (album == null && page != "Все треки" && (songs.isEmpty() || search))
                            feedBlocks(m, f, ctx, artist, if (search) false else null, feed = section)
                        if (songs.isEmpty() && f.length() == 0 && m.loading[page] != true)
                            item {
                                T(
                                    "Здесь пока пусто, как в открытом космосе",
                                    color = dim,
                                    m = Modifier.padding(24.dp),
                                    lines = 2,
                                )
                            }
                    }
                    if (f.s("next_from") != "" && !search && album == null)
                        item {
                            Chip("Загрузить ещё", I.ExpandMore, mod = Modifier.padding(16.dp)) {
                                m.more(section)
                            }
                        }
                    m.errors[section]?.let { msg ->
                        item { T(msg, color = dim, m = Modifier.padding(18.dp), lines = 4) }
                    }
                }
        }
    }
}

@Composable
fun Collections(page: String) {
    val m = M
    val items =
        remember(m.lists, m.library, m.home, page, m.pins) {
            when (page) {
                "Мои плейлисты" -> m.owned
                "Артисты" ->
                    m.library
                        .distinctBy { it.artist }
                        .map {
                            obj(
                                "name" to it.artist,
                                "id" to it.raw.s("artist_id"),
                                "photo_url" to it.art,
                            )
                        }
                "Альбомы" ->
                    m.library
                        .filter { it.raw.optLong("album_id") != 0L }
                        .distinctBy { it.raw.s("album_id") }
                        .map {
                            obj(
                                "title" to it.raw.s("album_title"),
                                "id" to it.raw.optLong("album_id"),
                                "owner_id" to it.raw.optLong("album_owner_id"),
                                "cover_url" to it.art,
                                "artists" to it.artist,
                            )
                        }
                else -> m.lists
            }.sortedByDescending { it.s("id") in m.pins }
        }
    if (page.contains("плейлист", true))
        Chip("Новый плейлист", I.Add, mod = Modifier.padding(horizontal = 15.dp)) {
            m.focus = null
            m.modal = "create"
        }
    LazyVerticalGrid(
        GridCells.Adaptive(140.dp),
        contentPadding = PaddingValues(16.dp),
        horizontalArrangement = Arrangement.spacedBy(15.dp),
        verticalArrangement = Arrangement.spacedBy(20.dp),
    ) {
        items(items) { p ->
            if (page == "Артисты")
                CardArt(p.s("photo_url"), p.s("name"), "", true) {
                    m.artist(p.s("id"), p.s("name"))
                }
            else Album(p)
        }
    }
}
