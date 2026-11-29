package lt.oranges.orangchat.data.local

import android.content.Context
import android.content.SharedPreferences
import android.util.Log
import androidx.security.crypto.EncryptedSharedPreferences
import androidx.security.crypto.MasterKey
import lt.oranges.orangchat.ui.theme.ThemePreference
import java.util.concurrent.CopyOnWriteArraySet

class TokenStore internal constructor(
    private val securePrefs: SharedPreferences,
    private val uiPrefs: SharedPreferences,
) {
    constructor(context: Context) : this(
        securePrefs = createSecurePrefs(context),
        uiPrefs = context.getSharedPreferences(UI_PREFS_NAME, Context.MODE_PRIVATE),
    )

    internal val secureLock = Any()

    private val tokenListeners = CopyOnWriteArraySet<(String?) -> Unit>()
    private val sessionClearListeners = CopyOnWriteArraySet<() -> Unit>()

    val cookiePrefs: SharedPreferences = securePrefs

    @Volatile
    var accessToken: String? = synchronized(secureLock) {
        securePrefs.getString(KEY_ACCESS, null)
    }
        private set

    init {
        migrateUiPrefsIfNeeded()
    }

    internal inline fun editSecure(block: SharedPreferences.Editor.() -> Unit): Boolean =
        synchronized(secureLock) {
            securePrefs.edit().apply(block).commit()
        }

    fun setAccessToken(token: String?) {
        val changed = synchronized(secureLock) {
            if (accessToken == token) return@synchronized false
            accessToken = token
            securePrefs.edit().apply {
                if (token == null) remove(KEY_ACCESS) else putString(KEY_ACCESS, token)
            }.commit()
            true
        }
        if (changed) {
            tokenListeners.forEach { it(token) }
        }
    }

    fun addTokenListener(listener: (String?) -> Unit) {
        tokenListeners += listener
    }

    fun addSessionClearListener(listener: () -> Unit) {
        sessionClearListeners += listener
    }

    var cachedUser: String?
        get() = synchronized(secureLock) { securePrefs.getString(KEY_USER, null) }
        set(value) {
            synchronized(secureLock) {
                securePrefs.edit().apply {
                    if (value == null) remove(KEY_USER) else putString(KEY_USER, value)
                }.commit()
            }
        }

    fun clear() {
        sessionClearListeners.forEach { it() }
        synchronized(secureLock) {
            accessToken = null
            securePrefs.edit()
                .remove(KEY_ACCESS)
                .remove(KEY_COOKIES)
                .remove(KEY_COOKIES_JSON)
                .remove(KEY_USER)
                .commit()
        }
        tokenListeners.forEach { it(null) }
    }

    var themePreference: ThemePreference
        get() = runCatching {
            ThemePreference.valueOf(uiPrefs.getString(KEY_THEME, ThemePreference.DARK.name)!!)
        }.getOrDefault(ThemePreference.DARK)
        set(value) = uiPrefs.edit().putString(KEY_THEME, value.name).apply()

    var themePresetId: String
        get() = uiPrefs.getString(KEY_THEME_PRESET, DEFAULT_THEME_PRESET) ?: DEFAULT_THEME_PRESET
        set(value) = uiPrefs.edit().putString(KEY_THEME_PRESET, value).apply()

    var developerMode: Boolean
        get() = uiPrefs.getBoolean(KEY_DEVELOPER_MODE, false)
        set(value) = uiPrefs.edit().putBoolean(KEY_DEVELOPER_MODE, value).apply()

    var backgroundOpacity: Float
        get() = uiPrefs.getFloat(KEY_BG_OPACITY, DEFAULT_BG_OPACITY)
        set(value) = uiPrefs.edit().putFloat(KEY_BG_OPACITY, value).apply()

    var ringtoneUri: String?
        get() = uiPrefs.getString(KEY_RINGTONE, null)
        set(value) = uiPrefs.edit().apply {
            if (value == null) remove(KEY_RINGTONE) else putString(KEY_RINGTONE, value)
        }.apply()

    var ringtoneName: String?
        get() = uiPrefs.getString(KEY_RINGTONE_NAME, null)
        set(value) = uiPrefs.edit().apply {
            if (value == null) remove(KEY_RINGTONE_NAME) else putString(KEY_RINGTONE_NAME, value)
        }.apply()

    var fontScale: Float
        get() = uiPrefs.getFloat(KEY_FONT_SCALE, 1f)
        set(value) = uiPrefs.edit().putFloat(KEY_FONT_SCALE, value).apply()

    var reducedMotion: Boolean
        get() = uiPrefs.getBoolean(KEY_REDUCED_MOTION, false)
        set(value) = uiPrefs.edit().putBoolean(KEY_REDUCED_MOTION, value).apply()

    var compactMessages: Boolean
        get() = uiPrefs.getBoolean(KEY_COMPACT, false)
        set(value) = uiPrefs.edit().putBoolean(KEY_COMPACT, value).apply()

    var joinMuted: Boolean
        get() = uiPrefs.getBoolean(KEY_JOIN_MUTED, false)
        set(value) = uiPrefs.edit().putBoolean(KEY_JOIN_MUTED, value).apply()

    var joinWithVideo: Boolean
        get() = uiPrefs.getBoolean(KEY_JOIN_VIDEO, false)
        set(value) = uiPrefs.edit().putBoolean(KEY_JOIN_VIDEO, value).apply()

    var notificationPreviews: Boolean
        get() = uiPrefs.getBoolean(KEY_NOTIFICATION_PREVIEWS, true)
        set(value) = uiPrefs.edit().putBoolean(KEY_NOTIFICATION_PREVIEWS, value).apply()

    var notificationPermissionAsked: Boolean
        get() = uiPrefs.getBoolean(KEY_NOTIFICATION_ASKED, false)
        set(value) = uiPrefs.edit().putBoolean(KEY_NOTIFICATION_ASKED, value).apply()

    private fun migrateUiPrefsIfNeeded() {
        if (uiPrefs.getBoolean(KEY_UI_MIGRATED, false)) return
        synchronized(secureLock) {
            if (uiPrefs.getBoolean(KEY_UI_MIGRATED, false)) return
            val editor = uiPrefs.edit()
            fun copyString(key: String) {
                if (!uiPrefs.contains(key) && securePrefs.contains(key)) {
                    runCatching { securePrefs.getString(key, null) }
                        .getOrNull()
                        ?.let { editor.putString(key, it) }
                }
            }
            fun copyBoolean(key: String) {
                if (!uiPrefs.contains(key) && securePrefs.contains(key)) {
                    runCatching { securePrefs.getBoolean(key, false) }
                        .getOrNull()
                        ?.let { editor.putBoolean(key, it) }
                }
            }
            fun copyFloat(key: String) {
                if (!uiPrefs.contains(key) && securePrefs.contains(key)) {
                    runCatching { securePrefs.getFloat(key, 0f) }
                        .getOrNull()
                        ?.let { editor.putFloat(key, it) }
                }
            }
            copyString(KEY_THEME)
            copyString(KEY_THEME_PRESET)
            copyString(KEY_RINGTONE)
            copyString(KEY_RINGTONE_NAME)
            copyFloat(KEY_FONT_SCALE)
            copyFloat(KEY_BG_OPACITY)
            copyBoolean(KEY_DEVELOPER_MODE)
            copyBoolean(KEY_REDUCED_MOTION)
            copyBoolean(KEY_COMPACT)
            copyBoolean(KEY_JOIN_MUTED)
            copyBoolean(KEY_JOIN_VIDEO)
            copyBoolean(KEY_NOTIFICATION_PREVIEWS)
            copyBoolean(KEY_NOTIFICATION_ASKED)
            editor.putBoolean(KEY_UI_MIGRATED, true).apply()
        }
    }

    companion object {
        private const val TAG = "TokenStore"
        private const val SECURE_PREFS_NAME = "orangchat_secure"
        private const val SECURE_FALLBACK_PREFS_NAME = "orangchat_secure_fallback"
        private const val UI_PREFS_NAME = "orangchat_ui_prefs"
        private const val KEY_UI_MIGRATED = "ui_prefs_migrated_v1"

        const val DEFAULT_THEME_PRESET = "obsidian"
        const val DEFAULT_BG_OPACITY = 0.18f

        const val KEY_ACCESS = "access_token"
        const val KEY_COOKIES = "cookies"
        const val KEY_COOKIES_JSON = "cookies_json"
        const val KEY_USER = "cached_user"
        const val KEY_THEME = "theme_pref"
        const val KEY_THEME_PRESET = "theme_preset_id"
        const val KEY_DEVELOPER_MODE = "pref_developer_mode"
        const val KEY_BG_OPACITY = "pref_bg_opacity"
        const val KEY_RINGTONE = "ringtone_uri"
        const val KEY_RINGTONE_NAME = "ringtone_name"
        const val KEY_FONT_SCALE = "pref_font_scale"
        const val KEY_REDUCED_MOTION = "pref_reduced_motion"
        const val KEY_COMPACT = "pref_compact_messages"
        const val KEY_JOIN_MUTED = "pref_join_muted"
        const val KEY_JOIN_VIDEO = "pref_join_video"
        const val KEY_NOTIFICATION_PREVIEWS = "pref_notification_previews"
        const val KEY_NOTIFICATION_ASKED = "pref_notification_permission_asked"

        private fun createSecurePrefs(context: Context): SharedPreferences {
            fun open(): SharedPreferences {
                val masterKey = MasterKey.Builder(context)
                    .setKeyScheme(MasterKey.KeyScheme.AES256_GCM)
                    .build()
                return EncryptedSharedPreferences.create(
                    context,
                    SECURE_PREFS_NAME,
                    masterKey,
                    EncryptedSharedPreferences.PrefKeyEncryptionScheme.AES256_SIV,
                    EncryptedSharedPreferences.PrefValueEncryptionScheme.AES256_GCM,
                )
            }
            return try {
                open()
            } catch (firstErr: Throwable) {
                Log.w(TAG, "EncryptedSharedPreferences open failed, retrying once", firstErr)
                try {
                    open()
                } catch (secondErr: Throwable) {
                    Log.e(TAG, "EncryptedSharedPreferences unavailable; refusing plaintext fallback", secondErr)
                    throw IllegalStateException("Secure token storage unavailable", secondErr)
                }
            }
        }
    }
}