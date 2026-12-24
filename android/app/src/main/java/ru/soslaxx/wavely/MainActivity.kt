package ru.soslaxx.wavely

import android.content.*
import android.net.Uri
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.*
import androidx.activity.enableEdgeToEdge
import androidx.compose.animation.*
import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.*
import androidx.compose.foundation.shape.*
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.*
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.*
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.*
import androidx.compose.ui.text.*
import androidx.compose.ui.text.font.*
import androidx.compose.ui.text.style.*
import androidx.compose.ui.unit.*
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import coil.compose.AsyncImage
import coil.imageLoader
import kotlin.math.*
import kotlinx.coroutines.*
import kotlinx.coroutines.delay
import org.json.*

class MainActivity : ComponentActivity() {
    private val controller by lazy {
        MediaController.Builder(
                this,
                SessionToken(this, ComponentName(this, MusicService::class.java)),
            )
            .buildAsync()
    }

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        enableEdgeToEdge(
            statusBarStyle =
                androidx.activity.SystemBarStyle.dark(android.graphics.Color.TRANSPARENT),
            navigationBarStyle = androidx.activity.SystemBarStyle.dark(android.graphics.Color.BLACK),
        )
        controller
        setContent { Main(viewModel()) }
    }

    override fun onDestroy() {
        MediaController.releaseFuture(controller)
        super.onDestroy()
    }
}

val font =
    FontFamily(
        Font(R.font.w450),
        Font(R.font.w600, FontWeight.SemiBold),
        Font(R.font.w720, FontWeight.Bold),
    )
val I = Icons.Rounded
val W = Color.White
val dim = W.copy(.66f)
val glass = W.copy(.09f)
val pill = RoundedCornerShape(50)

fun round(n: Int) = RoundedCornerShape(n.dp)

val colors =
    listOf(
        Color(0xff5caaff),
        Color(0xffb392ff),
        Color(0xffff76ae),
        Color(0xff49ddbd),
        Color(0xffffb562),
        W,
    )
val themes =
    listOf(
        "Midnight",
        "Pure Black",
        "Classic VK",
        "Performance",
        "Graphite",
        "Deep Navy",
        "AMOLED",
        "Midnight Purple",
        "Adaptive",
    )
val bases =
    listOf(
        Color(0xff0c0d0f),
        Color.Black,
        Color(0xff19191a),
        Color(0xff101113),
        Color(0xff18191d),
        Color(0xff0d1826),
        Color.Black,
        Color(0xff171124),
        Color(0xff0d1016),
    )
val LocalModel = staticCompositionLocalOf<Model> { error("Model") }
val M
    @Composable get() = LocalModel.current
val accent
    @Composable get() = if (M.accent == 6) Color(M.customAccent) else colors[M.accent]
val bg
    @Composable get() = if (M.theme == 8) lerp(bases[8], M.adaptive, .18f) else bases[M.theme]
val panelColor
    @Composable get() = W.copy(alpha = if (M.theme == 6) 0.055f else 0.04f).compositeOver(bg)
val motion
    @Composable get() = M.flag("motion") && M.theme != 3
val ms
    @Composable get() = if (motion) (250 / M.value("motionSpeed", 1f)).toInt() else 0
val wide
    @Composable get() = LocalConfiguration.current.screenWidthDp >= 700

@Composable
fun T(
    text: String,
    size: Int = 15,
    bold: Boolean = false,
    color: Color = W,
    m: Modifier = Modifier,
    lines: Int = 1,
    center: Boolean = false,
) {
    Text(
        text,
        m,
        color,
        size.sp,
        fontFamily = font,
        fontWeight = if (bold) FontWeight.Bold else FontWeight.Normal,
        maxLines = lines,
        overflow = TextOverflow.Ellipsis,
        lineHeight = (size * 1.25).sp,
        textAlign = if (center) TextAlign.Center else TextAlign.Start,
    )
}

