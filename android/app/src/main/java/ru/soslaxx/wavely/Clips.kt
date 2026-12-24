package ru.soslaxx.wavely

import android.net.Uri
import android.view.View
import android.webkit.WebChromeClient
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.compose.ui.window.*
import androidx.lifecycle.*
import androidx.media3.common.*
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.ui.PlayerView
import kotlinx.coroutines.withTimeoutOrNull

fun clipId(link: String): String? {
    val uri = Uri.parse(link)
    return Regex("/(?:video|clip)(-?[0-9]+_[0-9]+)").find(uri.path.orEmpty())?.groupValues?.get(1)
        ?: (uri.getQueryParameter("oid") + "_" + uri.getQueryParameter("id")).takeIf {
            it.matches(Regex("-?[0-9]+_[0-9]+"))
        }
}

@androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)
@Composable
fun Clip() {
    val m = M
    val link = m.video
    val ctx = LocalContext.current
    var cinema by remember(link) { mutableStateOf(false) }
    var custom by remember(link) { mutableStateOf<View?>(null) }
    var callback by remember(link) { mutableStateOf<WebChromeClient.CustomViewCallback?>(null) }
    var item by remember(link) { mutableStateOf<MediaItem?>(null) }
    var web by remember(link) { mutableStateOf(false) }
    LaunchedEffect(link) {
        val id = clipId(link)
        val data =
            id?.let {
                withTimeoutOrNull(7500) {
                    runCatching { m.request("clip", "key" to it) }.getOrNull()
                }
            }
        if (data != null && data.s("url").startsWith("https://")) {
            item =
                MediaItem.Builder()
                    .setUri(data.s("url"))
                    .setMimeType(
                        if (data.optBoolean("hls")) MimeTypes.APPLICATION_M3U8
                        else MimeTypes.VIDEO_MP4
                    )
                    .build()
        } else web = true
    }
    fun back() {
        when {
            custom != null -> {
                callback?.onCustomViewHidden()
                callback = null
                custom = null
            }
            cinema -> cinema = false
            else -> m.video = ""
        }
    }
    Dialog(
        { back() },
        DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false),
    ) {
        BackHandler { back() }
        Column(Modifier.fillMaxSize().background(Color.Black).safeDrawingPadding()) {
            if (!cinema && custom == null)
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    Btn(I.Close, "Закрыть") { back() }
                    T(m.videoTitle.ifBlank { "Клип" }, 16, true, m = Modifier.weight(1f))
                    Btn(I.Share, "Поделиться") { ctx.share(link) }
                    Btn(I.Fullscreen, "На весь экран") { cinema = true }
                }
            Box(Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.Center) {
                val source = item
                when {
                    web -> {
                        Web(
                            link,
                            cinema = { view, cb ->
                                custom = view
                                callback = cb
                            },
                        )
                        custom?.let { view ->
                            AndroidView(factory = { view }, modifier = Modifier.fillMaxSize())
                        }
                    }
                    source != null -> {
                        val player = remember(source) { ExoPlayer.Builder(ctx).build() }
                        DisposableEffect(player) {
                            val lifecycle = (ctx as? LifecycleOwner)?.lifecycle
                            val obs = LifecycleEventObserver { _, ev ->
                                if (ev == Lifecycle.Event.ON_STOP) player.pause()
                            }
                            lifecycle?.addObserver(obs)
                            player.addListener(
                                object : Player.Listener {
                                    override fun onPlayerError(error: PlaybackException) {
                                        web = true
                                    }
                                }
                            )
                            player.setAudioAttributes(AudioAttributes.DEFAULT, true)
                            player.setMediaItem(source)
                            player.prepare()
                            player.play()
                            onDispose {
                                lifecycle?.removeObserver(obs)
                                player.release()
                            }
                        }
                        AndroidView(
                            factory = { c ->
                                PlayerView(c).apply {
                                    this.player = player
                                    setShowBuffering(PlayerView.SHOW_BUFFERING_WHEN_PLAYING)
                                    setShowFastForwardButton(true)
                                    setShowRewindButton(true)
                                    controllerShowTimeoutMs = 3200
                                }
                            },
                            modifier = Modifier.fillMaxSize(),
                            onRelease = { it.player = null },
                        )
                    }
                    else -> OrbitLoader(Modifier.size(44.dp))
                }
                if (cinema && custom == null)
                    Btn(I.FullscreenExit, "Свернуть", mod = Modifier.align(Alignment.TopEnd)) {
                        cinema = false
                    }
            }
        }
    }
}
