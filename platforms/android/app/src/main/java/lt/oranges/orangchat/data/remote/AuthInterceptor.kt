package lt.oranges.orangchat.data.remote

import lt.oranges.orangchat.BuildConfig
import lt.oranges.orangchat.data.local.TokenStore
import okhttp3.HttpUrl
import okhttp3.HttpUrl.Companion.toHttpUrl
import okhttp3.Interceptor
import okhttp3.Response
import javax.inject.Inject
import javax.inject.Singleton

private val apiUrl = BuildConfig.API_BASE_URL.toHttpUrl()

internal fun HttpUrl.isApiOrigin(): Boolean =
    scheme == apiUrl.scheme && host == apiUrl.host && port == apiUrl.port

@Singleton
class AuthInterceptor @Inject constructor(
    private val tokenStore: TokenStore,
) : Interceptor {
    override fun intercept(chain: Interceptor.Chain): Response {
        if (!chain.request().url.isApiOrigin()) return chain.proceed(chain.request())
        val token = tokenStore.accessToken
        val request = if (token != null) {
            chain.request().newBuilder()
                .header("Authorization", "Bearer $token")
                .build()
        } else {
            chain.request()
        }
        return chain.proceed(request)
    }
}