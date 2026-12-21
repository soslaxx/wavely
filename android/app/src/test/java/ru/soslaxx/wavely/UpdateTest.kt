package ru.soslaxx.wavely

import org.junit.Assert.*
import org.junit.Test

class UpdateTest {
    @Test
    fun releaseNames() {
        assertEquals("0.4.8", androidAssetVersion("Wavely-0.4.8-android-universal.apk"))
        assertEquals("0.4.8", androidAssetVersion("Wavely-android-0.4.8.apk"))
        assertNull(androidAssetVersion("Wavely-Setup-x64.exe"))
        assertNull(androidAssetVersion("app-debug.apk"))
        assertTrue(newerVersion("0.4.8", "0.4.7"))
        assertFalse(newerVersion("0.4.8", "0.4.8"))
    }
}
