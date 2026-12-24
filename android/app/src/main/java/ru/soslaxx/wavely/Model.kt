package ru.soslaxx.wavely

import android.app.Application
import android.media.MediaMetadataRetriever
import android.net.Uri
import androidx.compose.runtime.*
import androidx.lifecycle.*
import java.io.File
import java.net.URL
import kotlinx.coroutines.*
import org.json.*

class Model(app: Application) : AndroidViewModel(app) {
    val api = Deck.api
    val prefs = api.prefs
    var users by mutableStateOf(JSONArray(prefs.getString("users", "[]")).rows())
    var uid by mutableLongStateOf(prefs.getLong("selected", 0))
    val profile
        get() = users.firstOrNull { it.optLong("id") == uid }

    var local by mutableStateOf(uid < 0)
    var login by mutableStateOf(uid == 0L)
    var page by mutableStateOf(if (local) "Моя музыка" else "Главная")
    var stack = mutableStateListOf<String>()
    var modal by mutableStateOf("")
    var full by mutableStateOf(false)
    var pane by mutableIntStateOf(0)
    var focus by mutableStateOf<Song?>(null)
    var selected by mutableStateOf(J())
    var query by mutableStateOf("")
    var update by mutableStateOf<Pair<String, String>?>(null)

    fun checkUpdates(manual: Boolean) {
        runTask("updates") {
            val current =
                api.context.packageManager.getPackageInfo(api.context.packageName, 0).versionName
                    ?: BuildConfig.VERSION_NAME
            val latest =
                try {
                    androidRelease(current)
                } catch (e: CancellationException) {
                    throw e
                } catch (e: Exception) {
                    if (manual) Deck.message = "Не удалось проверить обновления"
                    return@runTask
                }
            if (latest == null) {
                if (manual) Deck.message = "Новых версий для Android нет"
            } else if (manual || latest.first != prefs.getString("skipVersion", "")) update = latest
        }
    }

    var videoTitle by mutableStateOf("")
    var video by mutableStateOf("")
    var library by mutableStateOf(listOf<Song>())
    var lists by mutableStateOf(listOf<J>())
    var home by mutableStateOf(J())
    private var files by mutableStateOf(listOf<Song>())
    var offline: List<Song>
        get() = files
        set(value) {
            files = value
            Deck.offlineKeys = value.map { it.key }.toSet()
        }

    var pins by mutableStateOf(setOf<String>())
    var mixSettings by mutableStateOf(J())
    var mixChoice by mutableStateOf(J())
    var theme by mutableIntStateOf(prefs.getInt("theme", 6))
    var accent by mutableIntStateOf(prefs.getInt("accent", 5))
    val defaultSections =
        listOf(
            "Недавнее",
            "Мои треки",
            "Альбомы из истории",
            "Плейлисты",
            "Для вас",
            "Популярное",
            "Каталог VK",
            "Мои артисты",
            "Скачанное",
        )

    fun readOrder() =
        (prefs.getString("homeOrder", null)?.split('|').orEmpty() + defaultSections).distinct()

    var homeOrder by mutableStateOf(readOrder())
    var customAccent by mutableIntStateOf(prefs.getInt("customAccent", 0xff5caaff.toInt()))
    var adaptive by mutableStateOf(androidx.compose.ui.graphics.Color(0xff5caaff))
    var revision by mutableIntStateOf(0)
    var loading = mutableStateMapOf<String, Boolean>()
    val feeds = mutableStateMapOf<String, J>()
    val titles = mutableStateMapOf<String, String>()
    val errors = mutableStateMapOf<String, String>()
    var work = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    val sections
        get() =
            home.rows("sections") +
                listOf(
                    obj("id" to "friends", "title" to "Музыка друзей"),
                    obj("id" to "dialogs", "title" to "Вложения"),
                    obj("id" to "clips:музыкальный", "title" to "Клипы"),
                )

    val owned
        get() = lists.filter { it.optLong("owner_id") == uid }

