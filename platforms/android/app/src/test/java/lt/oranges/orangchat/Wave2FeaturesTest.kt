package lt.oranges.orangchat

import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import lt.oranges.orangchat.crypto.E2eePayloads
import lt.oranges.orangchat.crypto.SealedAttachmentRef
import lt.oranges.orangchat.data.model.Attachment
import lt.oranges.orangchat.data.model.OAuthProviderInfo
import lt.oranges.orangchat.data.remote.QrActionResult
import lt.oranges.orangchat.data.remote.UpdateMeRequest
import lt.oranges.orangchat.feature.auth.AuthViewModel
import lt.oranges.orangchat.feature.qrlogin.QrLoginLink
import lt.oranges.orangchat.util.ThumbHash
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.abs

class Wave2FeaturesTest {
    private val appJson = Json {
        ignoreUnknownKeys = true
        isLenient = true
        explicitNulls = false
        encodeDefaults = false
        coerceInputValues = true
    }

    @Test
    fun `qr login link parses token with optional pair secret`() {
        val withSecret = QrLoginLink.parse("orangchat://login?token=abc-123&p=AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8")
        assertEquals("abc-123", withSecret?.token)
        assertEquals("AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8", withSecret?.pairSecret)

        val encodedSecret = QrLoginLink.parse("orangchat://login?token=abc-123&p=AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8%3D")
        assertEquals("abc-123", encodedSecret?.token)
        assertEquals("AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8=", encodedSecret?.pairSecret)

        val withoutSecret = QrLoginLink.parse("orangchat://login?token=abc-123")
        assertEquals("abc-123", withoutSecret?.token)
        assertNull(withoutSecret?.pairSecret)

        assertNull(QrLoginLink.parse("orangchat://verify?token=abc-123"))
        assertNull(QrLoginLink.parse("https://chat.oranges.lt/login?token=abc-123"))
    }

    @Test
    fun `update me request serializes empty typingText when explicitly cleared`() {
        val cleared = appJson.encodeToString(UpdateMeRequest(typingText = ""))
        assertTrue("Expected typingText:\"\" in $cleared", cleared.contains("\"typingText\":\"\""))

        val omitted = appJson.encodeToString(UpdateMeRequest(typingIndicators = true))
        assertFalse("Expected typingText omitted in $omitted", omitted.contains("typingText"))
    }

    @Test
    fun `qr scan result decodes pending e2ee payload`() {
        val result = appJson.decodeFromString<QrActionResult>(
            """
            {
              "ok": true,
              "userAgent": "Mozilla/5.0",
              "ip": "127.0.0.1",
              "e2ee": {
                "transferId": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                "ikSigPub": "c2ln",
                "ikDhPub": "ZGg=",
                "deviceName": "Desktop Linux",
                "platform": "desktop",
                "logHead": { "seq": 3, "entryHash": "aGFzaA==" }
              }
            }
            """.trimIndent(),
        )
        assertTrue(result.ok)
        assertEquals("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", result.e2ee?.transferId)
        assertEquals(3, result.e2ee?.logHead?.seq)
        assertEquals("aGFzaA==", result.e2ee?.logHead?.entryHash)
    }

    @Test
    fun `thumbhash roundtrips opaque and alpha images`() {
        val w = 16
        val h = 8
        val rgba = ByteArray(w * h * 4)
        for (i in 0 until w * h) {
            rgba[i * 4] = 240.toByte()
            rgba[i * 4 + 1] = 100.toByte()
            rgba[i * 4 + 2] = 30.toByte()
            rgba[i * 4 + 3] = 255.toByte()
        }
        val hash = ThumbHash.rgbaToThumbHash(w, h, rgba)
        assertTrue(hash.size >= 5)
        val ratio = ThumbHash.thumbHashToApproximateAspectRatio(hash)
        assertTrue("Expected landscape ratio > 1.5, got $ratio", ratio > 1.5f)

        val decoded = ThumbHash.thumbHashToRGBA(hash)
        assertTrue(decoded.width > decoded.height)
        val center = (decoded.height / 2 * decoded.width + decoded.width / 2) * 4
        val r = decoded.rgba[center].toInt() and 0xff
        val g = decoded.rgba[center + 1].toInt() and 0xff
        val b = decoded.rgba[center + 2].toInt() and 0xff
        val a = decoded.rgba[center + 3].toInt() and 0xff
        assertTrue("r=$r", abs(r - 240) <= 20)
        assertTrue("g=$g", abs(g - 100) <= 20)
        assertTrue("b=$b", abs(b - 30) <= 20)
        assertEquals(255, a)

        val alphaRgba = ByteArray(8 * 12 * 4)
        for (i in 0 until 8 * 12) {
            alphaRgba[i * 4] = 50.toByte()
            alphaRgba[i * 4 + 1] = 180.toByte()
            alphaRgba[i * 4 + 2] = 220.toByte()
            alphaRgba[i * 4 + 3] = 128.toByte()
        }
        val alphaHash = ThumbHash.rgbaToThumbHash(8, 12, alphaRgba)
        val alphaDecoded = ThumbHash.thumbHashToRGBA(alphaHash)
        assertTrue(alphaDecoded.height > alphaDecoded.width)
        val alphaCenter = (alphaDecoded.height / 2 * alphaDecoded.width + alphaDecoded.width / 2) * 4
        val decA = alphaDecoded.rgba[alphaCenter + 3].toInt() and 0xff
        assertTrue("decA=$decA", abs(decA - 128) <= 25)
    }

    @Test
    fun `attachment and sealed ref serialize thumbhash`() {
        val attachment = appJson.decodeFromString<Attachment>(
            """
            {
              "id": "att-1",
              "url": "/attachments/att-1.png",
              "filename": "photo.png",
              "contentType": "image/png",
              "size": 2048,
              "thumbhash": "1QcSHQRnh493V4dIh4eXh1h4kJUI"
            }
            """.trimIndent(),
        )
        assertEquals("1QcSHQRnh493V4dIh4eXh1h4kJUI", attachment.thumbhash)

        val ref = SealedAttachmentRef(
            fileId = "f1",
            attachmentId = "att-1",
            key = "a2V5",
            nonce = "bm9uY2U=",
            filename = "photo.png",
            contentType = "image/png",
            size = 2048,
            thumbhash = "1QcSHQRnh493V4dIh4eXh1h4kJUI",
        )
        val decoded = E2eePayloads.decodeAttachments(E2eePayloads.encodeAttachments(listOf(ref))).single()
        assertEquals("1QcSHQRnh493V4dIh4eXh1h4kJUI", decoded.thumbhash)
    }

    @Test
    fun `oauth providers standardize proton mail label`() {
        val merged = AuthViewModel.mergeOAuthProviders(
            listOf(
                OAuthProviderInfo("proton", "Proton", configured = true),
                OAuthProviderInfo("apple", "Apple", configured = true),
            ),
        )
        val proton = merged.firstOrNull { it.id == "proton" }
        assertNotNull(proton)
        assertEquals("Proton Mail", proton?.label)
        assertTrue(proton?.configured == true)
        assertEquals(6, merged.size)
    }
}