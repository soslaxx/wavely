package ru.soslaxx.wavely

import android.app.*
import android.content.*
import android.media.audiofx.Equalizer
import android.net.Uri
import androidx.compose.runtime.*
import androidx.media3.common.*
import androidx.media3.datasource.*
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.session.*
import java.io.IOException
import java.util.concurrent.ConcurrentHashMap
import kotlinx.coroutines.*
import org.json.*

fun directAudio(url: String) =
    url.startsWith("https://") && !url.substringBefore('?').contains(".m3u8", true)

class Wavely : Application() {
    override fun onCreate() {
        super.onCreate()
        Deck.api = Api(this)
    }
}

@androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)
object Deck : Player.Listener {
    lateinit var api: Api
    private val prefs
        get() = api.prefs

    var uid by mutableLongStateOf(0)
    var engine by mutableStateOf<ExoPlayer?>(null)
    var queue by mutableStateOf(listOf<Song>())
    var current by mutableStateOf<Song?>(null)
    var history by mutableStateOf(listOf<Song>())
    var playing by mutableStateOf(false)
    var loading by mutableStateOf(false)
    var pos by mutableLongStateOf(0L)
    var length by mutableLongStateOf(0L)
    var repeat by mutableIntStateOf(0)
    var shuffle by mutableStateOf(false)
    var source by mutableStateOf("")
    var message by mutableStateOf("")
    var deadline by mutableLongStateOf(0L)
    var eq by mutableStateOf<Equalizer?>(null)
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    var offlineKeys = setOf<String>()
    private var mix: J? = null
    private var fill: Job? = null
    private var retried = 0
    private var retrying = false
    private var retryId: String? = null

    private data class Stream(val url: String, val hls: Boolean)

    lateinit var dataFactory: DataSource.Factory
    private val cache = ConcurrentHashMap<String, String>()
    private val alternatives = ConcurrentHashMap<String, List<Stream>>()
    private val log = ArrayDeque<String>()

    @Synchronized
    fun event(value: String) {
        if (!prefs.getBoolean("log", false)) {
            log.clear()
            return
        }
        if (log.size >= 256) log.removeFirst()
        log.addLast("${android.os.SystemClock.elapsedRealtime()} $value")
    }

    @Synchronized
    fun report() =
        "Wavely Android SDK ${android.os.Build.VERSION.SDK_INT}\n" + log.joinToString("\n")

    fun resolve(spec: DataSpec): DataSpec {
        if (spec.uri.scheme != "wavely") return spec
        val key = spec.uri.lastPathSegment ?: throw IOException()
        val user = spec.uri.host!!.toLong()
        val uri =
            cache["$user:$key"]
                ?: try {
                    val info = api.call(user, "stream", obj("key" to key))
                    val urls = info.getJSONArray("urls")
                    val manifests = info.optJSONArray("hls") ?: JSONArray()
                    val hls = (0 until manifests.length()).map { manifests.getString(it) }.toSet()
                    val links =
                        (0 until urls.length())
                            .map { urls.getString(it) }
                            .filter { it.startsWith("https://") }
                            .distinct()
                            .map { Stream(it, it in hls || !directAudio(it)) }
                            .sortedBy { it.hls }
                    val best = links.firstOrNull() ?: throw IOException()
                    // Media3 chooses an extractor before ResolvingDataSource sees the final URI.
                    // Retry with a fresh source, including for extensionless HLS manifests.
                    alternatives["$user:$key"] = (if (best.hls) links else links.drop(1)).take(5)
                    cache["$user:$key"] = best.url
                    event("streams=${links.size} hls=${links.count{it.hls}}")
                    best.url
                } catch (e: Exception) {
                    throw IOException("VK stream unavailable")
                }
        return spec.withUri(Uri.parse(uri))
    }

    fun clear() {
        fill?.cancel()
        mix = null
        engine?.stop()
        engine?.clearMediaItems()
        queue = emptyList()
        current = null
        history = emptyList()
        cache.clear()
        alternatives.clear()
        deadline = 0
    }

    fun switch(id: Long) {
        if (uid == id && current != null) return
        clear()
        uid = id
        offlineKeys = emptySet()
        history = JSONArray(prefs.getString("history$id", "[]")).rows().map(::Song)
        restoreLast()
    }

    fun restoreLast() {
        val p = engine ?: return
        if (uid == 0L || current != null) return
        val last = runCatching { prefs.getString("lastSong$uid", null)?.let { Song(J(it)) } }.getOrNull() ?: return
        queue = listOf(last)
        current = last
        source = "Недавнее"
        p.setMediaItem(item(last))
        p.playWhenReady = false
    }

