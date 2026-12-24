package ru.soslaxx.wavely

import android.content.*
import android.graphics.Bitmap
import android.net.Uri
import android.webkit.*
import androidx.activity.compose.*
import androidx.compose.animation.*
import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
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
import androidx.compose.ui.viewinterop.AndroidView
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import coil.compose.AsyncImage
import kotlin.math.*
import kotlinx.coroutines.*
import org.json.*

@Composable
fun Wave(mod: Modifier, small: Boolean = false) {
    val time =
        if (motion)
            rememberInfiniteTransition()
                .animateFloat(
                    0f,
                    6.283185f,
                    infiniteRepeatable(
                        tween((10000 / M.value("waveSpeed", 1f)).toInt(), easing = LinearEasing)
                    ),
                )
                .value
        else 0f
    Canvas(mod) {
        val w = size.width
        val h = size.height
        val bands = (w / 8.dp.toPx()).toInt().coerceIn(25, 150)
        val d = w / bands
        for (i in 0 until bands) {
            val x = i.toFloat() / bands
            val mix = (.51f + .49f * sin(5 * x + time))
            val top = lerp(Color(0xff3d1cdb), Color(0xff004cc7), mix)
            val mid = lerp(Color(0xff4076ff), Color(0xff25cffb), mix)
            val end = lerp(Color(0xffb016ff), Color(0xffff3eac), 1f - mix)
            val y = (.56f + .16f * sin(5.1f * x + time) + .072f * cos(10f * x - time * 2))
            val b =
                if (small)
                    Brush.verticalGradient(
                        0f to Color.Transparent,
                        y * .8f to Color.Transparent,
                        1f to end,
                    )
                else
                    Brush.verticalGradient(
                        0f to top,
                        y - .22f to mid,
                        y to lerp(mid, Color(0xffffa7ee), .69f),
                        y + .12f to end,
                        1f to Color(0xff7c136e),
                    )
            val start = androidx.compose.ui.geometry.Offset(d * i, 0f)
            val area = androidx.compose.ui.geometry.Size(d + 1, h)
            drawRect(b, start, area)
            drawRect(
                Brush.horizontalGradient(
                    listOf(Color.Black.copy(.105f), Color.Transparent, W.copy(.075f)),
                    i * d,
                    (i + 1) * d,
                ),
                start,
                area,
            )
        }
        drawRect(
            Brush.verticalGradient(
                listOf(Color.Black.copy(.12f), Color.Transparent, Color.Black.copy(.36f))
            )
        )
    }
}

