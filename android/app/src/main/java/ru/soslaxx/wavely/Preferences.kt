package ru.soslaxx.wavely

import android.content.*
import androidx.activity.compose.*
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.*
import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.lazy.*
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

@Composable
fun Toggle(k: String, label: String, default: Boolean = true, changed: (Boolean) -> Unit = {}) {
    val m = M
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 18.dp, vertical = 3.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        T(label, 15, m = Modifier.weight(1f), lines = 2)
        Switch(
            m.flag(k, default),
            {
                m.set(k, it)
                changed(it)
            },
            colors =
                SwitchDefaults.colors(
                    checkedThumbColor =
                        if (accent.luminance() > 0.35f) Color.Black else Color.White,
                    checkedTrackColor = accent,
                ),
        )
    }
}

@Composable
fun Adjust(
    k: String,
    label: String,
    d: Float,
    range: ClosedFloatingPointRange<Float>,
    changed: (Float) -> Unit = {},
) {
    val m = M
    Column(Modifier.padding(horizontal = 18.dp, vertical = 6.dp)) {
        Row {
            T(label, m = Modifier.weight(1f))
            T("%.2f".format(m.value(k, d)), 14, color = dim)
        }
        Slider(
            m.value(k, d),
            {
                m.set(k, it)
                changed(it)
            },
            valueRange = range,
            modifier = Modifier.height(32.dp),
        )
    }
}

