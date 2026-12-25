package lt.oranges.orangchat.feature.home

import android.content.Intent
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Edit
import androidx.compose.material.icons.filled.Folder
import androidx.compose.material.icons.filled.GraphicEq
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material.icons.filled.KeyboardArrowUp
import androidx.compose.material.icons.filled.Tag
import androidx.compose.material.icons.filled.VolumeUp
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil.compose.AsyncImage
import lt.oranges.orangchat.R
import lt.oranges.orangchat.data.model.AFK_TIMEOUT_CHOICES
import lt.oranges.orangchat.data.model.Channel
import lt.oranges.orangchat.data.model.ChannelType
import lt.oranges.orangchat.data.model.CommunityTag
import lt.oranges.orangchat.data.model.Emoji
import lt.oranges.orangchat.data.model.Hierarchy
import lt.oranges.orangchat.data.model.MessageNotificationLevel
import lt.oranges.orangchat.data.model.Permissions
import lt.oranges.orangchat.data.model.Server
import lt.oranges.orangchat.data.model.ServerBan
import lt.oranges.orangchat.data.model.ServerDetail
import lt.oranges.orangchat.data.model.Sound
import lt.oranges.orangchat.data.model.hasPermission
import lt.oranges.orangchat.data.remote.UpdateServerRequest
import lt.oranges.orangchat.data.remote.jsonNullable
import lt.oranges.orangchat.ui.components.Avatar
import lt.oranges.orangchat.ui.components.ButtonSize
import lt.oranges.orangchat.ui.components.ButtonVariant
import lt.oranges.orangchat.ui.components.COMMUNITY_TAG_COLORS
import lt.oranges.orangchat.ui.components.COMMUNITY_TAG_ICONS
import lt.oranges.orangchat.ui.components.CommunityTagBadge
import lt.oranges.orangchat.ui.components.CommunityTagIcon
import lt.oranges.orangchat.ui.components.ConfirmDialog
import lt.oranges.orangchat.ui.components.communityTagColor
import lt.oranges.orangchat.ui.components.communityTagIconSpec
import lt.oranges.orangchat.ui.components.ImageField
import lt.oranges.orangchat.ui.components.OrangButton
import lt.oranges.orangchat.ui.components.OrangDialog
import lt.oranges.orangchat.ui.components.OrangTextField
import lt.oranges.orangchat.ui.components.OrangUnderlineTabs
import lt.oranges.orangchat.ui.components.Text
import lt.oranges.orangchat.ui.theme.OrangTheme
import lt.oranges.orangchat.ui.theme.windowBackdrop
import lt.oranges.orangchat.util.AppStrings
import lt.oranges.orangchat.util.InviteLink
import lt.oranges.orangchat.util.absoluteUrl
import java.util.Locale

private enum class ServerSettingsTab(val label: String) {
    OVERVIEW("Overview"),
    COMMUNITY_TAG("Community Tag"),
    CHANNELS("Channels"),
    INVITES("Invites"),
    PEOPLE("People"),
    BANS("Bans"),
    EMOJIS("Emojis"),
    SOUNDBOARD("Soundboard"),
}

private data class GeneratedInvite(
    val code: String,
    val expiryLabel: String,
    val maxUsesLabel: String,
)

private val INVITE_EXPIRY_OPTIONS = listOf(
    "30m" to 1_800L,
    "1h" to 3_600L,
    "6h" to 21_600L,
    "1d" to 86_400L,
    "7d" to 604_800L,
    "Never" to null,
)

private val INVITE_MAX_USES_OPTIONS = listOf(
    "Unlimited" to null,
    "1" to 1,
    "5" to 5,
    "10" to 10,
    "25" to 25,
    "100" to 100,
)

private fun formatAfkTimeout(seconds: Int): String = when (seconds) {
    60 -> "1m"
    300 -> "5m"
    900 -> "15m"
    1800 -> "30m"
    3600 -> "1h"
    else -> "${seconds / 60}m"
}

@Composable
fun ServerSettingsScreen(
    detail: ServerDetail,
    selfId: String,
    onBack: () -> Unit,
    onSaveOverview: (UpdateServerRequest) -> Unit,
    iconUploading: Boolean,
    onUploadIcon: (Uri) -> Unit,
    onRemoveIcon: () -> Unit,
    isFounder: Boolean = false,
    vanityBetaAccess: Boolean = false,
    bannerUploading: Boolean = false,
    onUploadBanner: (Uri) -> Unit = {},
    onRemoveBanner: () -> Unit = {},
    onOpenRoles: () -> Unit,
    onOpenMembers: () -> Unit,
    onOpenAuditLog: () -> Unit,
    onCreateChannel: (name: String, type: String) -> Unit = { _, _ -> },
    onEditChannel: (Channel) -> Unit = {},
    onDeleteChannel: (String) -> Unit = {},
    onReorderChannels: (List<String>) -> Unit = {},
    onCreateInviteAdvanced: (expiresInSeconds: Long?, maxUses: Int?, onCode: (String) -> Unit) -> Unit = { _, _, _ -> },
    bans: List<ServerBan> = emptyList(),
    bansLoading: Boolean = false,
    onLoadBans: () -> Unit = {},
    onUnban: (String) -> Unit = {},
    serverEmojis: List<Emoji> = emptyList(),
    emojisLoading: Boolean = false,
    emojiUploading: Boolean = false,
    onLoadEmojis: () -> Unit = {},
    onUploadEmoji: (Uri, String) -> Unit = { _, _ -> },
    onRenameEmoji: (String, String) -> Unit = { _, _ -> },
    onDeleteEmoji: (String) -> Unit = {},
    serverSounds: List<Sound> = emptyList(),
    soundsLoading: Boolean = false,
    soundUploading: Boolean = false,
    onLoadSounds: () -> Unit = {},
    onUploadSound: (Uri, String, String?) -> Unit = { _, _, _ -> },
    onDeleteSound: (String) -> Unit = {},
    onLeave: () -> Unit,
    onDelete: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val c = OrangTheme.colors
    val isOwner = detail.server.ownerId == selfId
    val myPerms = Hierarchy.effectivePermissions(detail, selfId)
    val canManageServer = isOwner || myPerms.hasPermission(Permissions.MANAGE_SERVER)
    val canManageChannels = isOwner || myPerms.hasPermission(Permissions.MANAGE_CHANNELS)
    val canManageInvites = isOwner || myPerms.hasPermission(Permissions.MANAGE_INVITES)
    val canManageRoles = isOwner || myPerms.hasPermission(Permissions.MANAGE_ROLES)
    val canViewAuditLog = isOwner || myPerms.hasPermission(Permissions.VIEW_AUDIT_LOG)
    val canBanMembers = isOwner || myPerms.hasPermission(Permissions.BAN_MEMBERS)
    val canManageExpressions = isOwner || myPerms.hasPermission(Permissions.MANAGE_EXPRESSIONS)
    val canManageSoundboard = canManageExpressions || canManageServer

    val tabs = remember(
        isOwner,
        canManageChannels,
        canManageInvites,
        canBanMembers,
        canManageExpressions,
        canManageSoundboard,
    ) {
        buildList {
            add(ServerSettingsTab.OVERVIEW)
            if (isOwner) add(ServerSettingsTab.COMMUNITY_TAG)
            if (canManageChannels) add(ServerSettingsTab.CHANNELS)
            if (canManageInvites) add(ServerSettingsTab.INVITES)
            add(ServerSettingsTab.PEOPLE)
            if (canBanMembers) add(ServerSettingsTab.BANS)
            if (canManageExpressions) add(ServerSettingsTab.EMOJIS)
            if (canManageSoundboard) add(ServerSettingsTab.SOUNDBOARD)
        }
    }

    var selectedTabIndex by remember(detail.server.id) { mutableIntStateOf(0) }
    val safeIndex = selectedTabIndex.coerceIn(0, (tabs.size - 1).coerceAtLeast(0))
    val activeTab = tabs[safeIndex]

    LaunchedEffect(detail.server.id) {
        onLoadEmojis()
    }
    LaunchedEffect(detail.server.id, activeTab) {
        when (activeTab) {
            ServerSettingsTab.BANS -> onLoadBans()
            ServerSettingsTab.EMOJIS -> onLoadEmojis()
            ServerSettingsTab.SOUNDBOARD -> onLoadSounds()
            else -> Unit
        }
    }

    Column(modifier = modifier.fillMaxSize().windowBackdrop(c.surface0)) {
        Column(modifier = Modifier.fillMaxWidth().background(c.surface0)) {
            Row(
                modifier = Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Icon(
                    Icons.AutoMirrored.Filled.ArrowBack,
                    contentDescription = "Back",
                    tint = c.inkSecondary,
                    modifier = Modifier.clickable(onClick = onBack).padding(6.dp),
                )
                Spacer(Modifier.width(4.dp))
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = detail.server.name,
                        color = c.ink,
                        fontWeight = FontWeight.Bold,
                        fontSize = 17.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        text = "SERVER SETTINGS",
                        color = c.inkMuted,
                        fontSize = 10.sp,
                        fontFamily = FontFamily.Monospace,
                        letterSpacing = 1.2.sp,
                    )
                }
            }
            Box(modifier = Modifier.fillMaxWidth().height(1.dp).background(c.border))
        }

        OrangUnderlineTabs(
            tabs = tabs.map { it.label },
            selectedIndex = safeIndex,
            onSelect = { selectedTabIndex = it },
        )

        Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
            val canEditVanity = isOwner && vanityBetaAccess
            when (activeTab) {
                ServerSettingsTab.OVERVIEW -> OverviewTab(
                    detail = detail,
                    isOwner = isOwner,
                    canManageServer = canManageServer,
                    canEditVanity = canEditVanity,
                    emojiCount = serverEmojis.size,
                    iconUploading = iconUploading,
                    onUploadIcon = onUploadIcon,
                    onRemoveIcon = onRemoveIcon,
                    bannerUploading = bannerUploading,
                    onUploadBanner = onUploadBanner,
                    onRemoveBanner = onRemoveBanner,
                    onSaveOverview = onSaveOverview,
                    onLeave = onLeave,
                    onDelete = onDelete,
                )

                ServerSettingsTab.COMMUNITY_TAG -> CommunityTagTab(
                    server = detail.server,
                    onSaveTag = onSaveOverview,
                )

                ServerSettingsTab.CHANNELS -> ChannelsTab(
                    channels = detail.channels,
                    onCreateChannel = onCreateChannel,
                    onEditChannel = onEditChannel,
                    onDeleteChannel = onDeleteChannel,
                    onReorderChannels = onReorderChannels,
                )

                ServerSettingsTab.INVITES -> InvitesTab(
                    server = detail.server,
                    canEditVanity = canEditVanity,
                    onSaveVanity = { slug ->
                        onSaveOverview(UpdateServerRequest(vanityCode = jsonNullable(slug)))
                    },
                    onCreateInviteAdvanced = onCreateInviteAdvanced,
                )

                ServerSettingsTab.PEOPLE -> PeopleTab(
                    detail = detail,
                    canManageRoles = canManageRoles,
                    canViewAuditLog = canViewAuditLog,
                    onOpenMembers = onOpenMembers,
                    onOpenRoles = onOpenRoles,
                    onOpenAuditLog = onOpenAuditLog,
                )

                ServerSettingsTab.BANS -> BansTab(
                    bans = bans,
                    loading = bansLoading,
                    onUnban = onUnban,
                )

                ServerSettingsTab.EMOJIS -> EmojisTab(
                    emojis = serverEmojis,
                    loading = emojisLoading,
                    uploading = emojiUploading,
                    onUploadEmoji = onUploadEmoji,
                    onRenameEmoji = onRenameEmoji,
                    onDeleteEmoji = onDeleteEmoji,
                )

                ServerSettingsTab.SOUNDBOARD -> SoundboardTab(
                    sounds = serverSounds,
                    loading = soundsLoading,
                    uploading = soundUploading,
                    onUploadSound = onUploadSound,
                    onDeleteSound = onDeleteSound,
                )
            }
        }
    }
}

