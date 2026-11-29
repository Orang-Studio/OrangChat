package lt.oranges.orangchat.feature.home

import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.animate
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.awaitLongPressOrCancellation
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.Logout
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Chat
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.NotificationsActive
import androidx.compose.material.icons.filled.NotificationsOff
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupPositionProvider
import androidx.compose.ui.zIndex
import coil.compose.AsyncImage
import kotlinx.coroutines.launch
import lt.oranges.orangchat.R
import lt.oranges.orangchat.data.model.Server
import lt.oranges.orangchat.data.model.UnreadState
import lt.oranges.orangchat.feature.unread.MentionBadge
import lt.oranges.orangchat.feature.unread.UnreadDot
import lt.oranges.orangchat.feature.unread.hasUnreadInServer
import lt.oranges.orangchat.feature.unread.mentionsForServer
import lt.oranges.orangchat.feature.unread.unreadDmCount
import lt.oranges.orangchat.notifications.MuteDuration
import lt.oranges.orangchat.notifications.isActiveMute
import lt.oranges.orangchat.ui.components.ConfirmDialog
import lt.oranges.orangchat.ui.components.OrangDropdownMenu
import lt.oranges.orangchat.ui.components.Text
import lt.oranges.orangchat.ui.components.muteDurationItems
import lt.oranges.orangchat.ui.theme.OrangRadius
import lt.oranges.orangchat.ui.theme.OrangTheme
import lt.oranges.orangchat.util.AppStrings
import lt.oranges.orangchat.util.absoluteUrl
import kotlin.math.abs

