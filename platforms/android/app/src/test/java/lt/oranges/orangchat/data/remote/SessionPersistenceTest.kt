package lt.oranges.orangchat.data.remote

import android.content.SharedPreferences
import kotlinx.serialization.json.Json
import lt.oranges.orangchat.data.local.TokenStore
import okhttp3.Cookie
import okhttp3.HttpUrl.Companion.toHttpUrl
import okhttp3.Interceptor
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Protocol
import okhttp3.Request
import okhttp3.Response
import okhttp3.ResponseBody.Companion.toResponseBody
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.IOException
import java.util.Base64
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import javax.inject.Provider

class SessionPersistenceTest {
    private val json = Json {
        ignoreUnknownKeys = true
        isLenient = true
        explicitNulls = false
        encodeDefaults = false
        coerceInputValues = true
    }


    @Test
    fun `JwtExpiry detects expired, expiring-soon, valid, and malformed tokens`() {
        val now = 1_750_000_000L
        val expired = makeJwt(exp = now - 10)
        val expiringSoon = makeJwt(exp = now + 30)
        val valid = makeJwt(exp = now + 600)

        assertTrue(JwtExpiry.isExpiredOrExpiringSoon(expired, leewaySeconds = 60L, nowEpochSeconds = now))
        assertTrue(JwtExpiry.isExpiredOrExpiringSoon(expiringSoon, leewaySeconds = 60L, nowEpochSeconds = now))
        assertFalse(JwtExpiry.isExpiredOrExpiringSoon(expiringSoon, leewaySeconds = 10L, nowEpochSeconds = now))
        assertFalse(JwtExpiry.isExpiredOrExpiringSoon(valid, leewaySeconds = 60L, nowEpochSeconds = now))

        assertFalse(JwtExpiry.isExpiredOrExpiringSoon(null, leewaySeconds = 60L, nowEpochSeconds = now))
        assertFalse(JwtExpiry.isExpiredOrExpiringSoon("", leewaySeconds = 60L, nowEpochSeconds = now))
        assertFalse(JwtExpiry.isExpiredOrExpiringSoon("opaque-token", leewaySeconds = 60L, nowEpochSeconds = now))
        assertFalse(JwtExpiry.isExpiredOrExpiringSoon("a.!!!not-base64!!!.c", leewaySeconds = 60L, nowEpochSeconds = now))
        assertFalse(JwtExpiry.isExpiredOrExpiringSoon(makeRawJwt("""{"sub":"u1"}"""), leewaySeconds = 60L, nowEpochSeconds = now))
    }

    @Test
    fun `TokenStore separates UI prefs from secure storage and preserves new prefs`() {
        val securePrefs = InMemorySharedPreferences().apply {
            edit()
                .putString(TokenStore.KEY_ACCESS, "tok-1")
                .putString(TokenStore.KEY_RINGTONE_NAME, "Classic")
                .putFloat(TokenStore.KEY_FONT_SCALE, 1.25f)
                .commit()
        }
        val uiPrefs = InMemorySharedPreferences()

        val store = TokenStore(securePrefs, uiPrefs)
        assertEquals("tok-1", store.accessToken)
        assertEquals("Classic", store.ringtoneName)
        assertEquals(1.25f, store.fontScale, 0.001f)
        assertEquals("obsidian", store.themePresetId)
        assertFalse(store.developerMode)
        assertEquals(0.18f, store.backgroundOpacity, 0.001f)

        store.themePresetId = "midnight"
        store.developerMode = true
        store.backgroundOpacity = 0.42f
        assertEquals("midnight", uiPrefs.getString(TokenStore.KEY_THEME_PRESET, null))
        assertTrue(uiPrefs.getBoolean(TokenStore.KEY_DEVELOPER_MODE, false))
        assertEquals(0.42f, uiPrefs.getFloat(TokenStore.KEY_BG_OPACITY, 0f), 0.001f)
        assertFalse(securePrefs.contains(TokenStore.KEY_THEME_PRESET))
        assertFalse(securePrefs.contains(TokenStore.KEY_DEVELOPER_MODE))
        assertFalse(securePrefs.contains(TokenStore.KEY_BG_OPACITY))
    }