@Composable
private fun OverviewTab(
    detail: ServerDetail,
    isOwner: Boolean,
    canManageServer: Boolean,
    canEditVanity: Boolean,
    emojiCount: Int,
    iconUploading: Boolean,
    onUploadIcon: (Uri) -> Unit,
    onRemoveIcon: () -> Unit,
    bannerUploading: Boolean,
    onUploadBanner: (Uri) -> Unit,
    onRemoveBanner: () -> Unit,
    onSaveOverview: (UpdateServerRequest) -> Unit,
    onLeave: () -> Unit,
    onDelete: () -> Unit,
) {
    val c = OrangTheme.colors
    val context = LocalContext.current
    val srv = detail.server

    var name by remember(srv.id, srv.name) { mutableStateOf(srv.name) }
    var description by remember(srv.id, srv.description) { mutableStateOf(srv.description.orEmpty()) }
    var vanityCode by remember(srv.id, srv.vanityCode) { mutableStateOf(srv.vanityCode.orEmpty()) }
    var systemChannelId by remember(srv.id, srv.systemChannelId) { mutableStateOf(srv.systemChannelId) }
    var afkChannelId by remember(srv.id, srv.afkChannelId) { mutableStateOf(srv.afkChannelId) }
    var afkTimeout by remember(srv.id, srv.afkTimeout) { mutableIntStateOf(srv.afkTimeout) }
    var defaultNotifs by remember(srv.id, srv.defaultMessageNotifications) {
        mutableStateOf(srv.defaultMessageNotifications)
    }

    var pickingSystemChannel by remember { mutableStateOf(false) }
    var pickingAfkChannel by remember { mutableStateOf(false) }
    var confirmLeave by remember { mutableStateOf(false) }
    var confirmDelete by remember { mutableStateOf(false) }

    val textChannels = remember(detail.channels) {
        detail.channels.filter { it.type == ChannelType.TEXT }.sortedBy { it.position }
    }
    val voiceChannels = remember(detail.channels) {
        detail.channels.filter { it.type == ChannelType.VOICE }.sortedBy { it.position }
    }

    val iconPicker = rememberLauncherForActivityResult(
        ActivityResultContracts.PickVisualMedia(),
    ) { uri -> uri?.let(onUploadIcon) }

    val bannerPicker = rememberLauncherForActivityResult(
        ActivityResultContracts.PickVisualMedia(),
    ) { uri -> uri?.let(onUploadBanner) }

    val cleanedVanity = vanityCode.trim().lowercase()
    val dirty = name.trim() != srv.name ||
        description.trim() != srv.description.orEmpty() ||
        (canEditVanity && cleanedVanity != srv.vanityCode.orEmpty().lowercase()) ||
        systemChannelId != srv.systemChannelId ||
        afkChannelId != srv.afkChannelId ||
        afkTimeout != srv.afkTimeout ||
        defaultNotifs != srv.defaultMessageNotifications

    Column(
        modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(20.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            KpiCell("Members", "${detail.members.size}", Modifier.weight(1f))
            KpiCell("Channels", "${detail.channels.size}", Modifier.weight(1f))
            KpiCell("Roles", "${detail.roles.size}", Modifier.weight(1f))
            KpiCell("Emojis", "$emojiCount", Modifier.weight(1f))
        }

        ServerSection("Server Identity") {
            OrangTextField(
                value = name,
                onValueChange = { name = it },
                label = AppStrings.get(context, R.string.catalog_server_name_738825fc),
                enabled = canManageServer,
                hint = if (canManageServer) null else AppStrings.get(context, R.string.catalog_only_the_owner_can_rename_this_server_3db192cb),
                modifier = Modifier.fillMaxWidth(),
            )
            OrangTextField(
                value = description,
                onValueChange = { if (it.length <= 1024) description = it },
                label = "Description",
                enabled = canManageServer,
                hint = AppStrings.get(context, R.string.catalog_shown_on_the_invite_page_28e6606d),
                modifier = Modifier.fillMaxWidth(),
            )
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(c.surface1, RectangleShape)
                    .border(1.dp, c.border, RectangleShape)
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                ImageField(
                    label = AppStrings.get(context, R.string.catalog_server_icon_8bf2f95a),
                    url = srv.iconUrl,
                    height = 72.dp,
                    square = true,
                    busy = iconUploading,
                    enabled = canManageServer,
                    onPick = {
                        iconPicker.launch(
                            PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly),
                        )
                    },
                    onRemove = onRemoveIcon,
                )
                Box(modifier = Modifier.fillMaxWidth().height(1.dp).background(c.border))
                ImageField(
                    label = "Server Banner (3:1)",
                    url = srv.bannerUrl,
                    height = 108.dp,
                    square = false,
                    busy = bannerUploading,
                    enabled = canManageServer,
                    onPick = {
                        bannerPicker.launch(
                            PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly),
                        )
                    },
                    onRemove = onRemoveBanner,
                )
            }
        }

        if (canEditVanity) {
            ServerSection("Vanity Invite URL · Beta (Private Testers)") {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(c.surface1, RectangleShape)
                        .border(1.dp, c.border, RectangleShape)
                        .padding(14.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Text(
                            text = "INFINITE · NEVER EXPIRES",
                            color = c.ink,
                            fontSize = 9.sp,
                            fontFamily = FontFamily.Monospace,
                            fontWeight = FontWeight.SemiBold,
                            letterSpacing = 0.8.sp,
                            modifier = Modifier
                                .background(c.surface2, RectangleShape)
                                .border(1.dp, c.borderStrong, RectangleShape)
                                .padding(horizontal = 6.dp, vertical = 2.dp),
                        )
                        Text(
                            text = "chat.oranges.lt/invite/${cleanedVanity.ifBlank { "slug" }}",
                            color = c.inkSecondary,
                            fontSize = 11.sp,
                            fontFamily = FontFamily.Monospace,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f),
                        )
                    }
                    OrangTextField(
                        value = vanityCode,
                        onValueChange = { raw ->
                            vanityCode = raw
                                .lowercase(Locale.US)
                                .filter { it.isLetterOrDigit() || it == '-' || it == '_' }
                                .take(32)
                        },
                        label = "Vanity Code",
                        placeholder = "oranges",
                        hint = "Leave blank to remove your vanity invite link.",
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            }
        }

        ServerSection("System & AFK Channels") {
            val sysName = textChannels.firstOrNull { it.id == systemChannelId }?.name?.let { "#$it" } ?: "None"
            SelectorRow(
                label = "System Channel",
                subtitle = "Welcome and server system notices",
                value = sysName,
                enabled = canManageServer,
                onClick = { pickingSystemChannel = true },
            )

            val afkName = voiceChannels.firstOrNull { it.id == afkChannelId }?.name ?: "None"
            SelectorRow(
                label = "AFK Voice Channel",
                subtitle = "Inactive voice members are moved here",
                value = afkName,
                enabled = canManageServer,
                onClick = { pickingAfkChannel = true },
            )

            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(c.surface1, RectangleShape)
                    .border(1.dp, c.border, RectangleShape)
                    .padding(12.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(
                    "AFK TIMEOUT",
                    color = c.inkMuted,
                    fontSize = 10.sp,
                    fontFamily = FontFamily.Monospace,
                    letterSpacing = 1.sp,
                )
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    AFK_TIMEOUT_CHOICES.forEach { seconds ->
                        val selected = afkTimeout == seconds
                        Box(
                            modifier = Modifier
                                .weight(1f)
                                .background(if (selected) c.primary else c.surface2, RectangleShape)
                                .border(1.dp, if (selected) c.primary else c.border, RectangleShape)
                                .then(if (canManageServer) Modifier.clickable { afkTimeout = seconds } else Modifier)
                                .padding(vertical = 8.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                text = formatAfkTimeout(seconds),
                                color = if (selected) c.inkOnPrimary else c.inkSecondary,
                                fontSize = 12.sp,
                                fontFamily = FontFamily.Monospace,
                                fontWeight = FontWeight.SemiBold,
                            )
                        }
                    }
                }
            }
        }

        ServerSection("Default Notifications") {
            listOf(
                Triple(MessageNotificationLevel.ALL, "All Messages", "Members are notified for every new message."),
                Triple(MessageNotificationLevel.MENTIONS, "Only @mentions", "Members are only notified when directly mentioned."),
            ).forEach { (level, label, hint) ->
                val selected = defaultNotifs == level
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(if (selected) c.surface2 else c.surface1, RectangleShape)
                        .border(1.dp, if (selected) c.borderStrong else c.border, RectangleShape)
                        .then(if (canManageServer) Modifier.clickable { defaultNotifs = level } else Modifier)
                        .padding(horizontal = 14.dp, vertical = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(label, color = c.ink, fontSize = 14.sp, fontWeight = FontWeight.Medium)
                        Text(hint, color = c.inkMuted, fontSize = 12.sp)
                    }
                    if (selected) {
                        Icon(
                            Icons.Default.Check,
                            contentDescription = null,
                            tint = c.ink,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                }
            }
        }

        if (canManageServer) {
            OrangButton(
                text = AppStrings.get(context, R.string.catalog_save_changes_179359b3),
                onClick = {
                    val trimmedName = name.trim()
                    val trimmedDesc = description.trim()
                    onSaveOverview(
                        UpdateServerRequest(
                            name = if (trimmedName != srv.name) trimmedName else null,
                            description = if (trimmedDesc != srv.description.orEmpty()) trimmedDesc else null,
                            systemChannelId = if (systemChannelId != srv.systemChannelId) systemChannelId else null,
                            afkChannelId = if (afkChannelId != srv.afkChannelId) afkChannelId else null,
                            afkTimeout = if (afkTimeout != srv.afkTimeout) afkTimeout else null,
                            defaultMessageNotifications = if (defaultNotifs != srv.defaultMessageNotifications) {
                                if (defaultNotifs == MessageNotificationLevel.MENTIONS) "mentions" else "all"
                            } else {
                                null
                            },
                            vanityCode = if (canEditVanity && cleanedVanity != srv.vanityCode.orEmpty().lowercase()) {
                                jsonNullable(cleanedVanity.ifBlank { null })
                            } else {
                                null
                            },
                        ),
                    )
                },
                enabled = dirty && name.isNotBlank(),
                modifier = Modifier.fillMaxWidth(),
            )
        }

        ServerSection(AppStrings.get(context, R.string.catalog_danger_zone_963a652e)) {
            if (isOwner) {
                Text(
                    text = AppStrings.get(context, R.string.catalog_as_the_owner_you_cannot_leave_delete_030b7d7e),
                    color = c.inkMuted,
                    fontSize = 12.sp,
                )
                OrangButton(
                    text = AppStrings.get(context, R.string.catalog_delete_server_fb695fc6),
                    onClick = { confirmDelete = true },
                    variant = ButtonVariant.Danger,
                    modifier = Modifier.fillMaxWidth(),
                )
            } else {
                OrangButton(
                    text = AppStrings.get(context, R.string.catalog_leave_server_da6fea13),
                    onClick = { confirmLeave = true },
                    variant = ButtonVariant.Danger,
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        }

        Spacer(Modifier.height(16.dp))
    }

    if (pickingSystemChannel) {
        ChannelPickerDialog(
            title = "System Channel",
            channels = textChannels,
            selectedId = systemChannelId,
            prefix = "#",
            onDismiss = { pickingSystemChannel = false },
            onSelect = { id ->
                systemChannelId = id
                pickingSystemChannel = false
            },
        )
    }

    if (pickingAfkChannel) {
        ChannelPickerDialog(
            title = "AFK Voice Channel",
            channels = voiceChannels,
            selectedId = afkChannelId,
            prefix = "",
            onDismiss = { pickingAfkChannel = false },
            onSelect = { id ->
                afkChannelId = id
                pickingAfkChannel = false
            },
        )
    }

    if (confirmLeave) {
        ConfirmDialog(
            onDismiss = { confirmLeave = false },
            onConfirm = { confirmLeave = false; onLeave() },
            title = "Leave ${srv.name}?",
            message = "You will stop receiving its messages. You can rejoin with an invite.",
            confirmText = "Leave",
            destructive = true,
        )
    }

    if (confirmDelete) {
        ConfirmDialog(
            onDismiss = { confirmDelete = false },
            onConfirm = { confirmDelete = false; onDelete() },
            title = "Delete ${srv.name}?",
            message = "This removes the server, its channels and every message in them. It cannot be undone.",
            confirmText = "Delete",
            destructive = true,
        )
    }
}

@Composable
private fun CommunityTagTab(
    server: Server,
    onSaveTag: (UpdateServerRequest) -> Unit,
) {
    val c = OrangTheme.colors
    val initialTag = server.communityTag.orEmpty().uppercase(Locale.US)
    val initialIcon = server.communityTagIcon?.takeIf { it.isNotBlank() } ?: "flame"
    val initialColor = server.communityTagColor ?: communityTagIconSpec(initialIcon).defaultColor

    var tagText by remember(server.id, server.communityTag) { mutableStateOf(initialTag) }
    var selectedIcon by remember(server.id, server.communityTagIcon) { mutableStateOf(initialIcon) }
    var selectedColor by remember(server.id, server.communityTagColor) { mutableIntStateOf(initialColor) }

    val cleanedTag = tagText.trim().uppercase(Locale.US)
    val tagValid = cleanedTag.length in 2..4 && cleanedTag.all { it.isLetterOrDigit() }
    val hasExistingTag = !server.communityTag.isNullOrBlank()
    val dirty = cleanedTag != initialTag ||
        selectedIcon != initialIcon ||
        selectedColor != initialColor

    val previewTag = remember(server.id, server.name, cleanedTag, selectedIcon, selectedColor) {
        CommunityTag(
            serverId = server.id,
            serverName = server.name,
            tag = cleanedTag.ifBlank { "ORNG" },
            icon = selectedIcon,
            color = selectedColor,
        )
    }

    Column(
        modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(20.dp),
    ) {
        ServerSection("Live Preview") {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(c.surface1, RectangleShape)
                    .border(1.dp, c.border, RectangleShape)
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Box(
                        modifier = Modifier
                            .size(34.dp)
                            .background(c.surface3, CircleShape)
                            .border(1.dp, c.borderStrong, CircleShape),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            text = server.name.take(1).uppercase(Locale.US).ifBlank { "O" },
                            color = c.ink,
                            fontSize = 14.sp,
                            fontWeight = FontWeight.Bold,
                        )
                    }
                    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            Text(
                                text = "Member",
                                color = c.ink,
                                fontSize = 14.sp,
                                fontWeight = FontWeight.SemiBold,
                            )
                            CommunityTagBadge(tag = previewTag, interactive = false)
                        }
                        Text(
                            text = "Shown next to usernames across chat, members, and profiles.",
                            color = c.inkMuted,
                            fontSize = 11.sp,
                        )
                    }
                }
            }
        }

        ServerSection("Tag Text") {
            OrangTextField(
                value = tagText,
                onValueChange = { raw ->
                    tagText = raw
                        .filter { it.isLetterOrDigit() }
                        .uppercase(Locale.US)
                        .take(4)
                },
                label = "Community Tag (2–4 characters)",
                placeholder = "ORNG",
                hint = if (tagText.isNotEmpty() && !tagValid) {
                    "Must be 2 to 4 letters or numbers."
                } else {
                    "Uppercase letters and numbers only."
                },
                modifier = Modifier.fillMaxWidth(),
            )
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(c.surface1, RectangleShape)
                    .border(1.dp, c.borderStrong, RectangleShape)
                    .padding(12.dp),
            ) {
                Text(
                    text = "Updating your Community Tag text will require members to re-equip it. Changing just the icon or color keeps it equipped.",
                    color = c.inkSecondary,
                    fontSize = 12.sp,
                )
            }
        }

        ServerSection("Choose Badge") {
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                COMMUNITY_TAG_ICONS.chunked(4).forEach { rowIcons ->
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        rowIcons.forEach { spec ->
                            val active = spec.id == selectedIcon
                            Column(
                                modifier = Modifier
                                    .weight(1f)
                                    .background(if (active) c.surface3 else c.surface1, RectangleShape)
                                    .border(
                                        width = if (active) 1.5.dp else 1.dp,
                                        color = if (active) c.ink else c.border,
                                        shape = RectangleShape,
                                    )
                                    .clickable { selectedIcon = spec.id }
                                    .padding(vertical = 10.dp, horizontal = 4.dp),
                                horizontalAlignment = Alignment.CenterHorizontally,
                                verticalArrangement = Arrangement.spacedBy(5.dp),
                            ) {
                                CommunityTagIcon(
                                    iconId = spec.id,
                                    tint = communityTagColor(spec.id, selectedColor),
                                    modifier = Modifier.size(20.dp),
                                )
                                Text(
                                    text = spec.label,
                                    color = if (active) c.ink else c.inkMuted,
                                    fontSize = 10.sp,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                        }
                    }
                }
            }
        }

        ServerSection("Choose Color") {
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                COMMUNITY_TAG_COLORS.chunked(6).forEach { rowColors ->
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        rowColors.forEach { colorInt ->
                            val active = colorInt == selectedColor
                            val tint = Color((colorInt and 0xFFFFFF) or (0xFF shl 24))
                            Box(
                                modifier = Modifier
                                    .weight(1f)
                                    .height(44.dp)
                                    .background(if (active) c.surface3 else c.surface1, RectangleShape)
                                    .border(
                                        width = if (active) 1.5.dp else 1.dp,
                                        color = if (active) c.ink else c.border,
                                        shape = RectangleShape,
                                    )
                                    .clickable { selectedColor = colorInt },
                                contentAlignment = Alignment.Center,
                            ) {
                                CommunityTagIcon(
                                    iconId = selectedIcon,
                                    tint = tint,
                                    modifier = Modifier.size(20.dp),
                                )
                            }
                        }
                    }
                }
            }
        }

        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            OrangButton(
                text = "Save Community Tag",
                onClick = {
                    onSaveTag(
                        UpdateServerRequest(
                            communityTag = jsonNullable(cleanedTag),
                            communityTagIcon = jsonNullable(selectedIcon),
                            communityTagColor = jsonNullable(selectedColor),
                        ),
                    )
                },
                enabled = tagValid && (dirty || !hasExistingTag),
                modifier = Modifier.fillMaxWidth(),
            )
            if (hasExistingTag) {
                OrangButton(
                    text = "Remove Tag",
                    onClick = {
                        onSaveTag(
                            UpdateServerRequest(
                                communityTag = jsonNullable(null as String?),
                                communityTagIcon = jsonNullable(null as String?),
                                communityTagColor = jsonNullable(null as Int?),
                            ),
                        )
                    },
                    variant = ButtonVariant.Secondary,
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        }

        Spacer(Modifier.height(16.dp))
    }
}