@Composable
fun Btn(
    icon: ImageVector,
    desc: String,
    tint: Color = W,
    size: Int = 24,
    mod: Modifier = Modifier,
    onClick: () -> Unit,
) {
    IconButton(onClick, mod) { Icon(icon, desc, tint = tint, modifier = Modifier.size(size.dp)) }
}

@Composable
fun Chip(
    text: String,
    icon: ImageVector? = null,
    on: Boolean = false,
    mod: Modifier = Modifier,
    click: () -> Unit,
) {
    val c by animateColorAsState(if (on) accent else glass, tween(ms))
    Row(
        mod.heightIn(min = 38.dp)
            .clip(round(13))
            .background(c)
            .clickable(onClick = click)
            .padding(horizontal = 12.dp, vertical = 7.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.Center,
    ) {
        val ink = if (on && accent.luminance() > 0.34f) Color.Black else W
        if (icon != null) {
            Icon(icon, null, tint = ink, modifier = Modifier.size(18.dp))
            Spacer(Modifier.width(7.dp))
        }
        T(text, 14, true, ink)
    }
}

@Composable
fun OrbitLoader(mod: Modifier = Modifier, color: Color = accent) {
    val transition = rememberInfiniteTransition(label = "orbit")
    val angle by
        transition.animateFloat(
            0f,
            360f,
            infiniteRepeatable(tween(2600, easing = LinearEasing)),
            label = "angle",
        )
    val pulse by
        transition.animateFloat(
            0.75f,
            1f,
            infiniteRepeatable(tween(1200, easing = FastOutSlowInEasing), RepeatMode.Reverse),
            label = "pulse",
        )
    Canvas(mod) {
        val r = size.minDimension / 2f
        val c = center
        drawCircle(color.copy(alpha = 0.16f), r, c, style = Stroke(width = 1.dp.toPx()))
        drawCircle(
            color.copy(alpha = 0.10f),
            r * 0.58f,
            c,
            style = Stroke(width = 1.dp.toPx()),
        )
        drawCircle(color.copy(alpha = 0.12f), r * 0.42f, c)
        drawCircle(color, r * 0.20f * pulse, c)
        drawCircle(Color.White, r * 0.08f, c)
        val planets =
            listOf(
                Triple(1.9f, 0f, 0.14f),
                Triple(-1.35f, 140f, 0.10f),
                Triple(0.95f, 250f, 0.075f),
            )
        planets.forEachIndexed { i, (speed, phase, dot) ->
            val a = Math.toRadians((angle * speed + phase).toDouble())
            val p = Offset(c.x + cos(a).toFloat() * r, c.y + sin(a).toFloat() * r)
            val orbit = if (i == 1) 0.58f else 1f
            val pos = Offset(c.x + (p.x - c.x) * orbit, c.y + (p.y - c.y) * orbit)
            drawCircle(color.copy(alpha = 0.16f), r * dot * 2.4f, pos)
            drawCircle(color, r * dot, pos)
        }
    }
}

@Composable
fun Loading(text: String = "Загружаем…", mod: Modifier = Modifier) {
    Column(
        mod.fillMaxWidth().padding(24.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        OrbitLoader(Modifier.size(46.dp))
        Spacer(Modifier.height(10.dp))
        T(text, 14, color = dim)
    }
}

@Composable
fun Art(url: String, mod: Modifier, circle: Boolean = false) {
    Box(
        mod.clip(if (circle) CircleShape else round(M.value("corner", 12f).toInt()))
            .background(Brush.linearGradient(listOf(accent.copy(.38f), glass))),
        contentAlignment = Alignment.Center,
    ) {
        Icon(if (circle) I.Person else I.MusicNote, null, tint = dim)
        if (url.isNotBlank())
            AsyncImage(url, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
    }
}

@Composable
fun Field(value: String, hint: String, secret: Boolean = false, change: (String) -> Unit) {
    OutlinedTextField(
        value,
        change,
        Modifier.fillMaxWidth(),
        singleLine = true,
        shape = round(14),
        placeholder = { T(hint, color = dim) },
        visualTransformation =
            if (secret) androidx.compose.ui.text.input.PasswordVisualTransformation()
            else androidx.compose.ui.text.input.VisualTransformation.None,
    )
}

fun Context.open(url: String) {
    if (url.startsWith("https://"))
        runCatching { startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url))) }
            .onFailure { Deck.message = "Нет приложения для открытия ссылки" }
}