@Composable
fun ServerRail(
    servers: List<Server>,
    selectedServerId: String?,
    homeSelected: Boolean,
    onHome: () -> Unit,
    onSelectServer: (String) -> Unit,
    onAddServer: () -> Unit,
    modifier: Modifier = Modifier,
    selfId: String? = null,
    unreads: Map<String, UnreadState> = emptyMap(),
    mutes: Map<String, Long> = emptyMap(),
    onMute: (String, MuteDuration) -> Unit = { _, _ -> },
    onUnmute: (String) -> Unit = {},
    onMarkRead: (String) -> Unit = {},
    onReorder: (List<String>) -> Unit = {},
    onLeave: (String) -> Unit = {},
) {
        val context = LocalContext.current
    val c = OrangTheme.colors
    val haptics = LocalHapticFeedback.current
    val scope = rememberCoroutineScope()
    val listState = rememberLazyListState()
    var menuFor by remember { mutableStateOf<String?>(null) }
    var muteMenuFor by remember { mutableStateOf<String?>(null) }
    var confirmLeave by remember { mutableStateOf<Server?>(null) }
    var draggingId by remember { mutableStateOf<String?>(null) }
    var dragOffset by remember { mutableFloatStateOf(0f) }
    var order by remember { mutableStateOf(servers) }
    val shown = if (draggingId != null) order else servers
    val latestServers by rememberUpdatedState(servers)
    val latestOnReorder by rememberUpdatedState(onReorder)

    BackHandler(enabled = menuFor != null) { menuFor = null }

    Column(
        modifier = modifier
            .fillMaxHeight()
            .width(72.dp)
            .background(c.surface0)
            .padding(vertical = 12.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Box {
            RailButton(selected = homeSelected, onClick = onHome) {
                Icon(Icons.Default.Chat, contentDescription = AppStrings.get(context, R.string.catalog_direct_messages_e7596a09), tint = it)
            }
            MentionBadge(
                count = unreads.unreadDmCount(),
                modifier = Modifier.align(Alignment.TopEnd),
            )
        }
        Box(
            modifier = Modifier
                .width(32.dp)
                .padding(vertical = 2.dp)
                .background(c.border, RoundedCornerShape(1.dp))
                .size(width = 32.dp, height = 2.dp),
        )
        LazyColumn(
            state = listState,
            verticalArrangement = Arrangement.spacedBy(10.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            modifier = Modifier
                .weight(1f, fill = false)
                .pointerInput(Unit) {
                    awaitEachGesture {
                        val down = awaitFirstDown(requireUnconsumed = false)
                        val serverIds = latestServers.mapTo(HashSet()) { it.id }
                        val held = listState.layoutInfo.visibleItemsInfo.firstOrNull {
                            it.key in serverIds && down.position.y.toInt() in it.offset until it.offset + it.size
                        }?.key as? String ?: return@awaitEachGesture
                        val longPress = awaitLongPressOrCancellation(down.id) ?: return@awaitEachGesture
                        haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                        menuFor = held
                        var moved = 0f
                        while (true) {
                            val change = awaitPointerEvent(PointerEventPass.Initial)
                                .changes.firstOrNull { it.id == longPress.id } ?: break
                            val dy = change.positionChange().y
                            change.consume()
                            if (!change.pressed) break
                            if (draggingId == null) {
                                moved += dy
                                if (abs(moved) < viewConfiguration.touchSlop) continue
                                menuFor = null
                                order = latestServers
                                draggingId = held
                                dragOffset = moved
                            } else {
                                dragOffset += dy
                            }
                            val items = listState.layoutInfo.visibleItemsInfo
                            val current = items.firstOrNull { it.key == held } ?: continue
                            val center = (current.offset + dragOffset + current.size / 2).toInt()
                            val target = items.firstOrNull {
                                it.key != held && it.key in serverIds && center in it.offset until it.offset + it.size
                            } ?: continue
                            val from = order.indexOfFirst { it.id == held }
                            val to = order.indexOfFirst { it.id == target.key }
                            if (from < 0 || to < 0) continue
                            if (from == listState.firstVisibleItemIndex || to == listState.firstVisibleItemIndex) {
                                val index = listState.firstVisibleItemIndex
                                val offset = listState.firstVisibleItemScrollOffset
                                scope.launch { listState.scrollToItem(index, offset) }
                            }
                            order = order.toMutableList().apply { add(to, removeAt(from)) }
                            dragOffset += current.offset - target.offset
                            haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        }
                        if (draggingId != null) {
                            latestOnReorder(order.map { it.id })
                            scope.launch {
                                animate(dragOffset, 0f) { value, _ -> dragOffset = value }
                                draggingId = null
                            }
                        }
                    }
                },
        ) {
            items(shown, key = { it.id }) { server ->
                val dragging = server.id == draggingId
                Box(
                    modifier = if (dragging) {
                        Modifier
                            .zIndex(1f)
                            .graphicsLayer {
                                translationY = dragOffset
                                scaleX = 1.1f
                                scaleY = 1.1f
                            }
                    } else {
                        Modifier.animateItem()
                    },
                ) {
                    val muted = mutes[server.id].isActiveMute()
                    val unread = unreads.hasUnreadInServer(server.id)
                    ServerIcon(
                        server = server,
                        selected = server.id == selectedServerId && !homeSelected,
                        onClick = { onSelectServer(server.id) },
                    )
                    if (menuFor == server.id) {
                        ServerMenu(
                            server = server,
                            unread = unread || unreads.mentionsForServer(server.id) > 0,
                            muted = muted,
                            canLeave = selfId != null && server.ownerId != selfId,
                            onDismiss = { menuFor = null },
                            onMarkRead = { onMarkRead(server.id) },
                            onMute = { muteMenuFor = server.id },
                            onUnmute = { onUnmute(server.id) },
                            onLeave = { confirmLeave = server },
                        )
                    }
                    if (muted) {
                        Icon(
                            Icons.Default.NotificationsOff,
                            contentDescription = AppStrings.get(context, R.string.catalog_muted_b9e78ced),
                            tint = c.inkMuted,
                            modifier = Modifier.align(Alignment.BottomEnd).size(14.dp),
                        )
                    }
                    if (unread) {
                        UnreadDot(modifier = Modifier.align(Alignment.CenterStart))
                    }
                    MentionBadge(
                        count = unreads.mentionsForServer(server.id),
                        modifier = Modifier.align(Alignment.TopEnd),
                    )
                }
            }
            item(key = "add") {
                RailButton(selected = false, accent = true, onClick = onAddServer) {
                    Icon(Icons.Default.Add, contentDescription = AppStrings.get(context, R.string.catalog_add_a_server_5ee1e413), tint = it)
                }
            }
        }
    }

    OrangDropdownMenu(
        expanded = muteMenuFor != null,
        onDismiss = { muteMenuFor = null },
        items = muteDurationItems(context) { duration -> muteMenuFor?.let { onMute(it, duration) } },
    )
    confirmLeave?.let { server ->
        ConfirmDialog(
            onDismiss = { confirmLeave = null },
            onConfirm = { confirmLeave = null; onLeave(server.id) },
            title = "Leave ${server.name}?",
            message = "You will stop receiving its messages. You can rejoin with an invite.",
            confirmText = "Leave",
            destructive = true,
        )
    }
}

private class BesideAnchor(private val gap: Int) : PopupPositionProvider {
    override fun calculatePosition(
        anchorBounds: IntRect,
        windowSize: IntSize,
        layoutDirection: LayoutDirection,
        popupContentSize: IntSize,
    ) = IntOffset(
        anchorBounds.right + gap,
        anchorBounds.top.coerceAtMost(windowSize.height - popupContentSize.height).coerceAtLeast(0),
    )
}

@Composable
private fun ServerMenu(
    server: Server,
    unread: Boolean,
    muted: Boolean,
    canLeave: Boolean,
    onDismiss: () -> Unit,
    onMarkRead: () -> Unit,
    onMute: () -> Unit,
    onUnmute: () -> Unit,
    onLeave: () -> Unit,
) {
    val context = LocalContext.current
    val c = OrangTheme.colors
    val gap = with(LocalDensity.current) { 12.dp.roundToPx() }
    Popup(
        popupPositionProvider = remember(gap) { BesideAnchor(gap) },
        onDismissRequest = onDismiss,
    ) {
        Column(
            modifier = Modifier
                .widthIn(min = 220.dp, max = 300.dp)
                .width(IntrinsicSize.Max)
                .shadow(12.dp, RoundedCornerShape(OrangRadius.xl3))
                .clip(RoundedCornerShape(OrangRadius.xl3))
                .background(c.surface3)
                .border(1.dp, c.border, RoundedCornerShape(OrangRadius.xl3)),
        ) {
            Text(
                text = server.name,
                color = c.ink,
                fontWeight = FontWeight.Bold,
                fontSize = 16.sp,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.padding(horizontal = 16.dp, vertical = 14.dp),
            )
            Box(Modifier.fillMaxWidth().height(1.dp).background(c.border))
            ServerMenuRow(AppStrings.get(context, R.string.catalog_mark_as_read_c1ee860b), Icons.Default.Check, enabled = unread) {
                onDismiss(); onMarkRead()
            }
            if (muted) {
                ServerMenuRow(AppStrings.get(context, R.string.catalog_unmute_server_b4a70262), Icons.Default.NotificationsActive) {
                    onDismiss(); onUnmute()
                }
            } else {
                ServerMenuRow(AppStrings.get(context, R.string.catalog_mute_server_b02c984e), Icons.Default.NotificationsOff) {
                    onDismiss(); onMute()
                }
            }
            if (canLeave) {
                Box(Modifier.fillMaxWidth().height(1.dp).background(c.border))
                ServerMenuRow(
                    AppStrings.get(context, R.string.catalog_leave_server_da6fea13),
                    Icons.AutoMirrored.Filled.Logout,
                    destructive = true,
                ) { onDismiss(); onLeave() }
            }
        }
    }
}

@Composable
private fun ServerMenuRow(
    label: String,
    icon: ImageVector,
    enabled: Boolean = true,
    destructive: Boolean = false,
    onClick: () -> Unit,
) {
    val c = OrangTheme.colors
    val tint = when {
        !enabled -> c.inkMuted
        destructive -> c.danger
        else -> c.ink
    }
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(enabled = enabled, onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(icon, contentDescription = null, tint = tint, modifier = Modifier.size(20.dp))
        Spacer(Modifier.width(14.dp))
        Text(label, color = tint, fontSize = 15.sp, fontWeight = FontWeight.Medium)
    }
}

@Composable
private fun ServerIcon(
    server: Server,
    selected: Boolean,
    onClick: () -> Unit,
) {
    val c = OrangTheme.colors
    val shape = RoundedCornerShape(if (selected) OrangRadius.md else OrangRadius.squircle)
    Box(contentAlignment = Alignment.Center, modifier = Modifier.size(48.dp)) {
        if (!server.iconUrl.isNullOrBlank()) {
            AsyncImage(
                model = absoluteUrl(server.iconUrl),
                contentDescription = server.name,
                contentScale = ContentScale.Crop,
                modifier = Modifier
                    .size(48.dp)
                    .clip(shape)
                    .clickable(onClick = onClick)
                    .then(if (selected) Modifier.border(2.dp, c.primary, shape) else Modifier),
            )
        } else {
            Box(
                modifier = Modifier
                    .size(48.dp)
                    .clip(shape)
                    .background(if (selected) c.primary else c.surface3)
                    .clickable(onClick = onClick),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = server.name.take(2).uppercase(),
                    color = if (selected) c.inkOnPrimary else c.inkSecondary,
                    fontWeight = FontWeight.SemiBold,
                    fontSize = 15.sp,
                )
            }
        }
    }
}

@Composable
private fun RailButton(
    selected: Boolean,
    accent: Boolean = false,
    onClick: () -> Unit,
    content: @Composable (tint: Color) -> Unit,
) {
    val c = OrangTheme.colors
    val bg = when {
        selected -> c.primary
        accent -> c.surface3
        else -> c.surface3
    }
    val tint = when {
        selected -> c.inkOnPrimary
        accent -> c.success
        else -> c.inkSecondary
    }
    Box(
        modifier = Modifier
            .size(48.dp)
            .clip(CircleShape)
            .background(bg)
            .clickable(onClick = onClick),
        contentAlignment = Alignment.Center,
    ) { content(tint) }
}