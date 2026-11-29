package lt.oranges.orangchat.feature.chat

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import java.io.ByteArrayOutputStream
import java.io.IOException
import kotlin.math.roundToInt

object GifEncoder {
    const val MAX_DIM = 498
    private const val TRANSPARENT = 255
    private const val CLEAR = 256

    fun toStillGif(bytes: ByteArray): ByteArray {
        if (bytes.size >= 4 && String(bytes, 0, 4, Charsets.US_ASCII) == "GIF8") return bytes
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(bytes, 0, bytes.size, bounds)
        var sample = 1
        while (maxOf(bounds.outWidth, bounds.outHeight) / (sample * 2) >= MAX_DIM) sample *= 2
        val decoded = BitmapFactory.decodeByteArray(
            bytes, 0, bytes.size, BitmapFactory.Options().apply { inSampleSize = sample },
        ) ?: throw IOException("Unreadable image")
        val scale = minOf(1f, MAX_DIM / maxOf(decoded.width, decoded.height).toFloat())
        val width = maxOf(1, (decoded.width * scale).roundToInt())
        val height = maxOf(1, (decoded.height * scale).roundToInt())
        val bitmap = Bitmap.createScaledBitmap(decoded, width, height, true)
        val argb = IntArray(width * height)
        bitmap.getPixels(argb, 0, width, 0, 0, width, height)
        if (bitmap !== decoded) bitmap.recycle()
        decoded.recycle()
        return encode(argb, width, height)
    }

    fun encode(argb: IntArray, width: Int, height: Int): ByteArray {
        val counts = IntArray(1 shl 15)
        var transparent = false
        for (pixel in argb) {
            if (pixel ushr 24 < 128) transparent = true else counts[binOf(pixel)]++
        }
        val (palette, lookup) = quantize(counts, if (transparent) 255 else 256)
        val indices = ByteArray(argb.size) { p ->
            val pixel = argb[p]
            (if (pixel ushr 24 < 128) TRANSPARENT else lookup[binOf(pixel)]).toByte()
        }

        val out = ByteArrayOutputStream()
        fun u16(v: Int) { out.write(v and 0xff); out.write(v shr 8) }
        out.write("GIF89a".toByteArray(Charsets.US_ASCII))
        u16(width); u16(height)
        out.write(byteArrayOf(0xf7.toByte(), 0, 0))
        for (i in 0 until 768) out.write(palette.getOrElse(i) { 0 })
        out.write(byteArrayOf(0x21, 0xf9.toByte(), 4, if (transparent) 1 else 0, 0, 0, TRANSPARENT.toByte(), 0))
        out.write(0x2c); u16(0); u16(0); u16(width); u16(height); out.write(0)
        lzw(indices, out)
        out.write(0x3b)
        return out.toByteArray()
    }

    private fun binOf(pixel: Int) =
        (((pixel shr 16) and 0xff) shr 3 shl 10) or (((pixel shr 8) and 0xff) shr 3 shl 5) or ((pixel and 0xff) shr 3)

    private fun channel(bin: Int, c: Int) = (bin shr (10 - c * 5)) and 31

    private class Box(val bins: List<Int>) {
        var channel = 0
        var range = 0

        init {
            for (c in 0 until 3) {
                var lo = 31
                var hi = 0
                for (bin in bins) {
                    val v = channel(bin, c)
                    if (v < lo) lo = v
                    if (v > hi) hi = v
                }
                if (hi - lo > range) { channel = c; range = hi - lo }
            }
        }
    }

    private fun quantize(counts: IntArray, maxColors: Int): Pair<List<Int>, IntArray> {
        val boxes = mutableListOf(Box(counts.indices.filter { counts[it] > 0 }))
        while (boxes.size < maxColors) {
            var pick = -1
            boxes.forEachIndexed { i, box ->
                if (box.range > 0 && (pick < 0 || box.range > boxes[pick].range)) pick = i
            }
            if (pick < 0) break
            val c = boxes[pick].channel
            val bins = boxes[pick].bins.sortedBy { channel(it, c) }
            val total = bins.sumOf { counts[it].toLong() }
            var seen = 0L
            var cut = 1
            while (cut < bins.size - 1) {
                seen += counts[bins[cut - 1]]
                if (seen >= total / 2.0) break
                cut++
            }
            boxes.removeAt(pick)
            boxes.add(pick, Box(bins.subList(cut, bins.size)))
            boxes.add(pick, Box(bins.subList(0, cut)))
        }

        val palette = mutableListOf<Int>()
        val lookup = IntArray(counts.size)
        boxes.forEachIndexed { i, box ->
            val sum = LongArray(3)
            var weight = 0L
            for (bin in box.bins) {
                lookup[bin] = i
                for (c in 0 until 3) sum[c] += ((channel(bin, c) shl 3) or 4).toLong() * counts[bin]
                weight += counts[bin]
            }
            sum.forEach { palette += (it.toDouble() / maxOf(1L, weight)).roundToInt() }
        }
        return palette to lookup
    }

    private fun lzw(indices: ByteArray, out: ByteArrayOutputStream) {
        val bytes = ByteArrayOutputStream()
        var acc = 0
        var bits = 0
        var size = 9
        fun emit(code: Int) {
            acc = acc or (code shl bits)
            bits += size
            while (bits >= 8) {
                bytes.write(acc and 0xff)
                acc = acc ushr 8
                bits -= 8
            }
        }

        val dict = HashMap<Int, Int>()
        var next = CLEAR + 2
        emit(CLEAR)
        var prefix = indices[0].toInt() and 0xff
        for (i in 1 until indices.size) {
            val k = indices[i].toInt() and 0xff
            val key = (prefix shl 8) or k
            val code = dict[key]
            if (code != null) {
                prefix = code
                continue
            }
            emit(prefix)
            if (next == 4096) {
                emit(CLEAR)
                dict.clear()
                next = CLEAR + 2
                size = 9
            } else {
                if (next >= 1 shl size) size++
                dict[key] = next++
            }
            prefix = k
        }
        emit(prefix)
        emit(CLEAR + 1)
        if (bits > 0) bytes.write(acc and 0xff)

        out.write(8)
        val data = bytes.toByteArray()
        for (start in data.indices step 255) {
            val len = minOf(255, data.size - start)
            out.write(len)
            out.write(data, start, len)
        }
        out.write(0)
    }
}