fun Context.share(text: String) {
    startActivity(
        Intent.createChooser(
            Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, text),
            null,
        )
    )
}

val icons = listOf(I.Home, I.Explore, I.MenuBook, I.ChildCare, I.LibraryMusic)

@Composable
fun Navigation(rail: Boolean) {
    val m = M
    val items =
        if (m.local) listOf("Моя музыка", "Мои треки", "Недавнее", "Настройки") else if (rail) m.categories else m.categories.filterNot { it == "Книги и шоу" || it == "Детям" }
    @Composable
    fun Entry(i: Int, s: String) {
        val active = m.page == s
        val c by animateColorAsState(if (active) accent else dim, tween(ms))
        Column(
            Modifier.clip(round(13))
                .clickable { m.navigateRoot(s) }
                .padding(vertical = 9.dp)
                .fillMaxWidth(),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Icon(
                if (!m.local) icons[m.categories.indexOf(s)]
                else listOf(I.LibraryMusic, I.MusicNote, I.History, I.Settings)[i],
                s,
                tint = c,
                modifier = Modifier.size(25.dp),
            )
            T(s, if (rail) 12 else 10, active, c, Modifier.padding(top = 3.dp))
        }
    }
    if (rail)
        Column(
            Modifier.width(106.dp)
                .fillMaxHeight()
                .verticalScroll(rememberScrollState())
                .padding(6.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Image(
                androidx.compose.ui.res.painterResource(R.drawable.wavely),
                null,
                Modifier.padding(12.dp).size(40.dp),
            )
            items.forEachIndexed { i, s -> Entry(i, s) }
            Btn(I.Search, "Поиск") { m.go("Поиск") }
            Btn(I.Settings, "Настройки") { m.go("Настройки") }
        }
    else
        Row(Modifier.fillMaxWidth()) {
            items.forEachIndexed { i, s -> Box(Modifier.weight(1f)) { Entry(i, s) } }
        }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun Main(m: Model) {
    val ctx = LocalContext.current
    var notice by remember { mutableStateOf("") }
    LaunchedEffect(Deck.message) {
        if (Deck.message.isNotBlank()) {
            notice = Deck.message
            Deck.message = ""
        } else {
            delay(2500)
            notice = ""
        }
    }
    CompositionLocalProvider(LocalModel provides m) {
        MaterialTheme(
            colorScheme =
                darkColorScheme(
                    primary = accent,
                    onPrimary = Color.Black,
                    surface = bg,
                    background = bg,
                    surfaceVariant = glass,
                    secondary = accent,
                )
        ) {
            val art = Deck.current?.art
            LaunchedEffect(art, m.theme) {
                if (m.theme == 8 && art != null) {
                    val b =
                        (ctx.imageLoader
                                .execute(
                                    coil.request.ImageRequest.Builder(ctx)
                                        .data(art)
                                        .size(12)
                                        .allowHardware(false)
                                        .build()
                                )
                                .drawable as? android.graphics.drawable.BitmapDrawable)
                            ?.bitmap
                    m.adaptive =
                        if (b != null) Color(b.getPixel(b.width / 2, b.height / 2))
                        else colors.first()
                }
            }
            val tablet = wide
            val speed = ms
            BackHandler(
                m.page == "Настройки" ||
                    m.modal != "" ||
                    m.video != "" ||
                    m.full ||
                    m.stack.isNotEmpty() ||
                    m.login && m.uid != 0L
            ) {
                if (m.login && m.uid != 0L) m.login = false else m.back()
            }
            Box(Modifier.fillMaxSize().background(bg)) {
                if (m.login) Login()
                else {
                    Row(Modifier.fillMaxSize().navigationBarsPadding().imePadding()) {
                        if (tablet) Box(Modifier.statusBarsPadding()) { Navigation(true) }
                        Column(Modifier.weight(1f)) {
                            Box(Modifier.weight(1f)) {
                                AnimatedContent(
                                    m.page,
                                    transitionSpec = {
                                        (fadeIn(tween(speed)) +
                                            slideInHorizontally(tween(speed)) {
                                                it / 16
                                            }) togetherWith fadeOut(tween(speed / 2))
                                    },
                                ) { page ->
                                    Page(page)
                                }
                            }
                            AnimatedVisibility(
                                Deck.current != null,
                                enter = expandVertically(tween(speed)),
                                exit = shrinkVertically(tween(speed)),
                            ) {
                                Mini()
                            }
                            if (!tablet) Navigation(false)
                        }
                    }
                    AnimatedVisibility(
                        m.full,
                        enter = slideInVertically(tween(speed + speed / 3)) { it },
                        exit = slideOutVertically(tween(speed)) { it },
                    ) {
                        PlayerScreen()
                    }
                    if (m.modal != "")
                        ModalBottomSheet(
                            onDismissRequest = { m.modal = "" },
                            sheetState =
                                rememberModalBottomSheetState(skipPartiallyExpanded = true),
                            containerColor = panelColor,
                            tonalElevation = 0.dp,
                            shape =
                                RoundedCornerShape(
                                    topStart = m.value("sheetRadius", 22f).dp,
                                    topEnd = m.value("sheetRadius", 22f).dp,
                                ),
                        ) {
                            key(m.modal) { Sheet() }
                        }
                    if (m.pending != null || m.reset) {
                        val resetting = m.reset
                        AlertDialog(
                            onDismissRequest = {
                                m.reset = false
                                m.pending = null
                            },
                            containerColor = panelColor,
                            title = {
                                T(
                                    if (resetting) "Сбросить настройки?"
                                    else "Сохранить изменения?",
                                    20,
                                    true,
                                    lines = 2,
                                )
                            },
                            confirmButton = {
                                TextButton({
                                    if (resetting) m.resetSettings() else m.finishSettings(true)
                                }) {
                                    Text(if (resetting) "Сбросить" else "Сохранить")
                                }
                            },
                            dismissButton = {
                                TextButton({
                                    if (resetting) m.reset = false else m.finishSettings(false)
                                }) {
                                    Text(if (resetting) "Отмена" else "Не сохранять")
                                }
                            },
                        )
                    }
                    AnimatedVisibility(
                        notice.isNotEmpty(),
                        Modifier.align(Alignment.BottomCenter)
                            .navigationBarsPadding()
                            .padding(bottom = 128.dp),
                        enter = fadeIn() + slideInVertically { it / 2 },
                        exit = fadeOut(),
                    ) {
                        Row(
                            Modifier.padding(horizontal = 16.dp)
                                .shadow(10.dp, pill)
                                .background(lerp(bg, W, .16f), pill)
                                .padding(horizontal = 18.dp, vertical = 12.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Icon(I.Info, null, Modifier.size(18.dp), tint = accent)
                            Spacer(Modifier.width(10.dp))
                            T(notice, 14, true, lines = 3)
                        }
                    }
                    if (m.video.isNotEmpty()) Clip()
                    m.update?.let { (version, url) ->
                        AlertDialog(
                            onDismissRequest = { m.update = null },
                            title = { T("Wavely $version", 22, true) },
                            text = {
                                T(
                                    "Доступна новая версия для Android. Открыть страницу релиза на GitHub?",
                                    lines = 4,
                                )
                            },
                            confirmButton = {
                                TextButton({
                                    m.update = null
                                    ctx.open(url)
                                }) {
                                    Text("Открыть")
                                }
                            },
                            dismissButton = {
                                TextButton({
                                    m.prefs.edit().putString("skipVersion", version).apply()
                                    m.update = null
                                }) {
                                    Text("Пропустить")
                                }
                            },
                        )
                    }
                }
            }
        }
    }
}
