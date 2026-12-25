package lt.oranges.orangchat.feature.home

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Remove
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.launch
import lt.oranges.orangchat.data.model.Channel
import lt.oranges.orangchat.data.model.ChannelOverwrite
import lt.oranges.orangchat.data.model.ChannelType
import lt.oranges.orangchat.data.model.OverwriteType
import lt.oranges.orangchat.data.model.PermissionInfo
import lt.oranges.orangchat.data.model.Permissions
import lt.oranges.orangchat.data.model.Role
import lt.oranges.orangchat.data.model.toPermissionBits
import lt.oranges.orangchat.data.remote.PatchChannelRequest
import lt.oranges.orangchat.feature.roles.roleColor
import lt.oranges.orangchat.feature.settings.SettingsToggleRow
import lt.oranges.orangchat.ui.components.ButtonVariant
import lt.oranges.orangchat.ui.components.OrangButton
import lt.oranges.orangchat.ui.components.OrangTextField
import lt.oranges.orangchat.ui.components.OrangUnderlineTabs
import lt.oranges.orangchat.ui.components.RoleIcon
import lt.oranges.orangchat.ui.components.Text
import lt.oranges.orangchat.ui.components.isValidRoleIcon
import lt.oranges.orangchat.ui.theme.OrangTheme

private val TEXT_CHANNEL_PERMISSIONS = listOf(
    PermissionInfo(Permissions.VIEW_CHANNEL, "View Channel", "See this channel and read messages."),
    PermissionInfo(Permissions.SEND_MESSAGES, "Send Messages", "Post messages in this channel."),
    PermissionInfo(Permissions.EMBED_LINKS, "Embed Links", "Show link previews."),
    PermissionInfo(Permissions.ATTACH_FILES, "Attach Files", "Upload images and files."),
    PermissionInfo(Permissions.ADD_REACTIONS, "Add Reactions", "React to messages."),
    PermissionInfo(Permissions.MENTION_EVERYONE, "Mention Everyone", "Use @everyone and @here."),
    PermissionInfo(Permissions.READ_MESSAGE_HISTORY, "Read History", "Read earlier messages."),
    PermissionInfo(Permissions.MANAGE_MESSAGES, "Manage Messages", "Delete and pin messages."),
)

private val VOICE_CHANNEL_PERMISSIONS = listOf(
    PermissionInfo(Permissions.VIEW_CHANNEL, "View Channel", "See this voice channel."),
    PermissionInfo(Permissions.CONNECT, "Connect", "Join this voice channel."),
    PermissionInfo(Permissions.SPEAK, "Speak", "Transmit audio."),
    PermissionInfo(Permissions.VIDEO, "Video", "Turn on camera."),
    PermissionInfo(Permissions.SCREEN_SHARE, "Screen Share", "Share screen."),
    PermissionInfo(Permissions.MUTE_MEMBERS, "Mute Members", "Server-mute others."),
    PermissionInfo(Permissions.DEAFEN_MEMBERS, "Deafen Members", "Server-deafen others."),
    PermissionInfo(Permissions.MOVE_MEMBERS, "Move Members", "Move others between channels."),
)