@Composable
fun SettingsSection(title: String, subtitle: String = "") {
    Column(Modifier.padding(top = 22.dp, bottom = 4.dp)) {
        Row(
            Modifier.padding(horizontal = 18.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(Modifier.size(width = 4.dp, height = 18.dp).background(accent, pill))
            Spacer(Modifier.width(10.dp))
            T(title, 20, true)
        }
        if (subtitle.isNotEmpty())
            T(
                subtitle,
                13,
                color = dim,
                m = Modifier.padding(horizontal = 18.dp).padding(top = 4.dp),
                lines = 2,
            )
    }
}

@Composable
fun Settings() {
    val m = M
    val c = LocalContext.current
    val export =
        rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("text/plain")) { u
            ->
            if (u != null)
                runCatching {
                    c.contentResolver.openOutputStream(u)?.use {
                        it.write(Deck.report().toByteArray())
                    }
                }
        }
    LazyColumn(contentPadding = PaddingValues(bottom = 32.dp)) {
        item {
            SettingsSection("Оформление", "Тема, цвета и форма интерфейса")
            Row(
                Modifier.horizontalScroll(rememberScrollState()).padding(horizontal = 18.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                (listOf(6) + themes.indices.filter { it != 6 }).forEach { i ->
                    val name = themes[i]
                    Chip(name, on = m.theme == i) {
                        m.theme = i
                        m.prefs.edit().putInt("theme", i).apply()
                        m.set("motion", i != 3)
                        m.set("blur", i != 3)
                    }
                }
            }
            Row(
                Modifier.fillMaxWidth().padding(18.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                colors.forEachIndexed { i, col ->
                    Box(
                        Modifier.size(37.dp).background(col, CircleShape).clickable {
                            m.accent = i
                            m.prefs.edit().putInt("accent", i).apply()
                        },
                        contentAlignment = Alignment.Center,
                    ) {
                        if (m.accent == i) Icon(I.Check, null, tint = Color.Black)
                    }
                }
            }
            Toggle("compact", "Компактный список", false)
            GroupRow(I.Palette, "Свой цвет", "HEX") { m.modal = "palette" }
            GroupRow(I.DashboardCustomize, "Главная страница", "Порядок и видимость разделов") {
                m.modal = "home"
            }
            GroupRow(I.Bookmarks, "Профили оформления") { m.modal = "styles" }
            Toggle("dynamic", "Цвета обложки в плеере")
            if (m.theme != 3) {
                Toggle("blur", "Размытие обложки")
                Toggle("motion", "Анимации")
                Adjust("motionSpeed", "Скорость анимаций", 1f, 0.5f..2f)
                Adjust("radius", "Размытие", 48f, 1f..80f)
            }
            Adjust("tint", "Влияние обложки", 0.72f, 0f..1f)
            Adjust("dark", "Затемнение", 0.18f, 0f..0.8f)
            Adjust("corner", "Скругление", 12f, 0f..26f)
            Adjust("card", "Размер обложек", 132f, 105f..210f)
            Adjust("rowSize", "Обложка в списке", 48f, 44f..72f)
            Adjust("coverSize", "Обложка в плеере", 0.98f, 0.65f..1f)
            Adjust("playerCorner", "Скругление в плеере", 22f, 0f..48f)
            Adjust("sheetRadius", "Скругление меню", 22f, 0f..36f)
            Adjust("waveSpeed", "Скорость волны", 1f, 0.3f..2f)
            Toggle("showDuration", "Длительность в списке")
            Toggle("miniNext", "Следующий трек в мини-плеере", true)
        }
        item {
            SettingsSection("Воспроизведение", "Звук, скорость и таймеры")
            GroupRow(I.Equalizer, "Эквалайзер") { m.modal = "eq" }
            GroupRow(I.Bedtime, "Таймер сна") { m.modal = "timer" }
            Adjust("speed", "Скорость трека", 1f, 0.5f..2f) { Deck.engine?.setPlaybackSpeed(it) }
            Toggle("remaining", "Показывать оставшееся время")
        }
        item {
            SettingsSection("Текст песен", "Подсветка, размер и источники текста")
            Toggle("glow", "Свечение активной строки")
            Toggle("lyricsCenter", "Текст по центру", false)
            Adjust("lyricsFocus", "Высота активной строки", 0.36f, 0.15f..0.65f)
            Toggle("karaoke", "Подсветка караоке")
            Toggle("lyricsBlur", "Размывать соседние строки", false)
            Toggle("providers", "Искать текст в других сервисах")
            T(
                "Во время поиска сервисы получают название трека, исполнителя и длительность.",
                13,
                color = dim,
                m = Modifier.padding(horizontal = 18.dp),
                lines = 4,
            )
            Adjust("lyricsSize", "Размер шрифта", 25f, 16f..38f)
        }
        item {
            SettingsSection("Аккаунт и данные", "Аккаунты, история, загрузки и журнал")
            GroupRow(I.ManageAccounts, "Аккаунты") { m.modal = "accounts" }
            GroupRow(I.History, "Очистить историю на устройстве") { m.modal = "history" }
            GroupRow(I.Download, "Скачанное", "${m.offline.size} треков") { m.go("Скачанное") }
            Toggle("log", "Журнал плеера", false) { Deck.event("start") }
            if (m.flag("log", false))
                GroupRow(I.FileUpload, "Экспортировать журнал") { export.launch("Wavely.txt") }
        }
        item {
            SettingsSection("Обновления и о приложении", "Версия, обновления и связь с разработчиком")
            GroupRow(
                I.Language,
                "Wavely  ·  Android ${BuildConfig.VERSION_NAME}",
                "wavely.soslaxx.xyz",
            ) {
                c.open("https://wavely.soslaxx.xyz")
            }
            Toggle("updates", "Проверять GitHub при запуске", true)
            GroupRow(
                I.Update,
                if (m.loading["updates"] == true) "Проверяем…" else "Проверить обновления",
            ) {
                m.checkUpdates(true)
            }
            GroupRow(I.Code, "GitHub", "soslaxx/wavely") {
                c.open("https://github.com/soslaxx/wavely")
            }
            GroupRow(I.Send, "Telegram", "@soslaxx") { c.open("https://t.me/soslaxx") }
            GroupRow(I.Person, "ВКонтакте", "vk.ru/soslaxx") { c.open("https://vk.ru/soslaxx") }
            GroupRow(I.Public, "Сайт разработчика", "soslaxx.xyz") { c.open("https://soslaxx.xyz") }
        }
        item {
            SettingsSection("Сброс", "Вернуть Wavely к исходным настройкам")
            GroupRow(I.RestartAlt, "Сбросить настройки") { m.reset = true }
            T(
                "Wavely — твой музыкальный космос",
                13,
                color = dim,
                center = true,
                m = Modifier.fillMaxWidth().padding(24.dp),
            )
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun Sheet() {
    val m = M
    val c = LocalContext.current
    val t = m.focus
    val p = m.selected
    val pid = p.optLong("id")
    val owner = p.optLong("owner_id")
    val sheet = m.modal
    fun action(block: suspend () -> Unit) {
        m.modal = ""
        m.runTask("action") { block() }
    }
    Column(
        Modifier.fillMaxWidth()
            .navigationBarsPadding()
            .imePadding()
            .verticalScroll(rememberScrollState())
            .padding(bottom = 18.dp)
    ) {
        when (sheet) {
            "palette" -> {
                var hex by remember { mutableStateOf("%06X".format(m.customAccent and 0xffffff)) }
                Column(Modifier.padding(18.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
                    Field(hex, "Цвет акцента") { hex = it.trimStart('#').take(6) }
                    val rgb = hex.toIntOrNull(16)
                    if (rgb != null && hex.length == 6) {
                        Box(
                            Modifier.fillMaxWidth()
                                .height(64.dp)
                                .background(Color(rgb or 0xff000000.toInt()), round(14))
                        )
                        Chip("Применить") {
                            m.customAccent = rgb or 0xff000000.toInt()
                            m.accent = 6
                            m.prefs
                                .edit()
                                .putInt("customAccent", m.customAccent)
                                .putInt("accent", 6)
                                .apply()
                            m.modal = ""
                        }
                    }
                }
            }
            "home" -> {
                Header("Главная страница")
                Toggle("hero", "VK Микс")
                m.homeOrder.forEachIndexed { i, title ->
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Btn(I.KeyboardArrowUp, "Переместить выше") {
                            if (i > 0) {
                                m.homeOrder =
                                    m.homeOrder.toMutableList().apply { add(i - 1, removeAt(i)) }
                                m.prefs
                                    .edit()
                                    .putString("homeOrder", m.homeOrder.joinToString("|"))
                                    .apply()
                            }
                        }
                        Toggle("section$title", title)
                    }
                }
            }
            "styles" -> {
                var name by remember { mutableStateOf("") }
                val keys =
                    listOf(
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
                        "rowSize",
                        "coverSize",
                        "playerCorner",
                        "sheetRadius",
                        "waveSpeed",
                        "glow",
                        "lyricsCenter",
                        "lyricsFocus",
                        "miniNext",
                        "showDuration",
                        "motion",
                        "blur",
                        "dynamic",
                        "compact",
                        "karaoke",
                        "lyricsBlur",
                        "hero",
                    ) + m.homeOrder.map { "section$it" }
                Header("Профили оформления")
                Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    Field(name, "Название профиля") { name = it }
                    Chip("Сохранить текущий", I.Bookmark) {
                        if (name.isNotBlank()) {
                            val snapshot = J()
                            keys.forEach { snapshot.put(it, m.prefs.all[it]) }
                            m.prefs.edit().putString("style:$name", snapshot.toString()).apply()
                            m.modal = ""
                        }
                    }
                    m.prefs.all.keys
                        .filter { it.startsWith("style:") }
                        .forEach { k ->
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Chip(k.removePrefix("style:"), mod = Modifier.weight(1f)) {
                                    val snapshot = J(m.prefs.getString(k, "{}"))
                                    val edit = m.prefs.edit()
                                    keys.forEach { key ->
                                        when (val v = snapshot.opt(key)) {
                                            is String -> edit.putString(key, v)
                                            is Boolean -> edit.putBoolean(key, v)
                                            is Number ->
                                                if (
                                                    key in listOf("theme", "accent", "customAccent")
                                                )
                                                    edit.putInt(key, v.toInt())
                                                else edit.putFloat(key, v.toFloat())
                                            else -> edit.remove(key)
                                        }
                                    }
                                    edit.apply()
                                    m.revision++
                                    m.theme = m.prefs.getInt("theme", 6)
                                    m.accent = m.prefs.getInt("accent", 5)
                                    m.customAccent =
                                        m.prefs.getInt("customAccent", 0xff5caaff.toInt())
                                    m.homeOrder = m.readOrder()
                                    m.modal = ""
                                }
                                Btn(I.DeleteOutline, "Удалить профиль") {
                                    m.prefs.edit().remove(k).apply()
                                    m.modal = ""
                                }
                            }
                        }
                }
            }
            "accounts" -> {
                Header("Аккаунты")
                m.users.forEach { user ->
                    val id = user.optLong("id")
                    GroupRow(
                        if (id == m.uid) I.CheckCircle else I.Person,
                        user.s("first_name") + " " + user.s("last_name"),
                        user.s("screen_name"),
                    ) {
                        m.modal = ""
                        if (id != m.uid) m.choose(id)
                    }
                }
                GroupRow(I.Add, "Добавить аккаунт") {
                    m.modal = ""
                    if (
                        !m.guard {
                            m.login = true
                            m.startSettings()
                        }
                    )
                        m.login = true
                }
                if (m.uid > 0) GroupRow(I.Logout, "Выйти из аккаунта") { m.modal = "logout" }
            }
            "track" ->
                if (t != null) {
                    Row(
                        Modifier.padding(horizontal = 18.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Art(t.art, Modifier.size(54.dp))
                        Column(Modifier.padding(12.dp).weight(1f)) {
                            T(t.title, 17, true)
                            T(t.artist, color = dim)
                        }
                        if (!t.local) Heart(t)
                    }
                    GroupRow(I.PlaylistPlay, "Играть следующим") {
                        Deck.add(t, true)
                        m.modal = ""
                    }
                    GroupRow(I.QueueMusic, "В очередь") {
                        Deck.add(t)
                        m.modal = ""
                    }
                    if (!t.local) {
                        GroupRow(I.PlaylistAdd, "Добавить в плейлист") { m.modal = "add" }
                        val list = m.feeds[m.page]?.optJSONObject("playlist")
                        if (list != null && list.optLong("owner_id") == m.uid && !m.full)
                            GroupRow(I.RemoveCircleOutline, "Убрать из плейлиста") {
                                m.selected = list
                                m.modal = "drop"
                            }
                        GroupRow(I.Mic, "К исполнителю") {
                            m.artist(t.raw.s("artist_id"), t.artist)
                        }
                        if (t.raw.optLong("album_id") != 0L)
                            GroupRow(I.Album, "К альбому") {
                                m.playlist(
                                    obj(
                                        "owner_id" to t.raw.optLong("album_owner_id"),
                                        "id" to t.raw.optLong("album_id"),
                                        "title" to t.raw.s("album_title"),
                                    )
                                )
                            }
                        GroupRow(I.GraphicEq, "Микс по треку") { m.mix(t) }
                        GroupRow(I.ThumbDownOffAlt, "Не рекомендовать") {
                            action {
                                m.request("dislike", "track" to t.raw)
                                Deck.message = "Отправлено в VK"
                            }
                        }
                        if (m.offline.any { it.key == t.key })
                            GroupRow(I.DeleteOutline, "Удалить скачанный файл") { m.modal = "file" }
                        else
                            GroupRow(I.Download, "Скачать") {
                                m.modal = ""
                                m.download(t)
                            }
                        GroupRow(I.Share, "Поделиться") {
                            m.modal = ""
                            c.share("https://vk.ru/audio" + t.key)
                        }
                    }
                    GroupRow(I.Bedtime, "Таймер сна") { m.modal = "timer" }
                }
            "add" ->
                if (t != null) {
                    Header("Добавить в плейлист")
                    GroupRow(I.Add, "Создать плейлист") { m.modal = "create" }
                    m.owned.forEach { list ->
                        GroupRow(I.PlaylistAdd, list.s("title")) {
                            action {
                                m.request(
                                    "insert",
                                    "pid" to list.optLong("id"),
                                    "keys" to JSONArray(listOf(t.ref)),
                                )
                                m.refreshLists()
                                Deck.message = "Добавлено"
                            }
                        }
                    }
                }
            "album" -> {
                Header(p.s("title"))
                val pinned = p.s("id") in m.pins
                GroupRow(I.PushPin, if (pinned) "Открепить" else "Закрепить") {
                    m.pins = if (pinned) m.pins - p.s("id") else m.pins + p.s("id")
                    m.prefs.edit().putStringSet("pins" + m.uid, m.pins).apply()
                    m.modal = ""
                }
                if (owner == m.uid && pid > 0) {
                    GroupRow(I.Edit, "Изменить") { m.modal = "edit" }
                    GroupRow(I.DeleteOutline, "Удалить плейлист") { m.modal = "delete" }
                } else
                    GroupRow(I.Add, "Сохранить") {
                        action {
                            m.request(
                                "save",
                                "owner" to owner,
                                "pid" to pid,
                                "key" to p.s("access_key"),
                            )
                            m.refreshLists()
                        }
                    }
                GroupRow(I.Share, "Поделиться") {
                    c.share("https://vk.ru/music/album/${owner}_$pid")
                    m.modal = ""
                }
            }
            "create",
            "edit" -> {
                var name by remember { mutableStateOf(if (sheet == "edit") p.s("title") else "") }
                var desc by remember {
                    mutableStateOf(if (sheet == "edit") p.s("description") else "")
                }
                Column(Modifier.padding(18.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    T("Плейлист", 22, true)
                    Field(name, "Название") { name = it }
                    Field(desc, "Описание") { desc = it }
                    Chip("Сохранить", I.Check, true) {
                        if (name.isNotBlank()) {
                            val rows = m.feeds[m.page]?.songs().orEmpty()
                            if (
                                sheet == "edit" &&
                                    (m.loading[m.page] == true || rows.size < p.optInt("count"))
                            )
                                Deck.message = "Дождитесь загрузки всех треков"
                            else
                                action {
                                    val refs =
                                        if (sheet == "create") listOfNotNull(t?.ref)
                                        else rows.map { it.ref }
                                    m.request(
                                        sheet,
                                        "pid" to pid,
                                        "name" to name,
                                        "description" to desc,
                                        "keys" to JSONArray(refs),
                                    )
                                    m.refreshLists()
                                    if (sheet == "edit") m.playlist(p)
                                    Deck.message = "Сохранено"
                                }
                        }
                    }
                }
            }
            "history",
            "unlike",
            "delete",
            "logout",
            "file",
            "drop" -> {
                T(
                    when (sheet) {
                        "history" -> "Очистить историю прослушивания?"
                        "logout" -> "Выйти из VK?"
                        "delete" -> "Удалить плейлист «${p.s("title")}» из VK?"
                        "file" -> "Удалить файл с устройства?"
                        "drop" -> "Убрать трек из плейлиста?"
                        else -> "Удалить «${t?.title}» из моей музыки VK?"
                    },
                    20,
                    true,
                    m = Modifier.padding(20.dp),
                    lines = 4,
                )
                Row(Modifier.padding(16.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    Chip("Отмена", mod = Modifier.weight(1f)) { m.modal = "" }
                    Chip("Подтвердить", on = true, mod = Modifier.weight(1f)) {
                        m.modal = ""
                        when (sheet) {
                            "history" -> {
                                Deck.history = emptyList()
                                m.prefs.edit().remove("history" + m.uid).apply()
                            }
                            "logout" -> m.logout()
                            "unlike" -> t?.let { m.unlike(it) }
                            "delete" ->
                                action {
                                    m.request("delete", "pid" to pid)
                                    m.refreshLists()
                                    m.back()
                                }
                            "drop" ->
                                action {
                                    m.request(
                                        "drop",
                                        "pid" to pid,
                                        "keys" to JSONArray(listOf(t!!.ref)),
                                    )
                                    m.playlist(p)
                                }
                            "file" ->
                                if (t != null && t.offline(c, m.uid).delete()) {
                                    m.offline = m.offline.filterNot { it.key == t.key }
                                    m.prefs
                                        .edit()
                                        .putString("offline" + m.uid, m.offline.encoded())
                                        .apply()
                                }
                        }
                    }
                }
            }
            "timer" -> {
                Header("Таймер сна")
                listOf(10, 20, 30, 45, 60, 90, 0).forEach { minutes ->
                    GroupRow(I.Bedtime, if (minutes == 0) "Отключить" else "$minutes мин") {
                        Deck.deadline =
                            if (minutes == 0) 0
                            else android.os.SystemClock.elapsedRealtime() + minutes * 60000
                        m.modal = ""
                    }
                }
            }
            "eq" -> {
                Header("Эквалайзер")
                val eq = Deck.eq
                if (eq == null)
                    T(
                        "Запустите трек. Эффекты зависят от устройства.",
                        m = Modifier.padding(18.dp),
                        lines = 3,
                    )
                else {
                    Toggle("eq", "Включить", false) { eq.enabled = it }
                    val range = eq.bandLevelRange
                    repeat(eq.numberOfBands.toInt()) { i ->
                        val band = i.toShort()
                        val hz = eq.getCenterFreq(band) / 1000
                        var level by remember { mutableFloatStateOf(eq.getBandLevel(band) / 100f) }
                        Row(
                            Modifier.padding(horizontal = 18.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            T("$hz Гц", 13, m = Modifier.width(75.dp))
                            Slider(
                                level,
                                {
                                    level = it
                                    eq.setBandLevel(band, (it * 100).toInt().toShort())
                                    m.prefs.edit().putInt("eq$i", (it * 100).toInt()).apply()
                                },
                                Modifier.weight(1f),
                                valueRange = range[0] / 100f..range[1] / 100f,
                            )
                        }
                    }
                }
            }
            "mix" -> {
                Header("Настроить VK Микс")
                val groups =
                    m.mixSettings.rows("mix_categories").ifEmpty {
                        m.mixSettings.rows("categories")
                    }
                var choices by
                    remember(groups, m.mixChoice) {
                        mutableStateOf<Map<String, Set<String>>>(
                            groups.associate { g ->
                                val k = g.s("id")
                                val ids = m.mixChoice.optJSONArray(k)
                                val valid = g.rows("options").map { it.s("id") }.toSet()
                                k to
                                    when {
                                        ids != null ->
                                            (0 until ids.length())
                                                .map { ids.optString(it) }
                                                .toSet()
                                                .intersect(valid)
                                        m.prefs.contains("mix" + m.uid) -> emptySet<String>()
                                        else ->
                                            g.rows("options")
                                                .filter {
                                                    it.optBoolean("selected") ||
                                                        it.optInt("selected") == 1
                                                }
                                                .map { it.s("id") }
                                                .toSet()
                                    }
                            }
                        )
                    }
                if (groups.isEmpty())
                    T(
                        if (m.loading["options"] == true) "Загрузка…" else "VK не вернул настройки",
                        m = Modifier.padding(18.dp),
                    )
                groups.forEach { g ->
                    val k = g.s("id")
                    T(
                        g.s("title").ifEmpty { "Жанры и занятия" },
                        16,
                        true,
                        m = Modifier.padding(18.dp),
                    )
                    FlowRow(
                        Modifier.padding(horizontal = 16.dp),
                        horizontalArrangement = Arrangement.spacedBy(7.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        g.rows("options").forEach { v ->
                            val id = v.s("id")
                            val all = choices[k].orEmpty()
                            val active = id in all
                            Chip(v.s("title"), on = active) {
                                choices = choices + (k to if (active) all - id else all + id)
                            }
                        }
                    }
                }
                Row(Modifier.padding(18.dp), horizontalArrangement = Arrangement.spacedBy(9.dp)) {
                    Chip("Сбросить", mod = Modifier.weight(1f)) { choices = emptyMap() }
                    Chip("Применить", on = true, mod = Modifier.weight(1f)) {
                        val value = J()
                        choices
                            .filterValues { it.isNotEmpty() }
                            .forEach { (k, v) -> value.put(k, JSONArray(v)) }
                        m.mixChoice = value
                        m.prefs.edit().putString("mix" + m.uid, value.toString()).apply()
                        m.mix()
                    }
                }
            }
        }
    }
}
