package lt.oranges.orangchat.util

import android.graphics.Bitmap
import android.util.LruCache
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import java.util.Base64
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.roundToInt

object ThumbHash {
    data class Image(
        val width: Int,
        val height: Int,
        val rgba: ByteArray,
    )

    private const val MAX_INPUT_EDGE = 100
    private val imageBitmapCache = LruCache<String, ImageBitmap>(128)

    fun rgbaToThumbHash(w: Int, h: Int, rgba: ByteArray): ByteArray {
        require(w in 1..MAX_INPUT_EDGE && h in 1..MAX_INPUT_EDGE) {
            "ThumbHash input dimensions must be 1..$MAX_INPUT_EDGE, got ${w}x$h"
        }
        require(rgba.size >= w * h * 4) {
            "ThumbHash RGBA buffer too small for ${w}x$h"
        }

        // determine average color
        var avgR = 0f
        var avgG = 0f
        var avgB = 0f
        var avgA = 0f
        var i = 0
        var j = 0
        while (i < w * h) {
            val alpha = (rgba[j + 3].toInt() and 0xff) / 255f
            avgR += alpha / 255f * (rgba[j].toInt() and 0xff)
            avgG += alpha / 255f * (rgba[j + 1].toInt() and 0xff)
            avgB += alpha / 255f * (rgba[j + 2].toInt() and 0xff)
            avgA += alpha
            i++
            j += 4
        }
        if (avgA > 0f) {
            avgR /= avgA
            avgG /= avgA
            avgB /= avgA
        }

        val hasAlpha = avgA < w * h
        val lLimit = if (hasAlpha) 5 else 7
        val maxEdge = maxOf(w, h).toFloat()
        val lx = maxOf(1, (lLimit * w / maxEdge).roundToInt())
        val ly = maxOf(1, (lLimit * h / maxEdge).roundToInt())

        val l = FloatArray(w * h)
        val p = FloatArray(w * h)
        val q = FloatArray(w * h)
        val a = FloatArray(w * h)

        i = 0
        j = 0
        while (i < w * h) {
            val alpha = (rgba[j + 3].toInt() and 0xff) / 255f
            val r = avgR * (1f - alpha) + alpha / 255f * (rgba[j].toInt() and 0xff)
            val g = avgG * (1f - alpha) + alpha / 255f * (rgba[j + 1].toInt() and 0xff)
            val b = avgB * (1f - alpha) + alpha / 255f * (rgba[j + 2].toInt() and 0xff)
            l[i] = (r + g + b) / 3f
            p[i] = (r + g) / 2f - b
            q[i] = r - g
            a[i] = alpha
            i++
            j += 4
        }

        val (lDc, lAc, lScale) = encodeChannel(l, w, h, maxOf(3, lx), maxOf(3, ly))
        val (pDc, pAc, pScale) = encodeChannel(p, w, h, 3, 3)
        val (qDc, qAc, qScale) = encodeChannel(q, w, h, 3, 3)
        val (aDc, aAc, aScale) = if (hasAlpha) {
            encodeChannel(a, w, h, 5, 5)
        } else {
            ChannelEncoding(1f, FloatArray(0), 1f)
        }

        val isLandscape = w > h
        val header24 = (63f * lDc).roundToInt() or
            ((31.5f + 31.5f * pDc).roundToInt() shl 6) or
            ((31.5f + 31.5f * qDc).roundToInt() shl 12) or
            ((31f * lScale).roundToInt() shl 18) or
            (if (hasAlpha) 1 shl 23 else 0)
        val header16 = (if (isLandscape) ly else lx) or
            ((63f * pScale).roundToInt() shl 3) or
            ((63f * qScale).roundToInt() shl 9) or
            (if (isLandscape) 1 shl 15 else 0)

        val acStart = if (hasAlpha) 6 else 5
        val acCount = lAc.size + pAc.size + qAc.size + (if (hasAlpha) aAc.size else 0)
        val hash = ByteArray(acStart + (acCount + 1) / 2)
        hash[0] = header24.toByte()
        hash[1] = (header24 shr 8).toByte()
        hash[2] = (header24 shr 16).toByte()
        hash[3] = header16.toByte()
        hash[4] = (header16 shr 8).toByte()
        if (hasAlpha) {
            hash[5] = ((15f * aDc).roundToInt() or ((15f * aScale).roundToInt() shl 4)).toByte()
        }

        var acIndex = 0
        fun writeAc(ac: FloatArray) {
            for (f in ac) {
                val byteIdx = acStart + (acIndex shr 1)
                val nibble = (15f * f).roundToInt().coerceIn(0, 15) shl ((acIndex and 1) * 4)
                hash[byteIdx] = ((hash[byteIdx].toInt() and 0xff) or nibble).toByte()
                acIndex++
            }
        }
        writeAc(lAc)
        writeAc(pAc)
        writeAc(qAc)
        if (hasAlpha) writeAc(aAc)
        return hash
    }

