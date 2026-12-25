package lt.oranges.orangchat.feature.profile

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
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
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Badge
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.ChevronRight
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Edit
import androidx.compose.material.icons.filled.People
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import coil.compose.AsyncImage
import kotlinx.coroutines.delay
import lt.oranges.orangchat.data.model.Attachment
import lt.oranges.orangchat.data.model.PresenceStatus
import lt.oranges.orangchat.data.model.User
import lt.oranges.orangchat.feature.chat.mediaOrigin
import lt.oranges.orangchat.feature.chat.openMediaPreview
import lt.oranges.orangchat.feature.chat.rememberMediaOrigin
import lt.oranges.orangchat.ui.components.ActivityStatus
import lt.oranges.orangchat.ui.components.Avatar
import lt.oranges.orangchat.ui.components.CommunityTagBadge
import lt.oranges.orangchat.ui.components.DeviceIndicators
import lt.oranges.orangchat.ui.components.ProfileBadges
import lt.oranges.orangchat.ui.components.StatusIcon
import lt.oranges.orangchat.ui.components.Text
import lt.oranges.orangchat.ui.theme.OrangRadius
import lt.oranges.orangchat.ui.theme.LightBarIcons
import lt.oranges.orangchat.ui.theme.OrangTheme
import lt.oranges.orangchat.ui.theme.windowBackdrop
import lt.oranges.orangchat.ui.theme.UserNameText
import lt.oranges.orangchat.util.absoluteUrl

private data class SelfStatusOption(
    val status: PresenceStatus,
    val label: String,
    val description: String? = null,
)

private val SELF_STATUS_OPTIONS = listOf(
    SelfStatusOption(
        status = PresenceStatus.ONLINE,
        label = "Online",
    ),
    SelfStatusOption(
        status = PresenceStatus.IDLE,
        label = "Idle",
        description = "Stepped away for a moment",
    ),
    SelfStatusOption(
        status = PresenceStatus.DND,
        label = "Do Not Disturb",
        description = "Mute notifications",
    ),
    SelfStatusOption(
        status = PresenceStatus.OFFLINE,
        label = "Invisible",
        description = "Appear offline while staying connected",
    ),
)

private fun selfStatusLabel(status: PresenceStatus): String =
    SELF_STATUS_OPTIONS.firstOrNull { it.status == status }?.label ?: "Online"