    val history
        get() = Deck.history

    val categories = listOf("Главная", "Обзор", "Книги и шоу", "Детям", "Моя музыка")

    init {
        if (uid != 0L) load()
        if (flag("updates", true)) checkUpdates(false)
    }

    override fun onCleared() {
        work.cancel()
    }

    fun flag(k: String, d: Boolean = true): Boolean {
        revision
        return prefs.getBoolean(k, d)
    }

    fun value(k: String, d: Float): Float {
        revision
        return prefs.getFloat(k, d)
    }

    fun set(k: String, v: Boolean) {
        prefs.edit().putBoolean(k, v).apply()
        revision++
    }

    fun set(k: String, v: Float) {
        prefs.edit().putFloat(k, v).apply()
        revision++
    }

    private val settingKeys =
        setOf(
            "theme",
            "accent",
            "customAccent",
            "homeOrder",
            "corner",
            "card",
            "dark",
            "tint",
            "radius",
            "motionSpeed",
            "lyricsSize",
            "motion",
            "blur",
            "dynamic",
            "compact",
            "karaoke",
            "lyricsBlur",
            "hero",
            "log",
            "eq",
            "providers",
            "speed",
            "remaining",
            "updates",
            "coverSize",
            "glow",
            "rowSize",
            "sheetRadius",
            "miniNext",
            "lyricsCenter",
            "showDuration",
            "waveSpeed",
            "playerCorner",
            "lyricsFocus",
            "barHeight",
            "artCorner",
        )

    private fun snapshot() =
        prefs.all.filterKeys {
            it in settingKeys ||
                it.startsWith("section") ||
                it.matches(Regex("eq[0-9]+")) ||
                it.startsWith("style:")
        }

    private var original: Map<String, *>? = null
    var pending by mutableStateOf<(() -> Unit)?>(null)
    var reset by mutableStateOf(false)

    fun restore(values: Map<String, *>) {
        val edit = prefs.edit()
        snapshot().keys.forEach { edit.remove(it) }
        values.forEach { (key, v) ->
            when (v) {
                is Int -> edit.putInt(key, v)
                is Float -> edit.putFloat(key, v)
                is Boolean -> edit.putBoolean(key, v)
                is String -> edit.putString(key, v)
            }
        }
        edit.apply()
        theme = prefs.getInt("theme", 6)
        accent = prefs.getInt("accent", 5)
        customAccent = prefs.getInt("customAccent", 0xff5caaff.toInt())
        homeOrder = readOrder()
        revision++
        Deck.engine?.setPlaybackSpeed(value("speed", 1f))
        Deck.eq?.let { eq ->
            runCatching {
                eq.enabled = flag("eq", false)
                for (i in 0 until eq.numberOfBands) eq.setBandLevel(
                    i.toShort(),
                    prefs.getInt("eq$i", 0).toShort(),
                )
            }
        }
    }

    fun resetSettings() {
        restore(snapshot().filterKeys { it.startsWith("style:") })
        reset = false
    }

    fun finishSettings(save: Boolean) {
        val next = pending
        pending = null
        if (!save) original?.let { restore(it) }
        original = null
        next?.invoke()
    }

    fun guard(next: () -> Unit): Boolean {
        if (page == "Настройки" && original != null && original != snapshot()) {
            pending = next
            return true
        }
        return false
    }

    fun startSettings() {
        if (original == null) original = snapshot()
    }

    fun navigateRoot(name: String) {
        if (name != page && guard { navigateRoot(name) }) return
        stack.clear()
        route(name)
        stack.clear()
    }

    fun go(p: String) {
        if (p != page && guard { go(p) }) return
        if (p == "Настройки") startSettings() else original = null
        modal = ""
        full = false
        pane = 0
        if (p != page) {
            stack.add(page)
            page = p
        }
    }

