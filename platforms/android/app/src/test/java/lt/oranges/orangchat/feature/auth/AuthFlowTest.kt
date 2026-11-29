package lt.oranges.orangchat.feature.auth

import kotlinx.serialization.json.JsonPrimitive
import lt.oranges.orangchat.data.remote.PasskeyChallenge
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class AuthFlowTest {
    @Test
    fun `parses https mobile oauth callback with token or error`() {
        val ok = GoogleOAuth.callbackFrom("https://chat.oranges.lt/auth/mobile/callback?token=550e8400-e29b-41d4-a716-446655440000")
        assertEquals("550e8400-e29b-41d4-a716-446655440000", ok?.token)
        assertNull(ok?.error)

        val trailingSlash = GoogleOAuth.callbackFrom("https://chat.oranges.lt/auth/mobile/callback/?error=totp_required")
        assertNull(trailingSlash?.token)
        assertEquals("totp_required", trailingSlash?.error)
    }

    @Test
    fun `parses custom-scheme oauth fallback without colliding with qr login`() {
        val fallback = GoogleOAuth.callbackFrom("orangchat://login?oauthToken=abc_123-def")
        assertEquals("abc_123-def", fallback?.token)
        assertNull(fallback?.error)

        val fallbackErr = GoogleOAuth.callbackFrom("orangchat://login?oauthError=oauth_cancelled")
        assertNull(fallbackErr?.token)
        assertEquals("oauth_cancelled", fallbackErr?.error)

        assertNull(GoogleOAuth.callbackFrom("orangchat://login?token=550e8400-e29b-41d4-a716-446655440000"))
        assertNull(GoogleOAuth.callbackFrom("https://evil.example/auth/mobile/callback?token=abc"))
    }

    @Test
    fun `totp errors preserve needsTwoFactor and do not kick user back to login`() {
        val wrongCode = AuthViewModel.reduceHttpError(
            code = 401,
            body = """{"error":"That code isn't right. Try the current one.","code":"2fa_required"}""",
            keepTwoFactor = true,
            loginToken = null,
            passkeyPrompt = null,
            skipPasskey = true,
        )
        assertTrue(wrongCode.needsTwoFactor)
        assertTrue(wrongCode.skipPasskey)
        assertEquals("That code isn't right. Try the current one.", wrongCode.error)

        val rateLimited = AuthViewModel.reduceHttpError(
            code = 429,
            body = """{"error":"Too many attempts. Wait a moment."}""",
            keepTwoFactor = true,
            loginToken = null,
            passkeyPrompt = null,
            skipPasskey = true,
        )
        assertTrue(rateLimited.needsTwoFactor)
        assertTrue(rateLimited.skipPasskey)
        assertEquals("Too many attempts. Wait a moment.", rateLimited.error)

        val unexpected401 = AuthViewModel.reduceHttpError(
            code = 401,
            body = """{"error":"Unauthorized"}""",
            keepTwoFactor = true,
            loginToken = null,
            passkeyPrompt = null,
            skipPasskey = false,
        )
        assertTrue(unexpected401.needsTwoFactor)
        assertEquals("Unauthorized", unexpected401.error)
    }

    @Test
    fun `initial 2fa challenge enters totp step without showing an error`() {
        val challenge = AuthViewModel.reduceHttpError(
            code = 401,
            body = """{"error":"Enter the code from your authenticator app","code":"2fa_required"}""",
            keepTwoFactor = false,
            loginToken = null,
            passkeyPrompt = null,
            skipPasskey = false,
        )
        assertTrue(challenge.needsTwoFactor)
        assertNull(challenge.error)
    }

    @Test
    fun `non-2fa login error resets stale skipPasskey flag and keeps email loginToken`() {
        val badCreds = AuthViewModel.reduceHttpError(
            code = 401,
            body = """{"error":"Invalid email, username, or password"}""",
            keepTwoFactor = false,
            loginToken = null,
            passkeyPrompt = null,
            skipPasskey = true,
        )
        assertFalse(badCreds.needsTwoFactor)
        assertFalse(badCreds.skipPasskey)
        assertEquals("Invalid email, username, or password", badCreds.error)

        val badEmailCode = AuthViewModel.reduceHttpError(
            code = 401,
            body = """{"error":"Invalid or expired code"}""",
            keepTwoFactor = false,
            loginToken = "tok-123",
            passkeyPrompt = null,
            skipPasskey = false,
        )
        assertEquals("tok-123", badEmailCode.loginToken)
        assertEquals("Invalid or expired code", badEmailCode.error)
    }

    @Test
    fun `passkeyPrompt is retained on transient errors and dropped when ceremony was consumed`() {
        val prompt = PasskeyChallenge(JsonPrimitive("ok"), "ceremony-1")

        val serverBusy = AuthViewModel.reduceHttpError(
            code = 503,
            body = "",
            keepTwoFactor = false,
            loginToken = null,
            passkeyPrompt = prompt,
            skipPasskey = false,
        )
        assertEquals(prompt, serverBusy.passkeyPrompt)

        val rejected = AuthViewModel.reduceHttpError(
            code = 401,
            body = """{"error":"That passkey wasn't accepted"}""",
            keepTwoFactor = false,
            loginToken = null,
            passkeyPrompt = prompt,
            skipPasskey = false,
        )
        assertNull(rejected.passkeyPrompt)
        assertEquals("That passkey wasn't accepted", rejected.error)
    }
}