@Composable
private fun ChannelsTab(
    channels: List<Channel>,
    onCreateChannel: (name: String, type: String) -> Unit,
    onEditChannel: (Channel) -> Unit,
    onDeleteChannel: (String) -> Unit,
    onReorderChannels: (List<String>) -> Unit,
) {
    val c = OrangTheme.colors
    val sorted = remember(channels) { channels.sortedBy { it.position } }
    var creating by remember { mutableStateOf(false) }
    var deleteTarget by remember { mutableStateOf<Channel?>(null) }

    fun moveChannel(channelId: String, delta: Int) {
        val ids = sorted.map { it.id }.toMutableList()
        val idx = ids.indexOf(channelId)
        val target = idx + delta
        if (idx < 0 || target !in ids.indices) return
        val item = ids.removeAt(idx)
        ids.add(target, item)
        onReorderChannels(ids)
    }

    Column(
        modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = "CHANNELS (${sorted.size})",
                color = c.inkMuted,
                fontSize = 11.sp,
                fontFamily = FontFamily.Monospace,
                fontWeight = FontWeight.SemiBold,
                letterSpacing = 1.4.sp,
                modifier = Modifier.weight(1f),
            )
            OrangButton(
                text = "New Channel",
                onClick = { creating = true },
                variant = ButtonVariant.Secondary,
                size = ButtonSize.Sm,
            )
        }

        if (sorted.isEmpty()) {
            EmptyStateCard("No channels yet. Create your first text, voice, or category channel.")
        } else {
            sorted.forEachIndexed { idx, channel ->
                val icon = when (channel.type) {
                    ChannelType.VOICE -> Icons.Default.VolumeUp
                    ChannelType.CATEGORY -> Icons.Default.Folder
                    else -> Icons.Default.Tag
                }
                val typeLabel = when (channel.type) {
                    ChannelType.VOICE -> "VOICE"
                    ChannelType.CATEGORY -> "CATEGORY"
                    else -> "TEXT"
                }
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(c.surface1, RectangleShape)
                        .border(1.dp, c.border, RectangleShape)
                        .padding(horizontal = 12.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Icon(icon, contentDescription = null, tint = c.inkSecondary, modifier = Modifier.size(18.dp))
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = channel.name.orEmpty().ifBlank { "channel" },
                            color = c.ink,
                            fontSize = 14.sp,
                            fontWeight = FontWeight.Medium,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Row(
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                text = typeLabel,
                                color = c.inkMuted,
                                fontSize = 10.sp,
                                fontFamily = FontFamily.Monospace,
                                letterSpacing = 0.8.sp,
                            )
                            channel.topic?.takeIf { it.isNotBlank() }?.let { topic ->
                                Text(
                                    text = "· $topic",
                                    color = c.inkMuted,
                                    fontSize = 11.sp,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                        }
                    }
                    SmallIconButton(
                        icon = Icons.Default.KeyboardArrowUp,
                        contentDescription = "Move up",
                        enabled = idx > 0,
                        onClick = { moveChannel(channel.id, -1) },
                    )
                    SmallIconButton(
                        icon = Icons.Default.KeyboardArrowDown,
                        contentDescription = "Move down",
                        enabled = idx < sorted.lastIndex,
                        onClick = { moveChannel(channel.id, 1) },
                    )
                    SmallIconButton(
                        icon = Icons.Default.Edit,
                        contentDescription = "Edit channel",
                        onClick = { onEditChannel(channel) },
                    )
                    SmallIconButton(
                        icon = Icons.Default.Delete,
                        contentDescription = "Delete channel",
                        tint = c.danger,
                        onClick = { deleteTarget = channel },
                    )
                }
            }
        }
        Spacer(Modifier.height(16.dp))
    }

    if (creating) {
        CreateChannelDialog(
            onDismiss = { creating = false },
            onCreate = { name, type ->
                creating = false
                onCreateChannel(name, type)
            },
        )
    }

    deleteTarget?.let { target ->
        ConfirmDialog(
            onDismiss = { deleteTarget = null },
            onConfirm = {
                deleteTarget = null
                onDeleteChannel(target.id)
            },
            title = "Delete #${target.name ?: "channel"}?",
            message = "This permanently removes the channel and all messages in it.",
            confirmText = "Delete",
            destructive = true,
        )
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun InvitesTab(
    server: Server,
    canEditVanity: Boolean,
    onSaveVanity: (String?) -> Unit,
    onCreateInviteAdvanced: (expiresInSeconds: Long?, maxUses: Int?, onCode: (String) -> Unit) -> Unit,
) {
    val c = OrangTheme.colors
    val context = LocalContext.current
    val clipboard = LocalClipboardManager.current
    val serverId = server.id

    var expiryIndex by remember(serverId) { mutableIntStateOf(3) }
    var maxUsesIndex by remember(serverId) { mutableIntStateOf(0) } // unlimited default
    var generated by remember(serverId) { mutableStateOf<List<GeneratedInvite>>(emptyList()) }
    var copiedCode by remember(serverId) { mutableStateOf<String?>(null) }
    var vanityDraft by remember(serverId, server.vanityCode) { mutableStateOf(server.vanityCode.orEmpty()) }

    val activeVanity = server.vanityCode?.takeIf { it.isNotBlank() }
    val cleanedVanity = vanityDraft.trim().lowercase(Locale.US)
    val vanityDirty = cleanedVanity != server.vanityCode.orEmpty().lowercase(Locale.US)

    Column(
        modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(20.dp),
    ) {
        if (activeVanity != null || canEditVanity) {
            ServerSection("Vanity Invite URL") {
                if (activeVanity != null) {
                    val vanityLink = InviteLink.urlFor(activeVanity)
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .background(c.surface1, RectangleShape)
                            .border(1.dp, c.borderStrong, RectangleShape)
                            .padding(12.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Text(
                                text = "BETA · INFINITE",
                                color = c.ink,
                                fontSize = 9.sp,
                                fontFamily = FontFamily.Monospace,
                                fontWeight = FontWeight.SemiBold,
                                letterSpacing = 0.8.sp,
                                modifier = Modifier
                                    .background(c.surface2, RectangleShape)
                                    .border(1.dp, c.borderStrong, RectangleShape)
                                    .padding(horizontal = 6.dp, vertical = 2.dp),
                            )
                        }
                        Text(
                            text = vanityLink,
                            color = c.ink,
                            fontSize = 13.sp,
                            fontFamily = FontFamily.Monospace,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Spacer(Modifier.weight(1f))
                            Text(
                                text = if (copiedCode == "vanity:$activeVanity") "Copied" else "Copy",
                                color = c.ink,
                                fontSize = 12.sp,
                                fontWeight = FontWeight.SemiBold,
                                modifier = Modifier
                                    .background(c.surface2, RectangleShape)
                                    .border(1.dp, c.borderStrong, RectangleShape)
                                    .clickable {
                                        clipboard.setText(AnnotatedString(vanityLink))
                                        copiedCode = "vanity:$activeVanity"
                                    }
                                    .padding(horizontal = 10.dp, vertical = 5.dp),
                            )
                            Text(
                                text = "Share",
                                color = c.ink,
                                fontSize = 12.sp,
                                fontWeight = FontWeight.SemiBold,
                                modifier = Modifier
                                    .background(c.surface2, RectangleShape)
                                    .border(1.dp, c.borderStrong, RectangleShape)
                                    .clickable {
                                        val send = Intent(Intent.ACTION_SEND).apply {
                                            type = "text/plain"
                                            putExtra(Intent.EXTRA_TEXT, vanityLink)
                                        }
                                        context.startActivity(Intent.createChooser(send, "Share invite"))
                                    }
                                    .padding(horizontal = 10.dp, vertical = 5.dp),
                            )
                        }
                    }
                }

                if (canEditVanity) {
                    OrangTextField(
                        value = vanityDraft,
                        onValueChange = { raw ->
                            vanityDraft = raw
                                .lowercase(Locale.US)
                                .filter { it.isLetterOrDigit() || it == '-' || it == '_' }
                                .take(32)
                        },
                        label = "Vanity Slug",
                        placeholder = "oranges",
                        hint = "https://chat.oranges.lt/invite/${cleanedVanity.ifBlank { "slug" }}",
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        OrangButton(
                            text = "Save Vanity URL",
                            onClick = { onSaveVanity(cleanedVanity.ifBlank { null }) },
                            enabled = vanityDirty && cleanedVanity.isNotBlank(),
                            modifier = Modifier.weight(1f),
                        )
                        if (activeVanity != null) {
                            OrangButton(
                                text = "Remove",
                                onClick = {
                                    vanityDraft = ""
                                    onSaveVanity(null)
                                },
                                variant = ButtonVariant.Secondary,
                            )
                        }
                    }
                }
            }
        }

        ServerSection("Expire After") {
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                INVITE_EXPIRY_OPTIONS.forEachIndexed { idx, (label, _) ->
                    val selected = idx == expiryIndex
                    Text(
                        text = label,
                        color = if (selected) c.inkOnPrimary else c.inkSecondary,
                        fontSize = 12.sp,
                        fontFamily = FontFamily.Monospace,
                        fontWeight = FontWeight.SemiBold,
                        modifier = Modifier
                            .background(if (selected) c.primary else c.surface1, RectangleShape)
                            .border(1.dp, if (selected) c.primary else c.border, RectangleShape)
                            .clickable { expiryIndex = idx }
                            .padding(horizontal = 14.dp, vertical = 8.dp),
                    )
                }
            }
        }

        ServerSection("Max Uses") {
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                INVITE_MAX_USES_OPTIONS.forEachIndexed { idx, (label, _) ->
                    val selected = idx == maxUsesIndex
                    Text(
                        text = label,
                        color = if (selected) c.inkOnPrimary else c.inkSecondary,
                        fontSize = 12.sp,
                        fontFamily = FontFamily.Monospace,
                        fontWeight = FontWeight.SemiBold,
                        modifier = Modifier
                            .background(if (selected) c.primary else c.surface1, RectangleShape)
                            .border(1.dp, if (selected) c.primary else c.border, RectangleShape)
                            .clickable { maxUsesIndex = idx }
                            .padding(horizontal = 14.dp, vertical = 8.dp),
                    )
                }
            }
        }

        OrangButton(
            text = "Generate Invite",
            onClick = {
                val (expLabel, expSec) = INVITE_EXPIRY_OPTIONS[expiryIndex]
                val (usesLabel, maxUses) = INVITE_MAX_USES_OPTIONS[maxUsesIndex]
                onCreateInviteAdvanced(expSec, maxUses) { code ->
                    generated = listOf(GeneratedInvite(code, expLabel, usesLabel)) + generated
                }
            },
            modifier = Modifier.fillMaxWidth(),
        )

        if (generated.isNotEmpty()) {
            ServerSection("Generated Invites") {
                generated.forEach { inv ->
                    val link = InviteLink.urlFor(inv.code)
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .background(c.surface1, RectangleShape)
                            .border(1.dp, c.border, RectangleShape)
                            .padding(12.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Text(
                            text = link,
                            color = c.ink,
                            fontSize = 13.sp,
                            fontFamily = FontFamily.Monospace,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Text(
                                text = "EXPIRES: ${inv.expiryLabel.uppercase()} · USES: ${inv.maxUsesLabel.uppercase()}",
                                color = c.inkMuted,
                                fontSize = 10.sp,
                                fontFamily = FontFamily.Monospace,
                                modifier = Modifier.weight(1f),
                            )
                            Text(
                                text = if (copiedCode == inv.code) "Copied" else "Copy",
                                color = c.ink,
                                fontSize = 12.sp,
                                fontWeight = FontWeight.SemiBold,
                                modifier = Modifier
                                    .background(c.surface2, RectangleShape)
                                    .border(1.dp, c.borderStrong, RectangleShape)
                                    .clickable {
                                        clipboard.setText(AnnotatedString(link))
                                        copiedCode = inv.code
                                    }
                                    .padding(horizontal = 10.dp, vertical = 5.dp),
                            )
                            Text(
                                text = "Share",
                                color = c.ink,
                                fontSize = 12.sp,
                                fontWeight = FontWeight.SemiBold,
                                modifier = Modifier
                                    .background(c.surface2, RectangleShape)
                                    .border(1.dp, c.borderStrong, RectangleShape)
                                    .clickable {
                                        val send = Intent(Intent.ACTION_SEND).apply {
                                            type = "text/plain"
                                            putExtra(Intent.EXTRA_TEXT, link)
                                        }
                                        context.startActivity(Intent.createChooser(send, "Share invite"))
                                    }
                                    .padding(horizontal = 10.dp, vertical = 5.dp),
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun PeopleTab(
    detail: ServerDetail,
    canManageRoles: Boolean,
    canViewAuditLog: Boolean,
    onOpenMembers: () -> Unit,
    onOpenRoles: () -> Unit,
    onOpenAuditLog: () -> Unit,
) {
    val context = LocalContext.current
    Column(
        modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(20.dp),
    ) {
        ServerSection("Directory & Access") {
            ServerNavRow(
                label = "Members",
                subtitle = "Manage nicknames, roles, timeouts, kicks and bans",
                value = "${detail.members.size}",
                onClick = onOpenMembers,
            )
            if (canManageRoles) {
                ServerNavRow(
                    label = "Roles",
                    subtitle = "Create, reorder and edit role permissions",
                    value = "${detail.roles.size}",
                    onClick = onOpenRoles,
                )
            }
            if (canViewAuditLog) {
                ServerNavRow(
                    label = AppStrings.get(context, R.string.catalog_audit_log_3cfc5f1c),
                    subtitle = "Review moderation and server configuration history",
                    value = "VIEW",
                    onClick = onOpenAuditLog,
                )
            }
        }
    }
}

@Composable
private fun BansTab(
    bans: List<ServerBan>,
    loading: Boolean,
    onUnban: (String) -> Unit,
) {
    val c = OrangTheme.colors
    var unbanTarget by remember { mutableStateOf<ServerBan?>(null) }

    Column(
        modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Text(
            text = "BANNED USERS (${bans.size})",
            color = c.inkMuted,
            fontSize = 11.sp,
            fontFamily = FontFamily.Monospace,
            fontWeight = FontWeight.SemiBold,
            letterSpacing = 1.4.sp,
        )

        when {
            loading && bans.isEmpty() -> Box(
                modifier = Modifier.fillMaxWidth().padding(32.dp),
                contentAlignment = Alignment.Center,
            ) { CircularProgressIndicator(color = c.primary) }

            bans.isEmpty() -> EmptyStateCard("No banned users in this server.")

            else -> bans.forEach { ban ->
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(c.surface1, RectangleShape)
                        .border(1.dp, c.border, RectangleShape)
                        .padding(12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Avatar(user = ban.user, size = 36.dp)
                    Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        Text(
                            text = ban.user.displayName.ifBlank { ban.user.username },
                            color = c.ink,
                            fontSize = 14.sp,
                            fontWeight = FontWeight.Medium,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Text(
                            text = "@${ban.user.username}",
                            color = c.inkMuted,
                            fontSize = 12.sp,
                        )
                        ban.reason?.takeIf { it.isNotBlank() }?.let { reason ->
                            Text(
                                text = "Reason: $reason",
                                color = c.inkSecondary,
                                fontSize = 12.sp,
                            )
                        }
                        if (ban.createdAt.isNotBlank()) {
                            Text(
                                text = ban.createdAt.take(10),
                                color = c.inkMuted,
                                fontSize = 10.sp,
                                fontFamily = FontFamily.Monospace,
                            )
                        }
                    }
                    OrangButton(
                        text = "Unban",
                        onClick = { unbanTarget = ban },
                        variant = ButtonVariant.Secondary,
                        size = ButtonSize.Sm,
                    )
                }
            }
        }
    }

    unbanTarget?.let { target ->
        ConfirmDialog(
            onDismiss = { unbanTarget = null },
            onConfirm = {
                unbanTarget = null
                onUnban(target.user.id)
            },
            title = "Unban ${target.user.displayName.ifBlank { target.user.username }}?",
            message = "They will be able to rejoin this server with a new invite link.",
            confirmText = "Unban",
        )
    }
}

@Composable
private fun EmojisTab(
    emojis: List<Emoji>,
    loading: Boolean,
    uploading: Boolean,
    onUploadEmoji: (Uri, String) -> Unit,
    onRenameEmoji: (String, String) -> Unit,
    onDeleteEmoji: (String) -> Unit,
) {
    val c = OrangTheme.colors
    var pendingUploadUri by remember { mutableStateOf<Uri?>(null) }
    var uploadName by remember { mutableStateOf("") }
    var renameTarget by remember { mutableStateOf<Emoji?>(null) }
    var renameDraft by remember { mutableStateOf("") }
    var deleteTarget by remember { mutableStateOf<Emoji?>(null) }

    val emojiPicker = rememberLauncherForActivityResult(
        ActivityResultContracts.PickVisualMedia(),
    ) { uri ->
        if (uri != null) {
            pendingUploadUri = uri
            uploadName = ""
        }
    }

    Column(
        modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = "CUSTOM EMOJIS (${emojis.size})",
                color = c.inkMuted,
                fontSize = 11.sp,
                fontFamily = FontFamily.Monospace,
                fontWeight = FontWeight.SemiBold,
                letterSpacing = 1.4.sp,
                modifier = Modifier.weight(1f),
            )
            OrangButton(
                text = if (uploading) "Uploading..." else "Upload Emoji",
                onClick = {
                    emojiPicker.launch(
                        PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly),
                    )
                },
                enabled = !uploading,
                loading = uploading,
                variant = ButtonVariant.Secondary,
                size = ButtonSize.Sm,
            )
        }

        when {
            loading && emojis.isEmpty() -> Box(
                modifier = Modifier.fillMaxWidth().padding(32.dp),
                contentAlignment = Alignment.Center,
            ) { CircularProgressIndicator(color = c.primary) }

            emojis.isEmpty() -> EmptyStateCard("No custom emojis yet. Upload PNG, GIF, or WebP images.")

            else -> emojis.forEach { emoji ->
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(c.surface1, RectangleShape)
                        .border(1.dp, c.border, RectangleShape)
                        .padding(horizontal = 12.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    AsyncImage(
                        model = absoluteUrl(emoji.url),
                        contentDescription = emoji.name,
                        contentScale = ContentScale.Fit,
                        modifier = Modifier.size(32.dp),
                    )
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = ":${emoji.name}:",
                            color = c.ink,
                            fontSize = 13.sp,
                            fontFamily = FontFamily.Monospace,
                            fontWeight = FontWeight.Medium,
                        )
                        if (emoji.animated) {
                            Text(
                                text = "ANIMATED",
                                color = c.inkMuted,
                                fontSize = 10.sp,
                                fontFamily = FontFamily.Monospace,
                            )
                        }
                    }
                    SmallIconButton(
                        icon = Icons.Default.Edit,
                        contentDescription = "Rename emoji",
                        onClick = {
                            renameTarget = emoji
                            renameDraft = emoji.name
                        },
                    )
                    SmallIconButton(
                        icon = Icons.Default.Delete,
                        contentDescription = "Delete emoji",
                        tint = c.danger,
                        onClick = { deleteTarget = emoji },
                    )
                }
            }
        }
    }

    pendingUploadUri?.let { uri ->
        val sanitized = uploadName.filter { it.isLetterOrDigit() || it == '_' }.take(32)
        OrangDialog(
            onDismiss = { pendingUploadUri = null },
            title = "Name Custom Emoji",
            description = "Use letters, numbers, and underscores only.",
        ) {
            Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
                OrangTextField(
                    value = uploadName,
                    onValueChange = { uploadName = it.filter { ch -> ch.isLetterOrDigit() || ch == '_' }.take(32) },
                    label = "Shortcode",
                    placeholder = "party_parrot",
                    modifier = Modifier.fillMaxWidth(),
                )
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OrangButton(
                        text = "Cancel",
                        onClick = { pendingUploadUri = null },
                        variant = ButtonVariant.Secondary,
                        modifier = Modifier.weight(1f),
                    )
                    OrangButton(
                        text = "Upload",
                        onClick = {
                            pendingUploadUri = null
                            onUploadEmoji(uri, sanitized)
                        },
                        enabled = sanitized.length >= 2,
                        modifier = Modifier.weight(1f),
                    )
                }
            }
        }
    }

    renameTarget?.let { target ->
        val sanitized = renameDraft.filter { it.isLetterOrDigit() || it == '_' }.take(32)
        OrangDialog(
            onDismiss = { renameTarget = null },
            title = "Rename :${target.name}:",
        ) {
            Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
                OrangTextField(
                    value = renameDraft,
                    onValueChange = { renameDraft = it.filter { ch -> ch.isLetterOrDigit() || ch == '_' }.take(32) },
                    label = "New Shortcode",
                    modifier = Modifier.fillMaxWidth(),
                )
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OrangButton(
                        text = "Cancel",
                        onClick = { renameTarget = null },
                        variant = ButtonVariant.Secondary,
                        modifier = Modifier.weight(1f),
                    )
                    OrangButton(
                        text = "Save",
                        onClick = {
                            renameTarget = null
                            onRenameEmoji(target.id, sanitized)
                        },
                        enabled = sanitized.length >= 2 && sanitized != target.name,
                        modifier = Modifier.weight(1f),
                    )
                }
            }
        }
    }

    deleteTarget?.let { target ->
        ConfirmDialog(
            onDismiss = { deleteTarget = null },
            onConfirm = {
                deleteTarget = null
                onDeleteEmoji(target.id)
            },
            title = "Delete :${target.name}:?",
            message = "This emoji will be removed from the server.",
            confirmText = "Delete",
            destructive = true,
        )
    }
}