    private data class ChannelEncoding(
        val dc: Float,
        val ac: FloatArray,
        val scale: Float,
    )

    private fun encodeChannel(
        channel: FloatArray,
        w: Int,
        h: Int,
        nx: Int,
        ny: Int,
    ): ChannelEncoding {
        var dc = 0f
        val acList = ArrayList<Float>()
        var scale = 0f
        val fx = FloatArray(w)
        for (cy in 0 until ny) {
            var cx = 0
            while (cx * ny < nx * (ny - cy)) {
                var f = 0f
                for (x in 0 until w) {
                    fx[x] = cos(PI / w * cx * (x + 0.5)).toFloat()
                }
                for (y in 0 until h) {
                    val fy = cos(PI / h * cy * (y + 0.5)).toFloat()
                    val row = y * w
                    for (x in 0 until w) {
                        f += channel[row + x] * fx[x] * fy
                    }
                }
                f /= (w * h)
                if (cx > 0 || cy > 0) {
                    acList.add(f)
                    scale = maxOf(scale, abs(f))
                } else {
                    dc = f
                }
                cx++
            }
        }
        val ac = FloatArray(acList.size)
        if (scale > 0f) {
            val inv = 0.5f / scale
            for (k in acList.indices) {
                ac[k] = 0.5f + inv * acList[k]
            }
        }
        return ChannelEncoding(dc, ac, scale)
    }

    fun thumbHashToApproximateAspectRatio(hash: ByteArray): Float {
        require(hash.size >= 5) { "ThumbHash too short" }
        val header = hash[3].toInt() and 0xff
        val hasAlpha = (hash[2].toInt() and 0x80) != 0
        val isLandscape = (hash[4].toInt() and 0x80) != 0
        val lx = if (isLandscape) (if (hasAlpha) 5 else 7) else (header and 7)
        val ly = if (isLandscape) (header and 7) else (if (hasAlpha) 5 else 7)
        return maxOf(1, lx).toFloat() / maxOf(1, ly).toFloat()
    }

