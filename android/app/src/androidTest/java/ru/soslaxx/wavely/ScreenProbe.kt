package ru.soslaxx.wavely

import android.app.Activity
import android.app.Instrumentation
import android.content.Intent
import android.os.Bundle
import androidx.lifecycle.ViewModelProvider

/** Offline UI smoke test. Lives only in the separate instrumentation APK. */
class ScreenProbe : Instrumentation() {
    override fun onCreate(arguments: Bundle?) {
        super.onCreate(arguments)
        start()
    }

    private fun silence(index: Int, seconds: Int): Song {
        val size = seconds * 16000
        val b = java.nio.ByteBuffer.allocate(44 + size).order(java.nio.ByteOrder.LITTLE_ENDIAN)
        b.put("RIFF".toByteArray()).putInt(size + 36).put("WAVEfmt ".toByteArray()).putInt(16)
        b.putShort(1).putShort(1).putInt(8000).putInt(16000).putShort(2).putShort(16)
        b.put("data".toByteArray()).putInt(size)
        val file = java.io.File(targetContext.cacheDir, "test$index.wav")
        file.writeBytes(b.array())
        return Song(
            obj(
                "local" to android.net.Uri.fromFile(file).toString(),
                "title" to "Композиция $index",
                "artist" to "Исполнитель",
                "duration" to seconds,
                "cover_url" to
                    android.net.Uri.fromFile(
                            java.io.File(targetContext.cacheDir, "cover$index.jpg")
                        )
                        .toString(),
            )
        )
    }

    // A cached extensionless VK URL may contain a playlist despite the initial progressive source.
    @Suppress("UNCHECKED_CAST")
    private fun checkHlsFallback(row: Song) {
        val cache =
            Deck::class.java.getDeclaredField("cache").apply { isAccessible = true }.get(Deck)
                as MutableMap<String, String>
        val frame =
            "fff1508001bffc211004608c1c".chunked(2).map { it.toInt(16).toByte() }.toByteArray()
        java.io.File(targetContext.cacheDir, "test.aac").outputStream().use { out ->
            repeat(215) { out.write(frame) }
        }
        val manifest = java.io.File(targetContext.cacheDir, "teststream")
        manifest.writeText(
            "#EXTM3U\n#EXT-X-TARGETDURATION:5\n#EXT-X-VERSION:3\n#EXTINF:4.99,\ntest.aac\n#EXT-X-ENDLIST\n"
        )
        val enabled = Deck.api.prefs.getBoolean("log", false)
        try {
            runOnMainSync {
                Deck.api.prefs.edit().putBoolean("log", true).apply()
                cache["-999:" + row.ref] = android.net.Uri.fromFile(manifest).toString()
                Deck.add(row)
                Deck.engine!!.seekToDefaultPosition(2)
                Deck.engine!!.play()
            }
            val deadline = android.os.SystemClock.elapsedRealtime() + 10000
            while (android.os.SystemClock.elapsedRealtime() < deadline) {
                if (Deck.playing && Deck.current?.key == row.key && Deck.pos > 300) break
                Thread.sleep(120)
            }
            val log = Deck.report()
            check(
                log.contains("error 3003") &&
                    log.contains("retry HLS") &&
                    Deck.playing &&
                    Deck.current?.key == row.key &&
                    Deck.pos > 300
            ) {
                log
            }
        } finally {
            Deck.api.prefs.edit().putBoolean("log", enabled).apply()
        }
    }