@Composable
private fun SoundboardTab(
    sounds: List<Sound>,
    loading: Boolean,
    uploading: Boolean,
    onUploadSound: (Uri, String, String?) -> Unit,
    onDeleteSound: (String) -> Unit,
) {
    val c = OrangTheme.colors
    var pendingSoundUri by remember { mutableStateOf<Uri?>(null) }
    var soundName by remember { mutableStateOf("") }
    var soundEmoji by remember { mutableStateOf("") }
    var deleteTarget by remember { mutableStateOf<Sound?>(null) }

    val audioPicker = rememberLauncherForActivityResult(
        ActivityResultContracts.OpenDocument(),
    ) { uri ->
        if (uri != null) {
            pendingSoundUri = uri
            soundName = ""
            soundEmoji = ""
        }
    }

    Column(
        modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = "SOUNDBOARD (${sounds.size})",
                color = c.inkMuted,
                fontSize = 11.sp,
                fontFamily = FontFamily.Monospace,
                fontWeight = FontWeight.SemiBold,
                letterSpacing = 1.4.sp,
                modifier = Modifier.weight(1f),
            )
            OrangButton(
                text = if (uploading) "Uploading..." else "Upload Sound",
                onClick = { audioPicker.launch(arrayOf("audio/*")) },
                enabled = !uploading,
                loading = uploading,
                variant = ButtonVariant.Secondary,
                size = ButtonSize.Sm,
            )
        }

        when {
            loading && sounds.isEmpty() -> Box(
                modifier = Modifier.fillMaxWidth().padding(32.dp),
                contentAlignment = Alignment.Center,
            ) { CircularProgressIndicator(color = c.primary) }

            sounds.isEmpty() -> EmptyStateCard("No soundboard clips yet. Upload short MP3, OGG, or WAV clips.")

            else -> sounds.forEach { sound ->
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(c.surface1, RectangleShape)
                        .border(1.dp, c.border, RectangleShape)
                        .padding(horizontal = 12.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Box(
                        modifier = Modifier
                            .size(34.dp)
                            .background(c.surface2, RectangleShape)
                            .border(1.dp, c.border, RectangleShape),
                        contentAlignment = Alignment.Center,
                    ) {
                        val em = sound.emoji?.takeIf { it.isNotBlank() }
                        if (em != null) {
                            Text(em, fontSize = 16.sp)
                        } else {
                            Icon(
                                Icons.Default.GraphicEq,
                                contentDescription = null,
                                tint = c.inkSecondary,
                                modifier = Modifier.size(18.dp),
                            )
                        }
                    }
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = sound.name,
                            color = c.ink,
                            fontSize = 14.sp,
                            fontWeight = FontWeight.Medium,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        if (sound.duration > 0.0) {
                            Text(
                                text = String.format(Locale.US, "%.1fs", sound.duration),
                                color = c.inkMuted,
                                fontSize = 11.sp,
                                fontFamily = FontFamily.Monospace,
                            )
                        }
                    }
                    SmallIconButton(
                        icon = Icons.Default.Delete,
                        contentDescription = "Delete sound",
                        tint = c.danger,
                        onClick = { deleteTarget = sound },
                    )
                }
            }
        }
    }

    pendingSoundUri?.let { uri ->
        OrangDialog(
            onDismiss = { pendingSoundUri = null },
            title = "Upload Sound",
            description = "Give this soundboard clip a name and optional emoji.",
        ) {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                OrangTextField(
                    value = soundName,
                    onValueChange = { soundName = it.take(32) },
                    label = "Sound Name",
                    placeholder = "Airhorn",
                    modifier = Modifier.fillMaxWidth(),
                )
                OrangTextField(
                    value = soundEmoji,
                    onValueChange = { soundEmoji = it.take(8) },
                    label = "Emoji (optional)",
                    placeholder = "📯",
                    modifier = Modifier.fillMaxWidth(),
                )
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OrangButton(
                        text = "Cancel",
                        onClick = { pendingSoundUri = null },
                        variant = ButtonVariant.Secondary,
                        modifier = Modifier.weight(1f),
                    )
                    OrangButton(
                        text = "Upload",
                        onClick = {
                            pendingSoundUri = null
                            onUploadSound(uri, soundName.trim(), soundEmoji.trim().ifBlank { null })
                        },
                        enabled = soundName.trim().length >= 2,
                        modifier = Modifier.weight(1f),
                    )
                }
            }
        }
    }

    deleteTarget?.let { target ->
        ConfirmDialog(
            onDismiss = { deleteTarget = null },
            onConfirm = {
                deleteTarget = null
                onDeleteSound(target.id)
            },
            title = "Delete ${target.name}?",
            message = "This sound clip will be removed from the server soundboard.",
            confirmText = "Delete",
            destructive = true,
        )
    }
}

