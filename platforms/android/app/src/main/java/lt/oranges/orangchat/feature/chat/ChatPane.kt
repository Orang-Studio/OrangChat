package lt.oranges.orangchat.feature.chat

import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.layout.layout
import androidx.compose.foundation.layout.imeAnimationTarget
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import kotlinx.coroutines.withTimeoutOrNull
import lt.oranges.orangchat.R
import android.Manifest
import android.app.Activity
import android.app.KeyguardManager
import android.content.pm.PackageManager
import android.net.Uri
import android.view.inputmethod.InputMethodManager
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.StartOffset
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.content.MediaType
import androidx.compose.foundation.content.ReceiveContentListener
import androidx.compose.foundation.content.TransferableContent
import androidx.compose.foundation.content.consume
import androidx.compose.foundation.content.contentReceiver
import androidx.compose.foundation.content.hasMediaType
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.runtime.State
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.MutableState
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.InputTransformation
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.maxLength
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.automirrored.filled.Reply
import androidx.compose.material.icons.automirrored.filled.Send
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.AddReaction
import androidx.compose.material.icons.filled.AddTask
import androidx.compose.material.icons.filled.ArrowDownward
import androidx.compose.material.icons.filled.AttachFile
import androidx.compose.material.icons.filled.Call
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.ChevronRight
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.ContentCopy
import androidx.compose.material.icons.filled.EmojiEmotions
import androidx.compose.material.icons.filled.ErrorOutline
import androidx.compose.material.icons.filled.Keyboard
import androidx.compose.material.icons.filled.Flag
import androidx.compose.material.icons.filled.Tag
import androidx.compose.material.icons.filled.Videocam
import androidx.compose.material.icons.filled.Lock
import androidx.compose.material.icons.filled.LockOpen
import androidx.compose.material.icons.filled.Shield
import androidx.compose.material.icons.filled.Search
import androidx.compose.material3.TextButton
import androidx.compose.material3.Icon
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.minimumInteractiveComponentSize
import lt.oranges.orangchat.ui.components.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.first
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.blur
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.scale
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.PointerInputScope
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isShiftPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalLifecycleOwner
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.layout.ContentScale
import coil.compose.AsyncImage
import lt.oranges.orangchat.util.AppStrings
import lt.oranges.orangchat.util.absoluteUrl
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.ContextCompat
import androidx.core.content.FileProvider
import lt.oranges.orangchat.data.model.Attachment
import lt.oranges.orangchat.data.model.Message
import lt.oranges.orangchat.data.model.PresenceDevice
import lt.oranges.orangchat.data.model.PresenceStatus
import lt.oranges.orangchat.data.model.Role as ServerRole
import java.text.BreakIterator
import lt.oranges.orangchat.data.model.Server
import lt.oranges.orangchat.data.model.ServerMember
import lt.oranges.orangchat.data.model.User
import lt.oranges.orangchat.crypto.SealedAttachmentRef
import lt.oranges.orangchat.feature.home.AppViewModel
import lt.oranges.orangchat.feature.e2ee.ConversationEncryptionDialog
import lt.oranges.orangchat.feature.transfer.ContactQrScanner
import lt.oranges.orangchat.feature.chat.voicemessage.VoiceDeleteButton
import lt.oranges.orangchat.feature.chat.voicemessage.VoiceMicButton
import lt.oranges.orangchat.feature.chat.voicemessage.VoicePhase
import lt.oranges.orangchat.feature.chat.voicemessage.VoiceRecordingStrip
import lt.oranges.orangchat.feature.chat.voicemessage.orangVoiceRecorderColors
import lt.oranges.orangchat.feature.chat.voicemessage.rememberVoiceRecorderState
import lt.oranges.orangchat.data.model.UserActivity
import lt.oranges.orangchat.ui.components.ActivityStatus
import lt.oranges.orangchat.feature.unread.UnreadCountBadge
import lt.oranges.orangchat.ui.components.Avatar
import lt.oranges.orangchat.ui.components.GroupIcon
import lt.oranges.orangchat.ui.components.BotTag
import lt.oranges.orangchat.feature.roles.roleColor
import lt.oranges.orangchat.ui.components.CommunityTagBadge
import lt.oranges.orangchat.ui.components.ResolvedRoleIcon
import lt.oranges.orangchat.ui.components.RoleIcon
import lt.oranges.orangchat.ui.components.resolveMemberRoleIcon
import lt.oranges.orangchat.ui.components.MenuItem
import lt.oranges.orangchat.ui.components.OrangDropdownMenu
import lt.oranges.orangchat.ui.components.OrangTextField
import lt.oranges.orangchat.ui.components.OrangButton
import lt.oranges.orangchat.ui.components.OrangDialog
import lt.oranges.orangchat.ui.components.ButtonSize
import lt.oranges.orangchat.ui.components.ButtonVariant
import lt.oranges.orangchat.ui.theme.LocalOrangColors
import lt.oranges.orangchat.ui.theme.OrangRadius
import lt.oranges.orangchat.ui.theme.OrangTheme
import lt.oranges.orangchat.ui.theme.UserNameText
import lt.oranges.orangchat.util.EmojiRef
import lt.oranges.orangchat.util.EmojiSearch
import lt.oranges.orangchat.util.MentionUser
import lt.oranges.orangchat.util.Mentions
import lt.oranges.orangchat.util.OrangCalc
import lt.oranges.orangchat.data.remote.AttachmentUploader
import java.net.URLEncoder
import lt.oranges.orangchat.util.dayKey
import lt.oranges.orangchat.util.daysAgo
import lt.oranges.orangchat.util.formatDayLabel
import lt.oranges.orangchat.util.formatMessageTime
import lt.oranges.orangchat.util.parseInstant
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlin.math.abs
import kotlin.math.roundToInt
import kotlin.time.Duration
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Edit

private val REPLY_TRIGGER = 64.dp

private val AVATAR_COLUMN_WIDTH = 48.dp

private val MESSAGE_AVATAR_SIZE = 38.dp

private val EDIT_TRIGGER = 148.dp

private enum class SwipeAction { NONE, REPLY, EDIT }

private suspend fun PointerInputScope.detectSwipeToReply(
    onDelta: (Float) -> Unit,
    onRelease: () -> Unit,
    onCancel: () -> Unit,
) {
    awaitEachGesture {
        val down = awaitFirstDown(requireUnconsumed = false)
        val slop = viewConfiguration.touchSlop
        var travel = Offset.Zero
        var claimed = false
        while (true) {
            val event = awaitPointerEvent()
            val change = event.changes.firstOrNull { it.id == down.id } ?: break
            if (!change.pressed) {
                if (claimed) onRelease()
                return@awaitEachGesture
            }
            if (change.isConsumed) {
                if (claimed) onCancel()
                return@awaitEachGesture
            }
            if (claimed) {
                val dx = change.positionChange().x
                change.consume()
                onDelta(dx)
                continue
            }
            travel += change.positionChange()
            if (abs(travel.y) > slop || travel.x > slop) return@awaitEachGesture
            if (travel.x < -slop) {
                claimed = true
                change.consume()
                onDelta(travel.x + slop)
            }
        }
    }
}

private const val GROUP_WINDOW_MS = 5 * 60 * 1000L

private const val TYPING_THROTTLE_MS = 4_000L

private const val MESSAGE_MAX_LENGTH = 4_000

private const val MESSAGE_LENGTH_WARNING_THRESHOLD = MESSAGE_MAX_LENGTH - 400

private const val HIGHLIGHT_MS = 1_600L

private const val VOICE_HINT_MS = 2_500L

private const val JUMP_MAX_PAGES = 12

private const val JUMP_POLL_MS = 200L

private const val JUMP_MAX_INITIAL_WAITS = 50

private const val JUMP_MISSING_NOTICE_MS = 4_000L

private fun LazyListState.centerOffsetFor(index: Int): Int {
    val info = layoutInfo
    val viewport = (info.viewportEndOffset - info.viewportStartOffset)
        .takeIf { it > 0 } ?: info.viewportSize.height
    if (viewport <= 0) return 0
    val rowSize = info.visibleItemsInfo.firstOrNull { it.index == index }?.size
        ?: (viewport / 6)
    // In reverseLayout = true, index 0 sits at the bottom (layout start) and
    // negative scrollOffset shifts the item upward into the viewport.
    return -((viewport - rowSize) / 2).coerceAtLeast(0)
}

private suspend fun LazyListState.scrollRowToCenter(index: Int, animate: Boolean) {
    val visible = layoutInfo.visibleItemsInfo.any { it.index == index }
    if (animate && visible) {
        animateScrollToItem(index, centerOffsetFor(index))
        return
    }
    scrollToItem(index, centerOffsetFor(index))
    withTimeoutOrNull(800L) {
        snapshotFlow { layoutInfo.visibleItemsInfo.any { it.index == index } }
            .first { it }
    }
    // Re-center once the row's measured height is known in layoutInfo.
    scrollToItem(index, centerOffsetFor(index))
}

private data class MessageRowData(
    val message: Message,
    val grouped: Boolean,
    val isNotice: Boolean = false,
    val notice: SystemNotice? = null,
    val groupEnd: Boolean = true,
    val newDay: Boolean = false,
)

private fun messageRowKey(message: Message): String =
    message.clientId?.let { "client:$it" } ?: "server:${message.id}"

private fun isGrouped(previous: Message?, message: Message): Boolean {
    if (previous == null) return false
    if (message.isSystemNotice()) return false
    if (previous.isSystemNotice()) return false
    if (previous.author.id != message.author.id) return false
    if (message.replyToId != null) return false
    val prev = parseInstant(previous.createdAt)?.toEpochMilli() ?: return false
    val curr = parseInstant(message.createdAt)?.toEpochMilli() ?: return false
    return curr - prev in 0..GROUP_WINDOW_MS
}

