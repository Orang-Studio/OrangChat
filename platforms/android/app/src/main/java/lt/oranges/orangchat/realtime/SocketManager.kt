package lt.oranges.orangchat.realtime
import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.os.Handler
import android.os.Looper
import android.util.Log
import androidx.lifecycle.DefaultLifecycleObserver
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.ProcessLifecycleOwner
import dagger.hilt.android.qualifiers.ApplicationContext
import io.socket.client.Ack
import io.socket.client.IO
import io.socket.client.Socket
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.onSubscription
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.serialization.json.Json
import lt.oranges.orangchat.BuildConfig
import lt.oranges.orangchat.data.local.TokenStore
import lt.oranges.orangchat.data.model.Channel
import lt.oranges.orangchat.data.model.DmCall
import lt.oranges.orangchat.data.model.DmCallEnded
import lt.oranges.orangchat.data.model.Friend
import lt.oranges.orangchat.data.model.FriendRequest
import lt.oranges.orangchat.data.model.Message
import lt.oranges.orangchat.data.model.PendingLoginApproval
import lt.oranges.orangchat.data.model.Role
import lt.oranges.orangchat.data.model.Server
import lt.oranges.orangchat.data.model.ServerMember
import lt.oranges.orangchat.data.model.UnreadActivity
import lt.oranges.orangchat.data.model.User
import lt.oranges.orangchat.data.model.VoiceCredentials
import lt.oranges.orangchat.data.model.VoiceState
import lt.oranges.orangchat.data.remote.JwtExpiry
import lt.oranges.orangchat.data.remote.TokenRefresher
import org.json.JSONArray
import org.json.JSONObject
import java.util.concurrent.ConcurrentHashMap
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException
import javax.inject.Inject
import javax.inject.Singleton