    private fun item(t: Song, overrideStream: Stream? = null): MediaItem {
        val uri =
            when {
                overrideStream != null -> Uri.parse(overrideStream.url)
                t.local -> Uri.parse(t.key)
                t.raw.optLong("owner_id") == 0L && t.raw.s("url").startsWith("https://") ->
                    Uri.parse(t.raw.s("url"))
                offlineKeys.contains(t.key) -> Uri.fromFile(t.offline(api.context, uid))
                else ->
                    Uri.Builder()
                        .scheme("wavely")
                        .authority(uid.toString())
                        .appendPath(t.ref)
                        .build()
            }
        return MediaItem.Builder()
            .setMediaId(t.key)
            .setUri(uri)
            .apply { if (overrideStream?.hls == true) setMimeType(MimeTypes.APPLICATION_M3U8) }
            .setMediaMetadata(
                MediaMetadata.Builder()
                    .setTitle(t.title)
                    .setArtist(t.artist)
                    .setArtworkUri(
                        t.art.takeIf { it.startsWith("https://") }?.let { Uri.parse(it) }
                    )
                    .build()
            )
            .build()
    }

    fun play(rows: List<Song>, index: Int, name: String, options: J? = null) {
        if (index !in rows.indices) return
        val p =
            engine
                ?: run {
                    message = "Плеер ещё подключается"
                    return
                }
        fill?.cancel()
        mix = options
        source = name
        queue = rows
        retried = 0
        cache.clear()
        alternatives.clear()
        p.setMediaItems(rows.map { item(it) }, index, 0)
        p.prepare()
        p.play()
    }

    fun add(t: Song, next: Boolean = false) {
        val p = engine ?: return
        if (queue.isEmpty()) {
            play(listOf(t), 0, "Очередь")
            return
        }
        val i = if (next) p.currentMediaItemIndex + 1 else queue.size
        queue = queue.toMutableList().apply { add(i, t) }
        p.addMediaItem(i, item(t))
    }

    fun move(i: Int, j: Int) {
        if (i !in queue.indices || j !in queue.indices) return
        queue = queue.toMutableList().apply { add(j, removeAt(i)) }
        engine?.moveMediaItem(i, j)
    }

    fun remove(i: Int) {
        if (i !in queue.indices) return
        queue = queue.toMutableList().apply { removeAt(i) }
        engine?.removeMediaItem(i)
    }

    fun toggle() {
        engine?.let {
            if (it.playWhenReady && it.playbackState != Player.STATE_ENDED) it.pause()
            else {
                if (it.playbackState == Player.STATE_ENDED) it.seekToDefaultPosition(0)
                if (it.playbackState == Player.STATE_IDLE) {
                    cache.clear()
                    val i = it.currentMediaItemIndex
                    if (it.playerError != null && i in queue.indices) {
                        val resume = it.currentPosition.coerceAtLeast(0)
                        alternatives.clear()
                        retried = 0
                        it.replaceMediaItem(i, item(queue[i]))
                        it.seekTo(i, resume)
                    }
                    it.prepare()
                }
                it.play()
            }
        }
    }

    fun seek(ms: Long) {
        pos = ms.coerceAtLeast(0)
        engine?.seekTo(pos)
    }

    fun tick() {
        val p = engine ?: return
        pos = p.currentPosition.coerceAtLeast(0)
        length = p.duration.takeIf { it > 0 } ?: ((current?.duration ?: 0) * 1000L)
        if (deadline > 0 && android.os.SystemClock.elapsedRealtime() >= deadline) {
            deadline = 0
            p.pause()
        }
    }

    private fun refill() {
        val p = engine ?: return
        val args = mix ?: return
        if (fill?.isActive == true || queue.size - p.currentMediaItemIndex > 4) return
        fill =
            scope.launch {
                val old = queue.map { it.key }.toMutableSet()
                for (i in 0..4) {
                    val result =
                        try {
                            api.fetch(
                                uid,
                                if (i < 4) "mix" else "related",
                                if (i < 4) args else obj("key" to current?.key),
                            )
                        } catch (e: CancellationException) {
                            throw e
                        } catch (e: Exception) {
                            event("mix refill failed")
                            continue
                        }
                    val fresh = result.songs().filter { old.add(it.key) }
                    if (fresh.isEmpty()) continue
                    val ended = p.playbackState == Player.STATE_ENDED
                    val size = queue.size
                    queue = queue + fresh
                    p.addMediaItems(fresh.map { item(it) })
                    if (ended) {
                        p.seekToDefaultPosition(size)
                        p.play()
                    }
                    if (queue.size - p.currentMediaItemIndex > 4) break
                }
            }
    }

    override fun onMediaItemTransition(mediaItem: MediaItem?, reason: Int) {
        if (
            !retrying &&
                mediaItem != null &&
                (retryId != mediaItem.mediaId || reason == Player.MEDIA_ITEM_TRANSITION_REASON_AUTO)
        ) {
            retried = 0
            retryId = mediaItem.mediaId
        }
        current = queue.getOrNull(engine?.currentMediaItemIndex ?: -1)
        pos = 0
        event("transition $reason")
        refill()
    }

    override fun onIsPlayingChanged(isPlaying: Boolean) {
        playing = isPlaying
        if (isPlaying) rememberSong()
    }