@Composable
fun ChatPane(
    title: String,
    topic: String?,
    channelId: String,
    messages: List<Message>,
    pendingMessageIds: Set<String> = emptySet(),
    failedMessageIds: Set<String> = emptySet(),
    onRetryMessage: (String) -> Unit = {},
    onDiscardMessage: (String) -> Unit = {},
    selfId: String,
    members: List<ServerMember>,
    roles: List<ServerRole> = emptyList(),
    serverOwnerId: String? = null,
    presence: Map<String, PresenceStatus>,
    presenceDevices: Map<String, Set<PresenceDevice>> = emptyMap(),
    typingUserIds: Set<String>,
    typingTexts: Map<String, String?> = emptyMap(),
    onBack: () -> Unit,
    missedCount: Int = 0,
    onSend: (
        content: String,
        replyToId: String?,
        attachmentIds: List<String>,
        sealedAttachments: List<SealedAttachmentRef>,
        pendingAttachments: List<Attachment>,
        awaitUploads: (suspend () -> Pair<List<String>, List<SealedAttachmentRef>>)?,
    ) -> Unit,
    onEdit: (String, String, (String?) -> Unit) -> Unit,
    onDelete: (String) -> Unit,
    onReport: (Message, String, (String?) -> Unit) -> Unit,
    onReact: (Message, String) -> Unit,
    onTyping: () -> Unit,
    onSearch: (() -> Unit)? = null,
    onOpenDetails: (() -> Unit)? = null,
    onlineCount: Int? = null,
    modifier: Modifier = Modifier,
    onLoadOlder: () -> Unit = {},
    loadingOlder: Boolean = false,
    hasOlder: Boolean = true,
    jumpToMessageId: String? = null,
    onJumpHandled: () -> Unit = {},
    compact: Boolean = false,
    reducedMotion: Boolean = false,
    onStartCall: ((video: Boolean) -> Unit)? = null,
    onCall: Boolean = false,
    headerUser: User? = null,
    headerActivities: List<UserActivity> = emptyList(),
    onOpenProfile: (User) -> Unit = {},
    blockedIds: Set<String> = emptySet(),
    emojis: Map<String, EmojiRef> = emptyMap(),
    emojiServers: List<Server> = emptyList(),
    encryptionInfo: AppViewModel.ConversationEncryptionInfo? = null,
    onResetEncryption: (() -> Unit)? = null,
    onSetStrict: ((Boolean) -> Unit)? = null,
    onVerifyContact: ((String, String, (Boolean, String?) -> Unit) -> Unit)? = null,
    onAcceptIdentity: ((String) -> Unit)? = null,
    onCompareSafetyNumber: (
        (String, (AppViewModel.SafetyNumberVerdict) -> Unit) -> Unit
    )? = null,
    backgroundUrl: String? = null,
    backgroundOpacity: Float = 0.18f,
    iconUrl: String? = null,
    isGroup: Boolean = false,
    recentEmoji: RecentEmojiViewModel = hiltViewModel(),
    attachmentDrafts: AttachmentDraftViewModel = hiltViewModel(),
) {
    val roleIconsByUserId = remember(members, roles, serverOwnerId) {
        if (roles.isEmpty() && serverOwnerId == null) emptyMap()
        else members.mapNotNull { member ->
            resolveMemberRoleIcon(member, roles, serverOwnerId)?.let { member.userId to it }
        }.toMap()
    }
    val customEmojis = remember(emojis) { emojis.values.sortedBy { it.name.lowercase() } }
    val recentEmojis by recentEmoji.recent.collectAsState()
    val paneContext = LocalContext.current
    val emojiGroups = remember(customEmojis, emojiServers) {
        val fallback = AppStrings.get(paneContext, R.string.catalog_custom_081ae3fd)
        customEmojis.groupBy { it.serverId }.map { (serverId, list) ->
            val server = emojiServers.firstOrNull { it.id == serverId }
            CustomEmojiGroup(
                serverId = serverId,
                name = server?.name.orEmpty().ifBlank { fallback },
                iconUrl = server?.iconUrl,
                emojis = list,
            )
        }.sortedBy { it.name.lowercase() }
    }
    val c = OrangTheme.colors
    val rowColors = c
    val pendingUploads by attachmentDrafts.uploads.collectAsState()
    val uploadsByKey = remember(pendingUploads) { pendingUploads.associateBy { it.key } }
    val listState = key(channelId) { rememberLazyListState() }
    var reportTarget by remember(channelId) { mutableStateOf<Message?>(null) }
    var reportReason by remember(channelId) { mutableStateOf("") }
    var reportSending by remember(channelId) { mutableStateOf(false) }
    var reportSent by remember(channelId) { mutableStateOf(false) }
    var reportError by remember(channelId) { mutableStateOf<String?>(null) }
    var contactScannerOpen by remember(channelId) { mutableStateOf(false) }
    var scannedContactCode by remember(channelId) { mutableStateOf<String?>(null) }
    var contactVerifyBusy by remember(channelId) { mutableStateOf(false) }
    var contactVerifyError by remember(channelId) { mutableStateOf<String?>(null) }
    var contactVerified by remember(channelId) { mutableStateOf(false) }
    DisposableEffect(Unit) { onDispose { MediaPreviewHost.unbind() } }
    LaunchedEffect(messages, emojis, emojiGroups, onReact) {
        MediaPreviewHost.bind(messages, emojis, emojiGroups, onReact)
    }

    val rows = remember(messages) {
        val deduped = messages
            .distinctBy { it.id }
            .distinctBy(::messageRowKey)
        val days = deduped.map { dayKey(it.createdAt) }
        val newDay = deduped.indices.map { i -> i == 0 || days[i] != days[i - 1] }
        val grouped = deduped.mapIndexed { i, m ->
            !newDay[i] && isGrouped(deduped.getOrNull(i - 1), m)
        }
        deduped
            .mapIndexed { i, m ->
                MessageRowData(
                    m,
                    grouped[i],
                    m.isSystemNotice(),
                    SystemNotice.of(m),
                    groupEnd = grouped.getOrNull(i + 1) != true,
                    newDay = newDay[i],
                )
            }
            .asReversed()
    }

    LaunchedEffect(listState, rows.size) {
        snapshotFlow {
            val last = listState.layoutInfo.visibleItemsInfo.lastOrNull()?.index ?: 0
            rows.isNotEmpty() && last >= rows.size - 3
        }
            .distinctUntilChanged()
            .collect { nearOldest -> if (nearOldest) onLoadOlder() }
    }

    val newestId = messages.lastOrNull()?.id
    val awayFromBottom by remember(listState) {
        derivedStateOf { listState.firstVisibleItemIndex > 2 }
    }
    var lastObservedNewestId by remember(channelId) { mutableStateOf(newestId) }
    var hasNewMessages by remember(channelId) { mutableStateOf(false) }
    var localJumpTarget by remember(channelId) { mutableStateOf<String?>(null) }
    var activeJumpInProgress by remember(channelId) { mutableStateOf(false) }
    val activeJumpTarget = localJumpTarget ?: jumpToMessageId
    LaunchedEffect(newestId) {
        if (
            newestId != null &&
            lastObservedNewestId != null &&
            newestId != lastObservedNewestId &&
            awayFromBottom
        ) {
            hasNewMessages = true
        }
        lastObservedNewestId = newestId
        if (newestId != null && !awayFromBottom && !activeJumpInProgress && activeJumpTarget == null) {
            if (reducedMotion) listState.scrollToItem(0) else listState.animateScrollToItem(0)
        }
    }
    LaunchedEffect(awayFromBottom) {
        if (!awayFromBottom) hasNewMessages = false
    }

    var highlightedId by remember(channelId) { mutableStateOf<String?>(null) }
    LaunchedEffect(highlightedId) {
        if (highlightedId != null) {
            delay(HIGHLIGHT_MS)
            highlightedId = null
        }
    }

    var jumpMissing by remember(channelId) { mutableStateOf(false) }
    val liveRows by rememberUpdatedState(rows)
    val liveHasOlder by rememberUpdatedState(hasOlder)
    val liveLoadingOlder by rememberUpdatedState(loadingOlder)
    LaunchedEffect(activeJumpTarget, channelId) {
        val target = activeJumpTarget ?: return@LaunchedEffect
        val isLocal = localJumpTarget == target
        activeJumpInProgress = true
        jumpMissing = false
        var pagesAsked = 0
        var waitedForFirstPage = 0
        var landed = false
        try {
            while (pagesAsked <= JUMP_MAX_PAGES) {
                val index = liveRows.indexOfFirst { it.message.id == target }
                if (index >= 0) {
                    listState.scrollRowToCenter(index, animate = isLocal && !reducedMotion)
                    highlightedId = target
                    landed = true
                    break
                }
                if (liveRows.isEmpty()) {
                    if (waitedForFirstPage++ >= JUMP_MAX_INITIAL_WAITS) break
                    delay(JUMP_POLL_MS)
                    continue
                }
                if (!liveHasOlder) break
                if (!liveLoadingOlder) {
                    onLoadOlder()
                    pagesAsked++
                }
                delay(JUMP_POLL_MS)
            }
            if (!landed) jumpMissing = true
        } finally {
            activeJumpInProgress = false
            if (isLocal) {
                localJumpTarget = null
            } else {
                onJumpHandled()
            }
        }
    }
    LaunchedEffect(jumpMissing) {
        if (jumpMissing) {
            delay(JUMP_MISSING_NOTICE_MS)
            jumpMissing = false
        }
    }

    val nameOf: (String) -> String? = { uid ->
        members.firstOrNull { it.userId == uid }?.let { it.nickname ?: it.user.displayName }
    }

    val mentionNames = remember(members) {
        members.associate { it.userId to (it.nickname ?: it.user.displayName) }
    }

    val mentionUsers = remember(members) {
        members.associate {
            it.user.username.lowercase() to
                MentionUser(it.userId, it.nickname ?: it.user.displayName)
        }
    }

    var replyTo by remember(channelId) { mutableStateOf<Message?>(null) }
    var editingMessage by remember(channelId) { mutableStateOf<Message?>(null) }
    var editSaving by remember(channelId) { mutableStateOf(false) }
    var editError by remember(channelId) { mutableStateOf<String?>(null) }
    var encryptionOpen by remember(channelId) { mutableStateOf(false) }
    val context = LocalContext.current
    val relaxStrict = rememberLauncherForActivityResult(
        ActivityResultContracts.StartActivityForResult(),
    ) { result ->
        if (result.resultCode == Activity.RESULT_OK) onSetStrict?.invoke(false)
    }

    BackHandler(enabled = (editingMessage != null && !editSaving) || replyTo != null) {
        when {
            editingMessage != null && !editSaving -> {
                editingMessage = null
                editError = null
            }
            replyTo != null -> replyTo = null
        }
    }

    val jumpScope = rememberCoroutineScope()
    val jumpToMessage: (String) -> Unit = { id ->
        localJumpTarget = id
    }
    val jumpToLatest: () -> Unit = {
        hasNewMessages = false
        jumpScope.launch {
            if (reducedMotion) listState.scrollToItem(0) else listState.animateScrollToItem(0)
        }
    }

    val overlay = remember(channelId) { mutableStateOf<ChatOverlay?>(null) }
    Box(modifier.fillMaxSize()) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(c.surface2),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(c.surface2)
                .padding(horizontal = 8.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(modifier = Modifier.clickable(onClick = onBack).padding(4.dp)) {
                Icon(
                    Icons.AutoMirrored.Filled.ArrowBack,
                    contentDescription = "Back",
                    tint = c.inkSecondary,
                )
                UnreadCountBadge(
                    count = missedCount,
                    modifier = Modifier
                        .align(Alignment.BottomEnd)
                        .offset(x = 6.dp, y = 6.dp),
                )
            }
            Row(
                modifier = Modifier
                    .weight(1f)
                    .then(
                        if (onOpenDetails != null) {
                            Modifier.clickable(onClick = onOpenDetails)
                        } else {
                            Modifier
                        },
                    ),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                if (isGroup) {
                    GroupIcon(
                        iconUrl = iconUrl,
                        size = 28.dp,
                        modifier = Modifier.padding(horizontal = 4.dp),
                    )
                } else if (headerUser != null) {
                    Avatar(
                        user = headerUser.copy(
                            devices = presenceDevices[headerUser.id]?.toList() ?: headerUser.devices,
                        ),
                        size = 28.dp,
                        status = presence[headerUser.id] ?: PresenceStatus.OFFLINE,
                        modifier = Modifier.padding(horizontal = 4.dp),
                    )
                } else {
                    Icon(Icons.Default.Tag, contentDescription = null, tint = c.inkMuted, modifier = Modifier.padding(horizontal = 6.dp).size(18.dp))
                }
                Column(modifier = Modifier.weight(1f)) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(
                            title,
                            color = c.ink,
                            fontWeight = FontWeight.SemiBold,
                            fontSize = 16.sp,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f, fill = false),
                        )
                        if (onOpenDetails != null) {
                            Icon(
                                Icons.AutoMirrored.Filled.KeyboardArrowRight,
                                contentDescription = null,
                                tint = c.inkMuted,
                                modifier = Modifier.padding(start = 2.dp).size(18.dp),
                            )
                        }
                    }
                    if (headerUser != null) {
                        ActivityStatus(headerActivities)
                    } else if (onlineCount != null) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Box(
                                modifier = Modifier
                                    .size(8.dp)
                                    .background(c.success, CircleShape),
                            )
                            Spacer(Modifier.width(6.dp))
                            Text("$onlineCount Online", color = c.inkMuted, fontSize = 12.sp)
                        }
                    } else if (!topic.isNullOrBlank()) {
                        Text(topic, color = c.inkMuted, fontSize = 12.sp, maxLines = 1)
                    }
                }
            }
            if (encryptionInfo != null) {
                Icon(
                    imageVector = if (encryptionInfo.verified) Icons.Default.Shield else Icons.Default.Lock,
                    contentDescription = if (encryptionInfo.verified) {
                        "Encrypted and verified"
                    } else {
                        "Encrypted"
                    },
                    tint = if (encryptionInfo.identityChangedFor != null) c.danger else c.inkSecondary,
                    modifier = Modifier
                        .clickable { encryptionOpen = true }
                        .padding(6.dp)
                        .size(20.dp),
                )
            }
            if (onStartCall != null) {
                Icon(
                    Icons.Default.Call,
                    contentDescription = if (onCall) AppStrings.get(context, R.string.catalog_already_on_this_call_abb9cae6) else AppStrings.get(context, R.string.catalog_start_voice_call_f5e80dd9),
                    tint = if (onCall) c.inkMuted.copy(alpha = 0.4f) else c.inkSecondary,
                    modifier = Modifier
                        .clickable(enabled = !onCall) { onStartCall(false) }
                        .padding(6.dp)
                        .size(20.dp),
                )
                Icon(
                    Icons.Default.Videocam,
                    contentDescription = if (onCall) AppStrings.get(context, R.string.catalog_already_on_this_call_abb9cae6) else AppStrings.get(context, R.string.catalog_start_video_call_dac036c6),
                    tint = if (onCall) c.inkMuted.copy(alpha = 0.4f) else c.inkSecondary,
                    modifier = Modifier
                        .clickable(enabled = !onCall) { onStartCall(true) }
                        .padding(6.dp)
                        .size(20.dp),
                )
            }
            if (onSearch != null) {
                Icon(
                    Icons.Default.Search,
                    contentDescription = AppStrings.get(context, R.string.catalog_search_messages_abea65ae),
                    tint = c.inkSecondary,
                    modifier = Modifier
                        .clickable(onClick = onSearch)
                        .padding(6.dp)
                        .size(20.dp),
                )
            }
        }
        Box(modifier = Modifier.fillMaxWidth().height(1.dp).background(c.border))

        if (jumpMissing) {
            Text(
                text = AppStrings.get(context, R.string.catalog_couldn_t_reach_that_message_it_may_896fe39d),
                color = c.inkMuted,
                fontSize = 12.sp,
                modifier = Modifier
                    .fillMaxWidth()
                    .background(c.surface1)
                    .padding(horizontal = 12.dp, vertical = 8.dp),
            )
        }

        val typers = typingUserIds.map { id -> (nameOf(id) ?: "Someone") to typingTexts[id] }
        val activeTypingText = typingLabel(typers)
        var lastTypingLabel by remember(channelId) { mutableStateOf("") }
        if (activeTypingText.isNotEmpty()) lastTypingLabel = activeTypingText

        Box(modifier = Modifier.weight(1f).fillMaxWidth().clipToBounds()) {
            if (backgroundUrl != null) {
                AsyncImage(
                    model = absoluteUrl(backgroundUrl),
                    contentDescription = null,
                    contentScale = ContentScale.Crop,
                    modifier = Modifier
                        .fillMaxSize()
                        .alpha(backgroundOpacity.coerceIn(0.05f, 0.45f)),
                )
            }
            LazyColumn(
                state = listState,
                reverseLayout = true,
                modifier = Modifier.fillMaxSize(),
                contentPadding = androidx.compose.foundation.layout.PaddingValues(vertical = 8.dp),
            ) {
                items(rows, key = { messageRowKey(it.message) }) { row ->
                    val message = row.message
                    Column(modifier = Modifier.fillMaxWidth()) {
                    if (row.newDay) DateSeparatorRow(message.createdAt)
                    if (row.isNotice) {
                        val call = message.callNotice()
                        if (call != null) {
                            CallCardRow(
                                message = message,
                                notice = call,
                                selfId = selfId,
                                members = members,
                                onCall = onCall,
                                onStartCall = onStartCall,
                            )
                        } else {
                            SystemNoticeRow(row.notice, message, selfId)
                        }
                        return@Column
                    }
                    CompositionLocalProvider(LocalOrangColors provides rowColors) {
                        MessageRow(
                            message = message,
                            pending = message.id in pendingMessageIds,
                            failed = message.id in failedMessageIds,
                            uploadsByKey = uploadsByKey,
                            onRetry = { onRetryMessage(message.id) },
                            onDiscard = { onDiscardMessage(message.id) },
                            selfId = selfId,
                            grouped = row.grouped,
                            plated = false,
                            hasBackground = backgroundUrl != null,
                            groupEnd = row.groupEnd,
                            compact = compact,
                            nameOf = nameOf,
                            mentionNames = mentionNames,
                            mentionUsers = mentionUsers,
                            members = members,
                            authorRoleIcon = roleIconsByUserId[message.author.id],
                            repliedTo = message.replyToId?.let { id -> messages.firstOrNull { it.id == id } },
                            highlighted = message.id == highlightedId,
                            replyingTo = replyTo?.id == message.id,
                            editing = editingMessage?.id == message.id,
                            onJumpToMessage = jumpToMessage,
                            onReply = {
                                if (!editSaving) {
                                    editingMessage = null
                                    editError = null
                                    replyTo = it
                                }
                            },
                            onStartEdit = {
                                if (!editSaving) {
                                    replyTo = null
                                    editError = null
                                    editingMessage = it
                                }
                            },
                            onDelete = onDelete,
                            onReport = { reportTarget = it },
                            onReact = onReact,
                            onOpenProfile = onOpenProfile,
                            blocked = message.author.id != selfId && message.author.id in blockedIds,
                            emojis = emojis,
                            emojiGroups = emojiGroups,
                            recentEmojis = recentEmojis,
                            onRecordEmoji = recentEmoji::record,
                        )
                    }
                    }
                }
                if (loadingOlder) {
                    item(key = "loading-older") {
                        Box(
                            modifier = Modifier.fillMaxWidth().padding(12.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            CircularProgressIndicator(color = c.inkMuted, modifier = Modifier.size(18.dp))
                        }
                    }
                }
            }

            val latestLabel = if (hasNewMessages) AppStrings.get(context, R.string.catalog_new_messages_6d867124) else AppStrings.get(context, R.string.catalog_jump_to_latest_5aa2e089)
            androidx.compose.animation.AnimatedVisibility(
                visible = awayFromBottom,
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .padding(bottom = 12.dp),
                enter = if (reducedMotion) EnterTransition.None else fadeIn(tween(160)),
                exit = if (reducedMotion) ExitTransition.None else fadeOut(tween(120)),
            ) {
                val shape = RoundedCornerShape(OrangRadius.lg)
                Row(
                    modifier = Modifier
                        .clip(shape)
                        .background(c.surface3)
                        .border(1.dp, c.border, shape)
                        .clickable(role = Role.Button, onClick = jumpToLatest)
                        .semantics { contentDescription = latestLabel }
                        .padding(horizontal = 12.dp, vertical = 8.dp),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Icon(
                        Icons.Default.ArrowDownward,
                        contentDescription = null,
                        tint = c.inkSecondary,
                        modifier = Modifier.size(16.dp),
                    )
                    Text(
                        latestLabel,
                        color = c.ink,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.Medium,
                    )
                }
            }
        }

        encryptionInfo?.waitingOn?.takeIf { it.isNotEmpty() }?.let { waiting ->
            val names = waiting.mapNotNull(nameOf)
            val who = when (names.size) {
                0 -> AppStrings.get(context, R.string.catalog_someone_here_f47623b5)
                1 -> names[0]
                2 -> "${names[0]} and ${names[1]}"
                else -> "${names.dropLast(1).joinToString(", ")} and ${names.last()}"
            }
            val one = waiting.size == 1
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 4.dp)
                    .background(c.warning.copy(alpha = 0.12f), RoundedCornerShape(OrangRadius.lg))
                    .padding(horizontal = 12.dp, vertical = 8.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Icon(
                    Icons.Default.LockOpen,
                    contentDescription = null,
                    tint = c.warning,
                    modifier = Modifier.size(16.dp),
                )
                Column(Modifier.weight(1f)) {
                    Text(
                        AppStrings.get(context, R.string.catalog_this_conversation_is_not_encrypted_yet_00080602),
                        color = c.ink,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.Medium,
                    )
                    Text(
                        "$who ${if (one) "has" else "have"} not set up encryption on any device, " +
                            "and a locked message needs a key on their side to open it. " +
                            "Messages here are stored the ordinary way until then - it switches on by itself " +
                            "the moment ${if (one) AppStrings.get(context, R.string.catalog_they_open_371267bf) else AppStrings.get(context, R.string.catalog_they_all_open_8a0f4e5d)} OrangChat on a phone or computer.",
                        color = c.inkSecondary,
                        fontSize = 11.sp,
                    )
                }
            }
        }

        androidx.compose.animation.AnimatedVisibility(
            visible = typers.isNotEmpty(),
            enter = if (reducedMotion) {
                EnterTransition.None
            } else {
                expandVertically(tween(180)) + fadeIn(tween(180))
            },
            exit = if (reducedMotion) {
                ExitTransition.None
            } else {
                shrinkVertically(tween(140)) + fadeOut(tween(100))
            },
        ) {
            TypingRow(label = activeTypingText.ifEmpty { lastTypingLabel }, reducedMotion = reducedMotion)
        }

        key(channelId) {
            Composer(
                onSend = { content, attachmentIds, sealedAttachments, pendingAttachments, awaitUploads ->
                    onSend(content, replyTo?.id, attachmentIds, sealedAttachments, pendingAttachments, awaitUploads)
                    replyTo = null
                },
                onTyping = onTyping,
                channelId = channelId,
                customEmojis = customEmojis,
                emojiGroups = emojiGroups,
                members = members,
                overlay = overlay,
                replyTo = replyTo,
                replyAuthorName = replyTo?.let { nameOf(it.author.id) ?: it.author.displayName },
                onCancelReply = { replyTo = null },
                onJumpToMessage = jumpToMessage,
                editingMessage = editingMessage,
                editSaving = editSaving,
                editError = editError,
                onCancelEdit = {
                    if (!editSaving) {
                        editingMessage = null
                        editError = null
                    }
                },
                onSaveEdit = { target, content ->
                    editError = null
                    if (content == target.content) {
                        editingMessage = null
                    } else {
                        editSaving = true
                        onEdit(target.id, content) { error ->
                            editSaving = false
                            if (error == null) {
                                editingMessage = null
                            } else {
                                editError = error
                            }
                        }
                    }
                },
            )
        }
    }
    OverlayHost(overlay)
    }

    if (encryptionOpen && encryptionInfo != null) {
        ConversationEncryptionDialog(
            info = encryptionInfo,
            peerName = headerUser?.displayName,
            canScan = headerUser != null && onVerifyContact != null,
            onScan = {
                encryptionOpen = false
                contactScannerOpen = true
            },
            onSetStrict = onSetStrict,
            onRelaxStrict = {
                val keyguard = context.getSystemService(KeyguardManager::class.java)
                val intent = keyguard?.createConfirmDeviceCredentialIntent(
                    "Send without checking them first",
                    "Confirm your screen lock before letting messages go to an unchecked contact.",
                )
                if (intent != null) relaxStrict.launch(intent)
            },
            onResetEncryption = onResetEncryption,
            onCompareSafetyNumber = onCompareSafetyNumber,
            onAcceptIdentity = onAcceptIdentity,
            onDismiss = { encryptionOpen = false },
        )
    }

    reportTarget?.let { target ->
        val reportCategories = remember {
            listOf(
                "Spam",
                "Abuse or harassment",
                "Harmful misinformation or violence",
                "Exposing private identifying information",
                "Something else",
            )
        }
        var selectedCategory by remember(target.id) { mutableStateOf<String?>(null) }
        OrangDialog(
            onDismiss = {
                if (!reportSending) {
                    reportTarget = null
                    reportReason = ""
                    reportError = null
                    reportSent = false
                }
            },
            title = if (reportSent) {
                AppStrings.get(context, R.string.catalog_report_received_2568a541)
            } else {
                AppStrings.get(context, R.string.catalog_report_message_babfeaf5)
            },
            description = if (reportSent) {
                null
            } else {
                "Select an option that best describes the problem."
            },
        ) {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                if (reportSent) {
                    Text(
                        if (target.ciphertext != null) {
                            "Only this message was disclosed. OrangChat verified its encryption tag and sender-device signature; the rest of the conversation remains private."
                        } else {
                            "The message was preserved for review."
                        },
                        color = c.inkSecondary,
                        fontSize = 14.sp,
                    )
                    OrangButton(
                        text = "Done",
                        onClick = {
                            reportTarget = null
                            reportReason = ""
                            reportSent = false
                        },
                        modifier = Modifier.fillMaxWidth(),
                    )
                } else {
                    Text(
                        "Selected Message",
                        color = c.inkSecondary,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.SemiBold,
                    )
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .background(c.surface3, RoundedCornerShape(14.dp))
                            .border(1.dp, c.border, RoundedCornerShape(14.dp))
                            .padding(12.dp),
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                        verticalAlignment = Alignment.Top,
                    ) {
                        Avatar(target.author, size = 34.dp)
                        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(6.dp),
                            ) {
                                Text(
                                    nameOf(target.author.id) ?: target.author.displayName,
                                    color = c.ink,
                                    fontSize = 13.sp,
                                    fontWeight = FontWeight.SemiBold,
                                )
                                Text(
                                    formatMessageTime(target.createdAt),
                                    color = c.inkMuted,
                                    fontSize = 11.sp,
                                )
                            }
                            Text(
                                target.content.ifBlank { "Attachment-only message" },
                                color = c.inkSecondary,
                                fontSize = 13.sp,
                                maxLines = 4,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }

                    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        reportCategories.forEach { category ->
                            val picked = selectedCategory == category
                            val rowShape = RoundedCornerShape(14.dp)
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(rowShape)
                                    .background(if (picked) c.primary.copy(alpha = 0.14f) else c.surface3)
                                    .border(
                                        1.dp,
                                        if (picked) c.primary else c.border.copy(alpha = 0.7f),
                                        rowShape,
                                    )
                                    .clickable(enabled = !reportSending) {
                                        selectedCategory = if (picked) null else category
                                    }
                                    .padding(horizontal = 14.dp, vertical = 13.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Text(
                                    category,
                                    color = c.ink,
                                    fontSize = 14.sp,
                                    fontWeight = FontWeight.Medium,
                                    modifier = Modifier.weight(1f),
                                )
                                Icon(
                                    if (picked) Icons.Default.Check else Icons.Default.ChevronRight,
                                    contentDescription = null,
                                    tint = if (picked) c.primary else c.inkMuted,
                                    modifier = Modifier.size(18.dp),
                                )
                            }
                        }
                    }

                    if (target.ciphertext != null) {
                        Text(
                            AppStrings.get(context, R.string.catalog_reporting_reveals_this_one_decrypted_message_and_1e7d77a7),
                            color = c.inkMuted,
                            fontSize = 12.sp,
                        )
                    }

                    OrangTextField(
                        value = reportReason,
                        onValueChange = { reportReason = it.take(1000) },
                        label = AppStrings.get(context, R.string.catalog_what_happened_optional_9a81bdcf),
                        placeholder = AppStrings.get(context, R.string.catalog_add_context_for_the_reviewer_e44f9147),
                    )
                    reportError?.let { Text(it, color = c.danger, fontSize = 12.sp) }

                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        OrangButton(
                            text = AppStrings.get(context, R.string.catalog_send_report_a5b32af9),
                            onClick = {
                                reportSending = true
                                reportError = null
                                val combined = buildString {
                                    selectedCategory?.let { append(it) }
                                    val extra = reportReason.trim()
                                    if (extra.isNotEmpty()) {
                                        if (isNotEmpty()) append(": ")
                                        append(extra)
                                    }
                                }.take(1000)
                                onReport(target, combined) { error ->
                                    reportSending = false
                                    reportError = error
                                    reportSent = error == null
                                }
                            },
                            variant = ButtonVariant.Danger,
                            enabled = !reportSending,
                            loading = reportSending,
                            modifier = Modifier.fillMaxWidth(),
                        )
                        OrangButton(
                            text = "Cancel",
                            onClick = {
                                reportTarget = null
                                reportReason = ""
                                reportError = null
                            },
                            variant = ButtonVariant.Secondary,
                            enabled = !reportSending,
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                }
            }
        }
    }

    if (contactScannerOpen) {
        OrangDialog(
            onDismiss = { contactScannerOpen = false },
            title = AppStrings.get(context, R.string.catalog_scan_verification_code_9569a83c),
        ) {
            ContactQrScanner(
                onScanned = {
                    contactScannerOpen = false
                    scannedContactCode = it
                    contactVerifyError = null
                    contactVerified = false
                },
                onCancel = { contactScannerOpen = false },
            )
        }
    }

    scannedContactCode?.let { raw ->
        val contact = headerUser
        OrangDialog(
            onDismiss = {
                if (!contactVerifyBusy) {
                    scannedContactCode = null
                    contactVerifyError = null
                    contactVerified = false
                }
            },
            title = if (contactVerified) {
                "Checked"
            } else {
                "Is this ${contact?.displayName ?: AppStrings.get(context, R.string.catalog_the_right_person_3860646e)}?"
            },
        ) {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Text(
                    if (contactVerified) {
                        "This phone will remember the lock you saw in person, so a swapped one no longer matches. Now show them your own code - one scan only proves one direction."
                    } else {
                        "This phone will remember the lock on that code as theirs, and warn you if it ever changes. Only continue if this person showed you the code themselves."
                    },
                    color = c.inkSecondary,
                    fontSize = 14.sp,
                )
                contactVerifyError?.let { Text(it, color = c.danger, fontSize = 12.sp) }
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    OrangButton(
                        text = if (contactVerified) "Done" else AppStrings.get(context, R.string.catalog_yes_that_s_them_03f398c0),
                        onClick = {
                            if (contactVerified) {
                                scannedContactCode = null
                                contactVerified = false
                            } else if (contact != null && onVerifyContact != null) {
                                contactVerifyBusy = true
                                contactVerifyError = null
                                onVerifyContact(raw, contact.id) { ok, error ->
                                    contactVerifyBusy = false
                                    contactVerifyError = error
                                    contactVerified = ok
                                }
                            }
                        },
                        enabled = !contactVerifyBusy && contact != null && onVerifyContact != null,
                        loading = contactVerifyBusy,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    if (!contactVerified) {
                        OrangButton(
                            text = "Cancel",
                            onClick = {
                                scannedContactCode = null
                                contactVerifyError = null
                            },
                            variant = ButtonVariant.Secondary,
                            enabled = !contactVerifyBusy,
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                }
            }
        }
    }
}

