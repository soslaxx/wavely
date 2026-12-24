package ru.soslaxx.wavely

import org.junit.Assert.*
import org.junit.Test

class UpdateTest {
    @Test
    fun releaseNames() {
        assertEquals("0.4.9", releaseVersion("v0.4.9"))
        assertEquals("0.4.9", releaseVersion("0.4.9"))
        assertNull(releaseVersion("nightly"))
        assertTrue(isAndroidAsset("wavely-android.apk"))
        assertTrue(isAndroidAsset("Wavely-Android.apk"))
        assertFalse(isAndroidAsset("Wavely-Setup-x64.exe"))
        assertFalse(isAndroidAsset("app-debug.apk"))
        assertTrue(newerVersion("0.4.9", "0.4.8"))
        assertFalse(newerVersion("0.4.9", "0.4.9"))
    }
}
