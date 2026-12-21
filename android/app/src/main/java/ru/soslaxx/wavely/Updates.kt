package ru.soslaxx.wavely

import java.net.HttpURLConnection
import java.net.URL
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray

private const val REPO = "https://github.com/soslaxx/wavely"
private const val INDEX = "https://api.github.com/repos/soslaxx/wavely/releases?per_page=20"
private val apkName =
    Regex(
        "^wavely[-_](?:android[-_])?v?(\\d+\\.\\d+\\.\\d+)(?:[-_](?:android|universal|release))*\\.apk$",
        RegexOption.IGNORE_CASE,
    )

internal fun androidAssetVersion(name: String): String? =
    apkName.matchEntire(name)?.groupValues?.get(1)

internal fun newerVersion(candidate: String, current: String): Boolean {
    fun parts(v: String) = v.substringBefore('-').split('.').map { it.toIntOrNull() ?: -1 }
    val a = parts(candidate)
    val b = parts(current)
    if (a.size != 3 || b.size != 3 || a.any { it < 0 } || b.any { it < 0 }) return false
    for (i in 0..2) if (a[i] != b[i]) return a[i] > b[i]
    return false
}

internal suspend fun androidRelease(current: String): Pair<String, String>? =
    withContext(Dispatchers.IO) {
        val http = URL(INDEX).openConnection() as HttpURLConnection
        try {
            http.connectTimeout = 6000
            http.readTimeout = 8000
            http.setRequestProperty("User-Agent", "Wavely-Android")
            val releases =
                JSONArray(http.inputStream.bufferedReader().use { it.readTextLimited(1500000) })
            var latest = current
            var link = ""
            releases
                .rows()
                .filterNot { it.optBoolean("draft") || it.optBoolean("prerelease") }
                .forEach { release ->
                    val page = release.s("html_url")
                    if (page.startsWith("$REPO/releases/tag/")) {
                        for (asset in release.rows("assets")) {
                            val version =
                                androidAssetVersion(asset.s("name"))
                                    ?: continue
                            if (newerVersion(version, latest)) {
                                latest = version
                                link = page
                            }
                        }
                    }
                }
            if (link.isEmpty()) null else latest to link
        } finally {
            http.disconnect()
        }
    }