    fun back() {
        when {
            video != "" -> video = ""
            modal != "" -> modal = ""
            pane != 0 -> pane = 0
            full -> full = false
            guard { back() } -> Unit
            stack.isNotEmpty() -> {
                page = stack.removeAt(stack.lastIndex)
                if (page == "Настройки") startSettings() else original = null
            }
            page == "Настройки" && local -> page = "Моя музыка"
            else -> page = "Главная"
        }
    }

    fun runTask(tag: String, task: suspend () -> Unit) {
        if (loading[tag] == true) return
        work.launch {
            loading[tag] = true
            errors.remove(tag)
            try {
                task()
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                errors[tag] = e.hint()
                Deck.message = e.hint()
            } finally {
                loading.remove(tag)
            }
        }
    }

    fun choose(id: Long) {
        if (guard { choose(id) }) return
        original = null
        pending = null
        work.cancel()
        work = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
        newLikes.clear()
        removed.clear()
        Deck.clear()
        uid = id
        local = id < 0
        login = id == 0L
        stack.clear()
        feeds.clear()
        routes.clear()
        browseId = ""
        errors.clear()
        loading.clear()
        page = if (local) "Моя музыка" else "Главная"
        query = ""
        modal = ""
        video = ""
        full = false
        pane = 0
        focus = null
        selected = J()
        library = emptyList()
        home = J()
        lists = emptyList()
        offline = emptyList()
        prefs.edit().putLong("selected", id).apply()
        if (!login) load()
    }

    fun connect(data: J) {
        val p = data.getJSONObject("profile")
        val id = p.getLong("id")
        api.call(id, "logout")
        api.save(id, data.getJSONObject("session"))
        users = listOf(p) + users.filterNot { it.optLong("id") == id }
        prefs.edit().putString("users", JSONArray(users).toString()).apply()
        choose(id)
    }

    fun logout() {
        if (guard { logout() }) return
        val id = uid
        users = users.filterNot { it.optLong("id") == id }
        prefs
            .edit()
            .remove("k$id")
            .remove("history$id")
            .putString("users", JSONArray(users).toString())
            .apply()
        api.call(id, "logout")
        choose(users.firstOrNull()?.optLong("id") ?: 0)
    }

    suspend fun request(op: String, vararg fields: Pair<String, Any?>) =
        api.fetch(uid, op, obj(*fields))

    fun load() {
        Deck.switch(uid)
        mixSettings = J()
        pins = prefs.getStringSet("pins$uid", emptySet()).orEmpty()
        mixChoice = J(prefs.getString("mix$uid", "{}"))
        offline =
            JSONArray(prefs.getString("offline$uid", "[]")).rows().map(::Song).filter {
                it.offline(api.context, uid).exists()
            }
        if (local) {
            library = JSONArray(prefs.getString("imports", "[]")).rows().map(::Song)
            return
        }
        runTask("prepare") { request("prepare") }
        runTask("Главная") { home = request("catalog") }
        refreshLists()
        runTask("Для вас") { feeds["Для вас"] = request("related") }
        runTask("Популярное") { feeds["Популярное"] = request("popular") }
        refreshLibrary()
    }

