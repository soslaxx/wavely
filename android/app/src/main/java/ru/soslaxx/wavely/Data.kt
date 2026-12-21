package ru.soslaxx.wavely

import android.content.*
import android.security.keystore.*
import android.util.Base64
import java.io.File
import java.security.KeyStore
import java.util.UUID
import javax.crypto.*
import javax.crypto.spec.GCMParameterSpec
import kotlinx.coroutines.*
import org.json.*

typealias J = JSONObject

fun obj(vararg pairs: Pair<String, Any?>) = J().apply { pairs.forEach { put(it.first, it.second) } }

fun J.s(k: String) = if (isNull(k)) "" else optString(k)

fun JSONArray?.rows() =
    if (this == null) emptyList() else (0 until length()).mapNotNull { optJSONObject(it) }

fun J.rows(key: String) = optJSONArray(key).rows()

fun J.clean() =
    J(toString()).apply {
        remove("url")
        put("streams", JSONArray())
        remove("tracks")
    }

data class Song(val raw: J) {
    val key = raw.s("local").ifEmpty { raw.s("owner_id") + "_" + raw.s("id") }
    val title = raw.s("title")
    val artist = raw.s("artist")
    val art = raw.s("cover_url")
    val duration = raw.optInt("duration")
    val local = raw.s("local").isNotBlank()
    val ref = key + raw.s("access_key").let { if (it.isBlank()) "" else "_" + it }

    fun matches(t: Song) =
        key == t.key || raw.s("recording").let { it.isNotBlank() && it == t.raw.s("recording") }

    fun offline(c: Context, id: Long) = File(c.filesDir, "$id/$key.mp3")
}

fun J.songs() = rows("audios").map(::Song).distinctBy { it.key }

fun List<Song>.encoded() = JSONArray().also { a -> forEach { a.put(it.raw.clean()) } }.toString()

fun seconds(n: Long) = "%d:%02d".format(n / 60, n % 60)

object Bridge {
    init {
        System.loadLibrary("wavely_mobile")
    }

    external fun request(input: String): String
}

class Api(val context: android.app.Application) {
    val prefs = context.getSharedPreferences("wavely", 0)
    val device =
        prefs.getString("device", null)
            ?: UUID.randomUUID()
                .toString()
                .replace("-", "")
                .take(16)
                .plus(":" + UUID.randomUUID().toString().replace("-", ""))
                .also { prefs.edit().putString("device", it).apply() }
    private val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }

    private fun key(): SecretKey =
        (store.getKey("Wavely", null) as? SecretKey)
            ?: KeyGenerator.getInstance("AES", "AndroidKeyStore")
                .apply {
                    init(
                        KeyGenParameterSpec.Builder(
                                "Wavely",
                                KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
                            )
                            .setBlockModes("GCM")
                            .setEncryptionPaddings("NoPadding")
                            .build()
                    )
                }
                .generateKey()

    @Synchronized
    fun save(id: Long, session: J) {
        val c = Cipher.getInstance("AES/GCM/NoPadding")
        c.init(Cipher.ENCRYPT_MODE, key())
        c.updateAAD(id.toString().toByteArray())
        val text =
            Base64.encodeToString(
                c.iv + c.doFinal(session.toString().toByteArray()),
                Base64.NO_WRAP,
            )
        check(prefs.edit().putString("k$id", text).commit())
    }

    @Synchronized
    private fun read(id: Long): J? {
        val data = Base64.decode(prefs.getString("k$id", null) ?: return null, Base64.NO_WRAP)
        val c = Cipher.getInstance("AES/GCM/NoPadding")
        c.init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(128, data, 0, 12))
        c.updateAAD(id.toString().toByteArray())
        return J(String(c.doFinal(data, 12, data.size - 12)))
    }

    fun call(id: Long, op: String, args: J = J()): J {
        val old = if (id > 0 && op != "logout") read(id) else null
        val req =
            J(args.toString())
                .put("device", device)
                .put("uid", id)
                .put("op", op)
                .put("session", old)
        val resp = J(Bridge.request(req.toString()))
        resp.optJSONObject("secret")?.let { now ->
            synchronized(this) {
                if (
                    old != null &&
                        old.toString() != now.toString() &&
                        read(id)?.toString() == old.toString()
                )
                    save(id, now)
            }
        }
        if (resp.has("error")) throw ApiError(resp.s("error"))
        return resp.getJSONObject("data")
    }

    suspend fun fetch(id: Long, op: String, args: J = J()) =
        withContext(Dispatchers.IO) { call(id, op, args) }
}

class ApiError(msg: String) : Exception(msg)

fun Throwable.hint() =
    if (this is ApiError) message.orEmpty()
    else "Не удалось выполнить действие. Проверьте подключение."

fun java.io.Reader.readTextLimited(limit: Int = 200000): String = buildString {
    val buffer = CharArray(4096)
    while (length < limit) {
        val size = read(buffer, 0, minOf(limit - length, buffer.size))
        if (size <= 0) break
        append(buffer, 0, size)
    }
}