    override fun onStart() {
        val result = Bundle()
        try {
            waitForIdleSync()
            check(Deck.api.prefs.getLong("selected", 0) <= 0) {
                "Use an emulator without a signed-in account"
            }
            val intent =
                Intent(targetContext, MainActivity::class.java)
                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            val activityRef = java.util.concurrent.CompletableFuture<MainActivity>()
            val app = targetContext.applicationContext as android.app.Application
            app.registerActivityLifecycleCallbacks(
                object : android.app.Application.ActivityLifecycleCallbacks {
                    override fun onActivityCreated(a: Activity, b: Bundle?) {}

                    override fun onActivityPaused(a: Activity) {}

                    override fun onActivityStopped(a: Activity) {}

                    override fun onActivitySaveInstanceState(a: Activity, b: Bundle) {}

                    override fun onActivityStarted(a: Activity) {}

                    override fun onActivityDestroyed(a: Activity) {}

                    override fun onActivityResumed(a: Activity) {
                        if (a is MainActivity) {
                            app.unregisterActivityLifecycleCallbacks(this)
                            activityRef.complete(a)
                        }
                    }
                }
            )
            app.startActivity(intent)
            val activity = activityRef.get(20, java.util.concurrent.TimeUnit.SECONDS)
            val rows =
                (1..12).map { i ->
                    Song(
                        obj(
                            "id" to i,
                            "owner_id" to 10,
                            "genre_id" to (i % 6 + 1),
                            "title" to "Композиция $i",
                            "artist" to "Исполнитель $i",
                            "duration" to 164,
                            "cover_url" to "file:///data/user/0/ru.soslaxx.wavely/cache/cover$i.jpg",
                        )
                    )
                }
            val cue = Deck.api.call(0, "parse", obj("text" to "[00:03.00]Test\n[00:04.25]Next"))
            check(cue.rows("lines").size == 2)
            val link = Deck.api.call(0, "link", obj("url" to "https://vk.ru/artist/mashaimedved"))
            check(link.s("artist") == "mashaimedved")
            lateinit var m: Model
            runOnMainSync {
                m = ViewModelProvider(activity)[Model::class.java]
                m.local = false
                m.login = false
                m.page = "Главная"
                m.library = rows
                Deck.history = rows.reversed()
            }
            Thread.sleep(2800)
            fun capture(name: String) {
                val b = uiAutomation.takeScreenshot()
                val f = java.io.File(targetContext.cacheDir, "$name.png")
                f.outputStream().use {
                    b.compress(android.graphics.Bitmap.CompressFormat.PNG, 100, it)
                }
            }
            capture("home")
            runOnMainSync { m.go("Моя музыка") }
            Thread.sleep(1500)
            capture("library")
            runOnMainSync { m.go("Настройки") }
            Thread.sleep(1500)
            capture("settings")
            runOnMainSync {
                val old = m.flag("showDuration")
                m.set("showDuration", !old)
                m.go("Мои треки")
                check(m.pending != null && m.page == "Настройки")
                m.finishSettings(false)
                check(m.page == "Мои треки" && m.flag("showDuration") == old)
                check(clipId("https://vk.ru/clip-12_34") == "-12_34")
                check(clipId("https://vk.ru/video_ext.php?oid=44&id=2") == "44_2")
            }
            Thread.sleep(1000)
            capture("tracks")
            runOnMainSync {
                m.mixSettings =
                    J(
                        """{"categories":[{"title":"Настроение","id":"a","options":[{"id":"1","title":"Радостно"},{"id":"2","title":"Грустно"},{"id":"3","title":"Спокойно"}]},{"title":"Язык","id":"b","options":[{"id":"4","title":"Русский"},{"id":"5","title":"Без слов"}]}]}"""
                    )
                m.modal = "mix"
            }
            Thread.sleep(1400)
            capture("mix")
            val tracks = listOf(silence(1, 1), silence(2, 30))
            val key = "lrc" + tracks.last().key
            runOnMainSync {
                m.modal = ""
                m.go("Главная")
                Deck.switch(-999)
                Deck.play(tracks, 0, "Тестовая очередь")
            }
            val until = android.os.SystemClock.elapsedRealtime() + 12000
            while (Deck.current?.key != tracks.last().key || !Deck.playing) {
                check(android.os.SystemClock.elapsedRealtime() < until) { "queue did not advance" }
                Thread.sleep(100)
            }
            runOnMainSync {
                m.prefs
                    .edit()
                    .putString(
                        key,
                        "[00:00.01]Первая строка\n[00:06.00]Вторая строка\n[00:15.00]Третья строка",
                    )
                    .apply()
                Deck.engine?.pause()
                Deck.seek(7200)
                m.full = true
            }
            Thread.sleep(1800)
            capture("player")
            check(Deck.pos in 6900..7600 && !Deck.playing) { "paused seek failed" }
            runOnMainSync { m.pane = 2 }
            Thread.sleep(1600)
            capture("lyrics")
            runOnMainSync {
                Deck.move(1, 0)
                check(
                    Deck.engine?.currentMediaItemIndex == 0 &&
                        Deck.current?.key == tracks.last().key
                )
                m.pane = 1
            }
            Thread.sleep(1100)
            capture("queue")
            checkHlsFallback(rows.first())
            runOnMainSync {
                Deck.clear()
                m.prefs.edit().remove(key).remove("history-999").apply()
                activity.finish()
            }
            result.putString("result", "ok")
            finish(Activity.RESULT_OK, result)
        } catch (e: Throwable) {
            result.putString("failure", e.stackTraceToString().take(900))
            finish(Activity.RESULT_CANCELED, result)
        }
    }
}