    fun refreshLibrary() {
        if (local || uid == 0L) return
        val cacheUser = uid
        val cacheFile = File(api.context.filesDir, "library-$cacheUser.json")
        runTask("Мои треки") {
            val cached = withContext(Dispatchers.IO) {
                runCatching { JSONArray(cacheFile.readText()).rows().map(::Song) }.getOrDefault(emptyList())
            }
            if (uid != cacheUser) return@runTask
            if (library.isEmpty()) library = cached
            var off = 0
            var total = Int.MAX_VALUE
            var failures = 0
            val all = linkedMapOf<String, Song>()
            while (off < total && uid == cacheUser) {
                val result = try {
                    request("library", "offset" to off)
                } catch (e: CancellationException) { throw e }
                  catch (e: Exception) {
                    failures++
                    delay((1000L * failures).coerceAtMost(15000L))
                    continue
                }
                val batch = result.rows("audios").map(::Song)
                total = result.optInt("total", off + batch.size).coerceAtLeast(0)
                if (batch.isEmpty() && off < total) {
                    failures++
                    delay((1000L * failures).coerceAtMost(15000L))
                    continue
                }
                if (batch.isEmpty()) break
                failures = 0
                batch.forEach { all.putIfAbsent(it.key, it) }
                off += batch.size
                if (library.isEmpty()) library = all.values.toList()
                if (off >= total) break
            }
            if (uid == cacheUser && off >= total) {
                library = (newLikes + all.values).distinctBy { it.key }.filterNot { removed.contains(it.key) }
                val snapshot = library.encoded()
                withContext(Dispatchers.IO) {
                    runCatching {
                        val tmp = File(cacheFile.parentFile, cacheFile.name + ".tmp")
                        tmp.writeText(snapshot)
                        if (!tmp.renameTo(cacheFile)) { cacheFile.writeText(snapshot); tmp.delete() }
                    }
                }
            }
        }
    }

    private val newLikes = mutableListOf<Song>()
    private val removed = mutableSetOf<String>()

    fun refreshLists() {
        runTask("Плейлисты") { lists = request("playlists").rows("playlists") }
    }

    var browseId by mutableStateOf("")

    fun browse(id: String) {
        browseId = id
        val key = if (id == "") "Обзор" else "tab:$id"
        if (key in feeds) return
        val ref =
            if (id == "")
                sections.firstOrNull { it.s("title").contains("обзор", true) }?.s("id").orEmpty()
            else id
        if (ref != "") routes[key] = ref
        runTask(key) {
            feeds[key] = if (ref.isBlank()) request("popular") else request("section", "key" to ref)
        }
    }

    fun route(name: String) {
        if (name != page && guard { route(name) }) return
        go(name)
        if (name == "Обзор" && !local) {
            browse(browseId)
            return
        }
        if (local || name in feeds) return
        val words =
            when (name) {
                "Книги и шоу" -> listOf("книг", "подкаст", "book", "podcast")
                "Детям" -> listOf("дет", "kids")
                else -> listOf(name)
            }
        val section =
            sections.firstOrNull { v ->
                words.any { (v.s("title") + " " + v.s("url")).contains(it, true) }
            }
        if (section != null) feed(name, "section", obj("key" to section.s("id")))
        else
            when (name) {
                "Обзор" -> feed(name, "popular")
                "Для вас" -> feed(name, "related")
                "Книги и шоу",
                "Детям" ->
                    feed(
                        name,
                        "search",
                        obj("key" to if (name == "Детям") "Детские песни" else "Аудиокниги"),
                    )
            }
    }

    private val routes = mutableMapOf<String, String>()

    fun more(name: String) {
        val f = feeds[name] ?: return
        val cursor = f.s("next_from")
        val key = routes[name] ?: return
        if (cursor.isEmpty()) return
        runTask(name) {
            val next = request("section", "key" to key, "cursor" to cursor)
            val combined = J(f.toString())
            for (k in
                listOf("blocks", "audios", "albums", "playlists", "artists", "mixes")) combined.put(
                k,
                JSONArray(f.rows(k) + next.rows(k)),
            )
            combined.put("next_from", next.s("next_from").takeUnless { it == cursor })
            feeds[name] = combined
        }
    }