    private fun rememberSong() {
        val t = current ?: return
        prefs.edit().putString("lastSong$uid", t.raw.clean().toString()).apply()
        if (history.firstOrNull()?.key == t.key) return
        history = listOf(t) + history.filterNot { it.key == t.key }.take(149)
        prefs.edit().putString("history$uid", history.encoded()).apply()
    }

    override fun onEvents(player: Player, events: Player.Events) {
        if (player.isPlaying) rememberSong()
    }

    override fun onPlaybackStateChanged(state: Int) {
        loading = state == Player.STATE_BUFFERING
        event("state $state")
        if (state == Player.STATE_ENDED) refill()
    }

    override fun onPlayerError(error: PlaybackException) {
        event("error ${error.errorCode} cause=${error.cause?.javaClass?.simpleName}")
        val t = current ?: return
        val k = "$uid:${t.ref}"
        val p = engine ?: return
        if (!t.local && p.currentMediaItemIndex in queue.indices) {
            val links = alternatives[k].orEmpty()
            val alt =
                links.getOrNull(retried)
                    ?: if (
                        retried == 0 &&
                            error.errorCode ==
                                PlaybackException.ERROR_CODE_PARSING_CONTAINER_UNSUPPORTED
                    )
                        cache[k]?.let { Stream(it, true) }
                    else null
            val refresh = alt == null && retried == 0
            if (alt != null || refresh) {
                val index = p.currentMediaItemIndex
                val resume = p.currentPosition.coerceAtLeast(0)
                val play = p.playWhenReady
                retryId = t.key
                retried++
                if (refresh) cache.remove(k)
                event(
                    when (alt?.hls) {
                        true -> "retry HLS"
                        false -> "retry direct"
                        null -> "refresh URL"
                    }
                )
                // A replaceMediaItem call can keep the previously failed extractor.
                val primary = item(t, alt)
                val fresh =
                    if (alt?.hls == true)
                        androidx.media3.exoplayer.hls.HlsMediaSource.Factory(dataFactory)
                            .createMediaSource(primary)
                    else DefaultMediaSourceFactory(dataFactory).createMediaSource(primary)
                retrying = true
                try {
                    p.addMediaSource(index + 1, fresh)
                    p.removeMediaItem(index)
                    p.seekTo(index, resume)
                    p.prepare()
                    p.playWhenReady = play
                } finally {
                    retrying = false
                }
                return
            }
        }
        message = "Не удалось воспроизвести трек · ${error.errorCodeName}"
    }

    override fun onRepeatModeChanged(repeatMode: Int) {
        repeat = repeatMode
    }

    override fun onShuffleModeEnabledChanged(shuffleModeEnabled: Boolean) {
        shuffle = shuffleModeEnabled
    }

    override fun onAudioSessionIdChanged(audioSessionId: Int) {
        eq?.release()
        eq =
            runCatching {
                    Equalizer(0, audioSessionId).apply {
                        enabled = prefs.getBoolean("eq", false)
                        for (i in 0 until numberOfBands) setBandLevel(
                            i.toShort(),
                            prefs.getInt("eq$i", 0).toShort(),
                        )
                    }
                }
                .getOrNull()
    }
}

@androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)
class MusicService : MediaSessionService() {
    private lateinit var session: MediaSession
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)

    override fun onCreate() {
        super.onCreate()
        val http =
            DefaultHttpDataSource.Factory()
                .setUserAgent("Wavely/Android")
                .setConnectTimeoutMs(12000)
        val factory =
            ResolvingDataSource.Factory(DefaultDataSource.Factory(this, http)) { Deck.resolve(it) }
        Deck.dataFactory = factory
        val p =
            ExoPlayer.Builder(this)
                .setMediaSourceFactory(DefaultMediaSourceFactory(factory))
                .setAudioAttributes(AudioAttributes.DEFAULT, true)
                .setHandleAudioBecomingNoisy(true)
                .setWakeMode(C.WAKE_MODE_LOCAL)
                .build()
        Deck.engine = p
        p.addListener(Deck)
        Deck.restoreLast()
        p.setPlaybackSpeed(Deck.api.prefs.getFloat("speed", 1f))
        session =
            MediaSession.Builder(this, p)
                .setSessionActivity(
                    PendingIntent.getActivity(
                        this,
                        0,
                        Intent(this, MainActivity::class.java),
                        PendingIntent.FLAG_IMMUTABLE,
                    )
                )
                .build()
        scope.launch {
            while (isActive) {
                Deck.tick()
                delay(if (p.isPlaying) 120 else 650)
            }
        }
    }

    override fun onGetSession(controllerInfo: MediaSession.ControllerInfo) = session

    override fun onDestroy() {
        scope.cancel()
        Deck.eq?.release()
        Deck.eq = null
        Deck.clear()
        session.player.release()
        session.release()
        Deck.engine = null
        super.onDestroy()
    }
}