private fun channelPermissionsFor(type: ChannelType): List<PermissionInfo> = when (type) {
    ChannelType.VOICE -> VOICE_CHANNEL_PERMISSIONS
    ChannelType.CATEGORY -> (TEXT_CHANNEL_PERMISSIONS + VOICE_CHANNEL_PERMISSIONS).distinctBy { it.bit }
    else -> TEXT_CHANNEL_PERMISSIONS
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ChannelSettingsSheet(
    channel: Channel,
    onDismiss: () -> Unit,
    onSave: (PatchChannelRequest) -> Unit,
    roles: List<Role> = emptyList(),
    canManagePermissions: Boolean = false,
    onLoadPermissions: (suspend () -> Result<List<ChannelOverwrite>>)? = null,
    onSavePermission: (suspend (targetId: String, allow: String, deny: String) -> Result<ChannelOverwrite>)? = null,
    onDeletePermission: (suspend (targetId: String) -> Result<Unit>)? = null,
) {
    val c = OrangTheme.colors
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val voice = channel.type == ChannelType.VOICE
    val showPermsTab = canManagePermissions && roles.isNotEmpty() &&
        onLoadPermissions != null && onSavePermission != null
    var tab by remember(channel.id) { mutableIntStateOf(0) }

    var name by remember(channel.id) { mutableStateOf(channel.name.orEmpty()) }
    var topic by remember(channel.id) { mutableStateOf(channel.topic.orEmpty()) }
    var nsfw by remember(channel.id) { mutableStateOf(channel.nsfw) }
    var slowMode by remember(channel.id) { mutableStateOf(channel.rateLimitPerUser.toString()) }
    var userLimit by remember(channel.id) { mutableStateOf(channel.userLimit.toString()) }

    ModalBottomSheet(
        modifier = Modifier.statusBarsPadding(),
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = c.surface3,
        contentColor = c.ink,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp)
                .padding(bottom = 28.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Text("Edit Channel", color = c.ink, fontWeight = FontWeight.Bold, fontSize = 18.sp)

            if (showPermsTab) {
                OrangUnderlineTabs(
                    tabs = listOf("General", "Permissions"),
                    selectedIndex = tab,
                    onSelect = { tab = it },
                )
            }

            if (tab == 1 && showPermsTab) {
                ChannelPermissionsSection(
                    channel = channel,
                    roles = roles,
                    onLoadPermissions = onLoadPermissions!!,
                    onSavePermission = onSavePermission!!,
                    onDeletePermission = onDeletePermission,
                )
            } else {
                OrangTextField(
                    value = name,
                    onValueChange = { name = it },
                    label = "Name",
                    modifier = Modifier.fillMaxWidth(),
                )

                if (voice) {
                    OrangTextField(
                        value = userLimit,
                        onValueChange = { value -> userLimit = value.filter { it.isDigit() } },
                        label = "User limit",
                        hint = "0 for no limit",
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                        modifier = Modifier.fillMaxWidth(),
                    )
                } else {
                    OrangTextField(
                        value = topic,
                        onValueChange = { topic = it },
                        label = "Topic",
                        placeholder = "What is this channel about?",
                        singleLine = false,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    OrangTextField(
                        value = slowMode,
                        onValueChange = { value -> slowMode = value.filter { it.isDigit() } },
                        label = "Slow mode",
                        hint = "Seconds between messages, 0 to turn it off",
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                        modifier = Modifier.fillMaxWidth(),
                    )
                    SettingsToggleRow(
                        label = "Age-restricted",
                        checked = nsfw,
                        onCheckedChange = { nsfw = it },
                        hint = "Members confirm their age before opening this channel.",
                    )
                }

                OrangButton(
                    text = "Save",
                    enabled = name.isNotBlank(),
                    onClick = {
                        onSave(
                            PatchChannelRequest(
                                name = name.trim().takeIf { it != channel.name },
                                topic = if (voice) null else topic.trim().takeIf { it != channel.topic.orEmpty() },
                                nsfw = if (voice) null else nsfw.takeIf { it != channel.nsfw },
                                rateLimitPerUser = if (voice) {
                                    null
                                } else {
                                    slowMode.toIntOrNull()?.takeIf { it != channel.rateLimitPerUser }
                                },
                                userLimit = if (voice) {
                                    userLimit.toIntOrNull()?.takeIf { it != channel.userLimit }
                                } else {
                                    null
                                },
                            ),
                        )
                        onDismiss()
                    },
                    modifier = Modifier.fillMaxWidth(),
                )
            }

            OrangButton(
                text = "Close",
                variant = ButtonVariant.Ghost,
                onClick = onDismiss,
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}

@Composable
private fun ChannelPermissionsSection(
    channel: Channel,
    roles: List<Role>,
    onLoadPermissions: suspend () -> Result<List<ChannelOverwrite>>,
    onSavePermission: suspend (targetId: String, allow: String, deny: String) -> Result<ChannelOverwrite>,
    onDeletePermission: (suspend (targetId: String) -> Result<Unit>)?,
) {
    val c = OrangTheme.colors
    val scope = rememberCoroutineScope()
    val orderedRoles = remember(roles) {
        val everyone = roles.filter { it.position == Permissions.EVERYONE_POSITION }
        val others = roles.filter { it.position != Permissions.EVERYONE_POSITION }
            .sortedByDescending { it.position }
        everyone + others
    }
    val channelPerms = remember(channel.type) { channelPermissionsFor(channel.type) }
    val allChannelBits = remember(channelPerms) {
        channelPerms.fold(0L) { acc, info -> acc or info.bit }
    }

    var selectedRoleId by remember(channel.id, orderedRoles) {
        mutableStateOf(orderedRoles.firstOrNull()?.id.orEmpty())
    }
    var overwrites by remember(channel.id) { mutableStateOf<Map<String, ChannelOverwrite>>(emptyMap()) }
    var loading by remember(channel.id) { mutableStateOf(true) }
    var saving by remember(channel.id) { mutableStateOf(false) }
    var feedback by remember(channel.id) { mutableStateOf<String?>(null) }
    var errorMsg by remember(channel.id) { mutableStateOf<String?>(null) }

    var allowBits by remember(channel.id, selectedRoleId) { mutableLongStateOf(0L) }
    var denyBits by remember(channel.id, selectedRoleId) { mutableLongStateOf(0L) }

    LaunchedEffect(channel.id) {
        loading = true
        errorMsg = null
        onLoadPermissions()
            .onSuccess { list ->
                val byRole = list.filter { it.type == OverwriteType.ROLE }.associateBy { it.targetId }
                overwrites = byRole
                val cur = byRole[selectedRoleId]
                allowBits = cur?.allow?.toPermissionBits() ?: 0L
                denyBits = cur?.deny?.toPermissionBits() ?: 0L
            }
            .onFailure { errorMsg = it.message ?: "Failed to load permissions." }
        loading = false
    }

    LaunchedEffect(selectedRoleId, overwrites) {
        val cur = overwrites[selectedRoleId]
        allowBits = cur?.allow?.toPermissionBits() ?: 0L
        denyBits = cur?.deny?.toPermissionBits() ?: 0L
        feedback = null
    }

    val savedAllow = overwrites[selectedRoleId]?.allow?.toPermissionBits() ?: 0L
    val savedDeny = overwrites[selectedRoleId]?.deny?.toPermissionBits() ?: 0L
    val dirty = allowBits != savedAllow || denyBits != savedDeny

    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Text(
            text = "ROLE",
            color = c.inkMuted,
            fontSize = 11.sp,
            fontFamily = FontFamily.Monospace,
            letterSpacing = 1.2.sp,
        )

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            orderedRoles.forEach { role ->
                val active = role.id == selectedRoleId
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    modifier = Modifier
                        .background(if (active) c.surface1 else c.surface2, RectangleShape)
                        .border(1.dp, if (active) c.ink else c.border, RectangleShape)
                        .clickable { selectedRoleId = role.id }
                        .padding(horizontal = 10.dp, vertical = 7.dp),
                ) {
                    Box(
                        modifier = Modifier
                            .size(8.dp)
                            .background(roleColor(role.color, c.inkMuted), RectangleShape),
                    )
                    if (isValidRoleIcon(role.icon)) {
                        RoleIcon(
                            iconId = role.icon!!,
                            tint = roleColor(role.color, c.inkSecondary),
                            size = 13.dp,
                        )
                    }
                    Text(
                        text = role.name,
                        color = if (active) c.ink else c.inkSecondary,
                        fontSize = 12.sp,
                        fontWeight = if (active) FontWeight.SemiBold else FontWeight.Normal,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }

        if (loading) {
            Box(
                modifier = Modifier.fillMaxWidth().padding(vertical = 20.dp),
                contentAlignment = Alignment.Center,
            ) {
                CircularProgressIndicator(color = c.ink, strokeWidth = 2.dp, modifier = Modifier.size(22.dp))
            }
        } else {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                OrangButton(
                    text = "Turn On",
                    onClick = {
                        allowBits = allChannelBits
                        denyBits = 0L
                    },
                    variant = ButtonVariant.Secondary,
                    modifier = Modifier.weight(1f),
                )
                OrangButton(
                    text = "Turn Off",
                    onClick = {
                        allowBits = 0L
                        denyBits = allChannelBits
                    },
                    variant = ButtonVariant.Secondary,
                    modifier = Modifier.weight(1f),
                )
            }

            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                channelPerms.forEach { info ->
                    val state = when {
                        allowBits and info.bit != 0L -> 1
                        denyBits and info.bit != 0L -> -1
                        else -> 0
                    }
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .background(c.surface1, RectangleShape)
                            .border(1.dp, c.border, RectangleShape)
                            .padding(horizontal = 12.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(info.label, color = c.ink, fontSize = 13.sp, fontWeight = FontWeight.Medium)
                            Text(info.description, color = c.inkMuted, fontSize = 11.sp)
                        }
                        Spacer(Modifier.width(8.dp))
                        Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                            TriStateCell(
                                active = state == -1,
                                activeBg = c.danger,
                                activeInk = c.inkOnPrimary,
                                onClick = {
                                    allowBits = allowBits and info.bit.inv()
                                    denyBits = denyBits or info.bit
                                },
                            ) { tint ->
                                Icon(Icons.Default.Close, contentDescription = "Deny", tint = tint, modifier = Modifier.size(14.dp))
                            }
                            TriStateCell(
                                active = state == 0,
                                activeBg = c.surface3,
                                activeInk = c.ink,
                                onClick = {
                                    allowBits = allowBits and info.bit.inv()
                                    denyBits = denyBits and info.bit.inv()
                                },
                            ) { tint ->
                                Icon(Icons.Default.Remove, contentDescription = "Inherit", tint = tint, modifier = Modifier.size(14.dp))
                            }
                            TriStateCell(
                                active = state == 1,
                                activeBg = c.primary,
                                activeInk = c.inkOnPrimary,
                                onClick = {
                                    denyBits = denyBits and info.bit.inv()
                                    allowBits = allowBits or info.bit
                                },
                            ) { tint ->
                                Icon(Icons.Default.Check, contentDescription = "Allow", tint = tint, modifier = Modifier.size(14.dp))
                            }
                        }
                    }
                }
            }

            errorMsg?.let { Text(it, color = c.danger, fontSize = 12.sp) }
            feedback?.let { Text(it, color = c.inkSecondary, fontSize = 12.sp) }

            OrangButton(
                text = if (saving) "Saving..." else "Save Permissions",
                enabled = !saving && dirty && selectedRoleId.isNotBlank(),
                onClick = {
                    val targetId = selectedRoleId
                    val nextAllow = allowBits
                    val nextDeny = denyBits
                    scope.launch {
                        saving = true
                        errorMsg = null
                        feedback = null
                        if (nextAllow == 0L && nextDeny == 0L && onDeletePermission != null && targetId in overwrites) {
                            onDeletePermission(targetId)
                                .onSuccess {
                                    overwrites = overwrites - targetId
                                    feedback = "Permissions reset."
                                }
                                .onFailure { errorMsg = it.message ?: "Failed to save permissions." }
                        } else {
                            onSavePermission(targetId, nextAllow.toString(), nextDeny.toString())
                                .onSuccess { saved ->
                                    overwrites = overwrites + (targetId to saved)
                                    feedback = "Permissions saved."
                                }
                                .onFailure { errorMsg = it.message ?: "Failed to save permissions." }
                        }
                        saving = false
                    }
                },
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}

@Composable
private fun TriStateCell(
    active: Boolean,
    activeBg: androidx.compose.ui.graphics.Color,
    activeInk: androidx.compose.ui.graphics.Color,
    onClick: () -> Unit,
    icon: @Composable (androidx.compose.ui.graphics.Color) -> Unit,
) {
    val c = OrangTheme.colors
    Box(
        modifier = Modifier
            .size(28.dp)
            .background(if (active) activeBg else c.surface2, RectangleShape)
            .border(1.dp, if (active) c.borderStrong else c.border, RectangleShape)
            .clickable(onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        icon(if (active) activeInk else c.inkMuted)
    }
}