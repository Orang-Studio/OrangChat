package lt.oranges.orangchat.feature.auth

import java.net.URI
import java.net.URLDecoder
import java.nio.charset.StandardCharsets

data class GoogleOAuthCallback(
    val token: String? = null,
    val error: String? = null,
    val oauth2fa: String? = null,
)

object GoogleOAuth {
    private val VALUE = Regex("^[A-Za-z0-9_-]{1,64}$")

    fun startUrl(apiBaseUrl: String, provider: String = "google"): String =
        "${apiBaseUrl.trimEnd('/')}/auth/oauth/${provider.lowercase()}?client=android"

    fun callbackFrom(url: String): GoogleOAuthCallback? {
        val uri = runCatching { URI(url) }.getOrNull() ?: return null
        val scheme = uri.scheme?.lowercase()
        val host = uri.host?.lowercase()
        val values = uri.rawQuery.orEmpty()
            .split('&')
            .mapNotNull { part ->
                part.split('=', limit = 2)
                    .takeIf { it.size == 2 }
                    ?.let { decode(it[0]) to decode(it[1]) }
            }
            .toMap()

        if (scheme == "https" && host == "chat.oranges.lt" && uri.path?.trimEnd('/') == "/auth/mobile/callback") {
            val token = values["token"]?.takeIf(VALUE::matches)
            val error = values["error"]?.takeIf(VALUE::matches)
            val oauth2fa = values["oauth2fa"]?.takeIf(VALUE::matches)
            return GoogleOAuthCallback(token, error, oauth2fa)
                .takeIf { token != null || error != null || oauth2fa != null }
        }
        if (scheme == "orangchat" && host == "login") {
            val token = values["oauthToken"]?.takeIf(VALUE::matches)
            val error = values["oauthError"]?.takeIf(VALUE::matches)
            val oauth2fa = values["oauth2fa"]?.takeIf(VALUE::matches)
            return GoogleOAuthCallback(token, error, oauth2fa)
                .takeIf { token != null || error != null || oauth2fa != null }
        }
        return null
    }

    private fun decode(value: String): String =
        runCatching { URLDecoder.decode(value, StandardCharsets.UTF_8.name()) }.getOrDefault("")
}