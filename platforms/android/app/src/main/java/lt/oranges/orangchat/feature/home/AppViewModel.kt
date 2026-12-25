package lt.oranges.orangchat.feature.home

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import dagger.hilt.android.lifecycle.HiltViewModel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import lt.oranges.orangchat.data.local.OfflineCache
import lt.oranges.orangchat.data.model.AuditLogEntry
import lt.oranges.orangchat.data.model.Channel
import lt.oranges.orangchat.data.model.ChannelOverwrite
import lt.oranges.orangchat.data.model.ChannelType
import lt.oranges.orangchat.data.model.CommunityTagJoinResponse
import lt.oranges.orangchat.data.model.CommunityTagPreview
import lt.oranges.orangchat.data.model.Conversation
import lt.oranges.orangchat.data.model.Emoji
import lt.oranges.orangchat.data.model.Friend
import lt.oranges.orangchat.data.model.FriendRequest
import lt.oranges.orangchat.data.model.Message
import lt.oranges.orangchat.data.model.PendingLoginApproval
import lt.oranges.orangchat.data.model.PresenceDevice
import lt.oranges.orangchat.data.model.PresenceStatus
import lt.oranges.orangchat.data.model.UserActivity
import lt.oranges.orangchat.data.model.Reaction
import lt.oranges.orangchat.data.model.Server
import lt.oranges.orangchat.data.model.ServerBan
import lt.oranges.orangchat.data.model.ServerDetail
import lt.oranges.orangchat.data.model.ServerMember
import lt.oranges.orangchat.data.model.Sound
import lt.oranges.orangchat.data.model.User
import lt.oranges.orangchat.data.remote.PatchChannelRequest
import lt.oranges.orangchat.data.remote.PositionEntry
import lt.oranges.orangchat.data.remote.UpdateRoleRequest
import lt.oranges.orangchat.data.remote.UpdateServerRequest
import okhttp3.MediaType.Companion.toMediaTypeOrNull
import okhttp3.MultipartBody
import okhttp3.RequestBody.Companion.toRequestBody
import lt.oranges.orangchat.data.repository.AuthRepository
import lt.oranges.orangchat.data.repository.E2eeRepository
import lt.oranges.orangchat.data.repository.ServerRepository
import lt.oranges.orangchat.data.repository.SessionState
import lt.oranges.orangchat.data.repository.SocialRepository
import lt.oranges.orangchat.data.repository.StorageKeyRepository
import lt.oranges.orangchat.feature.chat.isSystemNotice
import lt.oranges.orangchat.feature.invite.PendingInviteStore
import lt.oranges.orangchat.feature.qrlogin.PendingQrLogin
import lt.oranges.orangchat.feature.qrlogin.PendingQrLoginStore
import lt.oranges.orangchat.feature.qrlogin.QrLoginDevice
import lt.oranges.orangchat.feature.share.PendingShareStore
import lt.oranges.orangchat.feature.unread.UnreadStore
import lt.oranges.orangchat.notifications.MuteDuration
import lt.oranges.orangchat.notifications.NotificationHelper
import lt.oranges.orangchat.notifications.NotificationMuteStore
import lt.oranges.orangchat.notifications.ReplyOutbox
import lt.oranges.orangchat.realtime.SocketEvent
import lt.oranges.orangchat.realtime.SocketManager
import lt.oranges.orangchat.util.AppForegroundState
import lt.oranges.orangchat.util.EmojiRef
import lt.oranges.orangchat.util.Mentions
import lt.oranges.orangchat.util.buildImagePart
import lt.oranges.orangchat.util.normalizeCustomEmojiNames
import java.time.Instant
import java.util.UUID
import javax.inject.Inject

private const val TYPING_TTL_MS = 6_000L