    fun thumbHashToRGBA(hash: ByteArray): Image {
        require(hash.size >= 5) { "ThumbHash too short" }

        val header24 = (hash[0].toInt() and 0xff) or
            ((hash[1].toInt() and 0xff) shl 8) or
            ((hash[2].toInt() and 0xff) shl 16)
        val header16 = (hash[3].toInt() and 0xff) or
            ((hash[4].toInt() and 0xff) shl 8)

        val lDc = (header24 and 63) / 63f
        val pDc = ((header24 shr 6) and 63) / 31.5f - 1f
        val qDc = ((header24 shr 12) and 63) / 31.5f - 1f
        val lScale = ((header24 shr 18) and 31) / 31f
        val hasAlpha = (header24 shr 23) != 0
        val pScale = ((header16 shr 3) and 63) / 63f
        val qScale = ((header16 shr 9) and 63) / 63f
        val isLandscape = (header16 shr 15) != 0
        val lx = maxOf(3, if (isLandscape) (if (hasAlpha) 5 else 7) else (header16 and 7))
        val ly = maxOf(3, if (isLandscape) (header16 and 7) else (if (hasAlpha) 5 else 7))
        if (hasAlpha) require(hash.size >= 6) { "ThumbHash missing alpha byte" }
        val aDc = if (hasAlpha) (hash[5].toInt() and 15) / 15f else 1f
        val aScale = if (hasAlpha) ((hash[5].toInt() shr 4) and 15) / 15f else 1f

        val acStart = if (hasAlpha) 6 else 5
        var acIndex = 0
        fun decodeChannel(nx: Int, ny: Int, scale: Float): FloatArray {
            val ac = ArrayList<Float>()
            for (cy in 0 until ny) {
                var cx = if (cy > 0) 0 else 1
                while (cx * ny < nx * (ny - cy)) {
                    val byteIdx = acStart + (acIndex shr 1)
                    val byteVal = if (byteIdx < hash.size) hash[byteIdx].toInt() and 0xff else 0x88
                    val nibble = (byteVal shr ((acIndex and 1) * 4)) and 15
                    ac.add((nibble / 7.5f - 1f) * scale)
                    acIndex++
                    cx++
                }
            }
            return ac.toFloatArray()
        }

        val lAc = decodeChannel(lx, ly, lScale)
        val pAc = decodeChannel(3, 3, pScale * 1.25f)
        val qAc = decodeChannel(3, 3, qScale * 1.25f)
        val aAc = if (hasAlpha) decodeChannel(5, 5, aScale) else FloatArray(0)

        val ratio = thumbHashToApproximateAspectRatio(hash)
        val w = maxOf(1, (if (ratio > 1f) 32f else 32f * ratio).roundToInt())
        val h = maxOf(1, (if (ratio > 1f) 32f / ratio else 32f).roundToInt())
        val rgba = ByteArray(w * h * 4)

        val fxCount = maxOf(lx, if (hasAlpha) 5 else 3)
        val fyCount = maxOf(ly, if (hasAlpha) 5 else 3)
        val fx = FloatArray(fxCount)
        val fy = FloatArray(fyCount)

        var i = 0
        for (y in 0 until h) {
            for (cy in 0 until fyCount) {
                fy[cy] = cos(PI / h * (y + 0.5) * cy).toFloat()
            }
            for (x in 0 until w) {
                var l = lDc
                var p = pDc
                var q = qDc
                var a = aDc

                for (cx in 0 until fxCount) {
                    fx[cx] = cos(PI / w * (x + 0.5) * cx).toFloat()
                }

                var j = 0
                for (cy in 0 until ly) {
                    val fy2 = fy[cy] * 2f
                    var cx = if (cy > 0) 0 else 1
                    while (cx * ly < lx * (ly - cy)) {
                        l += lAc[j++] * fx[cx] * fy2
                        cx++
                    }
                }

                j = 0
                for (cy in 0 until 3) {
                    val fy2 = fy[cy] * 2f
                    var cx = if (cy > 0) 0 else 1
                    while (cx < 3 - cy) {
                        val f = fx[cx] * fy2
                        p += pAc[j] * f
                        q += qAc[j] * f
                        j++
                        cx++
                    }
                }

                if (hasAlpha) {
                    j = 0
                    for (cy in 0 until 5) {
                        val fy2 = fy[cy] * 2f
                        var cx = if (cy > 0) 0 else 1
                        while (cx < 5 - cy) {
                            a += aAc[j++] * fx[cx] * fy2
                            cx++
                        }
                    }
                }

                val b = l - 2f / 3f * p
                val r = (3f * l - b + q) / 2f
                val g = r - q
                rgba[i++] = (r.coerceIn(0f, 1f) * 255f).toInt().toByte()
                rgba[i++] = (g.coerceIn(0f, 1f) * 255f).toInt().toByte()
                rgba[i++] = (b.coerceIn(0f, 1f) * 255f).toInt().toByte()
                rgba[i++] = (a.coerceIn(0f, 1f) * 255f).toInt().toByte()
            }
        }
        return Image(w, h, rgba)
    }