    @Test
    fun `PersistentCookieJar migrates legacy StringSet, survives null accessToken, and clears only on session clear`() {
        val futureEpochMs = System.currentTimeMillis() + 86_400_000L
        val url = "https://chat.oranges.lt/api/auth/refresh".toHttpUrl()
        val legacyCookie = Cookie.Builder()
            .name("oc_refresh")
            .value("refresh-legacy-123")
            .hostOnlyDomain("chat.oranges.lt")
            .path("/")
            .expiresAt(futureEpochMs)
            .httpOnly()
            .secure()
            .build()

        val securePrefs = InMemorySharedPreferences().apply {
            edit().putStringSet(TokenStore.KEY_COOKIES, setOf(legacyCookie.toString())).commit()
        }
        val tokenStore = TokenStore(securePrefs, InMemorySharedPreferences())
        tokenStore.setAccessToken("access-1")

        val jar = PersistentCookieJar(tokenStore)
        assertTrue(jar.hasValidCookieFor(url, "oc_refresh"))
        assertEquals("refresh-legacy-123", jar.loadForRequest(url).firstOrNull { it.name == "oc_refresh" }?.value)
        assertNotNull(securePrefs.getString(TokenStore.KEY_COOKIES_JSON, null))

        tokenStore.setAccessToken(null)
        assertTrue(jar.hasValidCookieFor(url, "oc_refresh"))

        tokenStore.clear()
        assertFalse(jar.hasValidCookieFor(url, "oc_refresh"))
        assertNull(securePrefs.getString(TokenStore.KEY_COOKIES_JSON, null))
        assertNull(securePrefs.getStringSet(TokenStore.KEY_COOKIES, null))
    }


    @Test
    fun `TokenRefresher coalesces concurrent calls into a single refresh request`() {
        val securePrefs = InMemorySharedPreferences()
        val tokenStore = TokenStore(securePrefs, InMemorySharedPreferences())
        val staleToken = makeJwt(exp = 100L)
        val freshToken = makeJwt(exp = System.currentTimeMillis() / 1000L + 3600L)
        tokenStore.setAccessToken(staleToken)

        val calls = AtomicInteger(0)
        val client = fakeClient { req ->
            calls.incrementAndGet()
            Thread.sleep(50)
            jsonResponse(req, 200, authResultJson(freshToken))
        }
        val refresher = TokenRefresher(
            tokenStore = tokenStore,
            baseUrlProvider = Provider { "https://chat.oranges.lt/api" },
            clientProvider = Provider { client },
            json = json,
        )

        val pool = Executors.newFixedThreadPool(4)
        val start = CountDownLatch(1)
        val futures = (1..4).map {
            pool.submit<TokenRefresher.Result> {
                start.await(2, TimeUnit.SECONDS)
                refresher.refresh(staleToken)
            }
        }
        start.countDown()
        val results = futures.map { it.get(5, TimeUnit.SECONDS) }
        pool.shutdownNow()

        assertEquals(1, calls.get())
        results.forEach { res ->
            assertEquals(TokenRefresher.Result.Refreshed(freshToken), res)
        }
        assertEquals(freshToken, tokenStore.accessToken)
    }

    @Test
    fun `TokenRefresher returns Unreachable on 5xx, 429, HTML 401, and IOException`() {
        val tokenStore = TokenStore(InMemorySharedPreferences(), InMemorySharedPreferences())
        val stale = makeJwt(exp = 100L)
        tokenStore.setAccessToken(stale)

        fun runCase(handler: (Request) -> Response): TokenRefresher.Result {
            val refresher = TokenRefresher(
                tokenStore = tokenStore,
                baseUrlProvider = Provider { "https://chat.oranges.lt/api" },
                clientProvider = Provider { fakeClient(handler) },
                json = json,
            )
            return refresher.refresh(stale)
        }

        assertEquals(TokenRefresher.Result.Unreachable, runCase { req ->
            jsonResponse(req, 500, """{"error":"internal"}""")
        })
        assertEquals(TokenRefresher.Result.Unreachable, runCase { req ->
            jsonResponse(req, 503, """{"error":"unavailable"}""")
        })
        assertEquals(TokenRefresher.Result.Unreachable, runCase { req ->
            jsonResponse(req, 429, """{"error":"Too many requests"}""")
        })
        assertEquals(TokenRefresher.Result.Unreachable, runCase { req ->
            Response.Builder()
                .request(req)
                .protocol(Protocol.HTTP_1_1)
                .code(401)
                .message("Unauthorized")
                .body("<html><body>Proxy 401</body></html>".toResponseBody("text/html".toMediaType()))
                .build()
        })
        assertEquals(TokenRefresher.Result.Unreachable, runCase { _ ->
            throw IOException("network down")
        })

        assertEquals(TokenRefresher.Result.Rejected, runCase { req ->
            jsonResponse(req, 401, """{"error":"Invalid refresh token"}""")
        })

        assertEquals(stale, tokenStore.accessToken)
    }

