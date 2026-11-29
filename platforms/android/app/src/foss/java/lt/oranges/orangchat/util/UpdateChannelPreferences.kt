package lt.oranges.orangchat.util

import android.content.Context
import lt.oranges.orangchat.BuildConfig

enum class UpdateChannel(val storageValue: String) {
    STABLE("stable"),
    DEV("dev"),
}

object UpdateChannelPreferences {
    private const val FILE = "orangchat_preferences"
    private const val CHANNEL = "update_channel"

    fun get(context: Context): UpdateChannel? =
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE)
            .getString(CHANNEL, null)
            ?.let { stored -> UpdateChannel.entries.firstOrNull { it.storageValue == stored } }

    fun set(context: Context, channel: UpdateChannel) {
        context.getSharedPreferences(FILE, Context.MODE_PRIVATE)
            .edit()
            .putString(CHANNEL, channel.storageValue)
            .apply()
    }

    fun resolved(context: Context): UpdateChannel =
        get(context) ?: UpdateChannel.entries.firstOrNull {
            it.storageValue == BuildConfig.UPDATE_CHANNEL_DEFAULT
        } ?: UpdateChannel.STABLE
}