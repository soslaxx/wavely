package ru.soslaxx.wavely

import org.junit.Assert.*
import org.junit.Test

class TimingTest {
    @Test
    fun introAndBreak() {
        val lines = withGaps(listOf(Line("a", 4800, 5900), Line("b", 11000, 13000)))
        assertEquals(listOf(0L, 4800L, 5900L, 11000L), lines.map { it.start })
        assertEquals(listOf(true, false, true, false), lines.map { it.gap })
    }

    @Test
    fun trackCounts() {
        assertEquals("1 трек", countLabel(1))
        assertEquals("112 треков", countLabel(112))
        assertEquals("22 трека", countLabel(22))
        assertEquals("4670 треков", countLabel(4670))
    }

    @Test
    fun shortGap() {
        val lines = listOf(Line("a", 1000, 3100), Line("b", 6000))
        assertEquals(lines, withGaps(lines))
    }

    @Test
    fun normalProgress() {
        assertEquals("2:05", seconds(125))
    }

    @Test
    fun versionNumbers() {
        assertTrue(newerVersion("0.10.0", "0.9.9-debug"))
        assertFalse(newerVersion("0.1.0", "0.1.0-debug"))
        assertFalse(newerVersion("1.0", "0.1.0-debug"))
    }

    @Test
    fun streamTypes() {
        assertFalse(directAudio("https://example.com/file.M3U8?key=test"))
        assertFalse(directAudio("http://example.com/file.mp3"))
        assertTrue(directAudio("https://example.com/file.mp3?format=.m3u8"))
    }

    @Test
    fun limitedRead() {
        assertEquals("abcd", "abcdef".reader().readTextLimited(4))
    }

    @Test
    fun multilineCue() {
        val lines = splitLyricLines(listOf(Line("one\ntwo", 1000, 5000)))
        assertEquals(listOf("one", "two"), lines.map { it.text })
        assertTrue(lines[1].start > lines[0].start)
        assertEquals(0f, lines[1].progress(lines[1].start, lines[1].end), 0f)
    }

    @Test
    fun exactAnchors() {
        val line = Line("🎵abc", 0, 10000, marks = mapOf(1 to 5000L))
        assertEquals(0.25f, line.progress(5000, 10000), 0.001f)
        assertEquals(2, line.boundaries[1])
        assertEquals(1f, line.progress(10000, 10000), 0f)
    }
}
