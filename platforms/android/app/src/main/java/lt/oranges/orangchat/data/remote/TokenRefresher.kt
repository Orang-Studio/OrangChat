package lt.oranges.orangchat.data.remote

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import lt.oranges.orangchat.data.local.TokenStore
import lt.oranges.orangchat.data.model.AuthResult
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.MediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import java.util.Base64
import javax.inject.Provider

object JwtExpiry {
    private val parser = Json { ignoreUnknownKeys = true }

    fun isExpiredOrExpiringSoon(
        token: String?,
        leewaySeconds: Long = 60L,
        nowEpochSeconds: Long = System.currentTimeMillis() / 1000L,
    ): Boolean {
        if (token.isNullOrBlank()) return false
        return runCatching {
            val parts = token.split('.')
            if (parts.size != 3) return false
            val payloadBytes = Base64.getUrlDecoder().decode(parts[1])
            val payload = parser.parseToJsonElement(String(payloadBytes, Charsets.UTF_8)).jsonObject
            val exp = payload["exp"]?.jsonPrimitive?.longOrNull ?: return false
            exp - leewaySeconds <= nowEpochSeconds
        }.getOrDefault(false)
    }
}

class TokenRefresher(
    private val tokenStore: TokenStore,
    private val baseUrlProvider: Provider<String>,
    private val clientProvider: Provider<OkHttpClient>,
    private val json: Json,
    private val cookieJar: PersistentCookieJar? = null,
) {
    sealed interface Result {
        data class Refreshed(val accessToken: String) : Result
        data object Rejected : Result
        data object Unreachable : Result
    }

    @Synchronized
    fun refresh(staleToken: String?): Result {
        val current = tokenStore.accessToken
        if (staleToken != null && current != null && current != staleToken) {
            return Result.Refreshed(current)
        }
        if (staleToken == null && current != null && !JwtExpiry.isExpiredOrExpiringSoon(current, 30L)) {
            return Result.Refreshed(current)
        }
        return runRefresh(current)
    }

    private fun runRefresh(tokenBeforeCall: String?): Result {
        return try {
            val url = baseUrlProvider.get().trimEnd('/') + "/auth/refresh"
            val httpUrl = url.toHttpUrlOrNull()
            if (cookieJar != null && httpUrl != null && !cookieJar.hasValidCookieFor(httpUrl, REFRESH_COOKIE_NAME)) {
                cookieJar.reloadFromDisk()
            }
            val req = Request.Builder()
                .url(url)
                .post(ByteArray(0).toRequestBody(null))
                .build()
            clientProvider.get().newCall(req).execute().use { resp ->
                val contentType = resp.body?.contentType()
                val body = resp.body?.string()
                if (!resp.isSuccessful) {
                    val failure = classifyFailure(resp.code, contentType, body)
                    if (failure == Result.Rejected) {
                        val latest = tokenStore.accessToken
                        if (latest != null && latest != tokenBeforeCall) {
                            return Result.Refreshed(latest)
                        }
                    }
                    return failure
                }
                if (body == null) return Result.Unreachable
                val token = runCatching {
                    json.decodeFromString(AuthResult.serializer(), body).tokens.accessToken
                }.getOrNull() ?: runCatching {
                    json.parseToJsonElement(body)
                        .jsonObject["tokens"]
                        ?.jsonObject?.get("accessToken")
                        ?.jsonPrimitive?.content
                        ?.takeIf { it.isNotBlank() }
                }.getOrNull() ?: return Result.Unreachable
                tokenStore.setAccessToken(token)
                Result.Refreshed(token)
            }
        } catch (_: Exception) {
            Result.Unreachable
        }
    }

    private fun classifyFailure(
        code: Int,
        contentType: MediaType?,
        body: String?,
    ): Result {
        if (code != 401) return Result.Unreachable
        if (contentType?.subtype?.contains("json", ignoreCase = true) != true) {
            return Result.Unreachable
        }
        val isAuthoritativeRejection = runCatching {
            val obj = json.parseToJsonElement(body ?: return@runCatching false).jsonObject
            if (!obj.containsKey("error")) return@runCatching false
            val errCode = obj["code"]?.jsonPrimitive?.content.orEmpty()
            val errMsg = obj["error"]?.jsonPrimitive?.content.orEmpty()
            if (errCode.contains("rate_limit", ignoreCase = true) ||
                errMsg.contains("too many requests", ignoreCase = true)
            ) {
                return@runCatching false
            }
            true
        }.getOrDefault(false)
        return if (isAuthoritativeRejection) Result.Rejected else Result.Unreachable
    }

    private companion object {
        const val REFRESH_COOKIE_NAME = "oc_refresh"
    }
}