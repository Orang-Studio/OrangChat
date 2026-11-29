package lt.oranges.orangchat.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.AutoAwesome
import androidx.compose.material.icons.filled.Block
import androidx.compose.material.icons.filled.Build
import androidx.compose.material.icons.filled.Campaign
import androidx.compose.material.icons.filled.Code
import androidx.compose.material.icons.filled.EmojiEvents
import androidx.compose.material.icons.filled.Lock
import androidx.compose.material.icons.filled.MusicNote
import androidx.compose.material.icons.filled.Visibility
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import lt.oranges.orangchat.data.model.Role
import lt.oranges.orangchat.data.model.ServerMember
import lt.oranges.orangchat.ui.theme.OrangTheme

data class RoleIconSpec(val id: String, val label: String)

val ROLE_ICONS: List<RoleIconSpec> = listOf(
    RoleIconSpec("crown", "Crown"),
    RoleIconSpec("shield", "Shield"),
    RoleIconSpec("sword", "Sword"),
    RoleIconSpec("star", "Star"),
    RoleIconSpec("flame", "Flame"),
    RoleIconSpec("bolt", "Bolt"),
    RoleIconSpec("gem", "Gem"),
    RoleIconSpec("heart", "Heart"),
    RoleIconSpec("code", "Code"),
    RoleIconSpec("wrench", "Wrench"),
    RoleIconSpec("megaphone", "Horn"),
    RoleIconSpec("music", "Music"),
    RoleIconSpec("gamepad", "Game"),
    RoleIconSpec("skull", "Skull"),
    RoleIconSpec("rocket", "Rocket"),
    RoleIconSpec("leaf", "Leaf"),
    RoleIconSpec("eye", "Eye"),
    RoleIconSpec("lock", "Lock"),
    RoleIconSpec("sparkles", "Sparkle"),
    RoleIconSpec("trophy", "Trophy"),
)

private val ROLE_ICON_IDS: Set<String> = ROLE_ICONS.map { it.id }.toSet()

private val CANVAS_ROLE_ICONS: Set<String> = setOf(
    "crown", "shield", "sword", "star", "flame", "bolt",
    "gem", "heart", "gamepad", "skull", "rocket", "leaf",
)

fun isValidRoleIcon(iconId: String?): Boolean =
    !iconId.isNullOrBlank() && iconId.lowercase() in ROLE_ICON_IDS

data class ResolvedRoleIcon(val iconId: String, val color: Int)

fun resolveMemberRoleIcon(
    member: ServerMember?,
    roles: List<Role>,
    ownerId: String?,
): ResolvedRoleIcon? {
    if (member == null) return null
    val iconRole = roles
        .filter { it.id in member.roleIds && isValidRoleIcon(it.icon) }
        .maxByOrNull { it.position }
    if (iconRole != null) {
        return ResolvedRoleIcon(iconRole.icon!!.lowercase(), iconRole.color)
    }
    if (ownerId != null && member.userId == ownerId) {
        val topColored = roles
            .filter { it.id in member.roleIds && it.color != 0 }
            .maxByOrNull { it.position }
        return ResolvedRoleIcon("crown", topColored?.color ?: 0)
    }
    return null
}

private fun materialRoleIcon(iconId: String): ImageVector? = when (iconId) {
    "code" -> Icons.Default.Code
    "wrench" -> Icons.Default.Build
    "megaphone" -> Icons.Default.Campaign
    "music" -> Icons.Default.MusicNote
    "eye" -> Icons.Default.Visibility
    "lock" -> Icons.Default.Lock
    "sparkles" -> Icons.Default.AutoAwesome
    "trophy" -> Icons.Default.EmojiEvents
    else -> null
}

@Composable
fun RoleIcon(
    iconId: String,
    tint: Color,
    modifier: Modifier = Modifier,
    size: Dp = 14.dp,
) {
    val key = iconId.lowercase()
    if (key in CANVAS_ROLE_ICONS) {
        CommunityTagIcon(iconId = key, tint = tint, modifier = modifier.size(size))
    } else {
        val vec = materialRoleIcon(key) ?: return
        Icon(
            imageVector = vec,
            contentDescription = null,
            tint = tint,
            modifier = modifier.size(size),
        )
    }
}

@Composable
fun RoleIconPicker(
    selected: String?,
    tint: Color,
    onSelect: (String?) -> Unit,
    modifier: Modifier = Modifier,
) {
    val c = OrangTheme.colors
    val normalized = selected?.takeIf { isValidRoleIcon(it) }?.lowercase()
    val entries: List<RoleIconSpec?> = listOf<RoleIconSpec?>(null) + ROLE_ICONS

    Column(modifier = modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        entries.chunked(5).forEach { rowItems ->
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                rowItems.forEach { spec ->
                    val active = spec?.id == normalized
                    Column(
                        modifier = Modifier
                            .weight(1f)
                            .background(if (active) c.surface3 else c.surface1, RectangleShape)
                            .border(
                                width = if (active) 1.5.dp else 1.dp,
                                color = if (active) c.ink else c.border,
                                shape = RectangleShape,
                            )
                            .clickable { onSelect(spec?.id) }
                            .padding(vertical = 8.dp, horizontal = 2.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        if (spec == null) {
                            Icon(
                                imageVector = Icons.Default.Block,
                                contentDescription = "None",
                                tint = if (active) c.ink else c.inkMuted,
                                modifier = Modifier.size(16.dp),
                            )
                            Text(
                                text = "None",
                                color = if (active) c.ink else c.inkMuted,
                                fontSize = 9.sp,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        } else {
                            RoleIcon(
                                iconId = spec.id,
                                tint = if (active) tint else tint.copy(alpha = 0.8f),
                                size = 16.dp,
                            )
                            Text(
                                text = spec.label,
                                color = if (active) c.ink else c.inkMuted,
                                fontSize = 9.sp,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                }
                repeat(5 - rowItems.size) {
                    Spacer(Modifier.weight(1f))
                }
            }
        }
    }
}