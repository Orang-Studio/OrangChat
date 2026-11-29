package lt.oranges.orangchat.feature.chat

import kotlin.math.abs
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class GifEncoderTest {
    private fun decodeIndices(gif: ByteArray): List<Int> {
        var at = 13 + 768 + 8 + 10
        val minSize = gif[at++].toInt()
        val data = mutableListOf<Int>()
        var len = gif[at++].toInt() and 0xff
        while (len > 0) {
            for (i in 0 until len) data += gif[at + i].toInt() and 0xff
            at += len
            len = gif[at++].toInt() and 0xff
        }
        val clear = 1 shl minSize
        var dict = mutableListOf<List<Int>>()
        var size = minSize + 1
        var prev: List<Int>? = null
        val out = mutableListOf<Int>()
        var bit = 0
        while (true) {
            var code = 0
            for (i in 0 until size) {
                code = code or (((data[bit shr 3] shr (bit and 7)) and 1) shl i)
                bit++
            }
            if (code == clear) {
                dict = MutableList(clear + 2) { listOf(it) }
                size = minSize + 1
                prev = null
                continue
            }
            if (code == clear + 1) break
            val entry = if (code < dict.size) dict[code] else prev!! + prev[0]
            out += entry
            if (prev != null) dict += prev + entry[0]
            if (dict.size == 1 shl size && size < 12) size++
            prev = entry
        }
        return out
    }

    @Test
    fun encodedGifDecodesBackToNearbyColours() {
        val w = 300
        val h = 200
        val argb = IntArray(w * h) { p ->
            val alpha = if (p % 97 == 0) 0 else 0xff
            (alpha shl 24) or (((p * 7) and 255) shl 16) or (((p shr 3) and 255) shl 8) or ((p * 13) and 255)
        }
        val gif = GifEncoder.encode(argb, w, h)
        assertEquals("GIF89a", String(gif, 0, 6, Charsets.US_ASCII))
        val indices = decodeIndices(gif)
        assertEquals(w * h, indices.size)
        for (p in argb.indices) {
            if (argb[p] ushr 24 == 0) {
                assertEquals(255, indices[p])
                continue
            }
            val entry = 13 + indices[p] * 3
            for ((k, bits) in intArrayOf(16, 8, 0).withIndex()) {
                val diff = (gif[entry + k].toInt() and 0xff) - ((argb[p] shr bits) and 0xff)
                assertTrue(abs(diff) < 72)
            }
        }
    }
}