package lt.oranges.orangchat.feature.chat

import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import dagger.hilt.android.qualifiers.ApplicationContext
import androidx.security.crypto.EncryptedSharedPreferences
import androidx.security.crypto.MasterKey
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import lt.oranges.orangchat.data.remote.ApiService
import lt.oranges.orangchat.data.remote.DraftBody
import lt.oranges.orangchat.data.repository.E2eeRepository
import java.util.Collections
import javax.inject.Inject
import javax.inject.Singleton

@Singleton
class MessageDraftStore @Inject constructor(
    @ApplicationContext context: Context,
    private val api: ApiService,
    private val e2ee: E2eeRepository,
) {
    private val prefs = EncryptedSharedPreferences.create(
        context,
        "oc_message_drafts",
        MasterKey.Builder(context).setKeyScheme(MasterKey.KeyScheme.AES256_GCM).build(),
        EncryptedSharedPreferences.PrefKeyEncryptionScheme.AES256_SIV,
        EncryptedSharedPreferences.PrefValueEncryptionScheme.AES256_GCM,
    )
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val dirty = Collections.synchronizedSet(mutableSetOf<String>())
    private val pendingDeletes = Collections.synchronizedSet(mutableSetOf<String>())
    private val timers = mutableMapOf<String, Job>()
    private val locks = mutableMapOf<String, Mutex>()
    private val revisions = mutableMapOf<String, Long>()

    init {
        prefs.all.keys
            .filter { it.startsWith(CLEARED_PREFIX) }
            .mapTo(pendingDeletes) { it.removePrefix(CLEARED_PREFIX) }
    }

    init {
        val cm = context.getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager
        cm?.registerDefaultNetworkCallback(object : ConnectivityManager.NetworkCallback() {
            override fun onAvailable(network: Network) = flush()
        })
    }

    private fun readLocal(channelId: String): String = prefs.getString(channelId, "") ?: ""

    private fun clearKey(channelId: String): String = "$CLEARED_PREFIX$channelId"

    private fun isPendingDelete(channelId: String): Boolean = pendingDeletes.contains(channelId)

    private fun writeLocal(channelId: String, content: String) {
        prefs.edit().apply {
            if (content.isBlank()) {
                remove(channelId)
                putBoolean(clearKey(channelId), true)
            } else {
                putString(channelId, content)
                remove(clearKey(channelId))
            }
        }.apply()
        if (content.isBlank()) pendingDeletes.add(channelId) else pendingDeletes.remove(channelId)
    }

    private fun cacheRemote(channelId: String, content: String) {
        if (content.isBlank()) return
        prefs.edit()
            .putString(channelId, content)
            .remove(clearKey(channelId))
            .apply()
        pendingDeletes.remove(channelId)
    }

    private fun lockFor(channelId: String): Mutex = synchronized(locks) {
        locks.getOrPut(channelId) { Mutex() }
    }

    private fun nextRevision(channelId: String): Long = synchronized(revisions) {
        val next = (revisions[channelId] ?: 0L) + 1L
        revisions[channelId] = next
        next
    }

    private fun currentRevision(channelId: String): Long = synchronized(revisions) {
        revisions[channelId] ?: 0L
    }

    private fun isCurrent(channelId: String, revision: Long): Boolean =
        currentRevision(channelId) == revision

    private fun snapshot(values: Set<String>): List<String> = synchronized(values) {
        values.toList()
    }

    private suspend fun push(channelId: String, revision: Long) {
        lockFor(channelId).withLock {
            if (!isCurrent(channelId, revision)) return@withLock

            val content = readLocal(channelId)
            val delete = isPendingDelete(channelId) || content.isBlank()
            val remoteDelete = delete || e2ee.shouldEncrypt(channelId)
            val result = if (remoteDelete) {
                runCatching { api.deleteDraft(channelId) }
            } else {
                runCatching { api.putDraft(channelId, DraftBody(content)) }
            }
            if (result.isFailure || !isCurrent(channelId, revision)) return@withLock

            if (delete) {
                prefs.edit().remove(clearKey(channelId)).apply()
                pendingDeletes.remove(channelId)
            }
            if (!remoteDelete && readLocal(channelId) == content && !isPendingDelete(channelId)) {
                dirty.remove(channelId)
            } else if (remoteDelete) {
                dirty.remove(channelId)
            }
        }
    }

    fun save(channelId: String, content: String) {
        val revision = nextRevision(channelId)
        writeLocal(channelId, content)
        dirty.add(channelId)
        synchronized(timers) {
            timers.remove(channelId)?.cancel()
            timers[channelId] = scope.launch {
                delay(SYNC_DEBOUNCE_MS)
                push(channelId, revision)
            }
        }
    }

    fun saveNow(channelId: String, content: String) {
        val revision = nextRevision(channelId)
        writeLocal(channelId, content)
        dirty.add(channelId)
        synchronized(timers) { timers.remove(channelId)?.cancel() }
        scope.launch { push(channelId, revision) }
    }

    fun clear(channelId: String) {
        val revision = nextRevision(channelId)
        writeLocal(channelId, "")
        dirty.remove(channelId)
        synchronized(timers) { timers.remove(channelId)?.cancel() }
        scope.launch { push(channelId, revision) }
    }

    suspend fun load(channelId: String): String {
        if (isPendingDelete(channelId)) return ""
        val local = readLocal(channelId)
        if (local.isNotEmpty()) return local
        if (e2ee.shouldEncrypt(channelId)) return ""
        val revision = currentRevision(channelId)
        return lockFor(channelId).withLock {
            if (isPendingDelete(channelId)) return@withLock ""
            val current = readLocal(channelId)
            if (current.isNotEmpty()) return@withLock current
            val remote = runCatching { api.getDraft(channelId).content }.getOrNull().orEmpty()
            if (!isCurrent(channelId, revision) || isPendingDelete(channelId)) {
                return@withLock readLocal(channelId)
            }
            cacheRemote(channelId, remote)
            remote
        }
    }

    fun flush() {
        for (channelId in snapshot(dirty)) {
            scope.launch { push(channelId, currentRevision(channelId)) }
        }
        for (channelId in snapshot(pendingDeletes)) scope.launch {
            push(channelId, currentRevision(channelId))
        }
    }

    companion object {
        private const val SYNC_DEBOUNCE_MS = 800L
        private const val CLEARED_PREFIX = "__cleared__::"
    }
}