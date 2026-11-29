package lt.oranges.orangchat.data.remote

import lt.oranges.orangchat.data.local.TokenStore
import okhttp3.Authenticator
import okhttp3.Request
import okhttp3.Response
import okhttp3.Route

class TokenAuthenticator(
    private val tokenStore: TokenStore,
    private val tokenRefresher: TokenRefresher,
) : Authenticator {
    override fun authenticate(route: Route?, response: Response): Request? {
        if (!response.request.url.isApiOrigin()) return null
        val path = response.request.url.encodedPath
        if (path.contains("/auth/") && !BEARER_AUTH_PATH.containsMatchIn(path)) return null
        if (responseCount(response) >= 2) return null

        val sent = response.request.header("Authorization")?.removePrefix("Bearer ")
        val current = tokenStore.accessToken
        if (sent == null && current != null) {
            return response.request.newBuilder()
                .header("Authorization", "Bearer $current")
                .build()
        }
        if (sent != null && current != null && current != sent) {
            return response.request.newBuilder()
                .header("Authorization", "Bearer $current")
                .build()
        }
        return when (val result = tokenRefresher.refresh(sent)) {
            is TokenRefresher.Result.Refreshed ->
                response.request.newBuilder()
                    .header("Authorization", "Bearer ${result.accessToken}")
                    .build()
            TokenRefresher.Result.Rejected -> {
                val latest = tokenStore.accessToken
                if (latest == null || latest == sent) {
                    tokenStore.clear()
                }
                null
            }
            TokenRefresher.Result.Unreachable -> null
        }
    }

    private fun responseCount(response: Response): Int {
        var count = 1
        var prior = response.priorResponse
        while (prior != null) {
            count++
            prior = prior.priorResponse
        }
        return count
    }

    private companion object {
        val BEARER_AUTH_PATH = Regex("/auth/(me|sessions|lockdown|qr/scan|qr/approve)(/|$)")
    }
}