    fun moreBlock(name: String, blockId: String) {
        val f = if (name == "Главная") home else feeds[name] ?: return
        val blocks = f.rows("blocks")
        val block = blocks.firstOrNull { it.s("id") == blockId } ?: return
        val cursor = block.s("next_from")
        if (cursor.isEmpty()) return
        runTask("more:$blockId") {
            val next = request("section", "key" to "more:$blockId", "cursor" to cursor)
            val nb = next.rows("blocks").firstOrNull() ?: next
            fun merge(old: List<J>, add: List<J>): JSONArray {
                val seen = old.map { it.toString() }.toMutableSet()
                val out = JSONArray()
                old.forEach { out.put(it) }
                add.forEach { if (seen.add(it.toString())) out.put(it) }
                return out
            }
            val merged = J(block.toString())
            for (k in listOf("audios", "playlists", "albums", "artists", "mixes", "links")) {
                val add = nb.rows(k).ifEmpty { next.rows(k) }
                if (add.isNotEmpty()) merged.put(k, merge(block.rows(k), add))
            }
            val nextCursor = nb.s("next_from").ifEmpty { next.s("next_from") }
            merged.put("next_from", nextCursor.takeUnless { it == cursor } ?: "")
            val updated = JSONArray()
            blocks.forEach { b -> if (b.s("id") == blockId) updated.put(merged) else updated.put(b) }
            val combined = J(f.toString())
            combined.put("blocks", updated)
            for (k in listOf("audios", "playlists", "albums", "artists", "mixes", "links")) {
                val add = nb.rows(k).ifEmpty { next.rows(k) }
                if (add.isNotEmpty()) combined.put(k, merge(f.rows(k), add))
            }
            if (name == "Главная") home = combined else feeds[name] = combined
        }
    }

    fun feed(name: String, op: String, args: J, title: String = name) {
        if (name != page && guard { feed(name, op, args, title) }) return
        if (op == "section") routes[name] = args.s("key")
        go(name)
        titles[name] = title
        runTask(name) {
            val result = api.fetch(uid, op, args)
            if (op == "search") {
                val clips =
                    runCatching { request("section", "key" to "clips:" + args.s("key")) }
                        .getOrNull()
                if (clips != null)
                    result.put("blocks", JSONArray(result.rows("blocks") + clips.rows("blocks")))
            }
            feeds[name] = result
        }
    }

    fun feed(name: String, op: String) = feed(name, op, J())

    fun artist(id: String, name: String) {
        if (local) {
            go("Мои треки")
            return
        }
        if (id.isBlank()) {
            search(name)
            return
        }
        feed("artist$id", "artist", obj("key" to id, "name" to name), name)
    }

    fun search(text: String) {
        query = text
        feed("search$text", "search", obj("key" to text), text)
    }

    fun playlist(p: J) {
        val k = "list" + p.s("owner_id") + "_" + p.s("id")
        go(k)
        titles[k] = p.s("title")
        runTask(k) {
            var rows = emptyList<J>()
            do {
                val value =
                    request(
                        "playlist",
                        "owner" to p.optLong("owner_id"),
                        "pid" to p.optLong("id"),
                        "key" to p.s("access_key"),
                        "offset" to rows.size,
                    )
                val add = value.rows("audios")
                rows = rows + add
                feeds[k] = value.put("audios", JSONArray(rows))
                if (add.isEmpty()) break
            } while (rows.size < value.optInt("total"))
        }
    }

    fun mix(t: Song? = null, key: String = "common") {
        modal = ""
        if (local) {
            Deck.play(library.shuffled(), 0, "Моя музыка")
            return
        }
        runTask("mix") {
            val args =
                obj(
                    "key" to key,
                    "options" to
                        mixChoice.takeIf { it.length() > 0 && key == "common" }?.toString(),
                    "entity" to t?.key,
                )
            var songs =
                if (t != null) request("related", "key" to t.key).songs()
                else api.fetch(uid, "mix", args).songs()
            if (songs.isEmpty()) songs = request("related").songs()
            if (songs.isEmpty()) throw ApiError("VK не вернул треки")
            Deck.play(
                songs,
                0,
                t?.let { "Микс · " + it.title } ?: "VK Микс",
                if (t == null) args else null,
            )
        }
    }

    fun tune() {
        modal = "mix"
        runTask("options") {
            val r = request("options")
            mixSettings = r.optJSONObject("settings") ?: r
        }
    }