    fun thumbHashToBitmap(b64: String): Bitmap? = runCatching {
        val hash = decodeBase64(b64)
        val image = thumbHashToRGBA(hash)
        val count = image.width * image.height
        val pixels = IntArray(count)
        var j = 0
        for (i in 0 until count) {
            val r = image.rgba[j++].toInt() and 0xff
            val g = image.rgba[j++].toInt() and 0xff
            val b = image.rgba[j++].toInt() and 0xff
            val a = image.rgba[j++].toInt() and 0xff
            pixels[i] = (a shl 24) or (r shl 16) or (g shl 8) or b
        }
        Bitmap.createBitmap(pixels, image.width, image.height, Bitmap.Config.ARGB_8888)
    }.getOrNull()

    fun decodeImageBitmap(b64: String): ImageBitmap? {
        val key = b64.trim()
        if (key.isEmpty()) return null
        imageBitmapCache.get(key)?.let { return it }
        val bitmap = thumbHashToBitmap(key) ?: return null
        return bitmap.asImageBitmap().also { imageBitmapCache.put(key, it) }
    }

    fun aspectRatio(b64: String?): Float? {
        if (b64.isNullOrBlank()) return null
        return runCatching { thumbHashToApproximateAspectRatio(decodeBase64(b64)) }.getOrNull()
    }

    fun bitmapToThumbHashBase64(bitmap: Bitmap): String? = runCatching {
        val srcW = bitmap.width
        val srcH = bitmap.height
        if (srcW <= 0 || srcH <= 0) return null

        val maxDim = maxOf(srcW, srcH)
        val scale = if (maxDim > MAX_INPUT_EDGE) MAX_INPUT_EDGE.toFloat() / maxDim else 1f
        val dstW = maxOf(1, (srcW * scale).roundToInt()).coerceAtMost(MAX_INPUT_EDGE)
        val dstH = maxOf(1, (srcH * scale).roundToInt()).coerceAtMost(MAX_INPUT_EDGE)

        val scaled = if (dstW == srcW && dstH == srcH) {
            bitmap
        } else {
            Bitmap.createScaledBitmap(bitmap, dstW, dstH, true)
        }
        val argb = if (scaled.config == Bitmap.Config.ARGB_8888) {
            scaled
        } else {
            scaled.copy(Bitmap.Config.ARGB_8888, false)
        }
        try {
            val pixels = IntArray(dstW * dstH)
            argb.getPixels(pixels, 0, dstW, 0, 0, dstW, dstH)
            val rgba = ByteArray(dstW * dstH * 4)
            var j = 0
            for (px in pixels) {
                rgba[j++] = ((px shr 16) and 0xff).toByte()
                rgba[j++] = ((px shr 8) and 0xff).toByte()
                rgba[j++] = (px and 0xff).toByte()
                rgba[j++] = ((px ushr 24) and 0xff).toByte()
            }
            Base64.getEncoder().encodeToString(rgbaToThumbHash(dstW, dstH, rgba))
        } finally {
            if (argb !== scaled && argb !== bitmap) argb.recycle()
            if (scaled !== bitmap) scaled.recycle()
        }
    }.getOrNull()

    private fun decodeBase64(raw: String): ByteArray {
        val normalized = raw.trim().replace('-', '+').replace('_', '/')
        val padded = when (normalized.length % 4) {
            2 -> "$normalized=="
            3 -> "$normalized="
            else -> normalized
        }
        return Base64.getDecoder().decode(padded)
    }
}