@Composable
private fun CreateChannelDialog(
    onDismiss: () -> Unit,
    onCreate: (name: String, type: String) -> Unit,
) {
    val c = OrangTheme.colors
    var name by remember { mutableStateOf("") }
    var type by remember { mutableStateOf("text") }

    OrangDialog(
        onDismiss = onDismiss,
        title = "Create Channel",
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                listOf("text" to "Text", "voice" to "Voice", "category" to "Category").forEach { (wire, label) ->
                    val selected = type == wire
                    Box(
                        modifier = Modifier
                            .weight(1f)
                            .background(if (selected) c.primary else c.surface1, RectangleShape)
                            .border(1.dp, if (selected) c.primary else c.border, RectangleShape)
                            .clickable { type = wire }
                            .padding(vertical = 9.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            text = label,
                            color = if (selected) c.inkOnPrimary else c.inkSecondary,
                            fontSize = 12.sp,
                            fontFamily = FontFamily.Monospace,
                            fontWeight = FontWeight.SemiBold,
                        )
                    }
                }
            }
            OrangTextField(
                value = name,
                onValueChange = { name = it.take(100) },
                label = "Channel Name",
                placeholder = if (type == "text") "general" else if (type == "voice") "Lounge" else "Information",
                modifier = Modifier.fillMaxWidth(),
            )
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                OrangButton(
                    text = "Cancel",
                    onClick = onDismiss,
                    variant = ButtonVariant.Secondary,
                    modifier = Modifier.weight(1f),
                )
                OrangButton(
                    text = "Create",
                    onClick = { onCreate(name.trim(), type) },
                    enabled = name.isNotBlank(),
                    modifier = Modifier.weight(1f),
                )
            }
        }
    }
}