@Singleton
class SocketManager @Inject constructor(
    @ApplicationContext private val context: Context,
    private val tokenStore: TokenStore,
    private val json: Json,
    private val tokenRefresher: TokenRefresher,
) {
    private var socket: Socket? = null
    @Volatile private var activeChannelId: String? = null
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    @Volatile private var lastAuthRefresh = 0L
    @Volatile private var backgroundedAt = 0L
    private var backgroundDisconnectJob: Job? = null
    private var presenceHeartbeatJob: Job? = null

    init {
        tokenStore.addTokenListener { token ->
            lastAuthRefresh = 0L
            if (token == null) disconnect() else reauthenticate()
        }
        registerConnectivityNudges()
    }

    private val _events = MutableSharedFlow<SocketEvent>(
        extraBufferCapacity = 256,
    )
    private val presences = ConcurrentHashMap<String, SocketEvent.Presence>()

    // the socket often connects before a screen listens, so a new listener hears about it here
    val events: SharedFlow<SocketEvent> = _events.onSubscription {
        if (isConnected) {
            emit(SocketEvent.ConnectionState(true))
            presences.values.forEach { emit(it) }
        }
    }

    val isConnected: Boolean get() = socket?.connected() == true

    @Synchronized
    fun connect() {
        if (!shouldKeepSocket()) return
        val token = tokenStore.accessToken ?: return
        if (JwtExpiry.isExpiredOrExpiringSoon(token, 60L)) {
            maybeRefreshAuth()
            return
        }
        socket?.let { existing ->
            if (!existing.connected()) existing.connect()
            return
        }

        val opts = IO.Options().apply {
            path = "/socket.io"
            transports = arrayOf("websocket")
            reconnection = true
            auth = mapOf("token" to token, "device" to "mobile")
        }
        val s = IO.socket(BuildConfig.SOCKET_URL, opts)
        registerListeners(s)
        socket = s
        s.connect()
    }

    @Synchronized
    fun disconnect() {
        presenceHeartbeatJob?.cancel()
        presenceHeartbeatJob = null
        socket?.let {
            it.off()
            it.disconnect()
            it.close()
        }
        socket = null
    }

    @Synchronized
    fun reauthenticate() {
        disconnect()
        connect()
    }

    @Synchronized
    fun reconnectIfNeeded() {
        if (!shouldKeepSocket()) return
        val token = tokenStore.accessToken ?: return
        if (JwtExpiry.isExpiredOrExpiringSoon(token, 60L)) {
            disconnect()
            maybeRefreshAuth()
            return
        }
        val s = socket
        if (s == null) connect() else if (!s.connected()) s.connect()
    }

    private fun maybeRefreshAuth() {
        val now = System.currentTimeMillis()
        if (now - lastAuthRefresh < AUTH_REFRESH_COOLDOWN_MS) return
        lastAuthRefresh = now
        val attempted = tokenStore.accessToken
        scope.launch {
            if (tokenRefresher.refresh(attempted) == TokenRefresher.Result.Rejected) {
                disconnect()
            }
        }
    }

    private fun registerConnectivityNudges() {
        val cm = context.getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager
        cm?.registerDefaultNetworkCallback(object : ConnectivityManager.NetworkCallback() {
            override fun onAvailable(network: Network) = reconnectIfNeeded()
        })
        Handler(Looper.getMainLooper()).post {
            val lifecycle = ProcessLifecycleOwner.get().lifecycle
            if (lifecycle.currentState.isAtLeast(Lifecycle.State.STARTED)) {
                enterForeground()
            } else {
                enterBackground()
            }
            lifecycle.addObserver(object : DefaultLifecycleObserver {
                override fun onStart(owner: LifecycleOwner) {
                    enterForeground()
                }

                override fun onStop(owner: LifecycleOwner) {
                    enterBackground()
                }
            })
        }
    }

    private fun enterForeground() {
        backgroundedAt = 0L
        backgroundDisconnectJob?.cancel()
        backgroundDisconnectJob = null
        reconnectIfNeeded()
        socket?.takeIf { it.connected() }?.emit("presence:lifecycle", "online")
    }

    private fun enterBackground() {
        if (backgroundedAt == 0L) backgroundedAt = System.currentTimeMillis()
        socket?.takeIf { it.connected() }?.emit("presence:lifecycle", "idle")
        backgroundDisconnectJob?.cancel()
        backgroundDisconnectJob = scope.launch {
            delay(BACKGROUND_GRACE_MS)
            if (!shouldKeepSocket()) disconnect()
        }
    }

    @Volatile private var callHold = false

    fun holdForCall(hold: Boolean) {
        callHold = hold
        if (hold) reconnectIfNeeded() else if (!shouldKeepSocket()) disconnect()
    }

    private fun shouldKeepSocket(): Boolean {
        val since = backgroundedAt
        return callHold || since == 0L || System.currentTimeMillis() - since < BACKGROUND_GRACE_MS
    }

    @Synchronized
    private fun startPresenceHeartbeat(s: Socket) {
        presenceHeartbeatJob?.cancel()
        presenceHeartbeatJob = scope.launch {
            while (isActive && s.connected()) {
                s.emit("presence:heartbeat", if (backgroundedAt == 0L) "online" else "idle")
                delay(PRESENCE_HEARTBEAT_MS)
            }
        }
    }

    private fun registerListeners(s: Socket) {
        s.on(Socket.EVENT_CONNECT) { _ ->
            presences.clear()
            startPresenceHeartbeat(s)
            activeChannelId?.let { s.emit("channel:join", it) }
            s.emit("presence:lifecycle", if (backgroundedAt == 0L) "online" else "idle")
            emit(SocketEvent.ConnectionState(true))
        }
        s.on(Socket.EVENT_DISCONNECT) { args ->
            presenceHeartbeatJob?.cancel()
            presenceHeartbeatJob = null
            emit(SocketEvent.ConnectionState(false, args.firstOrNull()?.toString()))
        }
        s.on(Socket.EVENT_CONNECT_ERROR) { args ->
            val msg = args.firstOrNull()?.toString().orEmpty()
            Log.w(TAG, "connect_error: $msg")
            emit(SocketEvent.ConnectionState(false, "connect_error"))
            if (msg.contains("unauthorized", ignoreCase = true) ||
                msg.contains("auth", ignoreCase = true)
            ) {
                maybeRefreshAuth()
            }
        }

        s.on("message:new") { a -> obj(a)?.let { emit(SocketEvent.MessageNew(decode<Message>(it))) } }
        s.on("message:updated") { a -> obj(a)?.let { emit(SocketEvent.MessageUpdated(decode<Message>(it))) } }
        s.on("message:deleted") { a ->
            obj(a)?.let { emit(SocketEvent.MessageDeleted(it.optString("channelId"), it.optString("messageId"))) }
        }
        s.on("typing") { a ->
            obj(a)?.let {
                val text = if (it.isNull("text")) null else it.optString("text")
                emit(SocketEvent.Typing(it.optString("channelId"), it.optString("userId"), text))
            }
        }
        s.on("presence") { a ->
            obj(a)?.let {
                val devices = it.optJSONArray("devices")?.let { array ->
                    List(array.length()) { index -> array.optString(index) }
                }.orEmpty()
                val activities = it.optJSONArray("activities")
                    ?.let { array -> json.decodeFromString<List<lt.oranges.orangchat.data.model.UserActivity>>(array.toString()) }
                    .orEmpty()
                val presence = SocketEvent.Presence(it.optString("userId"), it.optString("status"), devices, activities)
                presences[presence.userId] = presence
                emit(presence)
            }
        }
        s.on("reaction") { a ->
            obj(a)?.let {
                emit(
                    SocketEvent.ReactionEvent(
                        it.optString("channelId"), it.optString("messageId"),
                        it.optString("emoji"), it.optString("userId"), it.optBoolean("added"),
                    ),
                )
            }
        }
        s.on("member:joined") { a ->
            obj(a)?.let { emit(SocketEvent.MemberJoined(it.optString("serverId"), decodeField<ServerMember>(it, "member"))) }
        }
        s.on("member:updated") { a ->
            obj(a)?.let { emit(SocketEvent.MemberUpdated(it.optString("serverId"), decodeField<ServerMember>(it, "member"))) }
        }
        s.on("member:left") { a ->
            obj(a)?.let { emit(SocketEvent.MemberLeft(it.optString("serverId"), it.optString("userId"))) }
        }
        s.on("role:created") { a -> obj(a)?.let { emit(SocketEvent.RoleCreated(decode<Role>(it))) } }
        s.on("role:updated") { a -> obj(a)?.let { emit(SocketEvent.RoleUpdated(decode<Role>(it))) } }
        s.on("role:deleted") { a ->
            obj(a)?.let { emit(SocketEvent.RoleDeleted(it.optString("serverId"), it.optString("roleId"))) }
        }
        s.on("channel:created") { a -> obj(a)?.let { emit(SocketEvent.ChannelCreated(decode<Channel>(it))) } }
        s.on("channel:updated") { a -> obj(a)?.let { emit(SocketEvent.ChannelUpdated(decode<Channel>(it))) } }
        s.on("channel:deleted") { a ->
            obj(a)?.let {
                val sid = if (it.isNull("serverId")) null else it.optString("serverId")
                emit(SocketEvent.ChannelDeleted(sid, it.optString("channelId")))
            }
        }
        s.on("server:updated") { a -> obj(a)?.let { emit(SocketEvent.ServerUpdated(decode<Server>(it))) } }
        s.on("server:deleted") { a -> obj(a)?.let { emit(SocketEvent.ServerDeleted(it.optString("serverId"))) } }
        s.on("user:updated") { a -> obj(a)?.let { emit(SocketEvent.UserUpdated(decode<User>(it))) } }
        s.on("friend:request") { a -> obj(a)?.let { emit(SocketEvent.FriendRequestReceived(decode<FriendRequest>(it))) } }
        s.on("friend:accepted") { a -> obj(a)?.let { emit(SocketEvent.FriendAccepted(decode<Friend>(it))) } }
        s.on("friend:request:removed") { a -> obj(a)?.let { emit(SocketEvent.FriendRequestRemoved(it.optString("id"))) } }
        s.on("friend:removed") { a -> obj(a)?.let { emit(SocketEvent.FriendRemoved(it.optString("userId"))) } }
        s.on("voice:state") { a -> obj(a)?.let { emit(SocketEvent.VoiceStateChanged(decode<VoiceState>(it))) } }
        s.on("soundboard:played") { a ->
            obj(a)?.let {
                emit(
                    SocketEvent.SoundboardPlayed(
                        channelId = it.optString("channelId"),
                        soundId = it.optString("soundId"),
                        userId = it.optString("userId"),
                        url = it.optString("url"),
                        volume = it.optDouble("volume", 1.0),
                    ),
                )
            }
        }
        s.on("dm:call:ringing") { a -> obj(a)?.let { emit(SocketEvent.DmCallRinging(decode<DmCall>(it))) } }
        s.on("dm:call:accepted") { a -> obj(a)?.let { emit(SocketEvent.DmCallAccepted(decode<DmCall>(it))) } }
        s.on("dm:call:ended") { a -> obj(a)?.let { emit(SocketEvent.DmCallFinished(decode<DmCallEnded>(it))) } }
        s.on("unread:activity") { a ->
            obj(a)?.let { emit(SocketEvent.UnreadActivityEvent(decode<UnreadActivity>(it))) }
        }
        s.on("read:state") { a ->
            obj(a)?.let { emit(SocketEvent.ChannelRead(it.optString("channelId"))) }
        }
        s.on("auth:approval_request") { a ->
            obj(a)?.let {
                runCatching { decode<PendingLoginApproval>(it) }
                    .onSuccess { approval -> emit(SocketEvent.AuthApprovalRequested(approval)) }
            }
        }
        s.on("auth:approval_resolved") { a ->
            obj(a)?.let {
                val id = it.optString("approvalId").ifBlank { it.optString("id") }
                if (id.isNotBlank()) emit(SocketEvent.AuthApprovalResolved(id))
            }
        }
    }

    fun joinChannel(channelId: String) {
        activeChannelId = channelId
        socket?.emit("channel:join", channelId)
    }
    fun leaveChannel(channelId: String) {
        if (activeChannelId == channelId) activeChannelId = null
        socket?.emit("channel:leave", channelId)
    }
    fun startTyping(channelId: String) { socket?.emit("typing:start", channelId) }
    fun updatePresence(status: String) { socket?.emit("presence:update", status) }

    fun addReaction(channelId: String, messageId: String, emoji: String) =
        socket?.emit("reaction:add", payload("channelId" to channelId, "messageId" to messageId, "emoji" to emoji))

    fun removeReaction(channelId: String, messageId: String, emoji: String) =
        socket?.emit("reaction:remove", payload("channelId" to channelId, "messageId" to messageId, "emoji" to emoji))

    suspend fun sendMessage(
        channelId: String,
        content: String,
        replyToId: String? = null,
        attachmentIds: List<String> = emptyList(),
        ciphertext: String? = null,
        encEpoch: Int? = null,
        encVersion: Int? = null,
    ): Message =
        emitWithAck("message:send", buildJson {
            put("channelId", channelId)
            put("content", if (ciphertext == null) content else "")
            if (replyToId != null) put("replyToId", replyToId)
            if (attachmentIds.isNotEmpty()) put("attachmentIds", JSONArray(attachmentIds))
            if (ciphertext != null) {
                put("ciphertext", ciphertext)
                put("encEpoch", encEpoch)
                put("encVersion", encVersion)
            }
        }) { decode(it) }

    suspend fun editMessage(
        channelId: String,
        messageId: String,
        content: String,
        ciphertext: String? = null,
        encEpoch: Int? = null,
        encVersion: Int? = null,
    ): Message =
        emitWithAck("message:edit", buildJson {
            put("channelId", channelId)
            put("messageId", messageId)
            put("content", if (ciphertext == null) content else "")
            if (ciphertext != null) {
                put("ciphertext", ciphertext)
                put("encEpoch", encEpoch)
                put("encVersion", encVersion)
            }
        }) { decode(it) }

    suspend fun deleteMessage(channelId: String, messageId: String) {
        emitWithAckUnit("message:delete", buildJson {
            put("channelId", channelId); put("messageId", messageId)
        })
    }

    suspend fun joinVoice(channelId: String): VoiceCredentials =
        emitWithAck("voice:join", channelId) {
            VoiceCredentials(it.getString("token"), it.getString("url"))
        }

    fun leaveVoice(channelId: String) { socket?.emit("voice:leave", channelId) }

    suspend fun playSound(channelId: String, soundId: String) {
        emitWithAckUnit("soundboard:play", buildJson {
            put("channelId", channelId); put("soundId", soundId)
        })
    }

    fun updateVoice(
        channelId: String,
        muted: Boolean? = null,
        deafened: Boolean? = null,
        video: Boolean? = null,
    ) {
        socket?.emit("voice:update", buildJson {
            put("channelId", channelId)
            muted?.let { put("muted", it) }
            deafened?.let { put("deafened", it) }
            video?.let { put("video", it) }
        })
    }

    suspend fun startCall(channelId: String, video: Boolean): DmCall =
        emitWithAck("dm:call:start", buildJson {
            put("channelId", channelId); put("video", video)
        }) { decode(it) }

    suspend fun acceptCall(channelId: String): DmCall =
        emitWithAck("dm:call:respond", buildJson {
            put("channelId", channelId); put("accept", true)
        }) { decode(it) }

    suspend fun declineCall(channelId: String) {
        emitWithAckUnit("dm:call:respond", buildJson {
            put("channelId", channelId); put("accept", false)
        })
    }

    fun cancelCall(channelId: String) { socket?.emit("dm:call:cancel", channelId) }
    fun endCall(channelId: String) { socket?.emit("dm:call:end", channelId) }

    private fun emit(e: SocketEvent) { _events.tryEmit(e) }

    private fun obj(args: Array<out Any?>): JSONObject? = args.firstOrNull() as? JSONObject

    private inline fun <reified T> decode(o: JSONObject): T =
        try {
            json.decodeFromString(o.toString())
        } catch (e: Exception) {
            Log.e(TAG, "could not decode ${T::class.simpleName} from $o", e)
            throw e
        }

    private inline fun <reified T> decodeField(o: JSONObject, field: String): T =
        try {
            json.decodeFromString(o.getJSONObject(field).toString())
        } catch (e: Exception) {
            Log.e(TAG, "could not decode ${T::class.simpleName} from field '$field' of $o", e)
            throw e
        }

    private fun payload(vararg pairs: Pair<String, String>): JSONObject =
        JSONObject().apply { pairs.forEach { put(it.first, it.second) } }

    private inline fun buildJson(block: JSONObject.() -> Unit): JSONObject =
        JSONObject().apply(block)

    private suspend inline fun <T> emitWithAck(
        event: String,
        payload: Any,
        crossinline map: (JSONObject) -> T,
    ): T = suspendCancellableCoroutine { cont ->
        val s = socket ?: run {
            cont.resumeWithException(IllegalStateException("Socket not connected"))
            return@suspendCancellableCoroutine
        }
        s.emit(event, arrayOf(payload), Ack { args ->
            if (!cont.isActive) return@Ack
            val res = args.firstOrNull() as? JSONObject
            if (res == null) {
                cont.resumeWithException(IllegalStateException("$event: no ack from server"))
                return@Ack
            }
            if (res.optBoolean("ok", false)) {
                val data = res.optJSONObject("data") ?: JSONObject()
                runCatching { map(data) }
                    .onSuccess { cont.resume(it) }
                    .onFailure { cont.resumeWithException(it) }
            } else {
                cont.resumeWithException(RuntimeException(res.optString("error", "Request failed")))
            }
        })
    }

    private suspend fun emitWithAckUnit(event: String, payload: Any) =
        suspendCancellableCoroutine<Unit> { cont ->
            val s = socket ?: run {
                cont.resumeWithException(IllegalStateException("Socket not connected"))
                return@suspendCancellableCoroutine
            }
            s.emit(event, arrayOf(payload), Ack { args ->
                if (!cont.isActive) return@Ack
                val res = args.firstOrNull() as? JSONObject
                if (res == null || res.optBoolean("ok", false)) {
                    cont.resume(Unit)
                } else {
                    cont.resumeWithException(RuntimeException(res.optString("error", "Request failed")))
                }
            })
        }

    companion object {
        private const val TAG = "SocketManager"
        private const val AUTH_REFRESH_COOLDOWN_MS = 10_000L
        private const val PRESENCE_HEARTBEAT_MS = 60_000L
        private const val BACKGROUND_GRACE_MS = 5 * 60_000L
    }
}