internal fun typingPhrase(text: String?): String? = text?.trimEnd('.', '…', ' ')?.ifBlank { null }

private fun joinNames(names: List<String>): String =
    if (names.size <= 1) names.firstOrNull().orEmpty() else "${names.dropLast(1).joinToString(", ")} and ${names.last()}"

internal fun typingLabel(typers: List<Pair<String, String?>>): String {
    if (typers.isEmpty()) return ""
    if (typers.size > 3) return "Several people are typing…"
    val clauses = typers.groupBy({ typingPhrase(it.second) }, { it.first }).map { (text, names) ->
        "${joinNames(names)} ${text ?: if (names.size > 1) "are typing" else "is typing"}"
    }
    return "${joinNames(clauses)}…"
}

@Composable
private fun TypingRow(label: String, reducedMotion: Boolean, modifier: Modifier = Modifier) {
    val c = OrangTheme.colors
    Row(
        modifier = modifier
            .fillMaxWidth()
            .heightIn(min = 22.dp)
            .padding(horizontal = 16.dp, vertical = 3.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        TypingDots(reducedMotion = reducedMotion)
        Spacer(Modifier.width(7.dp))
        Text(
            text = label,
            color = c.inkSecondary,
            fontSize = 12.sp,
            fontWeight = FontWeight.Medium,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
private fun TypingDots(reducedMotion: Boolean) {
    val c = OrangTheme.colors
    val transition = rememberInfiniteTransition(label = "typing-dots")
    Row(horizontalArrangement = Arrangement.spacedBy(3.dp), verticalAlignment = Alignment.CenterVertically) {
        repeat(3) { index ->
            val bounce = if (reducedMotion) {
                null
            } else {
                transition.animateFloat(
                    initialValue = 0f,
                    targetValue = 1f,
                    animationSpec = infiniteRepeatable(
                        animation = tween(durationMillis = 600),
                        repeatMode = RepeatMode.Reverse,
                        initialStartOffset = StartOffset(index * 150),
                    ),
                    label = "dot-$index",
                )
            }
            val lift = with(LocalDensity.current) { 3.dp.toPx() }
            Box(
                modifier = Modifier
                    .size(5.dp)
                    .then(
                        if (bounce == null) {
                            Modifier
                        } else {
                            Modifier.graphicsLayer { translationY = -lift * bounce.value }
                        },
                    )
                    .clip(CircleShape)
                    .background(c.inkMuted),
            )
        }
    }
}

private val UNREADABLE_TEXTS = setOf(
    "This message can't be read on this device.",
    "This message failed its authenticity check and was not shown.",
)

private fun Message.isUnreadable() = ciphertext != null && content in UNREADABLE_TEXTS

@Composable
private fun SystemNoticeRow(notice: SystemNotice?, message: Message, selfId: String) {
    val c = OrangTheme.colors
    val name = if (message.author.id == selfId) "You" else message.author.displayName
    val text = notice?.describe(name) ?: message.content
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.weight(1f).widthIn(min = 16.dp).height(1.dp).background(c.border))
        Text(
            text = text,
            color = c.inkMuted,
            fontSize = 12.sp,
            textAlign = TextAlign.Center,
            modifier = Modifier.widthIn(max = 280.dp).padding(horizontal = 10.dp),
        )
        Box(Modifier.weight(1f).widthIn(min = 16.dp).height(1.dp).background(c.border))
    }
}

@Composable
private fun DateSeparatorRow(createdAt: String) {
    val c = OrangTheme.colors
    val context = LocalContext.current
    val label = when (daysAgo(createdAt)) {
        0L -> AppStrings.get(context, R.string.catalog_today_24345a14)
        1L -> AppStrings.get(context, R.string.catalog_yesterday_da24830f)
        else -> formatDayLabel(createdAt)
    }
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.weight(1f).height(1.dp).background(c.border))
        Text(
            text = label,
            color = c.inkMuted,
            fontSize = 11.sp,
            fontWeight = FontWeight.SemiBold,
            textAlign = TextAlign.Center,
            modifier = Modifier.padding(horizontal = 10.dp),
        )
        Box(Modifier.weight(1f).height(1.dp).background(c.border))
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun MessageRow(
    message: Message,
    pending: Boolean,
    failed: Boolean,
    uploadsByKey: Map<String, AttachmentDraftViewModel.PendingUpload> = emptyMap(),
    onRetry: () -> Unit,
    onDiscard: () -> Unit,
    selfId: String,
    grouped: Boolean,
    plated: Boolean,
    hasBackground: Boolean = false,
    groupEnd: Boolean,
    compact: Boolean,
    nameOf: (String) -> String?,
    mentionNames: Map<String, String>,
    mentionUsers: Map<String, MentionUser>,
    members: List<ServerMember>,
    authorRoleIcon: ResolvedRoleIcon? = null,
    repliedTo: Message?,
    highlighted: Boolean,
    replyingTo: Boolean,
    editing: Boolean = false,
    onJumpToMessage: (String) -> Unit,
    onReply: (Message) -> Unit,
    onStartEdit: (Message) -> Unit,
    onDelete: (String) -> Unit,
    onReport: (Message) -> Unit,
    onReact: (Message, String) -> Unit,
    onOpenProfile: (User) -> Unit,
    blocked: Boolean,
    emojis: Map<String, EmojiRef>,
    emojiGroups: List<CustomEmojiGroup>,
    recentEmojis: List<String>,
    onRecordEmoji: (String) -> Unit,
) {
    val context = LocalContext.current
    val c = OrangTheme.colors

    var revealed by remember(message.id) { mutableStateOf(false) }
    if (blocked && !revealed) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 12.dp, vertical = 2.dp)
                .clip(RoundedCornerShape(OrangRadius.lg))
                .background(c.surface2)
                .clickable { revealed = true }
                .padding(horizontal = 12.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = AppStrings.get(context, R.string.catalog_message_from_someone_you_blocked_9dfaf9d1),
                color = c.inkMuted,
                fontSize = 12.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            Text(
                text = AppStrings.get(context, R.string.catalog_show_d97d1ee3),
                color = c.ink,
                fontSize = 12.sp,
                fontWeight = FontWeight.Medium,
            )
        }
        return
    }

    val renderEmojis = remember(emojis, message.emojis) {
        emojis + message.emojis.associate {
            it.id to EmojiRef(it.id, it.name, it.url, it.animated, it.serverId)
        }
    }
    var menuOpen by remember { mutableStateOf(false) }
    var emojiOpen by remember { mutableStateOf(false) }
    val isMine = message.author.id == selfId
    val clipboard = LocalClipboardManager.current
    val pinged = !isMine && lt.oranges.orangchat.util.mentionsSelf(
        message.content,
        lt.oranges.orangchat.util.MentionContext(mentionNames, mentionUsers, selfId),
    )

    val dragScope = rememberCoroutineScope()
    val dragX = remember(message.id) { Animatable(0f) }
    val density = LocalDensity.current
    val replyPx = with(density) { REPLY_TRIGGER.toPx() }
    val editPx = with(density) { EDIT_TRIGGER.toPx() }
    val maxDrag = if (isMine) editPx * 1.2f else replyPx * 1.4f
    val haptics = LocalHapticFeedback.current

    val armed = when {
        isMine && dragX.value <= -editPx -> SwipeAction.EDIT
        dragX.value <= -replyPx -> SwipeAction.REPLY
        else -> SwipeAction.NONE
    }

    val plateShape = if (!plated) {
        RectangleShape
    } else {
        RoundedCornerShape(
            topStart = if (!grouped) OrangRadius.xl2 else 0.dp,
            topEnd = if (!grouped) OrangRadius.xl2 else 0.dp,
            bottomStart = if (groupEnd) OrangRadius.xl2 else 0.dp,
            bottomEnd = if (groupEnd) OrangRadius.xl2 else 0.dp,
        )
    }
    val rowSurface = when {
        plated -> c.plate
        hasBackground -> Color.Transparent
        else -> c.surface2
    }
    val restTint = when {
        editing -> c.primary.copy(alpha = 0.14f)
        replyingTo -> c.primary.copy(alpha = 0.11f)
        pinged -> c.primary.copy(alpha = 0.08f)
        else -> c.primary.copy(alpha = 0f)
    }
    val rowTint by animateColorAsState(
        targetValue = if (highlighted) c.primarySoft else restTint,
        animationSpec = tween(durationMillis = if (highlighted) 0 else 600),
        label = "message-highlight",
    )

    var dragging by remember(message.id) { mutableStateOf(false) }
    LaunchedEffect(armed) {
        if (dragging && armed != SwipeAction.NONE) {
            haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
        }
    }

    Box(modifier = Modifier.fillMaxWidth()) {
        Icon(
            if (armed == SwipeAction.EDIT) Icons.Default.Edit else Icons.AutoMirrored.Filled.Reply,
            contentDescription = null,
            tint = if (armed == SwipeAction.NONE) c.inkMuted else c.primary,
            modifier = Modifier
                .align(Alignment.CenterEnd)
                .padding(end = 16.dp)
                .size(18.dp)
                .alpha((-dragX.value / replyPx).coerceIn(0f, 1f)),
        )
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .alpha(if (pending) 0.5f else 1f)
            .offset { IntOffset(dragX.value.roundToInt(), 0) }
            .then(
                if (plated) {
                    Modifier.padding(
                        start = 8.dp,
                        end = 8.dp,
                        top = if (!grouped) 4.dp else 0.dp,
                        bottom = if (groupEnd) 4.dp else 0.dp,
                    )
                } else {
                    Modifier
                },
            )
            .then(
                if (editing || replyingTo || pinged) {
                    Modifier.shadow(
                        elevation = 8.dp,
                        shape = if (plated) plateShape else RoundedCornerShape(OrangRadius.md),
                        ambientColor = c.primary.copy(alpha = 0.18f),
                        spotColor = c.primary.copy(alpha = 0.18f),
                    )
                } else {
                    Modifier
                },
            )
            .then(if (plated) Modifier.clip(plateShape) else Modifier)
            .pointerInput(message.id, isMine, pending, failed) {
                if (!pending && !failed) detectSwipeToReply(
                    onDelta = { amount ->
                        dragging = true
                        dragScope.launch {
                            dragX.snapTo((dragX.value + amount).coerceIn(-maxDrag, 0f))
                        }
                    },
                    onRelease = {
                        val x = dragX.value
                        dragging = false
                        when {
                            isMine && x <= -editPx -> {
                                haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                                onStartEdit(message)
                            }
                            x <= -replyPx -> {
                                haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                                onReply(message)
                            }
                        }
                        dragScope.launch { dragX.animateTo(0f) }
                    },
                    onCancel = {
                        dragging = false
                        dragScope.launch { dragX.animateTo(0f) }
                    },
                )
            }
            .background(rowSurface, plateShape)
            .background(rowTint, plateShape)
            .combinedClickable(
                enabled = !pending && !failed,
                onClick = {},
                onLongClick = {
                    haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                    menuOpen = true
                },
            )
            .padding(
                start = if (plated) 12.dp else 16.dp,
                end = if (plated) 12.dp else 16.dp,
                top = if (grouped) 0.dp else if (compact) 4.dp else 8.dp,
                bottom = if (!groupEnd) 0.dp else if (compact) 1.dp else 2.dp,
            ),
    ) {
        repliedTo?.let { parent ->
            Row(
                verticalAlignment = Alignment.CenterVertically,
                modifier = Modifier
                    .padding(start = AVATAR_COLUMN_WIDTH)
                    .clickable { onJumpToMessage(parent.id) }
                    .padding(vertical = 2.dp),
            ) {
                Icon(
                    Icons.AutoMirrored.Filled.Reply,
                    contentDescription = null,
                    tint = c.inkMuted,
                    modifier = Modifier.size(12.dp),
                )
                Spacer(Modifier.width(4.dp))
                UserNameText(
                    user = parent.author,
                    text = nameOf(parent.author.id) ?: parent.author.displayName,
                    color = c.inkSecondary,
                    fontWeight = FontWeight.SemiBold,
                    fontSize = 11.sp,
                )
                Spacer(Modifier.width(4.dp))
                Text(
                    text = parent.content.replace("\n", " "),
                    color = c.inkMuted,
                    fontSize = 11.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
        Row(verticalAlignment = Alignment.Top) {
        if (grouped) {
            Spacer(Modifier.width(AVATAR_COLUMN_WIDTH))
        } else {
            Box(
                modifier = Modifier
                    .size(width = AVATAR_COLUMN_WIDTH, height = MESSAGE_AVATAR_SIZE)
                    .clickable { onOpenProfile(message.author) },
                contentAlignment = Alignment.TopStart,
            ) {
                Avatar(message.author, size = MESSAGE_AVATAR_SIZE)
            }
        }
        Spacer(Modifier.width(2.dp))
        Column(modifier = Modifier.weight(1f)) {
            if (!grouped) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    UserNameText(
                        user = message.author,
                        text = nameOf(message.author.id) ?: message.author.displayName,
                        color = c.ink,
                        fontWeight = FontWeight.SemiBold,
                        fontSize = 15.sp,
                        modifier = Modifier.clickable { onOpenProfile(message.author) },
                    )
                    authorRoleIcon?.let { resolved ->
                        Spacer(Modifier.width(4.dp))
                        RoleIcon(
                            iconId = resolved.iconId,
                            tint = roleColor(resolved.color, c.inkSecondary),
                            size = 13.dp,
                        )
                    }
                    message.author.communityTag?.let { tag ->
                        Spacer(Modifier.width(5.dp))
                        CommunityTagBadge(tag = tag, compact = true)
                    }
                    if (message.author.bot) {
                        Spacer(Modifier.width(5.dp))
                        BotTag()
                    }
                    Spacer(Modifier.width(8.dp))
                    Text(formatMessageTime(message.createdAt), color = c.inkMuted, fontSize = 11.sp)
                    if (message.editedAt != null) {
                        Spacer(Modifier.width(4.dp))
                        Text(AppStrings.get(context, R.string.catalog_edited_b6da09e0), color = c.inkMuted, fontSize = 10.sp)
                    }
                }
            }
            if (message.content.isNotBlank()) {
                MessageText(
                    content = message.content,
                    mentionNames = mentionNames,
                    mentionUsers = mentionUsers,
                    selfId = selfId,
                    emojis = renderEmojis,
                    fontSize = 15.sp,
                    color = if (failed || message.isUnreadable()) c.danger else null,
                    onMentionClick = { userId ->
                        members.firstOrNull { it.userId == userId }?.user?.let(onOpenProfile)
                    },
                )
                if (!message.isUnreadable() && detectChessContent(message.content)) {
                    OrangMateInlineChip()
                }
            }
            MessageAttachments(message.attachments, uploads = uploadsByKey)
            if (message.reactions.isNotEmpty()) {
                Spacer(Modifier.height(4.dp))
                val chipShape = RoundedCornerShape(OrangRadius.xl)
                val chipHeight = 28.dp
                Row(
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    message.reactions.forEach { r ->
                        Row(
                            modifier = Modifier
                                .height(chipHeight)
                                .clip(chipShape)
                                .background(if (r.me) c.primarySoft else c.surface3)
                                .border(1.dp, if (r.me) c.primary else c.border, chipShape)
                                .clickable { onReact(message, r.emoji) }
                                .padding(horizontal = 8.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            ReactionEmoji(r.emoji, renderEmojis)
                            Spacer(Modifier.width(4.dp))
                            Text("${r.count}", color = if (r.me) c.primary else c.inkSecondary, fontSize = 12.sp)
                        }
                    }
                    Box(
                        modifier = Modifier
                            .height(chipHeight)
                            .widthIn(min = 36.dp)
                            .clip(chipShape)
                            .background(c.surface3)
                            .border(1.dp, c.border, chipShape)
                            .clickable { emojiOpen = true }
                            .semantics { contentDescription = AppStrings.get(context, R.string.catalog_add_reaction_cf05eca8) },
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            Icons.Default.AddReaction,
                            contentDescription = null,
                            tint = c.inkMuted,
                            modifier = Modifier.size(16.dp),
                        )
                    }
                }
            }
            if (failed) {
                Spacer(Modifier.height(4.dp))
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Icon(
                        Icons.Default.ErrorOutline,
                        contentDescription = null,
                        tint = c.danger,
                        modifier = Modifier.size(14.dp),
                    )
                    Spacer(Modifier.width(4.dp))
                    Text(AppStrings.get(context, R.string.catalog_not_sent_587c501e), color = c.danger, fontSize = 11.sp)
                    Spacer(Modifier.width(4.dp))
                    FailedMessageAction("Retry", c.primary, onRetry)
                    FailedMessageAction("Delete", c.danger, onDiscard)
                }
            }
        }
        if (menuOpen || emojiOpen) {
            MessageActionsSheet(
                groups = emojiGroups,
                recent = recentEmojis,
                reacted = remember(message.reactions) {
                    message.reactions.filter { it.me }.map { it.emoji }.toSet()
                },
                startInPicker = emojiOpen,
                onPick = { chosen ->
                    onRecordEmoji(chosen.insert)
                    onReact(message, reactionValue(chosen))
                },
                onDismiss = {
                    menuOpen = false
                    emojiOpen = false
                },
                actions = buildList {
                    add(MenuItem("Reply", Icons.AutoMirrored.Filled.Reply) { onReply(message) })
                    if (message.content.isNotBlank()) {
                        add(
                            MenuItem(AppStrings.get(context, R.string.catalog_copy_message_26902efd), Icons.Default.ContentCopy) {
                                clipboard.setText(AnnotatedString(message.content))
                            },
                        )
                    }
                    add(
                        MenuItem("Add as a Task (OrangTask)", Icons.Default.AddTask) {
                            val taskText = message.content.trim().ifBlank {
                                message.attachments.firstOrNull()?.filename ?: "OrangChat task"
                            }
                            clipboard.setText(AnnotatedString(taskText))
                            val encoded = runCatching { URLEncoder.encode(taskText, "UTF-8") }.getOrDefault("")
                            openExternalUrl(context, "${ORANGTASK_URL}?quickAdd=$encoded")
                        },
                    )
                    if (isMine) {
                        add(MenuItem("Edit", Icons.Default.Edit) { onStartEdit(message) })
                        add(MenuItem("Delete", Icons.Default.Delete, destructive = true) { onDelete(message.id) })
                    } else {
                        add(
                            MenuItem(AppStrings.get(context, R.string.catalog_report_message_babfeaf5), Icons.Default.Flag, destructive = true) {
                                onReport(message)
                            },
                        )
                    }
                },
            )
        }
    }
    }
}
}