private val BANNER_HEIGHT = 112.dp
private val AVATAR_SIZE = 76.dp
private val AVATAR_RING = 5.dp
private val AVATAR_OVERLAP_BOTTOM = 42.dp

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun YouScreen(
    user: User,
    status: PresenceStatus,
    onDismiss: () -> Unit,
    onStatusChange: (PresenceStatus) -> Unit,
    onEditProfile: () -> Unit,
    onOpenFriends: () -> Unit,
    onOpenSettings: () -> Unit,
    reducedMotion: Boolean = false,
) {
    val c = OrangTheme.colors
    val context = LocalContext.current
    val view = LocalView.current
    val clipboard = LocalClipboardManager.current
    val definitions = LocalWidgetCatalog.current

    var statusExpanded by remember { mutableStateOf(false) }
    var copied by remember { mutableStateOf(false) }

    LaunchedEffect(copied) {
        if (copied) {
            delay(2_000L)
            copied = false
        }
    }

    val effect = remember(user.profileCss) { extractProfileEffect(user.profileCss) }
    val bannerAccent = user.accentColor?.let { Color(it or (0xFF shl 24)) } ?: c.surface4
    val cardShape = RoundedCornerShape(OrangRadius.xl)
    val sectionShape = RoundedCornerShape(OrangRadius.lg)

    val detailsUser = remember(user) {
        user.copy(
            badges = emptyList(),
            pronouns = null,
            activities = emptyList(),
        )
    }
    val showDetailsCard = remember(detailsUser, definitions) {
        hasProfileWidgetsNative(detailsUser, definitions)
    }

    val chevronRotation by animateFloatAsState(
        targetValue = if (statusExpanded) 90f else 0f,
        animationSpec = tween(durationMillis = 160),
        label = "statusChevron",
    )

    BackHandler(onBack = onDismiss)

    LightBarIcons()
    Box(
        modifier = Modifier
            .fillMaxSize()
            .windowBackdrop(Color.Black.copy(alpha = 0.68f))
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                onClick = onDismiss,
            )
            .statusBarsPadding()
            .navigationBarsPadding(),
        contentAlignment = Alignment.Center,
    ) {
        Column(
            modifier = Modifier
                .widthIn(max = 400.dp)
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 16.dp, vertical = 20.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(cardShape)
                    .background(c.surface2)
                    .border(1.dp, c.borderStrong, cardShape)
                    .clickable(
                        interactionSource = remember { MutableInteractionSource() },
                        indication = null,
                        onClick = {},
                    ),
            ) {
                if (effect == ProfileEffectId.EMBERS) {
                    ProfileEffectOverlay(
                        effect = effect,
                        reducedMotion = reducedMotion,
                        modifier = Modifier.matchParentSize(),
                    )
                }

                Column(modifier = Modifier.fillMaxWidth()) {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(BANNER_HEIGHT + AVATAR_OVERLAP_BOTTOM),
                    ) {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .height(BANNER_HEIGHT)
                                .background(bannerAccent),
                        ) {
                            if (!user.bannerUrl.isNullOrBlank()) {
                                val bannerOrigin = rememberMediaOrigin()
                                AsyncImage(
                                    model = absoluteUrl(user.bannerUrl),
                                    contentDescription = null,
                                    contentScale = ContentScale.Crop,
                                    modifier = Modifier
                                        .fillMaxSize()
                                        .mediaOrigin(bannerOrigin)
                                        .clickable {
                                            openMediaPreview(
                                                context,
                                                view,
                                                bannerOrigin,
                                                Attachment(
                                                    id = "banner:${user.id}",
                                                    url = user.bannerUrl,
                                                    filename = "${user.username}-banner.png",
                                                    contentType = "image/png",
                                                    size = 0L,
                                                ),
                                            )
                                        },
                                )
                            } else {
                                Box(
                                    modifier = Modifier
                                        .fillMaxSize()
                                        .background(
                                            Brush.linearGradient(
                                                colors = listOf(
                                                    Color.White.copy(alpha = 0.14f),
                                                    Color.Transparent,
                                                    Color.Black.copy(alpha = 0.34f),
                                                ),
                                            ),
                                        ),
                                )
                            }

                            Box(
                                modifier = Modifier
                                    .align(Alignment.TopEnd)
                                    .padding(10.dp)
                                    .size(28.dp)
                                    .clip(CircleShape)
                                    .background(Color.Black.copy(alpha = 0.52f))
                                    .border(1.dp, Color.White.copy(alpha = 0.18f), CircleShape)
                                    .clickable(onClick = onDismiss),
                                contentAlignment = Alignment.Center,
                            ) {
                                Icon(
                                    imageVector = Icons.Default.Close,
                                    contentDescription = "Close",
                                    tint = Color.White,
                                    modifier = Modifier.size(16.dp),
                                )
                            }
                        }

                        Row(
                            modifier = Modifier
                                .align(Alignment.BottomStart)
                                .fillMaxWidth()
                                .padding(horizontal = 14.dp),
                            verticalAlignment = Alignment.Bottom,
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            val avatarOrigin = rememberMediaOrigin()
                            val avatarClickMod = user.avatarUrl?.takeIf { it.isNotBlank() }?.let { url ->
                                Modifier
                                    .mediaOrigin(avatarOrigin)
                                    .clickable {
                                        openMediaPreview(
                                            context,
                                            view,
                                            avatarOrigin,
                                            Attachment(
                                                id = "avatar:${user.id}",
                                                url = url,
                                                filename = "${user.username}-avatar.png",
                                                contentType = "image/png",
                                                size = 0L,
                                            ),
                                        )
                                    }
                            } ?: Modifier
                            Box(
                                modifier = Modifier
                                    .clip(CircleShape)
                                    .background(c.surface2)
                                    .padding(AVATAR_RING)
                                    .then(avatarClickMod),
                            ) {
                                Avatar(
                                    user = user,
                                    size = AVATAR_SIZE,
                                    status = status,
                                    shape = CircleShape,
                                )
                            }

                            if (user.badges.isNotEmpty()) {
                                Box(
                                    modifier = Modifier
                                        .weight(1f)
                                        .padding(start = 10.dp, bottom = 4.dp),
                                    contentAlignment = Alignment.BottomEnd,
                                ) {
                                    ProfileBadges(
                                        badges = user.badges,
                                        pillContainer = true,
                                    )
                                }
                            }
                        }
                    }

                    // card body
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 16.dp),
                        verticalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        // identity block
                        Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
                            UserNameText(
                                user = user,
                                text = user.displayName.ifBlank { user.username },
                                color = c.ink,
                                fontWeight = FontWeight.Bold,
                                fontSize = 18.sp,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            FlowRow(
                                horizontalArrangement = Arrangement.spacedBy(6.dp),
                                verticalArrangement = Arrangement.spacedBy(4.dp),
                            ) {
                                Text(
                                    text = "@${user.username}",
                                    color = c.inkSecondary,
                                    fontSize = 13.sp,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                    modifier = Modifier.align(Alignment.CenterVertically),
                                )
                                if (!user.pronouns.isNullOrBlank()) {
                                    Text(
                                        text = "·",
                                        color = c.inkMuted,
                                        fontSize = 13.sp,
                                        modifier = Modifier.align(Alignment.CenterVertically),
                                    )
                                    Text(
                                        text = user.pronouns,
                                        color = c.inkMuted,
                                        fontSize = 13.sp,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                        modifier = Modifier.align(Alignment.CenterVertically),
                                    )
                                }
                                user.communityTag?.let { tag ->
                                    CommunityTagBadge(
                                        tag = tag,
                                        modifier = Modifier.align(Alignment.CenterVertically),
                                    )
                                }
                                DeviceIndicators(
                                    status = status,
                                    devices = user.devices.toSet(),
                                    modifier = Modifier.align(Alignment.CenterVertically),
                                )
                            }
                        }

                        val sectionBg = if (effect == ProfileEffectId.EMBERS) c.surface1.copy(alpha = 0.72f) else c.surface1

                        // activities card
                        if (user.activities.isNotEmpty()) {
                            Column(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(sectionShape)
                                    .background(sectionBg)
                                    .border(1.dp, c.border, sectionShape)
                                    .padding(12.dp),
                                verticalArrangement = Arrangement.spacedBy(6.dp),
                            ) {
                                Text(
                                    text = "ACTIVITY",
                                    color = c.inkMuted,
                                    fontSize = 10.sp,
                                    fontWeight = FontWeight.SemiBold,
                                    letterSpacing = 1.sp,
                                )
                                ActivityStatus(
                                    activities = user.activities,
                                    compact = false,
                                )
                            }
                        }

                        if (showDetailsCard) {
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(sectionShape)
                                    .background(sectionBg)
                                    .border(1.dp, c.border, sectionShape)
                                    .padding(12.dp),
                            ) {
                                ProfileWidgetsNative(
                                    user = detailsUser,
                                    modifier = Modifier.fillMaxWidth(),
                                )
                            }
                        }

                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(sectionShape)
                                .background(sectionBg)
                                .border(1.dp, c.border, sectionShape),
                        ) {
                            ActionRow(
                                icon = {
                                    Icon(
                                        imageVector = Icons.Default.Edit,
                                        contentDescription = null,
                                        tint = c.inkSecondary,
                                        modifier = Modifier.size(17.dp),
                                    )
                                },
                                label = "Edit Profile",
                                onClick = onEditProfile,
                            )

                            HairlineDivider()

                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clickable { statusExpanded = !statusExpanded }
                                    .padding(horizontal = 12.dp, vertical = 11.dp),
                            ) {
                                Box(
                                    modifier = Modifier.size(17.dp),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    StatusIcon(
                                        status = status,
                                        size = 12.dp,
                                    )
                                }
                                Spacer(Modifier.width(10.dp))
                                Text(
                                    text = selfStatusLabel(status),
                                    color = c.ink,
                                    fontSize = 14.sp,
                                    fontWeight = FontWeight.Medium,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                    modifier = Modifier.weight(1f),
                                )
                                Icon(
                                    imageVector = Icons.Default.ChevronRight,
                                    contentDescription = null,
                                    tint = if (statusExpanded) c.ink else c.inkMuted,
                                    modifier = Modifier
                                        .size(18.dp)
                                        .rotate(chevronRotation),
                                )
                            }

                            AnimatedVisibility(
                                visible = statusExpanded,
                                enter = expandVertically() + fadeIn(),
                                exit = shrinkVertically() + fadeOut(),
                            ) {
                                Column(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .background(c.surface0)
                                        .padding(top = 1.dp),
                                ) {
                                    HairlineDivider()
                                    Column(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .padding(6.dp),
                                        verticalArrangement = Arrangement.spacedBy(2.dp),
                                    ) {
                                        SELF_STATUS_OPTIONS.forEach { option ->
                                            val active = option.status == status
                                            val optShape = RoundedCornerShape(OrangRadius.sm)
                                            Row(
                                                verticalAlignment = Alignment.CenterVertically,
                                                modifier = Modifier
                                                    .fillMaxWidth()
                                                    .clip(optShape)
                                                    .background(if (active) c.surface3 else Color.Transparent)
                                                    .then(
                                                        if (active) Modifier.border(1.dp, c.borderStrong, optShape)
                                                        else Modifier,
                                                    )
                                                    .clickable {
                                                        onStatusChange(option.status)
                                                        statusExpanded = false
                                                    }
                                                    .padding(horizontal = 10.dp, vertical = 8.dp),
                                            ) {
                                                StatusIcon(
                                                    status = option.status,
                                                    size = 12.dp,
                                                )
                                                Spacer(Modifier.width(10.dp))
                                                Column(modifier = Modifier.weight(1f)) {
                                                    Text(
                                                        text = option.label,
                                                        color = c.ink,
                                                        fontSize = 13.sp,
                                                        fontWeight = FontWeight.SemiBold,
                                                        maxLines = 1,
                                                        overflow = TextOverflow.Ellipsis,
                                                    )
                                                    if (option.description != null) {
                                                        Text(
                                                            text = option.description,
                                                            color = c.inkMuted,
                                                            fontSize = 11.sp,
                                                            maxLines = 1,
                                                            overflow = TextOverflow.Ellipsis,
                                                        )
                                                    }
                                                }
                                                if (active) {
                                                    Icon(
                                                        imageVector = Icons.Default.Check,
                                                        contentDescription = null,
                                                        tint = c.ink,
                                                        modifier = Modifier.size(15.dp),
                                                    )
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            HairlineDivider()

                            ActionRow(
                                icon = {
                                    Icon(
                                        imageVector = if (copied) Icons.Default.Check else Icons.Default.Badge,
                                        contentDescription = null,
                                        tint = if (copied) c.success else c.inkSecondary,
                                        modifier = Modifier.size(17.dp),
                                    )
                                },
                                label = if (copied) "Copied!" else "Copy User ID",
                                labelColor = if (copied) c.success else c.ink,
                                onClick = {
                                    clipboard.setText(AnnotatedString(user.id))
                                    copied = true
                                },
                            )
                        }

                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            QuickFooterButton(
                                icon = Icons.Default.People,
                                label = "Friends",
                                onClick = onOpenFriends,
                                modifier = Modifier.weight(1f),
                            )
                            QuickFooterButton(
                                icon = Icons.Default.Settings,
                                label = "Settings",
                                onClick = onOpenSettings,
                                modifier = Modifier.weight(1f),
                            )
                        }
                    }
                }

                if (effect != ProfileEffectId.EMBERS) {
                    ProfileEffectOverlay(
                        effect = effect,
                        reducedMotion = reducedMotion,
                        modifier = Modifier
                            .matchParentSize()
                            .zIndex(2f),
                    )
                }
            }
        }
    }
}