@Composable
private fun ChannelPickerDialog(
    title: String,
    channels: List<Channel>,
    selectedId: String?,
    prefix: String,
    onDismiss: () -> Unit,
    onSelect: (String?) -> Unit,
) {
    val c = OrangTheme.colors
    OrangDialog(
        onDismiss = onDismiss,
        title = title,
    ) {
        Column(
            modifier = Modifier.fillMaxWidth(),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            if (channels.isEmpty()) {
                Text("No eligible channels in this server.", color = c.inkMuted, fontSize = 13.sp)
            } else {
                channels.forEach { channel ->
                    val selected = channel.id == selectedId
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .background(if (selected) c.surface2 else c.surface1, RectangleShape)
                            .border(1.dp, if (selected) c.borderStrong else c.border, RectangleShape)
                            .clickable { onSelect(channel.id) }
                            .padding(horizontal = 12.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = "$prefix${channel.name ?: "channel"}",
                            color = c.ink,
                            fontSize = 14.sp,
                            modifier = Modifier.weight(1f),
                        )
                        if (selected) {
                            Icon(
                                Icons.Default.Check,
                                contentDescription = null,
                                tint = c.ink,
                                modifier = Modifier.size(16.dp),
                            )
                        }
                    }
                }
            }
            Spacer(Modifier.height(4.dp))
            OrangButton(
                text = "Cancel",
                onClick = onDismiss,
                variant = ButtonVariant.Secondary,
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}

@Composable
private fun KpiCell(label: String, value: String, modifier: Modifier = Modifier) {
    val c = OrangTheme.colors
    Column(
        modifier = modifier
            .background(c.surface1, RectangleShape)
            .border(1.dp, c.border, RectangleShape)
            .padding(horizontal = 10.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        Text(
            text = value,
            color = c.ink,
            fontSize = 16.sp,
            fontFamily = FontFamily.Monospace,
            fontWeight = FontWeight.Bold,
        )
        Text(
            text = label.uppercase(),
            color = c.inkMuted,
            fontSize = 9.sp,
            fontFamily = FontFamily.Monospace,
            letterSpacing = 0.8.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
private fun SelectorRow(
    label: String,
    subtitle: String,
    value: String,
    enabled: Boolean,
    onClick: () -> Unit,
) {
    val c = OrangTheme.colors
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .background(c.surface1, RectangleShape)
            .border(1.dp, c.border, RectangleShape)
            .then(if (enabled) Modifier.clickable(onClick = onClick) else Modifier)
            .padding(horizontal = 14.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(label, color = c.ink, fontSize = 14.sp, fontWeight = FontWeight.Medium)
            Text(subtitle, color = c.inkMuted, fontSize = 12.sp)
        }
        Spacer(Modifier.width(8.dp))
        Text(
            text = value,
            color = c.inkSecondary,
            fontSize = 12.sp,
            fontFamily = FontFamily.Monospace,
        )
    }
}

@Composable
private fun ServerNavRow(
    label: String,
    subtitle: String,
    value: String,
    onClick: () -> Unit,
) {
    val c = OrangTheme.colors
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .background(c.surface1, RectangleShape)
            .border(1.dp, c.border, RectangleShape)
            .clickable(onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 13.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(label, color = c.ink, fontSize = 14.sp, fontWeight = FontWeight.Medium)
            Text(subtitle, color = c.inkMuted, fontSize = 12.sp)
        }
        if (value.isNotBlank()) {
            Text(
                text = value,
                color = c.inkSecondary,
                fontSize = 12.sp,
                fontFamily = FontFamily.Monospace,
            )
            Spacer(Modifier.width(8.dp))
        }
        Text("›", color = c.inkMuted, fontSize = 18.sp)
    }
}

@Composable
private fun SmallIconButton(
    icon: androidx.compose.ui.graphics.vector.ImageVector,
    contentDescription: String,
    onClick: () -> Unit,
    enabled: Boolean = true,
    tint: androidx.compose.ui.graphics.Color? = null,
) {
    val c = OrangTheme.colors
    val iconTint = tint ?: c.inkSecondary
    Box(
        modifier = Modifier
            .size(28.dp)
            .background(c.surface2, RectangleShape)
            .border(1.dp, c.border, RectangleShape)
            .then(if (enabled) Modifier.clickable(onClick = onClick) else Modifier),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            icon,
            contentDescription = contentDescription,
            tint = if (enabled) iconTint else c.inkMuted.copy(alpha = 0.35f),
            modifier = Modifier.size(16.dp),
        )
    }
}

@Composable
private fun EmptyStateCard(message: String) {
    val c = OrangTheme.colors
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .background(c.surface1, RectangleShape)
            .border(1.dp, c.border, RectangleShape)
            .padding(20.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(message, color = c.inkMuted, fontSize = 13.sp)
    }
}

@Composable
private fun ServerSection(title: String, content: @Composable () -> Unit) {
    val c = OrangTheme.colors
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(
            text = title.uppercase(),
            color = c.inkMuted,
            fontSize = 11.sp,
            fontFamily = FontFamily.Monospace,
            fontWeight = FontWeight.SemiBold,
            letterSpacing = 1.4.sp,
        )
        content()
    }
}