@Composable
private fun FailedMessageAction(label: String, tint: Color, onClick: () -> Unit) {
    Text(
        label,
        color = tint,
        fontSize = 11.sp,
        fontWeight = FontWeight.SemiBold,
        modifier = Modifier
            .minimumInteractiveComponentSize()
            .clickable(onClick = onClick)
            .padding(horizontal = 8.dp, vertical = 4.dp),
    )
}

private data class MentionQuery(val start: Int, val query: String)

private val MENTION_QUERY = Regex("(^|\\s)@([^\\s@]{0,32})$")

private fun activeMentionQuery(text: String, caret: Int): MentionQuery? {
    if (caret !in 0..text.length) return null
    val m = MENTION_QUERY.find(text.substring(0, caret)) ?: return null
    val q = m.groupValues[2]
    return MentionQuery(caret - q.length - 1, q)
}

@Composable
private fun OverlayHost(overlay: State<ChatOverlay?>) {
    val content = overlay.value ?: return
    BoxWithConstraints(Modifier.fillMaxSize()) { content() }
}

private val keyboardHeights = mutableMapOf<Int, Int>()

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun Composer(
    onSend: (
        content: String,
        attachmentIds: List<String>,
        sealedAttachments: List<SealedAttachmentRef>,
        pendingAttachments: List<Attachment>,
        awaitUploads: (suspend () -> Pair<List<String>, List<SealedAttachmentRef>>)?,
    ) -> Unit,
    onTyping: () -> Unit,
    initial: String = "",
    submitLabel: String? = null,
    channelId: String? = null,
    allowEmpty: Boolean = false,
    customEmojis: List<EmojiRef> = emptyList(),
    emojiGroups: List<CustomEmojiGroup> = emptyList(),
    members: List<ServerMember> = emptyList(),
    overlay: MutableState<ChatOverlay?>? = null,
    replyTo: Message? = null,
    replyAuthorName: String? = null,
    onCancelReply: () -> Unit = {},
    onJumpToMessage: (String) -> Unit = {},
    editingMessage: Message? = null,
    editSaving: Boolean = false,
    editError: String? = null,
    onCancelEdit: () -> Unit = {},
    onSaveEdit: (Message, String) -> Unit = { _, _ -> },
    drafts: AttachmentDraftViewModel = hiltViewModel(),
    textDrafts: MessageDraftViewModel = hiltViewModel(),
    assistantVm: ComposerAssistantViewModel = hiltViewModel(),
) {
    val c = OrangTheme.colors
    val textState = rememberTextFieldState(initial)
    val focusRequester = remember { FocusRequester() }
    val keyboard = LocalSoftwareKeyboardController.current
    var pickerOpen by remember { mutableStateOf(false) }
    var mediaDrawerOpen by remember(channelId) { mutableStateOf(false) }
    var holdPickerSpace by remember { mutableStateOf(false) }
    var savedComposeDraft by remember(channelId) { mutableStateOf<String?>(null) }
    var activeEditId by remember(channelId) { mutableStateOf<String?>(null) }
    var suppressNextTyping by remember(channelId) { mutableStateOf(false) }
    var lastTypingSent by remember(channelId) { mutableStateOf(0L) }
    val isEditing = editingMessage != null
    val context = LocalContext.current
    val density = LocalDensity.current
    val orientation = LocalConfiguration.current.orientation
    val ime = WindowInsets.ime
    val imeBottom = ime.getBottom(density)
    @OptIn(ExperimentalLayoutApi::class)
    val imeTarget = WindowInsets.imeAnimationTarget.getBottom(density)
    val navBottom = WindowInsets.navigationBars.getBottom(density)
    LaunchedEffect(imeBottom, imeTarget, orientation) {
        if (imeBottom > 0 && imeBottom == imeTarget) keyboardHeights[orientation] = imeBottom
    }
    @OptIn(ExperimentalLayoutApi::class)
    val imeTargetInsets = WindowInsets.imeAnimationTarget
    val navInsets = WindowInsets.navigationBars
    LaunchedEffect(holdPickerSpace) {
        if (holdPickerSpace) {
            withTimeoutOrNull(1_000) {
                snapshotFlow { ime.getBottom(density) to imeTargetInsets.getBottom(density) }
                    .first { (now, target) -> target > 0 && now == target }
            }
            holdPickerSpace = false
        }
    }
    val keyboardHeight = keyboardHeights[orientation]
        ?: with(density) { (LocalConfiguration.current.screenHeightDp.dp * 0.4f).roundToPx() }
    val voiceRecorder = remember(context) { VoiceMessageRecorder(context) }
    var recordingHint by remember(channelId) { mutableStateOf<String?>(null) }
    var recordingError by remember(channelId) { mutableStateOf<String?>(null) }
    var autoSendVoiceKey by remember(channelId) { mutableStateOf<String?>(null) }
    val voiceColors = orangVoiceRecorderColors()
    var pendingCameraUri by remember(channelId) { mutableStateOf<Uri?>(null) }
    var editingUploadKey by remember(channelId) { mutableStateOf<String?>(null) }
    var tokenWarning by remember(channelId) { mutableStateOf<PastedTokenKind?>(null) }
    var acknowledgedTokenContent by remember(channelId) { mutableStateOf<String?>(null) }
    var dismissedCalcKey by remember(channelId) { mutableStateOf<String?>(null) }
    var dismissedInstaUrl by remember(channelId) { mutableStateOf<String?>(null) }

    val editStagedImageLauncher = rememberLauncherForActivityResult(EditImageContract()) { editedUri ->
        val oldKey = editingUploadKey
        editingUploadKey = null
        if (editedUri != null && oldKey != null) {
            drafts.replace(oldKey, editedUri, channelId, temporary = true)
        }
    }

    LaunchedEffect(editingMessage?.id) {
        val target = editingMessage
        if (target != null) {
            if (activeEditId == null) {
                savedComposeDraft = textState.text.toString()
            }
            activeEditId = target.id
            mediaDrawerOpen = false
            pickerOpen = false
            suppressNextTyping = true
            textState.setTextAndPlaceCursorAtEnd(target.content)
            focusRequester.requestFocus()
            keyboard?.show()
        } else if (activeEditId != null) {
            activeEditId = null
            suppressNextTyping = true
            textState.setTextAndPlaceCursorAtEnd(savedComposeDraft.orEmpty())
            savedComposeDraft = null
        }
    }

    LaunchedEffect(replyTo?.id) {
        if (replyTo != null && editingMessage == null) {
            mediaDrawerOpen = false
            pickerOpen = false
            focusRequester.requestFocus()
            keyboard?.show()
        }
    }
    var dismissedMoveKey by remember(channelId) { mutableStateOf<String?>(null) }
    var dismissedMateText by remember(channelId) { mutableStateOf<String?>(null) }
    val instaBusy by assistantVm.instaBusy.collectAsState()
    val instaError by assistantVm.instaError.collectAsState()

    val cameraLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.TakePicture(),
    ) { saved ->
        val uri = pendingCameraUri
        pendingCameraUri = null
        if (saved && uri != null) {
            drafts.add(listOf(uri), channelId, temporaryUris = setOf(uri))
        } else if (uri != null) {
            runCatching { context.contentResolver.delete(uri, null, null) }
        }
    }
    val cameraPermissionLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { granted ->
        val uri = pendingCameraUri
        if (granted && uri != null) {
            cameraLauncher.launch(uri)
        } else if (uri != null) {
            pendingCameraUri = null
            runCatching { context.contentResolver.delete(uri, null, null) }
        }
    }
    fun openMic() {
        recordingError = null
        runCatching {
            voiceRecorder.start()
        }.onFailure {
            recordingError = "Could not start voice recording"
        }
    }

    fun sendVoice(duration: Duration) {
        val uri = voiceRecorder.stop() ?: run {
            if (channelId != null) recordingError = "Could not record the voice message"
            return
        }
        if (channelId == null) return
        val keys = drafts.add(listOf(uri), channelId, temporaryUris = setOf(uri))
        autoSendVoiceKey = keys.firstOrNull()
        if (autoSendVoiceKey == null) {
            runCatching { context.contentResolver.delete(uri, null, null) }
            recordingError = "Could not record the voice message"
        }
    }

    val voiceState = key(channelId) {
        rememberVoiceRecorderState(
            onStart = { openMic() },
            onCancel = { voiceRecorder.cancel() },
            onSend = { duration -> sendVoice(duration) },
            onTooShort = { recordingHint = AppStrings.get(context, R.string.catalog_hold_the_mic_to_record_then_let_48d81b83) },
        )
    }

    val recordPermissionLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { granted ->
        if (granted) {
            voiceState.start()
            voiceState.lock()
        } else {
            recordingError = AppStrings.get(context, R.string.catalog_microphone_access_is_needed_to_record_a_9afc8aaa)
        }
    }

    val canStartMic: () -> Boolean = {
        if (channelId == null) {
            false
        } else if (ContextCompat.checkSelfPermission(context, Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) {
            recordingError = null
            true
        } else {
            recordPermissionLauncher.launch(Manifest.permission.RECORD_AUDIO)
            false
        }
    }

    LaunchedEffect(voiceState.phase) {
        while (voiceState.phase.isRecording) {
            voiceState.tick()
            voiceState.pushAmplitude(voiceRecorder.amplitude())
            delay(100L)
        }
    }

    LaunchedEffect(recordingHint) {
        if (recordingHint != null) {
            delay(VOICE_HINT_MS)
            recordingHint = null
        }
    }

    LaunchedEffect(channelId, initial) {
        if (channelId == null) {
            textState.setTextAndPlaceCursorAtEnd(initial)
            focusRequester.requestFocus()
            keyboard?.show()
        }
    }

    LaunchedEffect(channelId) {
        if (channelId != null) {
            val saved = textDrafts.load(channelId)
            if (saved.isNotEmpty() && textState.text.isEmpty() && editingMessage == null) {
                suppressNextTyping = true
                textState.setTextAndPlaceCursorAtEnd(saved)
            }
        }
    }

    val view = LocalView.current
    val resetKeyboard: () -> Unit = {
        view.context.getSystemService(InputMethodManager::class.java)?.restartInput(view)
    }

    val mention = if (members.isEmpty()) null else {
        activeMentionQuery(textState.text.toString(), textState.selection.end)
    }
    val matches = remember(mention?.query, members) {
        val q = mention?.query?.lowercase() ?: return@remember emptyList()
        members.filter {
            (it.nickname ?: it.user.displayName).lowercase().contains(q) ||
                it.user.username.lowercase().contains(q)
        }.take(MENTION_LIMIT)
    }

    val pickMention: (ServerMember) -> Unit = { m ->
        val q = mention
        if (q != null) {
            val handle = m.user.username
            textState.edit {
                replace(q.start, q.start + q.query.length + 1, "@$handle ")
                selection = TextRange(q.start + handle.length + 2)
            }
        }
    }

    val shortcode = EmojiSearch.activeShortcode(textState.text.toString(), textState.selection.end)
    val emojiMatches = remember(shortcode?.query, customEmojis) {
        val q = shortcode?.query ?: return@remember emptyList()
        val custom = customEmojis
            .filter { it.name.lowercase().contains(q) }
            .map { EmojiSuggestion(":${it.name}:", ":${it.name}:", url = it.url) }
        val unicode = EmojiSearch.search(q, EMOJI_SUGGESTION_LIMIT)
            .map { EmojiSuggestion(":${it.name}:", it.char, char = it.char) }
        (custom + unicode).take(EMOJI_SUGGESTION_LIMIT)
    }

    val pickEmoji: (EmojiSuggestion) -> Unit = { suggestion ->
        val q = shortcode
        if (q != null) {
            val caret = textState.selection.end
            textState.edit {
                replace(q.start, caret, "${suggestion.insert} ")
                selection = TextRange(q.start + suggestion.insert.length + 1)
            }
        }
    }

    val uploads by drafts.uploads.collectAsState()
    val draftError by drafts.error.collectAsState()
    val visibleUploads = uploads.filter { it.key != autoSendVoiceKey && !it.detached }

    LaunchedEffect(autoSendVoiceKey, uploads) {
        val key = autoSendVoiceKey ?: return@LaunchedEffect
        val upload = uploads.firstOrNull { it.key == key } ?: return@LaunchedEffect
        if (upload.error != null) {
            autoSendVoiceKey = null
            drafts.remove(key)
            recordingError = upload.error
            return@LaunchedEffect
        }
        if (upload.settled) {
            autoSendVoiceKey = null
            drafts.remove(key)
            onSend(
                "",
                listOfNotNull(upload.attachment?.id, upload.sealed?.thumb?.attachmentId),
                listOfNotNull(upload.sealed),
                listOfNotNull(upload.attachment),
                null,
            )
        }
    }

    val filePicker = rememberLauncherForActivityResult(
        ActivityResultContracts.GetMultipleContents(),
    ) { uris ->
        if (uris.isNotEmpty()) drafts.add(uris, channelId)
    }

    fun launchCamera() {
        if (channelId == null) return
        val uri = runCatching {
            val directory = java.io.File(context.cacheDir, "camera").apply { mkdirs() }
            val file = java.io.File(directory, "photo-${java.util.UUID.randomUUID()}.jpg")
            FileProvider.getUriForFile(context, "${context.packageName}.fileprovider", file)
        }.getOrNull() ?: run {
            recordingError = "Could not prepare the camera"
            return
        }
        pendingCameraUri = uri
        if (ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) {
            cameraLauncher.launch(uri)
        } else {
            cameraPermissionLauncher.launch(Manifest.permission.CAMERA)
        }
    }

    val liveIsEditing by rememberUpdatedState(isEditing)
    LaunchedEffect(channelId) {
        snapshotFlow { textState.text.toString() }
            .drop(1)
            .collect { text ->
                if (suppressNextTyping) {
                    suppressNextTyping = false
                    return@collect
                }
                if (liveIsEditing) return@collect
                val now = System.currentTimeMillis()
                if (text.isNotEmpty() && now - lastTypingSent > TYPING_THROTTLE_MS) {
                    lastTypingSent = now
                    onTyping()
                }
                if (channelId != null) textDrafts.save(channelId, text.trim())
            }
    }

    val contentListener = remember(drafts) {
        object : ReceiveContentListener {
            override fun onReceive(transferableContent: TransferableContent): TransferableContent? {
                if (!transferableContent.hasMediaType(MediaType.Image)) return transferableContent
                val received = mutableListOf<Uri>()
                val remaining = transferableContent.consume { item ->
                    val uri = item.uri
                    if (uri == null) false else { received.add(uri); true }
                }
                if (received.isNotEmpty()) drafts.add(received, channelId)
                return remaining
            }
        }
    }

    val lifecycleOwner = LocalLifecycleOwner.current
    DisposableEffect(lifecycleOwner) {
        val observer = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_STOP) voiceState.forceCancel()
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose { lifecycleOwner.lifecycle.removeObserver(observer) }
    }

    if (channelId != null) {
        DisposableEffect(channelId) {
            onDispose {
                val content = (if (liveIsEditing) savedComposeDraft.orEmpty() else textState.text.toString()).trim()
                if (content.isEmpty()) textDrafts.clear(channelId)
                else textDrafts.saveNow(channelId, content)
                voiceState.forceCancel()
                voiceRecorder.cancel()
                pendingCameraUri?.let { uri ->
                    runCatching { context.contentResolver.delete(uri, null, null) }
                }
                drafts.clear()
            }
        }
    }

    Column {
        if (matches.isNotEmpty()) {
            MentionSuggestions(matches = matches, onPick = pickMention)
        }
        if (shortcode != null && emojiMatches.isNotEmpty()) {
            EmojiSuggestions(
                query = shortcode.query,
                matches = emojiMatches,
                onPick = pickEmoji,
            )
        }
        if (channelId != null && !isEditing) {
            ComposerAttachments(
                uploads = visibleUploads,
                onRemove = drafts::remove,
                onEditImage = { upload ->
                    val uri = upload.previewUri ?: return@ComposerAttachments
                    editingUploadKey = upload.key
                    editStagedImageLauncher.launch(uri)
                },
            )
            autoSendVoiceKey?.let { key ->
                val pending = uploads.firstOrNull { it.key == key }
                if (pending != null && !pending.settled) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 12.dp, vertical = 4.dp),
                    ) {
                        LinearProgressIndicator(
                            progress = { pending.progress },
                            color = c.primary,
                            trackColor = c.surface1,
                            modifier = Modifier.width(64.dp).height(3.dp),
                        )
                        Spacer(Modifier.width(8.dp))
                        Text(AppStrings.get(context, R.string.catalog_sending_voice_message_a48b5648), color = c.inkSecondary, fontSize = 12.sp)
                    }
                }
            }
            draftError?.let {
                Text(
                    it,
                    color = c.danger,
                    fontSize = 12.sp,
                    modifier = Modifier
                        .padding(horizontal = 12.dp, vertical = 4.dp)
                    .clickable { drafts.dismissError() },
                )
            }
            recordingError?.let {
                Text(
                    it,
                    color = c.danger,
                    fontSize = 12.sp,
                    modifier = Modifier
                        .padding(horizontal = 12.dp, vertical = 4.dp)
                        .clickable { recordingError = null },
                )
            }
            recordingHint?.let {
                Text(
                    it,
                    color = c.inkSecondary,
                    fontSize = 13.sp,
                    modifier = Modifier
                        .padding(vertical = 2.dp)
                        .align(Alignment.CenterHorizontally)
                        .background(c.surface4, RoundedCornerShape(OrangRadius.xl2))
                        .padding(horizontal = 12.dp, vertical = 6.dp),
                )
            }
        }

    val ready = visibleUploads.flatMap { upload ->
        listOfNotNull(upload.attachment?.id, upload.sealed?.thumb?.attachmentId)
    }
    val enabled = if (isEditing) {
        !editSaving && (textState.text.isNotBlank() || editingMessage?.attachments?.isNotEmpty() == true)
    } else {
        (textState.text.isNotBlank() || visibleUploads.isNotEmpty() || allowEmpty) &&
            visibleUploads.none { it.error != null }
    }
    val sendDraft: () -> Unit = {
        val content = textState.text.toString().trim()
        val editTarget = editingMessage
        if (editTarget != null) {
            if (!editSaving && (content.isNotEmpty() || editTarget.attachments.isNotEmpty())) {
                onSaveEdit(editTarget, content)
            }
        } else {
            val kind = findPastedTokenKind(content)
            if (kind != null && content != acknowledgedTokenContent) {
                tokenWarning = kind
            } else {
                if (visibleUploads.any { !it.settled }) {
                    onSend(
                        content,
                        emptyList(),
                        emptyList(),
                        visibleUploads.map { it.placeholder() },
                        drafts.detach(visibleUploads.map { it.key }),
                    )
                } else {
                    onSend(
                        content,
                        ready,
                        visibleUploads.mapNotNull { it.sealed },
                        visibleUploads.mapNotNull { it.attachment },
                        null,
                    )
                    visibleUploads.forEach { drafts.remove(it.key) }
                }
                lastTypingSent = 0L
                textState.setTextAndPlaceCursorAtEnd("")
                drafts.dismissError()
                channelId?.let { textDrafts.clear(it) }
                resetKeyboard()
            }
        }
    }

    val draftLength = textState.text.length
    if (draftLength >= MESSAGE_LENGTH_WARNING_THRESHOLD) {
        val atLimit = draftLength >= MESSAGE_MAX_LENGTH
        Text(
            "$draftLength/$MESSAGE_MAX_LENGTH",
            color = if (atLimit) c.danger else c.inkMuted,
            fontSize = 12.sp,
            fontWeight = if (atLimit) FontWeight.SemiBold else FontWeight.Normal,
            modifier = Modifier
                .align(Alignment.End)
                .padding(horizontal = 16.dp, vertical = 2.dp),
        )
    }

    val currentDraftText = textState.text.toString()
    val calcResult = remember(currentDraftText) { OrangCalc.evaluate(currentDraftText) }
        ?.takeIf { "${it.expression}=${it.formatted}" != dismissedCalcKey }
    val detectedInsta = remember(currentDraftText) { detectInstagramUrl(currentDraftText) }
        ?.takeIf { it != dismissedInstaUrl }
    val largeUploadKeys = visibleUploads
        .filter { it.ephemeral || it.size > AttachmentUploader.MAX_LOCAL_ATTACHMENT || it.attachment?.expiresAt != null }
        .joinToString(",") { it.key }
    val showOrangMove = largeUploadKeys.isNotEmpty() && largeUploadKeys != dismissedMoveKey
    val showOrangMate = remember(currentDraftText) { detectChessContent(currentDraftText) } &&
        currentDraftText != dismissedMateText

    if (calcResult != null || detectedInsta != null || showOrangMove || showOrangMate) {
        ComposerAssistantBar(
            calcResult = calcResult,
            instagramUrl = detectedInsta,
            hasLargeTransfer = showOrangMove,
            hasChess = showOrangMate,
            instaBusy = instaBusy,
            instaError = instaError,
            onInsertCalc = { result ->
                val raw = textState.text.toString()
                if (result.startIndex in 0..raw.length && result.endIndex in result.startIndex..raw.length) {
                    textState.edit {
                        replace(result.startIndex, result.endIndex, result.formatted)
                        selection = TextRange(result.startIndex + result.formatted.length)
                    }
                } else {
                    textState.setTextAndPlaceCursorAtEnd(result.formatted)
                }
                dismissedCalcKey = null
            },
            onDismissCalc = {
                calcResult?.let { dismissedCalcKey = "${it.expression}=${it.formatted}" }
            },
            onConvertInstagram = { igUrl ->
                assistantVm.convertInstagram(igUrl) { outcome ->
                    when (outcome) {
                        is InstaDownloadOutcome.Attached -> {
                            val remaining = textState.text.toString().replace(igUrl, "").trim()
                            onSend(remaining, listOf(outcome.attachment.id), emptyList(), listOf(outcome.attachment), null)
                            textState.setTextAndPlaceCursorAtEnd("")
                            channelId?.let { textDrafts.clear(it) }
                            dismissedInstaUrl = null
                        }
                        is InstaDownloadOutcome.DownloadedFile -> {
                            val remaining = textState.text.toString().replace(igUrl, "").trim()
                            textState.setTextAndPlaceCursorAtEnd(remaining)
                            drafts.add(listOf(outcome.uri), channelId, temporaryUris = setOf(outcome.uri))
                            dismissedInstaUrl = null
                        }
                        is InstaDownloadOutcome.CleanedUrl -> {
                            val updated = textState.text.toString().replace(igUrl, outcome.cleanUrl)
                            textState.setTextAndPlaceCursorAtEnd(updated)
                            dismissedInstaUrl = outcome.cleanUrl
                        }
                    }
                }
            },
            onDismissInstagram = {
                assistantVm.clearInstaError()
                dismissedInstaUrl = detectedInsta
            },
            onDismissOrangMove = { dismissedMoveKey = largeUploadKeys },
            onDismissOrangMate = { dismissedMateText = currentDraftText },
        )
    }

    val composerCardShape = RoundedCornerShape(22.dp)
    val showBanner = editingMessage != null || replyTo != null
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 10.dp, vertical = 8.dp)
            .clip(composerCardShape)
            .background(c.surface3)
            .border(
                1.dp,
                if (editError != null) c.danger else c.border,
                composerCardShape,
            ),
    ) {
        if (showBanner) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(c.surface4.copy(alpha = 0.5f))
                    .then(
                        if (replyTo != null && editingMessage == null) {
                            Modifier.clickable { onJumpToMessage(replyTo.id) }
                        } else {
                            Modifier
                        },
                    )
                    .padding(start = 14.dp, end = 10.dp, top = 8.dp, bottom = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                if (editingMessage != null) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = "Editing Message",
                            color = c.inkSecondary,
                            fontSize = 13.sp,
                            fontWeight = FontWeight.Medium,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        editError?.let { err ->
                            Text(
                                text = err,
                                color = c.danger,
                                fontSize = 11.sp,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                } else if (replyTo != null) {
                    Icon(
                        Icons.AutoMirrored.Filled.Reply,
                        contentDescription = null,
                        tint = c.primary,
                        modifier = Modifier.size(15.dp),
                    )
                    Spacer(Modifier.width(6.dp))
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = "Replying to ${replyAuthorName ?: replyTo.author.displayName}",
                            color = c.inkSecondary,
                            fontSize = 13.sp,
                            fontWeight = FontWeight.Medium,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        val snippet = replyTo.content.replace("\n", " ").trim()
                        if (snippet.isNotEmpty()) {
                            Text(
                                text = snippet,
                                color = c.inkMuted,
                                fontSize = 11.sp,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                }
                Spacer(Modifier.width(8.dp))
                Box(
                    modifier = Modifier
                        .size(22.dp)
                        .clip(CircleShape)
                        .background(c.inkMuted.copy(alpha = 0.25f))
                        .clickable(enabled = editingMessage == null || !editSaving) {
                            if (editingMessage != null) onCancelEdit() else onCancelReply()
                        },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        Icons.Default.Close,
                        contentDescription = if (editingMessage != null) "Cancel edit" else AppStrings.get(context, R.string.catalog_cancel_reply_bd62d2dd),
                        tint = c.ink,
                        modifier = Modifier.size(14.dp),
                    )
                }
            }
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(1.dp)
                    .background(c.border.copy(alpha = 0.55f)),
            )
        }

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 6.dp, vertical = 5.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            if (channelId != null && !isEditing) {
                Box(
                    modifier = Modifier
                        .size(36.dp)
                        .clip(CircleShape)
                        .clickable {
                            if (mediaDrawerOpen) {
                                mediaDrawerOpen = false
                                holdPickerSpace = true
                                focusRequester.requestFocus()
                                keyboard?.show()
                            } else {
                                pickerOpen = false
                                mediaDrawerOpen = true
                                keyboard?.hide()
                            }
                        },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        if (mediaDrawerOpen) Icons.Default.Close else Icons.Default.Add,
                        contentDescription = AppStrings.get(context, R.string.catalog_attach_files_137135db),
                        tint = c.inkSecondary,
                        modifier = Modifier.size(22.dp),
                    )
                }
            } else {
                Spacer(Modifier.width(6.dp))
            }

            Box(
                modifier = Modifier
                    .weight(1f)
                    .heightIn(min = 38.dp, max = 132.dp)
                    .verticalScroll(rememberScrollState())
                    .padding(horizontal = 6.dp, vertical = 8.dp),
                contentAlignment = Alignment.CenterStart,
            ) {
                val recording = voiceState.phase.isRecording
                val composerStyle = TextStyle(color = c.ink, fontSize = 15.sp)
                // Keep BasicTextField mounted (invisible + readOnly) while recording so
                // Android does not tear down the IME InputConnection and close the keyboard.
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .alpha(if (recording) 0f else 1f),
                ) {
                    if (textState.text.isEmpty()) {
                        BasicText(
                            if (isEditing) "Edit message" else "Message",
                            style = composerStyle.copy(color = c.inkMuted),
                        )
                    }
                    val draftText = textState.text.toString()
                    BasicText(
                        text = remember(draftText, customEmojis) {
                            highlightEmoji(draftText, c.primary, customEmojis)
                        },
                        style = composerStyle,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    BasicTextField(
                        state = textState,
                        readOnly = recording || editSaving,
                        textStyle = composerStyle.copy(color = Color.Transparent),
                        cursorBrush = SolidColor(if (recording) Color.Transparent else c.primary),
                        lineLimits = TextFieldLineLimits.MultiLine(),
                        inputTransformation = InputTransformation.maxLength(MESSAGE_MAX_LENGTH),
                        keyboardOptions = KeyboardOptions(
                            capitalization = KeyboardCapitalization.Sentences,
                            keyboardType = KeyboardType.Text,
                        ),
                        modifier = Modifier
                            .focusRequester(focusRequester)
                            .onFocusChanged {
                                if (it.isFocused && (pickerOpen || mediaDrawerOpen)) {
                                    pickerOpen = false
                                    mediaDrawerOpen = false
                                    holdPickerSpace = true
                                }
                            }
                            .fillMaxWidth()
                            .then(
                                if (channelId != null && !isEditing) Modifier.contentReceiver(contentListener)
                                else Modifier,
                            ),
                    )
                }
                if (recording) {
                    VoiceRecordingStrip(state = voiceState, colors = voiceColors)
                }
            }

            if (!voiceState.phase.isRecording) {
                Box(
                    modifier = Modifier
                        .size(36.dp)
                        .clip(CircleShape)
                        .clickable {
                            if (pickerOpen) {
                                pickerOpen = false
                                holdPickerSpace = true
                                focusRequester.requestFocus()
                                keyboard?.show()
                            } else {
                                mediaDrawerOpen = false
                                pickerOpen = true
                                keyboard?.hide()
                            }
                        },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        if (pickerOpen) Icons.Default.Keyboard else Icons.Default.EmojiEmotions,
                        contentDescription = AppStrings.get(context, R.string.catalog_add_emoji_or_gif_1d91d61d),
                        tint = c.inkMuted,
                        modifier = Modifier.size(21.dp),
                    )
                }
            }

            if (channelId != null && !isEditing) {
                if (voiceState.phase == VoicePhase.RecordingLocked) {
                    VoiceDeleteButton(
                        onClick = voiceState::cancelFromLock,
                        colors = voiceColors,
                    )
                } else {
                    VoiceMicButton(
                        state = voiceState,
                        canStart = canStartMic,
                        onTapTooShort = { recordingHint = AppStrings.get(context, R.string.catalog_hold_the_mic_to_record_then_let_48d81b83) },
                        colors = voiceColors,
                    )
                }
            }
            Spacer(Modifier.width(4.dp))
            val sendingVoice = !isEditing && voiceState.phase == VoicePhase.RecordingLocked
            val sendEnabled = when {
                isEditing -> enabled
                sendingVoice -> true
                voiceState.phase.isRecording -> false
                else -> enabled
            }
            val sendShape = if (isEditing) RoundedCornerShape(12.dp) else CircleShape
            Box(
                modifier = Modifier
                    .size(38.dp)
                    .clip(sendShape)
                    .background(if (sendEnabled) c.primary else c.surface4)
                    .clickable(enabled = sendEnabled) {
                        if (sendingVoice) voiceState.sendFromLock() else sendDraft()
                    },
                contentAlignment = Alignment.Center,
            ) {
                if (editSaving) {
                    CircularProgressIndicator(
                        color = c.inkOnPrimary,
                        strokeWidth = 2.dp,
                        modifier = Modifier.size(18.dp),
                    )
                } else {
                    Icon(
                        Icons.AutoMirrored.Filled.Send,
                        contentDescription = if (isEditing) "Save edit" else submitLabel ?: "Send",
                        tint = if (sendEnabled) c.inkOnPrimary else c.inkMuted,
                        modifier = Modifier.size(19.dp),
                    )
                }
            }
        }
    }

    tokenWarning?.let { kind ->
        OrangDialog(
            onDismiss = { tokenWarning = null },
            title = if (kind == PastedTokenKind.LOGIN) {
                "That looks like a login token"
            } else {
                "That looks like a bot token"
            },
        ) {
            Text(
                if (kind == PastedTokenKind.LOGIN) {
                    "A login token lets anyone who has it sign into an OrangChat " +
                        "account. Sending it would hand that account to everyone who can " +
                        "read this conversation."
                } else {
                    "A bot token is the password for a bot account: anyone with it can " +
                        "sign in as the bot, post in its servers and read its " +
                        "conversations. Sending it would hand that control to everyone " +
                        "who can read this conversation."
                },
                color = c.inkSecondary,
                fontSize = 14.sp,
            )
            Spacer(Modifier.height(16.dp))
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                OrangButton(
                    text = AppStrings.get(context, R.string.catalog_send_anyway_911263fe),
                    onClick = {
                        acknowledgedTokenContent = textState.text.toString().trim()
                        tokenWarning = null
                        sendDraft()
                    },
                    variant = ButtonVariant.Danger,
                    modifier = Modifier.fillMaxWidth(),
                )
                OrangButton(
                    text = "Cancel",
                    onClick = { tokenWarning = null },
                    variant = ButtonVariant.Secondary,
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        }
    }

    val drawerOpen = pickerOpen || mediaDrawerOpen
    if (drawerOpen || holdPickerSpace) {
        Spacer(
            Modifier.layout { measurable, _ ->
                val target = if (drawerOpen) 0 else imeTargetInsets.getBottom(this)
                val reserve = if (target > 0) target else keyboardHeight
                val height = (reserve - maxOf(ime.getBottom(this), navInsets.getBottom(this))).coerceAtLeast(0)
                val placeable = measurable.measure(Constraints.fixed(0, height))
                layout(0, height) { placeable.place(0, 0) }
            },
        )
    }
    val collapsedDrawerHeight = with(density) { (keyboardHeight - navBottom).coerceAtLeast(0).toDp() }
    val picker: ChatOverlay = {
        ExpressionPickerPanel(
            collapsedHeight = collapsedDrawerHeight,
            maxHeight = maxHeight,
            modifier = Modifier.align(Alignment.BottomCenter),
            onDismiss = { pickerOpen = false },
            gifsEnabled = channelId != null && !isEditing,
            customGroups = emojiGroups,
            onEmoji = { emoji ->
                textState.edit { append(emoji) }
            },
            onGif = { url ->
                if (url.startsWith("file:")) {
                    val keys = drafts.add(listOf(Uri.parse(url)), channelId)
                    if (keys.isNotEmpty()) {
                        val placeholders = drafts.uploads.value.filter { it.key in keys }.map { it.placeholder() }
                        onSend("", emptyList(), emptyList(), placeholders, drafts.detach(keys))
                    }
                } else {
                    onSend(url, emptyList(), emptyList(), emptyList(), null)
                }
            },
            onBackspace = {
                val caret = textState.selection.end
                val start = deleteStart(textState.text.toString(), caret)
                if (start < caret) {
                    textState.edit {
                        replace(start, caret, "")
                        selection = TextRange(start)
                    }
                }
            },
        )
    }
    val mediaDrawer: ChatOverlay = {
        MediaPickerDrawer(
            collapsedHeight = collapsedDrawerHeight,
            maxHeight = maxHeight,
            selectedCount = visibleUploads.size,
            onAttachUris = { uris, temporaryUris ->
                if (uris.isNotEmpty()) {
                    drafts.add(uris, channelId, temporaryUris = temporaryUris)
                }
                mediaDrawerOpen = false
            },
            onOpenCamera = {
                mediaDrawerOpen = false
                launchCamera()
            },
            onOpenNativeFiles = {
                mediaDrawerOpen = false
                filePicker.launch("*/*")
            },
            onDismiss = { mediaDrawerOpen = false },
            modifier = Modifier.align(Alignment.BottomCenter),
        )
    }
    if (overlay != null) {
        SideEffect {
            overlay.value = when {
                pickerOpen -> picker
                mediaDrawerOpen -> mediaDrawer
                else -> null
            }
        }
        DisposableEffect(Unit) { onDispose { overlay.value = null } }
    }
    }
}