@HiltViewModel
class AppViewModel @Inject constructor(
    @dagger.hilt.android.qualifiers.ApplicationContext private val appContext: android.content.Context,
    private val authRepository: AuthRepository,
    private val serverRepository: ServerRepository,
    private val socialRepository: SocialRepository,
    private val socketManager: SocketManager,
    private val notificationHelper: NotificationHelper,
    private val replyOutbox: ReplyOutbox,
    private val unreadStore: UnreadStore,
    private val muteStore: NotificationMuteStore,
    private val offlineCache: OfflineCache,
    private val pendingInviteStore: PendingInviteStore,
    private val pendingConversationStore: PendingConversationStore,
    private val pendingQrLoginStore: PendingQrLoginStore,
    private val pendingShareStore: PendingShareStore,
    private val pendingVerifyStore: lt.oranges.orangchat.feature.verify.PendingVerifyStore,
    private val pendingTransferStore: lt.oranges.orangchat.feature.transfer.PendingTransferStore,
    private val e2eeRepository: lt.oranges.orangchat.data.repository.E2eeRepository,
    private val storageKeyRepository: StorageKeyRepository,
    private val homeOrderStore: HomeOrderStore,
) : ViewModel() {
    data class ConversationEncryptionInfo(
        val safetyNumber: String? = null,
        val verified: Boolean = false,
        val group: Boolean = false,
        val myCode: String? = null,
        val strictHere: Boolean = false,
        val error: String? = null,
        val waitingOn: List<String> = emptyList(),
        val identityChangedFor: String? = null,
    )

    val unreads = unreadStore.states
    val serverOrder = homeOrderStore.serverOrder
    val pinnedDms = homeOrderStore.pinnedDms

    fun setServerOrder(ids: List<String>) = homeOrderStore.setServerOrder(ids)

    fun togglePinnedDm(channelId: String) = homeOrderStore.togglePinnedDm(channelId)

    fun markServerRead(serverId: String) {
        unreadStore.states.value.values
            .filter { it.serverId == serverId && (it.unread || it.mentionCount > 0) }
            .forEach { markChannelRead(it.channelId) }
    }

    val mutes = muteStore.mutes

    val pendingConversation = pendingConversationStore.channelId

    val pendingInvite = pendingInviteStore.code
    val pendingShare = pendingShareStore.share

    val pendingQrLogin = pendingQrLoginStore.pending

    val pendingVerify = pendingVerifyStore.code
    val pendingTransfer = pendingTransferStore.code

    fun clearPendingVerify() = pendingVerifyStore.consume()
    fun clearPendingTransfer() = pendingTransferStore.consume()

    fun clearPendingConversation() = pendingConversationStore.consume()

    fun clearPendingInvite() = pendingInviteStore.consume()
    fun clearPendingShare() = pendingShareStore.consume()
    fun clearPendingQrLogin() {
        pendingQrLoginStore.consume()
        _qrDevice.value = null
        _qrError.value = null
    }

    private val _qrApproving = MutableStateFlow(false)
    val qrApproving: StateFlow<Boolean> = _qrApproving.asStateFlow()
    private val _qrError = MutableStateFlow<String?>(null)
    val qrError: StateFlow<String?> = _qrError.asStateFlow()
    private val _qrDevice = MutableStateFlow<QrLoginDevice?>(null)
    val qrDevice: StateFlow<QrLoginDevice?> = _qrDevice.asStateFlow()

    private val _pendingApprovals = MutableStateFlow<List<PendingLoginApproval>>(emptyList())
    val pendingApprovals: StateFlow<List<PendingLoginApproval>> = _pendingApprovals.asStateFlow()
    private val _approvalResponding = MutableStateFlow(false)
    val approvalResponding: StateFlow<Boolean> = _approvalResponding.asStateFlow()
    private val _approvalError = MutableStateFlow<String?>(null)
    val approvalError: StateFlow<String?> = _approvalError.asStateFlow()

    fun refreshPendingApprovals() {
        if (authRepository.currentUser == null) return
        viewModelScope.launch {
            runCatching { authRepository.pendingLoginApprovals() }
                .onSuccess { list -> _pendingApprovals.value = list }
        }
    }

    fun respondToLoginApproval(approvalId: String, approve: Boolean) {
        if (_approvalResponding.value) return
        viewModelScope.launch {
            _approvalResponding.value = true
            _approvalError.value = null
            runCatching { authRepository.respondLoginApproval(approvalId, approve) }
                .onSuccess {
                    _pendingApprovals.update { list -> list.filterNot { it.approvalId == approvalId } }
                    _approvalResponding.value = false
                }
                .onFailure {
                    _approvalResponding.value = false
                    _approvalError.value = it.message ?: "Could not respond to sign-in request."
                }
        }
    }

    fun startQrLogin(pending: PendingQrLogin) {
        viewModelScope.launch {
            _qrDevice.value = null
            _qrError.value = null
            runCatching { authRepository.qrScan(pending.token) }
                .onSuccess { res ->
                    val userId = authRepository.currentUser?.id
                    val willTransfer = pending.pairSecret != null &&
                        res.e2ee != null &&
                        userId != null &&
                        runCatching { e2eeRepository.canTransferE2ee(userId) }.getOrDefault(false)
                    _qrDevice.value = QrLoginDevice(
                        userAgent = res.userAgent,
                        ip = res.ip,
                        e2ee = res.e2ee,
                        willTransferE2ee = willTransfer,
                    )
                }
                .onFailure { _qrError.value = it.message ?: "Could not sign in on the web" }
        }
    }

    fun approveQrLogin(pending: PendingQrLogin, onDone: () -> Unit) {
        viewModelScope.launch {
            _qrApproving.value = true
            _qrError.value = null
            runCatching {
                val scanE2ee = _qrDevice.value?.e2ee
                val userId = authRepository.currentUser?.id
                val approveE2ee = if (pending.pairSecret != null && scanE2ee != null && userId != null) {
                    val storageKey = runCatching { storageKeyRepository.storageKey() }.getOrNull()
                    runCatching {
                        e2eeRepository.prepareQrSignInTransfer(
                            e2ee = scanE2ee,
                            pairSecretB64 = pending.pairSecret,
                            userId = userId,
                            storageKey = storageKey,
                        )
                    }.getOrNull()
                } else {
                    null
                }
                authRepository.qrApprove(pending.token, approveE2ee)
            }.onSuccess {
                _qrApproving.value = false
                onDone()
            }.onFailure {
                _qrApproving.value = false
                _qrError.value = it.message ?: "Could not sign in on the web"
            }
        }
    }

    private val _loadingOlder = MutableStateFlow<Set<String>>(emptySet())
    val loadingOlder: StateFlow<Set<String>> = _loadingOlder.asStateFlow()

    private val _channelsAtStart = MutableStateFlow<Set<String>>(emptySet())

    val channelsAtStart: StateFlow<Set<String>> = _channelsAtStart.asStateFlow()

    val session: StateFlow<SessionState> = authRepository.session

    private val _servers = MutableStateFlow<List<Server>>(emptyList())
    val servers: StateFlow<List<Server>> = _servers.asStateFlow()

    private val _serverDetail = MutableStateFlow<ServerDetail?>(null)
    val serverDetail: StateFlow<ServerDetail?> = _serverDetail.asStateFlow()

    private val _selectedServerId = MutableStateFlow<String?>(null)
    val selectedServerId: StateFlow<String?> = _selectedServerId.asStateFlow()

    private val serverDetailMemoryCache = mutableMapOf<String, ServerDetail>()
    private var serverSelectionJob: Job? = null

    private val _currentChannelId = MutableStateFlow<String?>(null)
    val currentChannelId: StateFlow<String?> = _currentChannelId.asStateFlow()

    private val _messages = MutableStateFlow<Map<String, List<Message>>>(emptyMap())
    val messages: StateFlow<Map<String, List<Message>>> = _messages.asStateFlow()

    private val _pendingMessageIds = MutableStateFlow<Set<String>>(emptySet())
    val pendingMessageIds: StateFlow<Set<String>> = _pendingMessageIds.asStateFlow()

    private val _failedMessageIds = MutableStateFlow<Set<String>>(emptySet())
    val failedMessageIds: StateFlow<Set<String>> = _failedMessageIds.asStateFlow()

    private data class PendingOutgoing(
        val localId: String,
        val channelId: String,
        val content: String,
        val replyToId: String?,
        val attachmentIds: List<String>,
        val sealedAttachments: List<lt.oranges.orangchat.crypto.SealedAttachmentRef>,
        val awaitUploads: (suspend () -> Pair<List<String>, List<lt.oranges.orangchat.crypto.SealedAttachmentRef>>)? = null,
    )

    private val pendingOutbox = mutableListOf<PendingOutgoing>()

    private val failedOutbox = mutableListOf<PendingOutgoing>()
    private var outboxJob: Job? = null

    private val _typing = MutableStateFlow<Map<String, Set<String>>>(emptyMap())
    val typing: StateFlow<Map<String, Set<String>>> = _typing.asStateFlow()

    private val _typingTexts = MutableStateFlow<Map<String, String?>>(emptyMap())
    val typingTexts: StateFlow<Map<String, String?>> = _typingTexts.asStateFlow()

    private val typingExpiry = mutableMapOf<String, Job>()

    private val _presence = MutableStateFlow<Map<String, PresenceStatus>>(emptyMap())
    val presence: StateFlow<Map<String, PresenceStatus>> = _presence.asStateFlow()

    private val _presenceDevices = MutableStateFlow<Map<String, Set<PresenceDevice>>>(emptyMap())
    val presenceDevices: StateFlow<Map<String, Set<PresenceDevice>>> = _presenceDevices.asStateFlow()

    private val _presenceActivities = MutableStateFlow<Map<String, List<UserActivity>>>(emptyMap())
    val presenceActivities: StateFlow<Map<String, List<UserActivity>>> = _presenceActivities.asStateFlow()

    private val _dms = MutableStateFlow<List<Conversation>>(emptyList())
    val dms: StateFlow<List<Conversation>> = _dms.asStateFlow()

    private val _friends = MutableStateFlow<List<Friend>>(emptyList())
    val friends: StateFlow<List<Friend>> = _friends.asStateFlow()

    private val _blockedUsers = MutableStateFlow<List<User>>(emptyList())
    val blockedUsers: StateFlow<List<User>> = _blockedUsers.asStateFlow()
    val blockedIds: StateFlow<Set<String>> = _blockedUsers
        .map { list -> list.map { it.id }.toSet() }
        .stateIn(viewModelScope, SharingStarted.Eagerly, emptySet())

    private val _incomingRequests = MutableStateFlow<List<FriendRequest>>(emptyList())
    val incomingRequests: StateFlow<List<FriendRequest>> = _incomingRequests.asStateFlow()

    private val _outgoingRequests = MutableStateFlow<List<FriendRequest>>(emptyList())
    val outgoingRequests: StateFlow<List<FriendRequest>> = _outgoingRequests.asStateFlow()

    private val _connected = MutableStateFlow(false)
    val connected: StateFlow<Boolean> = _connected.asStateFlow()

    private val _online = MutableStateFlow(true)
    val online: StateFlow<Boolean> = _online.asStateFlow()

    private val _error = MutableStateFlow<String?>(null)
    val error: StateFlow<String?> = _error.asStateFlow()

    private val _emojis = MutableStateFlow<Map<String, EmojiRef>>(emptyMap())
    val emojis: StateFlow<Map<String, EmojiRef>> = _emojis.asStateFlow()

    private var emojiCatalog: List<Emoji> = emptyList()

    private val _sounds = MutableStateFlow<List<Sound>>(emptyList())
    val sounds: StateFlow<List<Sound>> = _sounds.asStateFlow()

    private val messageCacheJobs = mutableMapOf<String, Job>()
    private var navigationCacheJob: Job? = null
    private var serverDetailCacheJob: Job? = null
    private var offlineNavigationAvailable = false

    init {
        observeSocket()
        observeNetwork()
    }

    private fun observeNetwork() {
        val cm = appContext.getSystemService(android.content.Context.CONNECTIVITY_SERVICE)
            as? android.net.ConnectivityManager ?: return
        val active = cm.activeNetwork?.let(cm::getNetworkCapabilities)
        _online.value = active?.hasCapability(android.net.NetworkCapabilities.NET_CAPABILITY_INTERNET) == true
        cm.registerDefaultNetworkCallback(object : android.net.ConnectivityManager.NetworkCallback() {
            override fun onLost(network: android.net.Network) {
                _online.value = false
            }

            override fun onCapabilitiesChanged(
                network: android.net.Network,
                capabilities: android.net.NetworkCapabilities,
            ) {
                _online.value = capabilities.hasCapability(android.net.NetworkCapabilities.NET_CAPABILITY_INTERNET) &&
                    capabilities.hasCapability(android.net.NetworkCapabilities.NET_CAPABILITY_VALIDATED)
            }
        })
    }

    fun bootstrap() {
        viewModelScope.launch { authRepository.restoreSession() }
    }

    fun loadInitialData() {
        restorePendingMessages()
        flushQueuedReplies()
        syncEncryptionIdentity()
        viewModelScope.launch {
            hydrateNavigationCache()
            refreshServers()
            refreshDms()
            refreshFriends()
            refreshBlocks()
            refreshUnreads()
            refreshEmojis()
            refreshPendingApprovals()
            runCatching { e2eeRepository.loadStrictOverrides() }
        }
    }

    private suspend fun hydrateNavigationCache() {
        val userId = authRepository.currentUser?.id ?: return
        val cached = offlineCache.navigation(userId) ?: return
        cached.servers.forEach { server ->
            offlineCache.serverDetail(userId, server.id)?.let { detail ->
                serverDetailMemoryCache[server.id] = detail
            }
        }
        offlineNavigationAvailable = true
        _servers.value = cached.servers
        _dms.value = cached.dms
        _friends.value = cached.friends
        _incomingRequests.value = cached.incomingRequests
        _outgoingRequests.value = cached.outgoingRequests
        unreadStore.hydrate(cached.unreads)
        if (cached.emojis.isNotEmpty()) applyEmojis(cached.emojis)
        if (cached.sounds.isNotEmpty()) _sounds.value = cached.sounds
        _presence.update { live ->
            cached.friends.associate { it.user.id to PresenceStatus.OFFLINE } +
                (userId to PresenceStatus.OFFLINE) + live
        }
    }

    private val _e2eeError = MutableStateFlow<String?>(null)

    val e2eeError: StateFlow<String?> = _e2eeError.asStateFlow()
    private val _conversationEncryption =
        MutableStateFlow<Map<String, ConversationEncryptionInfo>>(emptyMap())
    val conversationEncryption: StateFlow<Map<String, ConversationEncryptionInfo>> =
        _conversationEncryption.asStateFlow()

    private fun syncEncryptionIdentity() = viewModelScope.launch {
        val userId = authRepository.currentUser?.id ?: return@launch
        e2eeRepository.setGlobalStrict(authRepository.currentUser?.e2eeStrict == true)
        val local = e2eeRepository.identity()
        if (local == null || local.userId != userId) {
            val enrolled = runCatching { e2eeRepository.enrol(userId) }
            if (enrolled.isSuccess) return@launch
        }
        runCatching { e2eeRepository.selfMonitor(userId) }
            .onFailure { error ->
                if (error !is java.io.IOException) _e2eeError.value = error.message
            }
    }

    fun clearE2eeError() {
        _e2eeError.value = null
    }

    fun verifyScannedContact(raw: String, onDone: (Boolean, String?) -> Unit) {
        viewModelScope.launch {
            runCatching { e2eeRepository.acceptScannedContact(raw) }
                .onSuccess {
                    onDone(true, null)
                    flushPendingMessages()
                }
                .onFailure { onDone(false, it.message) }
        }
    }

    fun verifyScannedContactFor(
        raw: String,
        expectedUserId: String,
        onDone: (Boolean, String?) -> Unit,
    ) {
        val scanned = runCatching {
            lt.oranges.orangchat.crypto.E2eeQr.decodeContactVerify(raw)
        }.getOrElse {
            onDone(false, it.message ?: "That verification code is invalid.")
            return
        }
        if (scanned.userId != expectedUserId) {
            onDone(false, "That code belongs to a different account. Ask this contact to show their own code.")
            return
        }
        verifyScannedContact(raw, onDone)
    }

    fun safetyNumberWith(userId: String): String? = e2eeRepository.safetyNumberWith(userId)

    fun isContactVerified(userId: String): Boolean = e2eeRepository.isVerified(userId)

    fun myContactQr(): String? = e2eeRepository.myContactQr()

    enum class SafetyNumberVerdict { MATCH, MISMATCH, INCOMPLETE, UNAVAILABLE }

    fun compareSafetyNumber(
        channelId: String,
        peerUserIds: List<String>,
        group: Boolean,
        typed: String,
        onDone: (SafetyNumberVerdict) -> Unit,
    ) = viewModelScope.launch {
        val expected = _conversationEncryption.value[channelId]?.safetyNumber
        when {
            expected == null -> onDone(SafetyNumberVerdict.UNAVAILABLE)
            lt.oranges.orangchat.crypto.E2ee.normalizeSafetyNumber(typed) == null ->
                onDone(SafetyNumberVerdict.INCOMPLETE)
            !lt.oranges.orangchat.crypto.E2ee.safetyNumbersMatch(typed, expected) ->
                onDone(SafetyNumberVerdict.MISMATCH)
            group -> onDone(SafetyNumberVerdict.MATCH)
            else -> {
                val recorded = runCatching { peerUserIds.forEach(e2eeRepository::markVerified) }
                if (recorded.isFailure) {
                    _error.value = recorded.exceptionOrNull()?.message
                        ?: "Could not record that check."
                    onDone(SafetyNumberVerdict.UNAVAILABLE)
                } else {
                    loadConversationEncryption(channelId, peerUserIds, group)
                    flushPendingMessages()
                    onDone(SafetyNumberVerdict.MATCH)
                }
            }
        }
    }

    fun loadConversationEncryption(
        channelId: String,
        peerUserIds: List<String>,
        group: Boolean,
    ) = viewModelScope.launch {
        runCatching {
            val channel = runCatching { e2eeRepository.channelState(channelId) }.getOrNull()
            val waitingOn = if (channel != null && !channel.e2ee && !channel.capable) {
                val withDevices = channel.memberDevices.map { it.userId }.toSet()
                peerUserIds.filterNot { it in withDevices }
            } else {
                emptyList()
            }
            ConversationEncryptionInfo(
                safetyNumber = e2eeRepository.conversationSafetyNumber(peerUserIds, group),
                verified = peerUserIds.isNotEmpty() && peerUserIds.all(e2eeRepository::isVerified),
                group = group,
                myCode = e2eeRepository.myContactQr(),
                strictHere = e2eeRepository.strictFor(
                    channelId,
                    if (group) "group_dm" else "dm",
                ),
                waitingOn = waitingOn,
            )
        }.onSuccess { info ->
            _conversationEncryption.update { it + (channelId to info) }
        }.onFailure { error ->
            _conversationEncryption.update {
                it + (channelId to ConversationEncryptionInfo(
                    group = group,
                    error = error.message,
                    identityChangedFor = (error as? E2eeRepository.IdentityChangedException)?.userId,
                ))
            }
        }
    }

    fun acceptIdentityChange(
        channelId: String,
        peerUserIds: List<String>,
        group: Boolean,
        userId: String,
    ) = viewModelScope.launch {
        runCatching { e2eeRepository.acceptIdentityChange(userId) }
            .onFailure { _error.value = it.message ?: "Could not accept the new identity" }
            .onSuccess {
                loadConversationEncryption(channelId, peerUserIds, group).join()
                flushPendingMessages()
                val held = _messages.value[channelId] ?: return@launch
                val byId = e2eeRepository.decryptAll(held).associateBy { it.id }
                _messages.update { m ->
                    m + (channelId to m[channelId].orEmpty().map { byId[it.id] ?: it })
                }
                scheduleMessageCache(channelId)
            }
    }

    fun resetConversationEncryption(channelId: String) = viewModelScope.launch {
        runCatching { e2eeRepository.rotate(channelId, announce = true) }
            .onFailure { _error.value = it.message ?: "Could not reset encryption" }
    }

    fun setConversationStrict(channelId: String, enabled: Boolean) {
        e2eeRepository.setStrictFor(channelId, enabled)
        _conversationEncryption.update { current ->
            val info = current[channelId] ?: ConversationEncryptionInfo()
            current + (channelId to info.copy(strictHere = enabled))
        }
        viewModelScope.launch { runCatching { e2eeRepository.pushStrictFor(channelId, enabled) } }
        if (enabled) {
            viewModelScope.launch {
                runCatching { e2eeRepository.rotate(channelId) }.onFailure { error ->
                    if (error !is E2eeRepository.VerificationRequiredException) {
                        _error.value = error.message ?: "Could not reset encryption"
                    }
                }
            }
        }
    }

    private fun flushQueuedReplies() = viewModelScope.launch {
        replyOutbox.all().forEach { entry ->
            runCatching { serverRepository.sendMessage(entry.channelId, entry.text) }
                .onSuccess { sent ->
                    replyOutbox.remove(entry)
                    if (_messages.value.containsKey(sent.channelId)) appendMessage(sent)
                    notificationHelper.clearUnsentMarkers(entry.channelId)
                }
        }
    }

    fun refreshUnreads() = viewModelScope.launch {
        runCatching { serverRepository.getUnreads() }
            .onSuccess {
                unreadStore.hydrate(it)
                scheduleNavigationCache()
            }
    }

    fun refreshServers() = viewModelScope.launch {
        runCatching { serverRepository.listServers() }
            .onSuccess {
                _servers.value = it
                scheduleNavigationCache()
            }
            .onFailure {
                if (!offlineNavigationAvailable && _servers.value.isEmpty()) _error.value = it.message
            }
    }

    fun refreshDms() = viewModelScope.launch {
        val conversations = runCatching { socialRepository.listDms() }.getOrNull() ?: return@launch
        val readable = buildList {
            for (conversation in conversations) {
                val latest = conversation.latestMessage?.let { message ->
                    runCatching { e2eeRepository.decrypt(message) }.getOrDefault(message)
                }
                add(conversation.copy(latestMessage = latest))
            }
        }
        _dms.value = readable
        scheduleNavigationCache()
    }

    fun refreshEmojis() = viewModelScope.launch {
        runCatching { serverRepository.listUsableEmojis() }
            .onSuccess { list ->
                applyEmojis(list)
                scheduleNavigationCache()
            }
    }

    private fun applyEmojis(list: List<Emoji>) {
        emojiCatalog = list
        _emojis.value = list.associate {
            it.id to EmojiRef(it.id, it.name, it.url, it.animated, it.serverId)
        }
    }

    fun refreshSounds() = viewModelScope.launch {
        runCatching { serverRepository.listUsableSounds() }
            .onSuccess {
                _sounds.value = it
                scheduleNavigationCache()
            }
    }

    fun refreshFriends() = viewModelScope.launch {
        runCatching { socialRepository.listFriends() }.onSuccess { list ->
            _friends.value = list
            _presence.update { m -> m + list.associate { it.user.id to it.user.status } }
            _presenceDevices.update { m -> m + list.associate { it.user.id to it.user.devices.toSet() } }
            _presenceActivities.update { m -> m + list.associate { it.user.id to it.user.activities } }
            scheduleNavigationCache()
        }
        runCatching { socialRepository.listRequests() }.onSuccess {
            _incomingRequests.value = it.incoming
            _outgoingRequests.value = it.outgoing
            scheduleNavigationCache()
        }
    }

    fun selectServer(serverId: String): Job {
        _selectedServerId.value = serverId
        _currentChannelId.value = null

        serverSelectionJob?.cancel()
        val memoryCached = serverDetailMemoryCache[serverId]
        var cached = memoryCached
        if (memoryCached != null) {
            applyServerDetail(memoryCached, livePresence = false)
        } else {
            _serverDetail.value = null
        }

        val job = viewModelScope.launch {
            if (cached == null) {
                val userId = authRepository.currentUser?.id
                cached = userId?.let { offlineCache.serverDetail(it, serverId) }
                if (_selectedServerId.value != serverId) return@launch
                cached?.let { applyServerDetail(it, livePresence = false) }
            }

            val result = runCatching { serverRepository.getServer(serverId) }
            if (_selectedServerId.value != serverId) return@launch
            result
                .onSuccess { detail ->
                    applyServerDetail(detail, livePresence = true)
                    scheduleServerDetailCache()
                    refreshSounds()
                }
                .onFailure { if (cached == null) _error.value = it.message }
        }
        serverSelectionJob = job
        job.invokeOnCompletion {
            if (serverSelectionJob === job) serverSelectionJob = null
        }
        return job
    }

    private fun applyServerDetail(detail: ServerDetail, livePresence: Boolean) {
        serverDetailMemoryCache[detail.server.id] = detail
        _serverDetail.value = detail
        muteStore.indexChannels(detail.server.id, detail.channels.map { it.id })
        _presence.update { m ->
            m + detail.members.associate {
                it.user.id to if (livePresence) it.user.status else (m[it.user.id] ?: PresenceStatus.OFFLINE)
            }
        }
        _presenceDevices.update { m ->
            m + detail.members.associate {
                it.user.id to if (livePresence) it.user.devices.toSet() else (m[it.user.id] ?: emptySet())
            }
        }
        _presenceActivities.update { m ->
            m + detail.members.associate {
                it.user.id to if (livePresence) it.user.activities else (m[it.user.id] ?: emptyList())
            }
        }
        val current = _currentChannelId.value
        if (current == null || detail.channels.none { it.id == current }) {
            detail.channels.firstOrNull { it.type == ChannelType.TEXT }?.let { selectChannel(it.id) }
        }
    }

    fun selectChannel(channelId: String) {
        _currentChannelId.value = channelId
        socketManager.joinChannel(channelId)
        if (_messages.value[channelId] == null) loadHistory(channelId)
        unreadStore.setActiveChannel(channelId)
        scheduleNavigationCache()
        notificationHelper.clearConversationNotifications(channelId)
        viewModelScope.launch { runCatching { serverRepository.markChannelRead(channelId) } }
    }

    fun openConversation(channelId: String, onOpened: (isDm: Boolean) -> Unit) = viewModelScope.launch {
        val known = _dms.value.any { it.id == channelId } ||
            _serverDetail.value?.channels?.any { it.id == channelId } == true
        val serverId = if (known) {
            _serverDetail.value?.channels?.firstOrNull { it.id == channelId }?.serverId
        } else {
            runCatching { serverRepository.getChannel(channelId).serverId }.getOrNull()
        }
        if (serverId != null && serverId != _serverDetail.value?.server?.id) {
            selectServer(serverId).join()
        }
        selectChannel(channelId)
        onOpened(serverId == null)
    }

    fun markChannelRead(channelId: String) = viewModelScope.launch {
        unreadStore.markRead(channelId)
        scheduleNavigationCache()
        notificationHelper.clearConversationNotifications(channelId)
        runCatching { serverRepository.markChannelRead(channelId) }
    }

    fun onChatVisible(channelId: String) {
        notificationHelper.clearConversationNotifications(channelId)
        markChannelRead(channelId)
    }

    fun clearActiveChannel() {
        unreadStore.setActiveChannel(null)
    }

    fun loadOlderMessages(channelId: String) = viewModelScope.launch {
        if (channelId in _loadingOlder.value || channelId in _channelsAtStart.value) return@launch
        val oldest = _messages.value[channelId]?.firstOrNull() ?: return@launch
        _loadingOlder.update { it + channelId }
        runCatching { serverRepository.getHistory(channelId, before = oldest.id) }
            .onSuccess { page ->
                if (page.items.isEmpty()) {
                    _channelsAtStart.update { it + channelId }
                } else {
                    val items = e2eeRepository.decryptAll(page.items.reversed())
                    _messages.update { m ->
                        val held = m[channelId].orEmpty()
                        val fresh = items.distinctBy(Message::id).filterNot { pageRow ->
                            held.any { it.id == pageRow.id }
                        }
                        m + (channelId to (fresh + held).distinctBy(Message::id))
                    }
                    scheduleMessageCache(channelId)
                }
            }
        _loadingOlder.update { it - channelId }
    }

    fun loadHistory(channelId: String) = viewModelScope.launch {
        val userId = authRepository.currentUser?.id
        val cached = userId?.let { offlineCache.messages(it, channelId) }.orEmpty()
        if (cached.isNotEmpty()) {
            _messages.update { current ->
                val cachedIds = cached.mapTo(mutableSetOf()) { it.id }
                val localOnly = current[channelId].orEmpty().filterNot { it.id in cachedIds }
                current + (channelId to (cached + localOnly).sortedBy { it.createdAt })
            }
        }
        runCatching { serverRepository.getHistory(channelId) }
            .onSuccess { page ->
                val items = e2eeRepository.decryptAll(page.items.reversed())
                _messages.update { current ->
                    val existing = current[channelId].orEmpty()
                    val local = _pendingMessageIds.value + _failedMessageIds.value
                    val pending = existing.filter { it.id in local }
                    current + (channelId to mergeHistoryPage(existing, items, pending))
                }
                scheduleMessageCache(channelId)
            }
            .onFailure { if (cached.isEmpty()) _error.value = it.message }
    }

    private fun mergeHistoryPage(
        existing: List<Message>,
        page: List<Message>,
        pending: List<Message>,
    ): List<Message> {
        if (page.isEmpty()) return existing
        val windowStart = page.first().createdAt
        val pageIds = page.mapTo(mutableSetOf()) { it.id }
        val older = existing.filter { it.createdAt < windowStart && it.id !in pageIds }
        return (older + page + pending).distinctBy(Message::id)
    }

    fun sendMessage(
        channelId: String,
        content: String,
        replyToId: String? = null,
        attachmentIds: List<String> = emptyList(),
        sealedAttachments: List<lt.oranges.orangchat.crypto.SealedAttachmentRef> = emptyList(),
        pendingAttachments: List<lt.oranges.orangchat.data.model.Attachment> = emptyList(),
        awaitUploads: (suspend () -> Pair<List<String>, List<lt.oranges.orangchat.crypto.SealedAttachmentRef>>)? = null,
    ) {
        val author = authRepository.currentUser?.asUser() ?: return
        val normalizedContent = normalizeCustomEmojiNames(content, _emojis.value)
        val localId = "pending:${UUID.randomUUID()}"
        val pending = PendingOutgoing(
            localId,
            channelId,
            normalizedContent,
            replyToId,
            attachmentIds,
            sealedAttachments,
            awaitUploads,
        )
        _pendingMessageIds.update { it + localId }
        val optimistic = Message(
            id = localId,
            channelId = channelId,
            author = author,
            content = normalizedContent,
            createdAt = Instant.now().toString(),
            replyToId = replyToId,
            attachments = pendingAttachments,
            clientId = localId,
        )
        _messages.update { current ->
            current + (channelId to (current[channelId].orEmpty() + optimistic))
        }
        updateConversationLatest(optimistic)
        uploadAndQueue(pending)
    }

    private fun uploadAndQueue(pending: PendingOutgoing) {
        val awaitUploads = pending.awaitUploads ?: return queueOutgoing(pending)
        val localId = pending.localId
        val channelId = pending.channelId
        viewModelScope.launch {
            runCatching { awaitUploads() }
                .onSuccess { (ids, sealed) ->
                    if (ids.isEmpty() && sealed.isEmpty() && pending.content.isBlank()) {
                        _pendingMessageIds.update { it - localId }
                        _messages.update { current ->
                            current + (channelId to current[channelId].orEmpty().filterNot { it.id == localId })
                        }
                        return@onSuccess
                    }
                    queueOutgoing(
                        pending.copy(
                            attachmentIds = pending.attachmentIds + ids,
                            sealedAttachments = pending.sealedAttachments + sealed,
                            awaitUploads = null,
                        ),
                    )
                }
                .onFailure { cause ->
                    if (cause is CancellationException) return@onFailure
                    rejectPendingMessage(localId)
                    failedOutbox += pending
                    _error.value = cause.message?.takeIf { it.isNotBlank() } ?: FAILED_TO_SEND
                }
        }
    }

    private fun queueOutgoing(pending: PendingOutgoing) {
        pendingOutbox += pending
        e2eeRepository.saveQueuedMessage(
            pending.localId,
            pending.channelId,
            pending.content,
            pending.replyToId,
            pending.attachmentIds,
            pending.sealedAttachments,
        )
        flushPendingMessages()
    }

    private fun flushPendingMessages() {
        if (!_connected.value || !socketManager.isConnected || outboxJob?.isActive == true) return
        outboxJob = viewModelScope.launch {
            var heldForVerification = false
            try {
                while (_connected.value && socketManager.isConnected) {
                    val pending = pendingOutbox.firstOrNull() ?: break
                    val result = runCatching {
                        val sealed = if (e2eeRepository.shouldEncrypt(pending.channelId)) {
                            e2eeRepository.seal(
                                pending.channelId,
                                pending.content,
                                pending.replyToId,
                                attachments = pending.sealedAttachments.ifEmpty { null },
                            )
                        } else {
                            null
                        }
                        socketManager.sendMessage(
                            pending.channelId,
                            pending.content,
                            pending.replyToId,
                            pending.attachmentIds,
                            ciphertext = sealed?.ciphertext,
                            encEpoch = sealed?.encEpoch,
                            encVersion = sealed?.encVersion,
                        )
                    }
                    result.onSuccess { sent ->
                        confirmPendingMessage(pending.localId, sent)
                        pendingOutbox.removeAll { it.localId == pending.localId }
                        e2eeRepository.removeQueuedMessage(pending.localId)
                        unreadStore.markRead(pending.channelId)
                        scheduleNavigationCache()
                        notificationHelper.clearConversationNotifications(pending.channelId)
                    }.onFailure { error ->
                        if (!_connected.value || !socketManager.isConnected) return@launch
                        if (error is E2eeRepository.VerificationRequiredException) {
                            _error.value = error.message
                            heldForVerification = true
                            return@launch
                        }
                        rejectPendingMessage(pending.localId)
                        failedOutbox += pending
                        pendingOutbox.removeAll { it.localId == pending.localId }
                        e2eeRepository.removeQueuedMessage(pending.localId)
                        android.util.Log.e(SEND_TAG, "send failed in ${pending.channelId}", error)
                        _error.value = when {
                            error is kotlinx.serialization.SerializationException -> FAILED_TO_SEND
                            else -> error.message?.takeIf { it.isNotBlank() } ?: FAILED_TO_SEND
                        }
                    }
                }
            } finally {
                outboxJob = null
                if (!heldForVerification && _connected.value && pendingOutbox.isNotEmpty()) {
                    flushPendingMessages()
                }
            }
        }
    }

    private fun restorePendingMessages() = viewModelScope.launch {
        val author = authRepository.currentUser?.asUser() ?: return@launch
        val known = pendingOutbox.map(PendingOutgoing::localId).toSet()
        val queued = withContext(Dispatchers.IO) { e2eeRepository.queuedMessages() }
        for (saved in queued) {
            if (saved.id in known) continue
            pendingOutbox += PendingOutgoing(
                saved.id,
                saved.channelId,
                saved.content,
                saved.replyToId,
                saved.attachmentIds,
                saved.sealedAttachments,
            )
            _pendingMessageIds.update { it + saved.id }
            _messages.update { current ->
                val existing = current[saved.channelId].orEmpty()
                if (existing.any { it.id == saved.id || it.clientId == saved.id }) return@update current
                val optimistic = Message(
                    id = saved.id,
                    channelId = saved.channelId,
                    author = author,
                    content = saved.content,
                    createdAt = Instant.now().toString(),
                    replyToId = saved.replyToId,
                    clientId = saved.id,
                )
                current + (saved.channelId to (existing + optimistic))
            }
        }
        flushPendingMessages()
    }

    private fun confirmPendingMessage(localId: String, sent: Message, opened: Boolean = false) {
        if (!opened && sent.ciphertext != null) {
            viewModelScope.launch {
                confirmPendingMessage(localId, e2eeRepository.decrypt(sent), opened = true)
            }
            return
        }
        _pendingMessageIds.update { it - localId }
        _failedMessageIds.update { it - localId }
        failedOutbox.removeAll { it.localId == localId }
        val confirmed = sent.copy(clientId = localId)
        _messages.update { current ->
            val existing = current[confirmed.channelId].orEmpty()
            val withoutConfirmedCopy = existing.filterNot { it.id == confirmed.id }
            val replaced = withoutConfirmedCopy.map { if (it.id == localId) confirmed else it }
            current + (confirmed.channelId to
                if (replaced.any { it.id == confirmed.id }) replaced else replaced + confirmed)
        }
        updateConversationLatest(confirmed)
        scheduleMessageCache(confirmed.channelId)
    }

    private fun rejectPendingMessage(localId: String) {
        _pendingMessageIds.update { it - localId }
        _failedMessageIds.update { it + localId }
    }

    fun retryFailedMessage(localId: String) {
        val failed = failedOutbox.firstOrNull { it.localId == localId } ?: return
        failedOutbox.removeAll { it.localId == localId }
        _failedMessageIds.update { it - localId }
        _pendingMessageIds.update { it + localId }
        uploadAndQueue(failed)
    }

    fun discardFailedMessage(localId: String) {
        failedOutbox.removeAll { it.localId == localId }
        _failedMessageIds.update { it - localId }
        _messages.update { current ->
            current.mapValues { (_, messages) -> messages.filterNot { it.id == localId } }
        }
    }

    private fun updateConversationLatest(message: Message) {
        val hasConversation = _dms.value.any { it.id == message.channelId }
        if (!hasConversation) return
        _dms.update { conversations ->
            conversations
                .map { conversation ->
                    if (conversation.id == message.channelId) {
                        conversation.copy(
                            lastMessageAt = message.createdAt,
                            latestMessage = message,
                        )
                    } else {
                        conversation
                    }
                }
                .sortedByDescending { it.lastMessageAt.orEmpty() }
        }
        scheduleNavigationCache()
    }

    private fun replaceConversationLatest(message: Message) {
        if (_dms.value.none { it.latestMessage?.id == message.id }) return
        _dms.update { conversations ->
            conversations.map { conversation ->
                if (conversation.latestMessage?.id == message.id) {
                    conversation.copy(latestMessage = message)
                } else {
                    conversation
                }
            }
        }
        scheduleNavigationCache()
    }

    fun editMessage(
        channelId: String,
        messageId: String,
        content: String,
        onDone: (String?) -> Unit = {},
    ) = viewModelScope.launch {
        val normalizedContent = normalizeCustomEmojiNames(content, _emojis.value)
        runCatching {
            val message = _messages.value[channelId].orEmpty().firstOrNull { it.id == messageId }
            val sealed = if (message != null && e2eeRepository.isEncrypted(channelId)) {
                e2eeRepository.sealEdit(message, normalizedContent)
            } else {
                null
            }
            socketManager.editMessage(
                channelId,
                messageId,
                normalizedContent,
                ciphertext = sealed?.ciphertext,
                encEpoch = sealed?.encEpoch,
                encVersion = sealed?.encVersion,
            )
        }
            .onSuccess { updated ->
                replaceMessage(updated)
                onDone(null)
            }
            .onFailure {
                val message = it.message?.takeIf(String::isNotBlank) ?: "Edit failed"
                _error.value = message
                onDone(message)
            }
    }

    fun deleteMessage(channelId: String, messageId: String) = viewModelScope.launch {
        runCatching { socketManager.deleteMessage(channelId, messageId) }
            .onFailure { _error.value = it.message }
    }

    fun reportMessage(
        message: Message,
        reason: String,
        onDone: (String?) -> Unit,
    ) = viewModelScope.launch {
        runCatching { e2eeRepository.reportMessage(message, reason) }
            .onSuccess { onDone(null) }
            .onFailure { onDone(it.message ?: "The report could not be sent.") }
    }

    fun toggleReaction(channelId: String, message: Message, emoji: String) {
        val mine = message.reactions.any { it.emoji == emoji && it.me }
        if (mine) socketManager.removeReaction(channelId, message.id, emoji)
        else socketManager.addReaction(channelId, message.id, emoji)
    }

    fun startTyping(channelId: String) {
        if (authRepository.currentUser?.typingIndicators == false) return
        socketManager.startTyping(channelId)
    }

    fun createServer(name: String) = viewModelScope.launch {
        runCatching { serverRepository.createServer(name) }
            .onSuccess { refreshServers(); selectServer(it.id) }
            .onFailure { _error.value = it.message }
    }

    fun serverJoined(serverId: String) {
        refreshServers()
        selectServer(serverId)
    }

    suspend fun loadCommunityTagPreview(serverId: String): Result<CommunityTagPreview> =
        runCatching { serverRepository.getCommunityTagPreview(serverId) }

    suspend fun joinServerByCommunityTag(serverId: String): Result<CommunityTagJoinResponse> =
        runCatching { serverRepository.joinServerByCommunityTag(serverId) }

    suspend fun loadChannelPermissions(channelId: String): Result<List<ChannelOverwrite>> =
        runCatching { serverRepository.listChannelPermissions(channelId) }

    suspend fun saveChannelPermission(
        serverId: String,
        channelId: String,
        targetId: String,
        allow: String,
        deny: String,
        type: String = "role",
    ): Result<ChannelOverwrite> =
        runCatching { serverRepository.putChannelPermission(channelId, targetId, allow, deny, type) }
            .onSuccess { refreshServerDetail(serverId) }

    suspend fun deleteChannelPermission(
        serverId: String,
        channelId: String,
        targetId: String,
        type: String = "role",
    ): Result<Unit> =
        runCatching { serverRepository.deleteChannelPermission(channelId, targetId, type) }
            .onSuccess { refreshServerDetail(serverId) }

    fun renameServer(serverId: String, name: String) = viewModelScope.launch {
        runCatching { serverRepository.updateServer(serverId, name = name) }
            .onSuccess { refreshServers(); selectServer(serverId) }
            .onFailure { _error.value = it.message }
    }

    fun refreshServerDetail(serverId: String) = viewModelScope.launch {
        runCatching { serverRepository.getServer(serverId) }
            .onSuccess { detail ->
                serverDetailMemoryCache[serverId] = detail
                if (_selectedServerId.value == serverId) {
                    applyServerDetail(detail, livePresence = true)
                    scheduleServerDetailCache()
                }
            }
            .onFailure { _error.value = it.message }
    }

    private val _auditLog = MutableStateFlow<List<AuditLogEntry>>(emptyList())
    val auditLog: StateFlow<List<AuditLogEntry>> = _auditLog.asStateFlow()
    private val _auditLogLoading = MutableStateFlow(false)
    val auditLogLoading: StateFlow<Boolean> = _auditLogLoading.asStateFlow()

    fun loadAuditLog(serverId: String) = viewModelScope.launch {
        _auditLogLoading.value = true
        runCatching { serverRepository.auditLog(serverId) }
            .onSuccess { _auditLog.value = it.items }
            .onFailure { _error.value = it.message }
        _auditLogLoading.value = false
    }

    private val _serverIconUploading = MutableStateFlow(false)
    val serverIconUploading: StateFlow<Boolean> = _serverIconUploading.asStateFlow()

    fun uploadServerIcon(serverId: String, uri: android.net.Uri) = viewModelScope.launch {
        _serverIconUploading.value = true
        runCatching {
            val part = withContext(Dispatchers.IO) { buildImagePart(appContext, uri) }
            val uploaded = authRepository.uploadImage(part, "avatar")
            serverRepository.updateServerSettings(
                serverId,
                UpdateServerRequest(iconUrl = uploaded.url),
            )
        }
            .onSuccess { refreshServers(); refreshServerDetail(serverId) }
            .onFailure { _error.value = it.message ?: "Upload failed" }
        _serverIconUploading.value = false
    }

    fun removeServerIcon(serverId: String) =
        updateServerSettings(serverId, UpdateServerRequest(iconUrl = ""))

    private val _serverBannerUploading = MutableStateFlow(false)
    val serverBannerUploading: StateFlow<Boolean> = _serverBannerUploading.asStateFlow()

    fun uploadServerBanner(serverId: String, uri: android.net.Uri) = viewModelScope.launch {
        _serverBannerUploading.value = true
        runCatching {
            val part = withContext(Dispatchers.IO) { buildImagePart(appContext, uri) }
            val uploaded = authRepository.uploadImage(part, "banner")
            serverRepository.updateServerSettings(
                serverId,
                UpdateServerRequest(bannerUrl = uploaded.url),
            )
        }
            .onSuccess { refreshServers(); refreshServerDetail(serverId) }
            .onFailure { _error.value = it.message ?: "Upload failed" }
        _serverBannerUploading.value = false
    }

    fun removeServerBanner(serverId: String) =
        updateServerSettings(serverId, UpdateServerRequest(bannerUrl = ""))

    private val _serverBans = MutableStateFlow<List<ServerBan>>(emptyList())
    val serverBans: StateFlow<List<ServerBan>> = _serverBans.asStateFlow()
    private val _serverBansLoading = MutableStateFlow(false)
    val serverBansLoading: StateFlow<Boolean> = _serverBansLoading.asStateFlow()

    fun loadBans(serverId: String) = viewModelScope.launch {
        _serverBansLoading.value = true
        runCatching { serverRepository.listBans(serverId) }
            .onSuccess { _serverBans.value = it }
            .onFailure { _error.value = it.message }
        _serverBansLoading.value = false
    }

    fun unbanMember(serverId: String, userId: String) = viewModelScope.launch {
        runCatching { serverRepository.unbanMember(serverId, userId) }
            .onSuccess { _serverBans.update { list -> list.filterNot { it.user.id == userId } } }
            .onFailure { _error.value = it.message }
    }

    private val _serverEmojis = MutableStateFlow<List<Emoji>>(emptyList())
    val serverEmojis: StateFlow<List<Emoji>> = _serverEmojis.asStateFlow()
    private val _serverEmojisLoading = MutableStateFlow(false)
    val serverEmojisLoading: StateFlow<Boolean> = _serverEmojisLoading.asStateFlow()
    private val _serverEmojiUploading = MutableStateFlow(false)
    val serverEmojiUploading: StateFlow<Boolean> = _serverEmojiUploading.asStateFlow()

    fun loadServerEmojis(serverId: String) = viewModelScope.launch {
        _serverEmojisLoading.value = true
        runCatching { serverRepository.listEmojis(serverId) }
            .onSuccess { _serverEmojis.value = it }
            .onFailure { _error.value = it.message }
        _serverEmojisLoading.value = false
    }

    fun uploadServerEmoji(serverId: String, uri: android.net.Uri, name: String) = viewModelScope.launch {
        _serverEmojiUploading.value = true
        runCatching {
            val part = withContext(Dispatchers.IO) { buildImagePart(appContext, uri) }
            serverRepository.createEmoji(serverId, part, name.trim())
        }
            .onSuccess { created ->
                _serverEmojis.update { it + created }
                refreshEmojis()
            }
            .onFailure { _error.value = it.message ?: "Emoji upload failed" }
        _serverEmojiUploading.value = false
    }

    fun renameServerEmoji(serverId: String, emojiId: String, name: String) = viewModelScope.launch {
        runCatching { serverRepository.renameEmoji(serverId, emojiId, name.trim()) }
            .onSuccess { updated ->
                _serverEmojis.update { list -> list.map { if (it.id == emojiId) updated else it } }
                refreshEmojis()
            }
            .onFailure { _error.value = it.message }
    }

    fun deleteServerEmoji(serverId: String, emojiId: String) = viewModelScope.launch {
        runCatching { serverRepository.deleteEmoji(serverId, emojiId) }
            .onSuccess {
                _serverEmojis.update { list -> list.filterNot { it.id == emojiId } }
                refreshEmojis()
            }
            .onFailure { _error.value = it.message }
    }

    private val _serverSounds = MutableStateFlow<List<Sound>>(emptyList())
    val serverSounds: StateFlow<List<Sound>> = _serverSounds.asStateFlow()
    private val _serverSoundsLoading = MutableStateFlow(false)
    val serverSoundsLoading: StateFlow<Boolean> = _serverSoundsLoading.asStateFlow()
    private val _serverSoundUploading = MutableStateFlow(false)
    val serverSoundUploading: StateFlow<Boolean> = _serverSoundUploading.asStateFlow()

    fun loadServerSounds(serverId: String) = viewModelScope.launch {
        _serverSoundsLoading.value = true
        runCatching { serverRepository.listSounds(serverId) }
            .onSuccess { _serverSounds.value = it }
            .onFailure { _error.value = it.message }
        _serverSoundsLoading.value = false
    }

    fun uploadServerSound(serverId: String, uri: android.net.Uri, name: String, emoji: String?) = viewModelScope.launch {
        _serverSoundUploading.value = true
        runCatching {
            val part = withContext(Dispatchers.IO) {
                val resolver = appContext.contentResolver
                val bytes = resolver.openInputStream(uri)?.use { it.readBytes() }
                    ?: error("Could not read that audio file")
                val mime = resolver.getType(uri) ?: "audio/mpeg"
                val ext = when {
                    mime.contains("ogg") -> "ogg"
                    mime.contains("wav") -> "wav"
                    mime.contains("webm") -> "webm"
                    mime.contains("mp4") || mime.contains("m4a") -> "m4a"
                    else -> "mp3"
                }
                val body = bytes.toRequestBody(mime.toMediaTypeOrNull())
                MultipartBody.Part.createFormData("file", "sound.$ext", body)
            }
            serverRepository.createSound(serverId, part, name.trim(), emoji?.trim()?.ifBlank { null })
        }
            .onSuccess { created ->
                _serverSounds.update { it + created }
                refreshSounds()
            }
            .onFailure { _error.value = it.message ?: "Sound upload failed" }
        _serverSoundUploading.value = false
    }

    fun deleteServerSound(serverId: String, soundId: String) = viewModelScope.launch {
        runCatching { serverRepository.deleteSound(serverId, soundId) }
            .onSuccess {
                _serverSounds.update { list -> list.filterNot { it.id == soundId } }
                refreshSounds()
            }
            .onFailure { _error.value = it.message }
    }

    fun reorderRoles(serverId: String, roleIdsOrderedHighToLow: List<String>) = viewModelScope.launch {
        val entries = roleIdsOrderedHighToLow.mapIndexed { idx, id ->
            PositionEntry(id = id, position = roleIdsOrderedHighToLow.size - idx)
        }
        runCatching { serverRepository.reorderRoles(serverId, entries) }
            .onSuccess { refreshServerDetail(serverId) }
            .onFailure { _error.value = it.message }
    }

    fun reorderChannels(serverId: String, channelIdsOrdered: List<String>) = viewModelScope.launch {
        val entries = channelIdsOrdered.mapIndexed { idx, id ->
            PositionEntry(id = id, position = idx)
        }
        runCatching { serverRepository.reorderChannels(serverId, entries) }
            .onSuccess { refreshServerDetail(serverId) }
            .onFailure { _error.value = it.message }
    }

    fun setDmBackground(channelId: String, uri: android.net.Uri) = viewModelScope.launch {
        runCatching {
            val part = withContext(Dispatchers.IO) { buildImagePart(appContext, uri) }
            val uploaded = authRepository.uploadImage(part, "chat-background")
            socialRepository.setDmBackground(channelId, uploaded.url)
        }
            .onSuccess {
                applyDmBackground(channelId, it.backgroundUrl)
            }
            .onFailure { _error.value = it.message ?: "Upload failed" }
    }

    fun clearDmBackground(channelId: String) = viewModelScope.launch {
        runCatching { socialRepository.setDmBackground(channelId, null) }
            .onSuccess { applyDmBackground(channelId, null) }
            .onFailure { _error.value = it.message ?: "Failed to clear background" }
    }

    private fun applyDmBackground(channelId: String, url: String?) {
        _dms.update { conversations ->
            conversations.map { if (it.id == channelId) it.copy(backgroundUrl = url) else it }
        }
    }

    fun setDmIcon(channelId: String, uri: android.net.Uri) = viewModelScope.launch {
        runCatching {
            val part = withContext(Dispatchers.IO) { buildImagePart(appContext, uri) }
            val uploaded = authRepository.uploadImage(part, "group-icon")
            socialRepository.setDmIcon(channelId, uploaded.url)
        }
            .onSuccess { applyDmIcon(channelId, it.iconUrl) }
            .onFailure { _error.value = it.message ?: "Upload failed" }
    }

    fun clearDmIcon(channelId: String) = viewModelScope.launch {
        runCatching { socialRepository.setDmIcon(channelId, null) }
            .onSuccess { applyDmIcon(channelId, null) }
            .onFailure { _error.value = it.message ?: "Failed to clear icon" }
    }

    private fun applyDmIcon(channelId: String, url: String?) {
        _dms.update { conversations ->
            conversations.map { if (it.id == channelId) it.copy(iconUrl = url) else it }
        }
    }

    fun updateServerSettings(serverId: String, patch: UpdateServerRequest) = viewModelScope.launch {
        runCatching { serverRepository.updateServerSettings(serverId, patch) }
            .onSuccess { refreshServers(); refreshServerDetail(serverId) }
            .onFailure { _error.value = it.message }
    }

    fun updateChannelSettings(serverId: String, channelId: String, patch: PatchChannelRequest) = viewModelScope.launch {
        runCatching { serverRepository.patchChannel(channelId, patch) }
            .onSuccess { refreshServerDetail(serverId) }
            .onFailure { _error.value = it.message }
    }

    fun createRole(serverId: String, name: String) = viewModelScope.launch {
        runCatching { serverRepository.createRole(serverId, name, null, null) }
            .onSuccess { refreshServerDetail(serverId) }
            .onFailure { _error.value = it.message }
    }

    fun updateRole(serverId: String, roleId: String, patch: UpdateRoleRequest) = viewModelScope.launch {
        runCatching { serverRepository.updateRole(serverId, roleId, patch) }
            .onSuccess { refreshServerDetail(serverId) }
            .onFailure { _error.value = it.message }
    }

    fun deleteRole(serverId: String, roleId: String) = viewModelScope.launch {
        runCatching { serverRepository.deleteRole(serverId, roleId) }
            .onSuccess { refreshServerDetail(serverId) }
            .onFailure { _error.value = it.message }
    }

    fun assignRole(serverId: String, userId: String, roleId: String) = viewModelScope.launch {
        runCatching { serverRepository.assignRole(serverId, userId, roleId) }
            .onSuccess { refreshServerDetail(serverId) }
            .onFailure { _error.value = it.message }
    }

    fun unassignRole(serverId: String, userId: String, roleId: String) = viewModelScope.launch {
        runCatching { serverRepository.unassignRole(serverId, userId, roleId) }
            .onSuccess { refreshServerDetail(serverId) }
            .onFailure { _error.value = it.message }
    }

    fun setNickname(serverId: String, userId: String, nickname: String?) = viewModelScope.launch {
        runCatching { serverRepository.setNickname(serverId, userId, nickname) }
            .onSuccess { refreshServerDetail(serverId) }
            .onFailure { _error.value = it.message }
    }

    fun timeoutMember(serverId: String, userId: String, durationSeconds: Long) = viewModelScope.launch {
        runCatching { serverRepository.timeoutMember(serverId, userId, durationSeconds) }
            .onSuccess { refreshServerDetail(serverId) }
            .onFailure { _error.value = it.message }
    }

    fun liftTimeout(serverId: String, userId: String) = viewModelScope.launch {
        runCatching { serverRepository.liftTimeout(serverId, userId) }
            .onSuccess { refreshServerDetail(serverId) }
            .onFailure { _error.value = it.message }
    }

    fun kickMember(serverId: String, userId: String) = viewModelScope.launch {
        runCatching { serverRepository.kickMember(serverId, userId) }
            .onSuccess { refreshServerDetail(serverId) }
            .onFailure { _error.value = it.message }
    }

    fun banMember(serverId: String, userId: String) = viewModelScope.launch {
        runCatching { serverRepository.banMember(serverId, userId) }
            .onSuccess { refreshServerDetail(serverId) }
            .onFailure { _error.value = it.message }
    }

    fun leaveServer(serverId: String, onDone: () -> Unit = {}) = viewModelScope.launch {
        runCatching { serverRepository.leaveServer(serverId) }
            .onSuccess {
                serverDetailMemoryCache.remove(serverId)
                if (_selectedServerId.value == serverId) {
                    serverSelectionJob?.cancel()
                    _selectedServerId.value = null
                    _serverDetail.value = null
                    _currentChannelId.value = null
                }
                refreshServers()
                onDone()
            }
            .onFailure { _error.value = it.message }
    }

    fun deleteServer(serverId: String, onDone: () -> Unit = {}) = viewModelScope.launch {
        runCatching { serverRepository.deleteServer(serverId) }
            .onSuccess {
                serverDetailMemoryCache.remove(serverId)
                serverSelectionJob?.cancel()
                _selectedServerId.value = null
                _serverDetail.value = null
                _currentChannelId.value = null
                refreshServers()
                onDone()
            }
            .onFailure { _error.value = it.message }
    }

    fun createInvite(serverId: String, onCode: (String) -> Unit) = viewModelScope.launch {
        runCatching { serverRepository.createInvite(serverId) }
            .onSuccess { onCode(it.code) }
            .onFailure { _error.value = it.message }
    }

    fun createInviteAdvanced(
        serverId: String,
        expiresInSeconds: Long?,
        maxUses: Int?,
        onCode: (String) -> Unit,
    ) = viewModelScope.launch {
        runCatching { serverRepository.createInvite(serverId, expiresInSeconds, maxUses) }
            .onSuccess { onCode(it.code) }
            .onFailure { _error.value = it.message }
    }

    fun joinInvite(code: String) = viewModelScope.launch {
        runCatching { serverRepository.joinInvite(code) }
            .onSuccess { refreshServers(); selectServer(it.id) }
            .onFailure { _error.value = it.message }
    }

    fun createChannel(serverId: String, name: String, type: String) = viewModelScope.launch {
        runCatching { serverRepository.createChannel(serverId, name, type) }
            .onSuccess { refreshServerDetail(serverId) }
            .onFailure { _error.value = it.message }
    }

    fun deleteChannel(serverId: String, channelId: String) = viewModelScope.launch {
        runCatching { serverRepository.deleteChannel(channelId) }
            .onSuccess {
                if (_currentChannelId.value == channelId) _currentChannelId.value = null
                refreshServerDetail(serverId)
            }
            .onFailure { _error.value = it.message }
    }

    fun sendFriendRequest(username: String, onDone: (Boolean) -> Unit = {}) = viewModelScope.launch {
        runCatching { socialRepository.sendRequest(username) }
            .onSuccess { refreshFriends(); onDone(true) }
            .onFailure { _error.value = it.message; onDone(false) }
    }

    fun acceptRequest(id: String) = viewModelScope.launch {
        runCatching { socialRepository.acceptRequest(id) }.onSuccess { refreshFriends() }
    }

    fun declineRequest(id: String) = viewModelScope.launch {
        runCatching { socialRepository.declineRequest(id) }.onSuccess { refreshFriends() }
    }

    fun removeFriend(userId: String) = viewModelScope.launch {
        runCatching { socialRepository.removeFriend(userId) }.onSuccess { refreshFriends() }
    }

    fun refreshBlocks() = viewModelScope.launch {
        runCatching { socialRepository.listBlockedUsers() }.onSuccess { _blockedUsers.value = it }
    }

    fun blockUser(userId: String) = viewModelScope.launch {
        runCatching { socialRepository.blockUser(userId) }
            .onSuccess { refreshBlocks(); refreshFriends() }
            .onFailure { _error.value = it.message }
    }

    fun unblockUser(userId: String) = viewModelScope.launch {
        runCatching { socialRepository.unblockUser(userId) }
            .onSuccess { refreshBlocks() }
            .onFailure { _error.value = it.message }
    }

    fun leaveConversation(channelId: String) = viewModelScope.launch {
        runCatching { socialRepository.leaveDm(channelId) }
            .onSuccess {
                if (_currentChannelId.value == channelId) _currentChannelId.value = null
                refreshDms()
            }
            .onFailure { _error.value = it.message }
    }

    fun openDmWith(userId: String, onOpened: (String) -> Unit) = viewModelScope.launch {
        runCatching { socialRepository.createDm(listOf(userId)) }
            .onSuccess { convo -> refreshDms(); selectChannel(convo.id); onOpened(convo.id) }
            .onFailure { _error.value = it.message }
    }

    fun createGroupDm(userIds: List<String>, onOpened: (String) -> Unit) = viewModelScope.launch {
        if (userIds.size < 2) return@launch
        runCatching { socialRepository.createDm(userIds) }
            .onSuccess { convo -> refreshDms(); selectChannel(convo.id); onOpened(convo.id) }
            .onFailure { _error.value = it.message }
    }

    fun addGroupParticipants(channelId: String, userIds: List<String>, onDone: () -> Unit) = viewModelScope.launch {
        if (userIds.isEmpty()) return@launch
        runCatching { socialRepository.addDmParticipants(channelId, userIds) }
            .onSuccess { refreshDms(); onDone() }
            .onFailure { _error.value = it.message }
    }

    fun mute(id: String, duration: MuteDuration) = muteStore.mute(id, duration)

    fun unmute(id: String) = muteStore.unmute(id)

    fun isMuted(id: String): Boolean = muteStore.isMuted(id)

    fun updateStatus(status: PresenceStatus) = viewModelScope.launch {
        val wire = when (status) {
            PresenceStatus.ONLINE -> "online"
            PresenceStatus.IDLE -> "idle"
            PresenceStatus.DND -> "dnd"
            PresenceStatus.OFFLINE -> "offline"
        }
        socketManager.updatePresence(wire)
        runCatching { authRepository.updateMe(lt.oranges.orangchat.data.remote.UpdateMeRequest(status = wire)) }
    }

    fun logout() = viewModelScope.launch {
        navigationCacheJob?.cancel()
        serverDetailCacheJob?.cancel()
        serverSelectionJob?.cancel()
        serverDetailMemoryCache.clear()
        _selectedServerId.value = null
        messageCacheJobs.values.forEach(Job::cancel)
        messageCacheJobs.clear()
        authRepository.currentUser?.id?.let { offlineCache.clear(it) }
        authRepository.logout()
    }

    fun clearError() { _error.value = null }

    // Main and not Main.immediate, the first event must wait until every field here exists
    private fun observeSocket() = viewModelScope.launch(Dispatchers.Main) {
        socketManager.events.collect { event -> applyEvent(event) }
    }

    private fun applyEvent(event: SocketEvent) {
        when (event) {
            is SocketEvent.ConnectionState -> {
                val wasConnected = _connected.value
                _connected.value = event.connected
                if (event.connected && !wasConnected) {
                    reconcileAfterReconnect()
                    flushPendingMessages()
                } else if (!event.connected && wasConnected) {
                    outboxJob?.cancel()
                    outboxJob = null
                    _presence.update { statuses ->
                        statuses.mapValues { PresenceStatus.OFFLINE }
                    }
                    _presenceDevices.value = emptyMap()
                    _presenceActivities.value = emptyMap()
                    typingExpiry.values.forEach(Job::cancel)
                    typingExpiry.clear()
                    _typing.value = emptyMap()
                }
            }
            is SocketEvent.MessageNew -> {
                viewModelScope.launch {
                    val message = e2eeRepository.decrypt(event.message)
                    val selfId = authRepository.currentUser?.id
                    val pending = pendingOutbox.firstOrNull {
                        message.author.id == selfId &&
                            it.channelId == message.channelId &&
                            it.content == message.content &&
                            it.replyToId == message.replyToId
                    }
                    if (pending != null) {
                        confirmPendingMessage(pending.localId, message)
                        pendingOutbox.removeAll { it.localId == pending.localId }
                        e2eeRepository.removeQueuedMessage(pending.localId)
                    } else {
                        appendMessage(message)
                    }
                    clearTyping(message.channelId, message.author.id)
                }
            }
            is SocketEvent.UnreadActivityEvent -> {
                val selfId = authRepository.currentUser?.id
                if (event.activity.authorId != selfId) {
                    unreadStore.onActivity(
                        channelId = event.activity.channelId,
                        serverId = event.activity.serverId,
                        mentionsMe = selfId != null && selfId in event.activity.mentions,
                    )
                    scheduleNavigationCache()
                }
            }
            is SocketEvent.ChannelRead -> {
                unreadStore.markRead(event.channelId)
                scheduleNavigationCache()
                notificationHelper.clearConversationNotifications(event.channelId)
            }
            is SocketEvent.MessageUpdated -> replaceMessage(event.message)
            is SocketEvent.MessageDeleted -> removeMessage(event.channelId, event.messageId)
            is SocketEvent.Typing -> {
                if (event.userId == authRepository.currentUser?.id) return
                _typingTexts.update { it + (event.userId to event.text) }
                addTyping(event.channelId, event.userId)
            }
            is SocketEvent.Presence -> {
                _presence.update { it + (event.userId to parseStatus(event.status)) }
                _presenceDevices.update {
                    it + (event.userId to event.devices.mapNotNull(::parseDevice).toSet())
                }
                _presenceActivities.update { it + (event.userId to event.activities) }
            }
            is SocketEvent.ReactionEvent -> applyReaction(event)
            is SocketEvent.ChannelCreated -> updateServerChannels { it + event.channel }
            is SocketEvent.ChannelUpdated -> updateServerChannels { list ->
                list.map { if (it.id == event.channel.id) event.channel else it }
            }.also {
                if (event.channel.serverId == null) {
                    applyDmBackground(event.channel.id, event.channel.backgroundUrl)
                    applyDmIcon(event.channel.id, event.channel.iconUrl)
                }
            }
            is SocketEvent.ChannelDeleted -> updateServerChannels { list ->
                list.filterNot { it.id == event.channelId }
            }
            is SocketEvent.MemberJoined -> updateMembers { it + event.member }
            is SocketEvent.MemberUpdated -> updateMembers { list ->
                list.map { if (it.userId == event.member.userId) event.member else it }
            }
            is SocketEvent.MemberLeft -> updateMembers { list -> list.filterNot { it.userId == event.userId } }
            is SocketEvent.ServerUpdated -> {
                _servers.update { list ->
                    list.map { if (it.id == event.server.id) event.server else it }
                }
                serverDetailMemoryCache[event.server.id]?.let { cached ->
                    serverDetailMemoryCache[event.server.id] = cached.copy(server = event.server)
                }
                updateCurrentServerDetail { detail ->
                    if (detail?.server?.id == event.server.id) detail.copy(server = event.server) else detail
                }
                scheduleNavigationCache()
                scheduleServerDetailCache()
            }
            is SocketEvent.ServerDeleted -> {
                _servers.update { list -> list.filterNot { it.id == event.serverId } }
                scheduleNavigationCache()
            }
            is SocketEvent.FriendRequestReceived -> _incomingRequests.update { current ->
                if (current.any { it.id == event.request.id }) current else current + event.request
            }.also { scheduleNavigationCache() }
            is SocketEvent.FriendAccepted -> refreshFriends()
            is SocketEvent.FriendRequestRemoved -> {
                _incomingRequests.update { l -> l.filterNot { it.id == event.id } }
                _outgoingRequests.update { l -> l.filterNot { it.id == event.id } }
                scheduleNavigationCache()
            }
            is SocketEvent.FriendRemoved -> {
                _friends.update { l -> l.filterNot { it.user.id == event.userId } }
                scheduleNavigationCache()
            }
            is SocketEvent.AuthApprovalRequested -> {
                _approvalError.value = null
                _pendingApprovals.update { list ->
                    if (list.any { it.approvalId == event.approval.approvalId }) list
                    else listOf(event.approval) + list
                }
            }
            is SocketEvent.AuthApprovalResolved -> {
                _pendingApprovals.update { list ->
                    list.filterNot { it.approvalId == event.approvalId }
                }
            }
            else -> Unit
        }
    }

    private fun reconcileAfterReconnect() {
        if (_e2eeError.value == null) syncEncryptionIdentity()
        refreshPendingApprovals()
        refreshUnreads()
        refreshFriends()
        refreshDms()
        refreshSelectedServer()
        val channelId = _currentChannelId.value ?: return
        viewModelScope.launch {
            runCatching { serverRepository.getHistory(channelId) }.onSuccess { page ->
                val items = e2eeRepository.decryptAll(page.items)
                _messages.update { map ->
                    val existing = map[channelId].orEmpty()
                    val localIds = existing.mapNotNull { m -> m.clientId?.let { m.id to it } }.toMap()
                    val merged = (existing + items.map { it.copy(clientId = localIds[it.id]) })
                        .associateBy { it.id }
                        .values
                        .sortedBy { it.createdAt }
                        map + (channelId to merged)
                    }
                    scheduleMessageCache(channelId)
                }
        }
    }

    private fun refreshSelectedServer() {
        val serverId = _selectedServerId.value ?: return
        viewModelScope.launch {
            runCatching { serverRepository.getServer(serverId) }
                .onSuccess { refreshed ->
                    serverDetailMemoryCache[serverId] = refreshed
                    if (_selectedServerId.value != serverId) return@onSuccess
                    _serverDetail.value = refreshed
                    _presence.update { current ->
                        current + refreshed.members.associate {
                            it.user.id to it.user.status
                        }
                    }
                    _presenceDevices.update { current ->
                        current + refreshed.members.associate {
                            it.user.id to it.user.devices.toSet()
                        }
                    }
                    _presenceActivities.update { current ->
                        current + refreshed.members.associate {
                            it.user.id to it.user.activities
                        }
                    }
                    scheduleServerDetailCache()
                }
        }
    }

    private fun appendMessage(message: Message) {
        if (message.ciphertext != null) {
            viewModelScope.launch { insertMessage(e2eeRepository.decrypt(message)) }
            return
        }
        insertMessage(message)
    }

    private fun insertMessage(message: Message) {
        var isNew = false
        _messages.update { map ->
            val list = map[message.channelId].orEmpty()
            if (list.any {
                    it.id == message.id ||
                        (message.clientId != null && it.clientId == message.clientId)
                }) map
            else { isNew = true; map + (message.channelId to (list + message)) }
        }
        clearTyping(message.channelId, message.author.id)
        if (isNew) {
            updateConversationLatest(message)
            scheduleMessageCache(message.channelId)
            maybeNotify(message)
        }
    }

    private fun maybeNotify(message: Message) {
        val me = authRepository.currentUser
        if (me == null || message.author.id == me.id) return
        if (message.isSystemNotice()) return
        if (muteStore.isChannelMuted(message.channelId)) return

        val isDm = _dms.value.any { it.id == message.channelId }
        val mentionsMe = Mentions.mentionsUser(message.content, me.id, me.username)
        if (AppForegroundState.isOnScreen(message.channelId)) return
        if (!isDm && !mentionsMe && AppForegroundState.isForeground) return

        val title = when {
            isDm -> message.author.displayName
            mentionsMe -> "${message.author.displayName} mentioned you"
            else -> message.author.displayName
        }
        val nameOf: (String) -> String? = { uid ->
            _serverDetail.value?.members?.firstOrNull { it.userId == uid }?.user?.displayName
                ?: _friends.value.firstOrNull { it.user.id == uid }?.user?.displayName
        }
        val image = message.attachments
            .firstOrNull { it.isImage && !it.flagged && it.filename != "sealed" }
            ?.takeIf { message.ciphertext == null }
        val body = Mentions.render(message.content, nameOf).ifBlank {
            if (image != null) "Sent an image" else "Sent an attachment"
        }
        notificationHelper.notifyMessage(
            channelId = message.channelId,
            title = title,
            body = body,
            senderId = message.author.id,
            senderName = message.author.displayName,
            senderAvatarUrl = message.author.avatarUrl,
            isGroup = !isDm,
            messageId = message.id,
            imageUrl = image?.url,
        )
    }

    private fun replaceMessage(message: Message, opened: Boolean = false) {
        if (!opened && message.ciphertext != null) {
            e2eeRepository.forgetCachedMessage(message.id)
            viewModelScope.launch {
                replaceMessage(e2eeRepository.decrypt(message), opened = true)
            }
            return
        }
        _messages.update { map ->
            val list = map[message.channelId] ?: return@update map
            map + (message.channelId to
                list.map { if (it.id == message.id) message else it }.distinctBy(Message::id))
        }
        replaceConversationLatest(message)
        scheduleMessageCache(message.channelId)
    }

    private fun removeMessage(channelId: String, messageId: String) {
        e2eeRepository.forgetCachedMessage(messageId)
        _messages.update { map ->
            val list = map[channelId] ?: return@update map
            map + (channelId to list.filterNot { it.id == messageId })
        }
        if (_dms.value.any { it.id == channelId }) refreshDms()
        scheduleMessageCache(channelId)
    }

    private fun addTyping(channelId: String, userId: String) {
        _typing.update { it + (channelId to (it[channelId].orEmpty() + userId)) }
        val key = "$channelId:$userId"
        typingExpiry.remove(key)?.cancel()
        typingExpiry[key] = viewModelScope.launch {
            kotlinx.coroutines.delay(TYPING_TTL_MS)
            typingExpiry.remove(key)
            clearTyping(channelId, userId)
        }
    }

    private fun clearTyping(channelId: String, userId: String) {
        typingExpiry.remove("$channelId:$userId")?.cancel()
        _typing.update { it + (channelId to (it[channelId].orEmpty() - userId)) }
    }

    private fun applyReaction(e: SocketEvent.ReactionEvent) {
        _messages.update { map ->
            val list = map[e.channelId] ?: return@update map
            val myId = authRepository.currentUser?.id
            map + (e.channelId to list.map { msg ->
                if (msg.id != e.messageId) return@map msg
                val reactions = msg.reactions.toMutableList()
                val idx = reactions.indexOfFirst { it.emoji == e.emoji }
                if (e.added) {
                    if (idx >= 0) {
                        val r = reactions[idx]
                        reactions[idx] = r.copy(count = r.count + 1, me = r.me || e.userId == myId)
                    } else {
                        reactions.add(Reaction(e.emoji, 1, e.userId == myId))
                    }
                } else if (idx >= 0) {
                    val r = reactions[idx]
                    val count = (r.count - 1).coerceAtLeast(0)
                    if (count == 0) reactions.removeAt(idx)
                    else reactions[idx] = r.copy(count = count, me = r.me && e.userId != myId)
                }
                msg.copy(reactions = reactions)
            })
        }
        _messages.value[e.channelId]?.firstOrNull { it.id == e.messageId }?.let {
            lt.oranges.orangchat.feature.chat.MediaPreviewHost.replaceMessage(it)
        }
        scheduleMessageCache(e.channelId)
    }

    private fun updateServerChannels(transform: (List<Channel>) -> List<Channel>) {
        updateCurrentServerDetail { d -> d?.copy(channels = transform(d.channels)) }
        scheduleServerDetailCache()
    }

    private fun updateMembers(transform: (List<ServerMember>) -> List<ServerMember>) {
        updateCurrentServerDetail { d -> d?.copy(members = transform(d.members)) }
        scheduleServerDetailCache()
    }

    private inline fun updateCurrentServerDetail(transform: (ServerDetail?) -> ServerDetail?) {
        val updated = transform(_serverDetail.value)
        _serverDetail.value = updated
        updated?.let { serverDetailMemoryCache[it.server.id] = it }
    }

    private fun scheduleNavigationCache() {
        val userId = authRepository.currentUser?.id ?: return
        navigationCacheJob?.cancel()
        navigationCacheJob = viewModelScope.launch {
            kotlinx.coroutines.delay(CACHE_WRITE_DEBOUNCE_MS)
            if (authRepository.currentUser?.id != userId) return@launch
            runCatching {
                offlineCache.storeNavigation(
                    userId,
                    OfflineCache.Navigation(
                        servers = _servers.value,
                        dms = _dms.value,
                        friends = _friends.value,
                        incomingRequests = _incomingRequests.value,
                        outgoingRequests = _outgoingRequests.value,
                        unreads = unreadStore.states.value.values.toList(),
                        emojis = emojiCatalog,
                        sounds = _sounds.value,
                    ),
                )
            }
        }
    }

    private fun scheduleServerDetailCache() {
        val userId = authRepository.currentUser?.id ?: return
        val detail = _serverDetail.value ?: return
        serverDetailCacheJob?.cancel()
        serverDetailCacheJob = viewModelScope.launch {
            kotlinx.coroutines.delay(CACHE_WRITE_DEBOUNCE_MS)
            if (authRepository.currentUser?.id != userId) return@launch
            if (_serverDetail.value?.server?.id == detail.server.id) {
                runCatching {
                    offlineCache.storeServerDetail(userId, _serverDetail.value ?: detail)
                }
            }
        }
    }

    private fun scheduleMessageCache(channelId: String) {
        val userId = authRepository.currentUser?.id ?: return
        messageCacheJobs.remove(channelId)?.cancel()
        messageCacheJobs[channelId] = viewModelScope.launch {
            kotlinx.coroutines.delay(CACHE_WRITE_DEBOUNCE_MS)
            if (authRepository.currentUser?.id != userId) {
                messageCacheJobs.remove(channelId)
                return@launch
            }
            runCatching {
                offlineCache.storeMessages(userId, channelId, _messages.value[channelId].orEmpty())
            }
            messageCacheJobs.remove(channelId)
        }
    }

    private fun parseStatus(s: String): PresenceStatus = when (s) {
        "online" -> PresenceStatus.ONLINE
        "idle" -> PresenceStatus.IDLE
        "dnd" -> PresenceStatus.DND
        else -> PresenceStatus.OFFLINE
    }

    private fun parseDevice(s: String): PresenceDevice? = when (s) {
        "mobile" -> PresenceDevice.MOBILE
        "browser" -> PresenceDevice.BROWSER
        "desktop" -> PresenceDevice.DESKTOP
        else -> null
    }
}

private const val SEND_TAG = "OrangChatSend"
private const val FAILED_TO_SEND = "Couldn't send that message."
private const val CACHE_WRITE_DEBOUNCE_MS = 300L

private inline fun <T> MutableStateFlow<T>.update(function: (T) -> T) {
    while (true) {
        val prev = value
        val next = function(prev)
        if (compareAndSet(prev, next)) return
    }
}