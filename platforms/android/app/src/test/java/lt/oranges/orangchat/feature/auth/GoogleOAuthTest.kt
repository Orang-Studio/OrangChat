package lt.oranges.orangchat.feature.auth

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class GoogleOAuthTest {
    @Test
    fun `builds the Android Google OAuth start URL`() {
        assertEquals(
            "https://chat.oranges.lt/api/auth/oauth/google?client=android",
            GoogleOAuth.startUrl("https://chat.oranges.lt/api/"),
        )
        assertEquals(
            "https://chat.oranges.lt/api/auth/oauth/discord?client=android",
            GoogleOAuth.startUrl("https://chat.oranges.lt/api/", "discord"),
        )
        assertEquals(
            "https://chat.oranges.lt/api/auth/oauth/microsoft?client=android",
            GoogleOAuth.startUrl("https://chat.oranges.lt/api/", "Microsoft"),
        )
    }

    @Test
    fun `accepts a valid one-time callback token`() {
        assertEquals(
            GoogleOAuthCallback(token = "12345678-abcd-4321-abcd-123456789abc"),
            GoogleOAuth.callbackFrom(
                "https://chat.oranges.lt/auth/mobile/callback?token=12345678-abcd-4321-abcd-123456789abc",
            ),
        )
    }

    @Test
    fun `accepts a provider error callback`() {
        assertEquals(
            GoogleOAuthCallback(error = "oauth_failed"),
            GoogleOAuth.callbackFrom(
                "https://chat.oranges.lt/auth/mobile/callback?error=oauth_failed",
            ),
        )
    }

    @Test
    fun `rejects callbacks for another scheme or malformed values`() {
        assertNull(GoogleOAuth.callbackFrom("orangchat://oauth?token=good-token"))
        assertNull(
            GoogleOAuth.callbackFrom(
                "https://chat.oranges.lt/auth/mobile/callback?token=bad%20token",
            ),
        )
    }
}