private val TRAILING_EMOJI = Regex("(<a?:[a-zA-Z0-9_]+:[^>\\s]+>|:[a-z0-9_+-]+:)$", RegexOption.IGNORE_CASE)

private fun deleteStart(text: String, caret: Int): Int {
    if (caret <= 0 || caret > text.length) return caret
    val head = text.substring(0, caret)
    TRAILING_EMOJI.find(head)?.let { return it.range.first }
    val breaks = BreakIterator.getCharacterInstance()
    breaks.setText(head)
    val previous = breaks.preceding(caret)
    return if (previous == BreakIterator.DONE) 0 else previous
}

private const val MENTION_LIMIT = 8

private const val EMOJI_SUGGESTION_LIMIT = 8

data class EmojiSuggestion(
    val label: String,
    val insert: String,
    val url: String? = null,
    val char: String? = null,
)

@Composable
private fun EmojiSuggestions(
    query: String,
    matches: List<EmojiSuggestion>,
    onPick: (EmojiSuggestion) -> Unit,
) {
    val c = OrangTheme.colors
    val context = LocalContext.current
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 8.dp, vertical = 4.dp)
            .background(c.surface3, RoundedCornerShape(OrangRadius.lg))
            .border(1.dp, c.border, RoundedCornerShape(OrangRadius.lg))
            .padding(4.dp),
    ) {
        Text(
            AppStrings.get(context, R.string.catalog_emoji_matching_1_s_2d947ad2, ":$query"),
            color = c.inkMuted,
            fontSize = 11.sp,
            fontWeight = FontWeight.SemiBold,
            modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp),
        )
        matches.forEach { suggestion ->
            Row(
                verticalAlignment = Alignment.CenterVertically,
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(OrangRadius.md))
                    .clickable { onPick(suggestion) }
                    .padding(horizontal = 8.dp, vertical = 6.dp),
            ) {
                if (suggestion.url != null) {
                    AsyncImage(
                        model = absoluteUrl(suggestion.url),
                        contentDescription = suggestion.label,
                        modifier = Modifier.size(22.dp),
                    )
                } else {
                    Text(suggestion.char.orEmpty(), fontSize = 18.sp)
                }
                Spacer(Modifier.width(10.dp))
                Text(
                    suggestion.label,
                    color = c.ink,
                    fontSize = 14.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

private enum class PastedTokenKind { LOGIN, BOT }

private fun findPastedTokenKind(text: String): PastedTokenKind? {
    val login = Regex(
        "\\b[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}\\b",
        RegexOption.IGNORE_CASE,
    )
    if (login.containsMatchIn(text)) return PastedTokenKind.LOGIN
    val bot = Regex("\\b[A-Za-z0-9_-]{6,24}\\.[A-Za-z0-9_-]{32,80}\\b")
    if (bot.containsMatchIn(text)) return PastedTokenKind.BOT
    return null
}

@Composable
private fun MentionSuggestions(
    matches: List<ServerMember>,
    onPick: (ServerMember) -> Unit,
) {
    val c = OrangTheme.colors
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 8.dp, vertical = 4.dp)
            .background(c.surface3, RoundedCornerShape(OrangRadius.lg))
            .border(1.dp, c.border, RoundedCornerShape(OrangRadius.lg))
            .padding(4.dp),
    ) {
        matches.forEach { m ->
            Row(
                verticalAlignment = Alignment.CenterVertically,
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(OrangRadius.md))
                    .clickable { onPick(m) }
                    .padding(horizontal = 8.dp, vertical = 6.dp),
            ) {
                Avatar(user = m.user, size = 24.dp)
                Spacer(Modifier.width(8.dp))
                Text(
                    m.nickname ?: m.user.displayName,
                    color = c.ink,
                    fontSize = 14.sp,
                    fontWeight = FontWeight.Medium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Spacer(Modifier.width(6.dp))
                Text(
                    "@${m.user.username}",
                    color = c.inkMuted,
                    fontSize = 12.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}