@Composable
fun Login() {
    val m = M
    var step by remember { mutableStateOf("start") }
    var phone by remember { mutableStateOf("") }
    var pass by remember { mutableStateOf("") }
    var code by remember { mutableStateOf("") }
    var data by remember { mutableStateOf(J()) }
    var status by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    var checkingCode by remember { mutableStateOf(false) }
    val context = LocalContext.current
    var challenge by remember { mutableStateOf<J?>(null) }
    val scope = rememberCoroutineScope()
    var job by remember { mutableStateOf<Job?>(null) }
    fun answer(value: String) {
        challenge = null
        scope.launch { m.api.fetch(0, "verify", obj("answer" to value)) }
    }
    LaunchedEffect(busy) {
        while (busy) {
            delay(400)
            if (challenge == null) {
                val c = m.api.fetch(0, "verify")
                if (c.has("url")) challenge = c
            }
        }
    }
    fun reset() {
        job?.cancel()
        step = "start"
        pass = ""
        code = ""
        data = J()
        status = ""
        busy = false
    }
    BackHandler(step != "start") { reset() }
    fun submit(qr: Boolean = false) {
        if (busy) return
        busy = true
        status = ""
        job =
            scope.launch {
                try {
                    suspend fun call(name: String) = m.api.fetch(0, name, data)
                    if (qr) {
                        step = "vk"
                        data = call("qr")
                        val url = data.s("url")
                        if (url.isNotEmpty()) context.open(url)
                        repeat(95) {
                            delay(1800)
                            val r = call("poll")
                            if (r.has("profile")) {
                                m.connect(r)
                                return@launch
                            }
                            if (r.optBoolean("scanned"))
                                status = "Код отправлен. Введите код, показанный на телефоне"
                        }
                        status = "Время истекло. Обновите ссылку."
                    } else {
                        when (step) {
                            "phone" -> {
                                if (phone.trim().isEmpty()) {
                                    status = "Введите телефон или почту"
                                    return@launch
                                }
                                data.put("phone", phone.trim())
                                data = call("phone").put("phone", phone.trim())
                                val method = data.s("next")
                                if (method in listOf("sms", "push", "callreset")) {
                                    data.put("method", method)
                                    data.put("grant", "phone_confirmation_sid")
                                    val r = call("otp")
                                    if (r.s("sid") != "") data.put("sid", r.s("sid"))
                                    step = "otp"
                                    status = r.s("info")
                                } else if (method in listOf("email", "codegen", "reserve_code")) {
                                    data.put("method", method)
                                    data.put("grant", "phone_confirmation_sid")
                                    step = "otp"
                                    status = ""
                                } else if (method == "passkey") {
                                    status =
                                        "Для этого аккаунта доступен только вход по ключу доступа. Используйте вход через VK."
                                    step = "start"
                                } else {
                                    data.put("grant", "password")
                                    step = "password"
                                }
                                return@launch
                            }
                            "otp" -> {
                                data.put("code", code)
                                val r = call("check")
                                data.remove("code")
                                code = ""
                                if (r.s("sid") != "") data.put("sid", r.s("sid"))
                                if (!r.optBoolean("exist", true)) {
                                    status = "Не удалось подтвердить вход. Попробуйте ещё раз"
                                    return@launch
                                }
                                if (r.optBoolean("skip")) {
                                    data.put("grant", "without_password")
                                } else {
                                    data.put("grant", "phone_confirmation_sid")
                                    step = "password"
                                    return@launch
                                }
                            }
                            "password" -> {
                                if (pass.isEmpty()) {
                                    status = "Введите пароль"
                                    return@launch
                                }
                                data.put("pass", pass)
                            }
                            "two" -> data.put("code", code)
                        }
                        val r = call("token")
                        if (r.has("profile")) m.connect(r)
                        else {
                            data.put("sid", r.s("sid"))
                            code = ""
                            step = "two"
                            status = r.s("mask")
                        }
                    }
                } catch (e: CancellationException) {
                    throw e
                } catch (e: Exception) {
                    status = e.hint()
                } finally {
                    busy = false
                }
            }
    }
    Box(Modifier.fillMaxSize().background(bg)) {
        Wave(Modifier.fillMaxWidth().fillMaxHeight(.54f))
        Box(
            Modifier.fillMaxSize()
                .background(
                    Brush.verticalGradient(
                        0f to Color.Transparent,
                        .16f to bg.copy(.18f),
                        .54f to bg,
                        1f to bg,
                    )
                )
        )
        Column(
            Modifier.align(Alignment.Center)
                .widthIn(max = 450.dp)
                .fillMaxWidth()
                .safeDrawingPadding()
                .imePadding()
                .verticalScroll(rememberScrollState())
                .padding(26.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Image(
                androidx.compose.ui.res.painterResource(R.drawable.wavely),
                null,
                Modifier.size(92.dp),
            )
            T("Wavely", 44, true, m = Modifier.padding(top = 10.dp))
            T("VK Музыка  ·  Android", 16, color = dim)
            Spacer(Modifier.height(38.dp))
            AnimatedContent(step) { s ->
                Column(
                    Modifier.fillMaxWidth(),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    if (s == "start") {
                        Chip(
                            "Войти по номеру",
                            I.Phone,
                            true,
                            Modifier.fillMaxWidth().height(54.dp),
                        ) {
                            step = "phone"
                        }
                        Chip(
                            "Войти через VK",
                            I.Login,
                            mod = Modifier.fillMaxWidth().height(54.dp),
                        ) {
                            submit(true)
                        }
                        if (m.uid != 0L) TextButton({ m.login = false }) { T("Вернуться") }
                        else TextButton({ m.choose(-1) }) { T("Музыка на устройстве", color = dim) }
                    } else if (s == "vk") {
                        val url = data.s("url")
                        if (url != "") {
                            T(
                                "Открыли VK в браузере. Войдите в аккаунт и введите код, который появится на экране.",
                                14,
                                color = dim,
                                center = true,
                                lines = 4,
                            )
                            Chip("Открыть VK ещё раз", I.OpenInBrowser) { context.open(url) }
                            Field(code, "Код подтверждения") { code = it }
                            if (code.length >= 4)
                                TextButton({
                                    if (!checkingCode) scope.launch {
                                        checkingCode = true
                                        try {
                                            val r =
                                                m.api.fetch(
                                                    0,
                                                    "qrCode",
                                                    J(data.toString()).put("code", code),
                                                )
                                            if (r.optBoolean("ok")) {
                                                code = ""
                                                status = "Код принят. Завершаем вход…"
                                            } else {
                                                status = "Неверный код. Попробуйте ещё раз"
                                            }
                                        } catch (e: Exception) {
                                            status = e.hint()
                                        } finally {
                                            checkingCode = false
                                        }
                                    }
                                }) {
                                    if (checkingCode) OrbitLoader(Modifier.size(20.dp))
                                    else T("Подтвердить")
                                }
                        } else if (busy) OrbitLoader(Modifier.size(44.dp))
                        if (!busy) Chip("Обновить ссылку") { submit(true) }
                    } else {
                        when (s) {
                            "phone" -> {
                                T(
                                    "Код подтверждения прилетит в SMS, push или на почту",
                                    14,
                                    color = dim,
                                    lines = 4,
                                    center = true,
                                )
                                Field(phone, "Телефон или почта") { phone = it }
                            }
                            "password" -> Field(pass, "Пароль", true) { pass = it }
                            else -> Field(code, "Код подтверждения") { code = it }
                        }
                        Chip(
                            if (busy) "Проверяем…" else "Продолжить",
                            on = true,
                            mod = Modifier.fillMaxWidth().height(52.dp),
                        ) {
                            submit()
                        }
                    }
                    if (status != "") T(status, 14, color = dim, lines = 5, center = true)
                    if (s != "start")
                        TextButton({ reset() }) { T("Другой способ входа", color = dim) }
                }
            }
        }
        challenge?.let { q ->
            Dialog({ answer("") }, DialogProperties(usePlatformDefaultWidth = false)) {
                if (q.optBoolean("web")) Web(q.s("url")) { answer(it) }
                else
                    Column(Modifier.padding(28.dp).background(bg, round(16)).padding(18.dp)) {
                        var text by remember { mutableStateOf("") }
                        AsyncImage(q.s("url"), "Проверка", Modifier.fillMaxWidth().height(120.dp))
                        Field(text, "Введите символы") { text = it }
                        Chip("Готово") { answer(text) }
                    }
            }
        }
    }
}

@Suppress("SetJavaScriptEnabled")
@Composable
fun Web(
    link: String,
    cinema: ((android.view.View?, WebChromeClient.CustomViewCallback?) -> Unit)? = null,
    answer: ((String) -> Unit)? = null,
) {
    fun safe(u: Uri) =
        u.scheme == "https" &&
            listOf("vk.com", "vk.ru", "vkid.ru", "vkvideo.ru", "vkvideo.com", "vkvideo.net").any {
                u.host == it || u.host?.endsWith("." + it) == true
            }
    AndroidView(
        factory = { c ->
            WebView(c).apply {
                settings.javaScriptEnabled = true
                settings.domStorageEnabled = true
                settings.allowFileAccess = false
                settings.allowContentAccess = false
                webChromeClient =
                    object : WebChromeClient() {
                        override fun onShowCustomView(
                            view: android.view.View,
                            callback: CustomViewCallback,
                        ) {
                            if (cinema != null) cinema(view, callback)
                            else callback.onCustomViewHidden()
                        }

                        override fun onHideCustomView() {
                            cinema?.invoke(null, null)
                        }
                    }
                webViewClient =
                    object : WebViewClient() {
                        override fun shouldOverrideUrlLoading(v: WebView, r: WebResourceRequest) =
                            r.isForMainFrame && !safe(r.url)

                        override fun onPageStarted(v: WebView, url: String, icon: Bitmap?) {
                            if (!safe(Uri.parse(url))) {
                                v.stopLoading()
                                return
                            }
                            if (answer != null) {
                                val script =
                                    c.assets
                                        .open("verification.js")
                                        .bufferedReader()
                                        .use { it.readText() }
                                        .replace(
                                            "window.ipc.postMessage(value)",
                                            "window.wavelyVerification=value",
                                        )
                                v.evaluateJavascript(script, null)
                            }
                        }
                    }
                if (answer != null) {
                    val poll =
                        object : Runnable {
                            override fun run() {
                                if (!isAttachedToWindow) return
                                if (safe(Uri.parse(url.orEmpty())))
                                    evaluateJavascript("window.wavelyVerification") { value ->
                                        if (
                                            value != null &&
                                                value.length in 18..16386 &&
                                                value.startsWith("\"")
                                        )
                                            answer(value.trim('"'))
                                        else postDelayed(this, 450)
                                    }
                                else postDelayed(this, 450)
                            }
                        }
                    postDelayed(poll, 700)
                }
                if (safe(Uri.parse(link))) loadUrl(link)
            }
        },
        modifier = Modifier.fillMaxSize(),
        onRelease = {
            it.stopLoading()
            it.destroy()
        },
    )
}