    @Test
    fun `TokenAuthenticator never clears TokenStore on transient error or when newer token was installed`() {
        val tokenStore = TokenStore(InMemorySharedPreferences(), InMemorySharedPreferences())
        val oldToken = makeJwt(exp = 100L)
        val newerToken = makeJwt(exp = System.currentTimeMillis() / 1000L + 3600L)
        tokenStore.setAccessToken(oldToken)

        val unreachableRefresher = TokenRefresher(
            tokenStore = tokenStore,
            baseUrlProvider = Provider { "https://chat.oranges.lt/api" },
            clientProvider = Provider { fakeClient { req -> jsonResponse(req, 503, """{"error":"down"}""") } },
            json = json,
        )
        val authUnreachable = TokenAuthenticator(tokenStore, unreachableRefresher)
        val req401 = unauthorizedApiResponse(oldToken)
        assertNull(authUnreachable.authenticate(null, req401))
        assertEquals(oldToken, tokenStore.accessToken)

        val raceRefresher = TokenRefresher(
            tokenStore = tokenStore,
            baseUrlProvider = Provider { "https://chat.oranges.lt/api" },
            clientProvider = Provider {
                fakeClient { req ->
                    tokenStore.setAccessToken(newerToken)
                    jsonResponse(req, 401, """{"error":"Revoked"}""")
                }
            },
            json = json,
        )
        val authRace = TokenAuthenticator(tokenStore, raceRefresher)
        val retryReq = authRace.authenticate(null, unauthorizedApiResponse(oldToken))
        assertNotNull(retryReq)
        assertEquals("Bearer $newerToken", retryReq?.header("Authorization"))
        assertEquals(newerToken, tokenStore.accessToken)

        val rejectedRefresher = TokenRefresher(
            tokenStore = tokenStore,
            baseUrlProvider = Provider { "https://chat.oranges.lt/api" },
            clientProvider = Provider { fakeClient { req -> jsonResponse(req, 401, """{"error":"Revoked"}""") } },
            json = json,
        )
        val authReject = TokenAuthenticator(tokenStore, rejectedRefresher)
        assertNull(authReject.authenticate(null, unauthorizedApiResponse(newerToken)))
        assertNull(tokenStore.accessToken)
    }


    private fun makeJwt(exp: Long): String = makeRawJwt("""{"sub":"user-1","exp":$exp}""")

    private fun makeRawJwt(payloadJson: String): String {
        val encoder = Base64.getUrlEncoder().withoutPadding()
        val header = encoder.encodeToString("""{"alg":"HS256","typ":"JWT"}""".toByteArray())
        val payload = encoder.encodeToString(payloadJson.toByteArray())
        return "$header.$payload.signature"
    }

    private fun authResultJson(accessToken: String): String =
        """{"user":{"id":"u1","username":"alice","displayName":"Alice","email":"a@b.c"},"tokens":{"accessToken":"$accessToken"}}"""

    @Test
    fun `bearer credentials stay on the API origin`() {
        val store = TokenStore(InMemorySharedPreferences(), InMemorySharedPreferences())
        store.setAccessToken("current")
        val client = OkHttpClient.Builder()
            .addInterceptor(AuthInterceptor(store))
            .addInterceptor { chain -> jsonResponse(chain.request(), 401, "{}") }
            .build()
        val refresher = TokenRefresher(store, Provider { error("unexpected refresh") }, Provider { client }, json)
        val authenticator = TokenAuthenticator(store, refresher)
        val api = lt.oranges.orangchat.BuildConfig.API_BASE_URL.toHttpUrl()
        for (url in listOf(api.newBuilder().host("example.org").build(),
            api.newBuilder().port(8443).build(), api.newBuilder().scheme("http").build())) {
            client.newCall(Request.Builder().url(url).build()).execute().use { response ->
                assertNull(response.request.header("Authorization"))
                assertNull(authenticator.authenticate(null, response))
            }
        }
        client.newCall(Request.Builder().url(api).build()).execute().use { response ->
            assertEquals("Bearer current", response.request.header("Authorization"))
        }
    }

    private fun fakeClient(handler: (Request) -> Response): OkHttpClient =
        OkHttpClient.Builder()
            .addInterceptor(Interceptor { chain -> handler(chain.request()) })
            .build()