    fun heart(t: Song) {
        if (local) return
        val copy = library.find { it.matches(t) }
        if (copy != null) {
            focus = copy
            modal = "unlike"
            return
        }
        runTask("like" + t.key) {
            val r = request("add", "track" to t.raw)
            val song =
                if (r.optLong("id") > 0)
                    Song(J(t.raw.toString()).put("id", r.getLong("id")).put("owner_id", uid))
                else t
            removed.remove(song.key)
            newLikes.add(0, song)
            library = (listOf(song) + library).distinctBy { it.key }
            Deck.message = "Добавлено в мою музыку"
        }
    }

    fun unlike(t: Song) {
        runTask("like" + t.key) {
            request("remove", "owner" to t.raw.optLong("owner_id"), "pid" to t.raw.optLong("id"))
            removed.add(t.key)
            newLikes.removeAll { it.key == t.key }
            library = library.filterNot { it.key == t.key }
        }
    }

    fun download(t: Song) {
        if (t.local) return
        val user = uid
        runTask("download" + t.key) {
            val urls = request("stream", "key" to t.ref).getJSONArray("urls")
            val url =
                (0 until urls.length()).map { urls.optString(it) }.firstOrNull { directAudio(it) }
                    ?: throw ApiError("Прямое скачивание недоступно")

            withContext(Dispatchers.IO) {
                val dest = t.offline(api.context, user)
                dest.parentFile!!.mkdirs()
                val tmp = File.createTempFile("audio", ".part", dest.parentFile)
                try {
                    URL(url)
                        .openConnection()
                        .apply {
                            connectTimeout = 12000
                            readTimeout = 20000
                        }
                        .getInputStream()
                        .use { input -> tmp.outputStream().use { input.copyTo(it) } }
                    check(tmp.length() > 1024 && tmp.renameTo(dest))
                } finally {
                    tmp.delete()
                }
            }
            offline = (listOf(t) + offline).distinctBy { it.key }
            prefs.edit().putString("offline$uid", offline.encoded()).apply()
            Deck.message = "Сохранено офлайн"
        }
    }

    fun import(uris: List<Uri>) {
        runTask("files") {
            val tracks =
                withContext(Dispatchers.IO) {
                    uris.mapNotNull { uri ->
                        runCatching {
                                api.context.contentResolver.takePersistableUriPermission(
                                    uri,
                                    android.content.Intent.FLAG_GRANT_READ_URI_PERMISSION,
                                )
                                MediaMetadataRetriever().use { m ->
                                    m.setDataSource(api.context, uri)
                                    val artwork =
                                        m.embeddedPicture
                                            ?.takeIf { it.size in 1..8_000_000 }
                                            ?.let { data ->
                                                runCatching {
                                                        val dir =
                                                            File(api.context.filesDir, "covers")
                                                                .apply { mkdirs() }
                                                        val cover =
                                                            File(
                                                                dir,
                                                                java.util.UUID.nameUUIDFromBytes(
                                                                        uri.toString().toByteArray()
                                                                    )
                                                                    .toString() + ".jpg",
                                                            )
                                                        cover.writeBytes(data)
                                                        Uri.fromFile(cover).toString()
                                                    }
                                                    .getOrNull()
                                            }
                                    Song(
                                        obj(
                                            "cover_url" to artwork,
                                            "local" to uri.toString(),
                                            "title" to
                                                (m.extractMetadata(7)
                                                    ?: uri.lastPathSegment?.substringAfterLast(
                                                        '/'
                                                    )),
                                            "artist" to (m.extractMetadata(2) ?: "На устройстве"),
                                            "duration" to
                                                ((m.extractMetadata(9)?.toLongOrNull() ?: 0) / 1000),
                                        )
                                    )
                                }
                            }
                            .getOrNull()
                    }
                }
            library = (tracks + library).distinctBy { it.key }
            prefs.edit().putString("imports", library.encoded()).apply()
            if (tracks.isEmpty()) Deck.message = "Не удалось прочитать файл"
        }
    }
}
