package lt.oranges.orangchat.data.remote

import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import lt.oranges.orangchat.BuildConfig
import lt.oranges.orangchat.data.local.TokenStore
import okhttp3.Cookie
import okhttp3.CookieJar
import okhttp3.HttpUrl
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import javax.inject.Inject
import javax.inject.Singleton

@Singleton
class PersistentCookieJar @Inject constructor(
    private val tokenStore: TokenStore,
) : CookieJar {
    @Serializable
    internal data class StoredCookie(
        val name: String,
        val value: String,
        val domain: String,
        val path: String,
        val expiresAt: Long,
        val secure: Boolean,
        val httpOnly: Boolean,
        val hostOnly: Boolean,
    ) {
        fun toOkHttpCookie(): Cookie? = runCatching {
            Cookie.Builder()
                .name(name)
                .value(value)
                .apply {
                    if (hostOnly) hostOnlyDomain(domain) else domain(domain)
                }
                .path(path)
                .expiresAt(expiresAt)
                .apply {
                    if (secure) secure()
                    if (httpOnly) httpOnly()
                }
                .build()
        }.getOrNull()

        companion object {
            fun fromOkHttpCookie(cookie: Cookie): StoredCookie = StoredCookie(
                name = cookie.name,
                value = cookie.value,
                domain = cookie.domain,
                path = cookie.path,
                expiresAt = cookie.expiresAt,
                secure = cookie.secure,
                httpOnly = cookie.httpOnly,
                hostOnly = cookie.hostOnly,
            )
        }
    }

    private val prefs get() = tokenStore.cookiePrefs
    private val cache = LinkedHashMap<String, Cookie>()

    init {
        load()
        tokenStore.addSessionClearListener {
            clear()
        }
    }

    @Synchronized
    fun clear() {
        cache.clear()
        tokenStore.editSecure {
            remove(TokenStore.KEY_COOKIES)
            remove(TokenStore.KEY_COOKIES_JSON)
        }
    }

    @Synchronized
    fun reloadFromDisk() {
        load()
    }

    @Synchronized
    fun hasValidCookieFor(url: HttpUrl, name: String): Boolean {
        if (cache.isEmpty()) load()
        val now = System.currentTimeMillis()
        return cache.values.any { it.name == name && it.expiresAt >= now && it.matches(url) }
    }

    @Synchronized
    override fun saveFromResponse(url: HttpUrl, cookies: List<Cookie>) {
        if (!url.isApiOrigin()) return
        if (cache.isEmpty()) load()
        var changed = false
        for (cookie in cookies) {
            val k = cookieKey(cookie)
            if (cookie.expiresAt < System.currentTimeMillis()) {
                if (cache.remove(k) != null) changed = true
            } else {
                cache[k] = cookie
                changed = true
            }
        }
        if (changed) persist(url)
    }

    @Synchronized
    override fun loadForRequest(url: HttpUrl): List<Cookie> {
        if (!url.isApiOrigin()) return emptyList()
        if (cache.isEmpty()) load()
        val now = System.currentTimeMillis()
        val valid = ArrayList<Cookie>()
        val it = cache.values.iterator()
        var evicted = false
        while (it.hasNext()) {
            val c = it.next()
            if (c.expiresAt < now) {
                it.remove()
                evicted = true
            } else if (c.matches(url)) {
                valid.add(c)
            }
        }
        if (evicted) persist(url)
        return valid
    }

    @Synchronized
    private fun persist(url: HttpUrl? = null) {
        val payload = cookieJson.encodeToString(
            ListSerializer(StoredCookie.serializer()),
            cache.values.map(StoredCookie::fromOkHttpCookie),
        )
        val written = tokenStore.editSecure {
            putString(TokenStore.KEY_COOKIES_JSON, payload)
        }
        if (written && synchronized(tokenStore.secureLock) { prefs.contains(TokenStore.KEY_COOKIES) }) {
            tokenStore.editSecure { remove(TokenStore.KEY_COOKIES) }
        }
        if (url != null) lastUrl = url
    }

    @Synchronized
    private fun load() {
        val now = System.currentTimeMillis()
        val rawJson = synchronized(tokenStore.secureLock) {
            prefs.getString(TokenStore.KEY_COOKIES_JSON, null)
        }
        if (!rawJson.isNullOrBlank()) {
            val decoded = runCatching {
                cookieJson.decodeFromString(ListSerializer(StoredCookie.serializer()), rawJson)
            }.getOrNull()
            if (decoded != null) {
                for (stored in decoded) {
                    val cookie = stored.toOkHttpCookie() ?: continue
                    if (cookie.expiresAt >= now) {
                        val key = cookieKey(cookie)
                        if (!cache.containsKey(key)) {
                            cache[key] = cookie
                        }
                    }
                }
                return
            }
        }

        val url = lastUrl ?: DEFAULT_URL
        val legacy = synchronized(tokenStore.secureLock) {
            prefs.getStringSet(TokenStore.KEY_COOKIES, null)?.toList().orEmpty()
        }
        var migrated = false
        for (raw in legacy) {
            Cookie.parse(url, raw)?.let { cookie ->
                if (cookie.expiresAt >= now) {
                    val key = cookieKey(cookie)
                    if (!cache.containsKey(key)) {
                        cache[key] = cookie
                    }
                    migrated = true
                }
            }
        }
        if (migrated) {
            val payload = cookieJson.encodeToString(
                ListSerializer(StoredCookie.serializer()),
                cache.values.map(StoredCookie::fromOkHttpCookie),
            )
            tokenStore.editSecure {
                putString(TokenStore.KEY_COOKIES_JSON, payload)
            }
        }
    }

    private fun cookieKey(cookie: Cookie): String = "${cookie.domain}|${cookie.path}|${cookie.name}"

    companion object {
        private val cookieJson = Json {
            ignoreUnknownKeys = true
            encodeDefaults = true
        }
        private var lastUrl: HttpUrl? = null
        private val DEFAULT_URL: HttpUrl =
            BuildConfig.API_BASE_URL.toHttpUrlOrNull()?.newBuilder()?.encodedPath("/")?.build()
                ?: HttpUrl.Builder().scheme("https").host("chat.oranges.lt").build()
    }
}