    private fun jsonResponse(request: Request, code: Int, body: String): Response =
        Response.Builder()
            .request(request)
            .protocol(Protocol.HTTP_1_1)
            .code(code)
            .message(if (code in 200..299) "OK" else "Error")
            .body(body.toResponseBody("application/json".toMediaType()))
            .build()

    private fun unauthorizedApiResponse(bearerToken: String): Response {
        val req = Request.Builder()
            .url("https://chat.oranges.lt/api/auth/me")
            .header("Authorization", "Bearer $bearerToken")
            .build()
        return jsonResponse(req, 401, """{"error":"Unauthorized"}""")
    }

    private class InMemorySharedPreferences : SharedPreferences {
        private val data = LinkedHashMap<String, Any?>()
        private val listeners = LinkedHashSet<SharedPreferences.OnSharedPreferenceChangeListener>()

        @Synchronized
        override fun getAll(): MutableMap<String, *> = LinkedHashMap(data)

        @Synchronized
        override fun getString(key: String?, defValue: String?): String? =
            (data[key] as? String) ?: defValue

        @Suppress("UNCHECKED_CAST")
        @Synchronized
        override fun getStringSet(key: String?, defValues: MutableSet<String>?): MutableSet<String>? =
            (data[key] as? Set<String>)?.toMutableSet() ?: defValues

        @Synchronized
        override fun getInt(key: String?, defValue: Int): Int =
            (data[key] as? Int) ?: defValue

        @Synchronized
        override fun getLong(key: String?, defValue: Long): Long =
            (data[key] as? Long) ?: defValue

        @Synchronized
        override fun getFloat(key: String?, defValue: Float): Float =
            (data[key] as? Float) ?: defValue

        @Synchronized
        override fun getBoolean(key: String?, defValue: Boolean): Boolean =
            (data[key] as? Boolean) ?: defValue

        @Synchronized
        override fun contains(key: String?): Boolean = data.containsKey(key)

        override fun edit(): SharedPreferences.Editor = EditorImpl()

        @Synchronized
        override fun registerOnSharedPreferenceChangeListener(
            listener: SharedPreferences.OnSharedPreferenceChangeListener?,
        ) {
            if (listener != null) listeners += listener
        }

        @Synchronized
        override fun unregisterOnSharedPreferenceChangeListener(
            listener: SharedPreferences.OnSharedPreferenceChangeListener?,
        ) {
            if (listener != null) listeners -= listener
        }

        private inner class EditorImpl : SharedPreferences.Editor {
            private val updates = LinkedHashMap<String, Any?>()
            private val removals = LinkedHashSet<String>()
            private var clearAll = false

            override fun putString(key: String?, value: String?): SharedPreferences.Editor = apply {
                if (key != null) {
                    if (value == null) removals += key else updates[key] = value
                }
            }

            override fun putStringSet(key: String?, values: MutableSet<String>?): SharedPreferences.Editor = apply {
                if (key != null) {
                    if (values == null) removals += key else updates[key] = LinkedHashSet(values)
                }
            }

            override fun putInt(key: String?, value: Int): SharedPreferences.Editor = apply {
                if (key != null) updates[key] = value
            }

            override fun putLong(key: String?, value: Long): SharedPreferences.Editor = apply {
                if (key != null) updates[key] = value
            }

            override fun putFloat(key: String?, value: Float): SharedPreferences.Editor = apply {
                if (key != null) updates[key] = value
            }

            override fun putBoolean(key: String?, value: Boolean): SharedPreferences.Editor = apply {
                if (key != null) updates[key] = value
            }

            override fun remove(key: String?): SharedPreferences.Editor = apply {
                if (key != null) {
                    removals += key
                    updates.remove(key)
                }
            }

            override fun clear(): SharedPreferences.Editor = apply {
                clearAll = true
                updates.clear()
                removals.clear()
            }

            override fun commit(): Boolean {
                val changedKeys = LinkedHashSet<String>()
                val snapshotListeners: List<SharedPreferences.OnSharedPreferenceChangeListener>
                synchronized(this@InMemorySharedPreferences) {
                    if (clearAll) {
                        changedKeys += data.keys
                        data.clear()
                    }
                    for (k in removals) {
                        if (data.remove(k) != null) changedKeys += k
                    }
                    for ((k, v) in updates) {
                        data[k] = v
                        changedKeys += k
                    }
                    snapshotListeners = listeners.toList()
                }
                for (key in changedKeys) {
                    for (listener in snapshotListeners) {
                        listener.onSharedPreferenceChanged(this@InMemorySharedPreferences, key)
                    }
                }
                return true
            }

            override fun apply() {
                commit()
            }
        }
    }
}