@Composable
private fun ActionRow(
    icon: @Composable () -> Unit,
    label: String,
    labelColor: Color = OrangTheme.colors.ink,
    onClick: () -> Unit,
) {
    Row(
        verticalAlignment = Alignment.CenterVertically,
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(horizontal = 12.dp, vertical = 11.dp),
    ) {
        Box(
            modifier = Modifier.size(17.dp),
            contentAlignment = Alignment.Center,
        ) {
            icon()
        }
        Spacer(Modifier.width(10.dp))
        Text(
            text = label,
            color = labelColor,
            fontSize = 14.sp,
            fontWeight = FontWeight.Medium,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
    }
}

@Composable
private fun HairlineDivider() {
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .height(1.dp)
            .background(OrangTheme.colors.border),
    )
}

@Composable
private fun QuickFooterButton(
    icon: ImageVector,
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val c = OrangTheme.colors
    val shape = RoundedCornerShape(OrangRadius.sm)
    Row(
        modifier = modifier
            .clip(shape)
            .background(c.surface1)
            .border(1.dp, c.borderStrong, shape)
            .clickable(onClick = onClick)
            .padding(horizontal = 12.dp, vertical = 10.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = c.inkSecondary,
            modifier = Modifier.size(17.dp),
        )
        Text(
            text = label,
            color = c.ink,
            fontSize = 13.sp,
            fontWeight = FontWeight.Medium,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}