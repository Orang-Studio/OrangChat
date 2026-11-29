package lt.oranges.orangchat.feature.home

import android.content.Context
import dagger.hilt.android.qualifiers.ApplicationContext
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import javax.inject.Inject
import javax.inject.Singleton

@Singleton
class HomeOrderStore @Inject constructor(@ApplicationContext context: Context) {
    private val prefs = context.getSharedPreferences("home_order", Context.MODE_PRIVATE)

    private val mutableServerOrder = MutableStateFlow(read(KEY_SERVERS))
    val serverOrder: StateFlow<List<String>> = mutableServerOrder.asStateFlow()

    private val mutablePinnedDms = MutableStateFlow(read(KEY_PINNED_DMS))
    val pinnedDms: StateFlow<List<String>> = mutablePinnedDms.asStateFlow()

    fun setServerOrder(ids: List<String>) {
        mutableServerOrder.value = ids
        write(KEY_SERVERS, ids)
    }

    fun togglePinnedDm(id: String) {
        val current = mutablePinnedDms.value
        val next = if (id in current) current - id else listOf(id) + current
        mutablePinnedDms.value = next
        write(KEY_PINNED_DMS, next)
    }

    private fun read(key: String): List<String> =
        prefs.getString(key, null)?.split(',')?.filter { it.isNotBlank() }.orEmpty()

    private fun write(key: String, ids: List<String>) {
        prefs.edit().putString(key, ids.joinToString(",")).apply()
    }

    private companion object {
        const val KEY_SERVERS = "servers"
        const val KEY_PINNED_DMS = "pinned_dms"
    }
}

fun <T> List<T>.inSavedOrder(order: List<String>, id: (T) -> String): List<T> {
    val index = order.withIndex().associate { it.value to it.index }
    return sortedBy { index[id(it)] ?: Int.MAX_VALUE }
}