package lt.oranges.orangchat.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil.compose.AsyncImage
import kotlinx.coroutines.launch
import lt.oranges.orangchat.data.model.CommunityTag
import lt.oranges.orangchat.data.model.CommunityTagJoinResponse
import lt.oranges.orangchat.data.model.CommunityTagPreview
import lt.oranges.orangchat.ui.theme.OrangRadius
import lt.oranges.orangchat.ui.theme.OrangTheme
import lt.oranges.orangchat.util.absoluteUrl
import java.util.Locale

@Composable
fun CommunityTagJoinDialog(
    tag: CommunityTag,
    onLoadPreview: suspend (String) -> Result<CommunityTagPreview>,
    onJoin: suspend (String) -> Result<CommunityTagJoinResponse>,
    onOpenServer: (String) -> Unit,
    onJoinedServer: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    val c = OrangTheme.colors
    val scope = rememberCoroutineScope()
    var loading by remember(tag.serverId) { mutableStateOf(true) }
    var joining by remember(tag.serverId) { mutableStateOf(false) }
    var preview by remember(tag.serverId) { mutableStateOf<CommunityTagPreview?>(null) }
    var error by remember(tag.serverId) { mutableStateOf<String?>(null) }

    LaunchedEffect(tag.serverId) {
        loading = true
        error = null
        onLoadPreview(tag.serverId)
            .onSuccess { preview = it }
            .onFailure { error = it.message ?: "Failed to load server info." }
        loading = false
    }

    val displayName = preview?.serverName?.ifBlank { null }
        ?: tag.serverName.ifBlank { tag.tag.uppercase(Locale.US) }
    val displayTag = remember(tag, preview) {
        val p = preview
        if (p != null) {
            CommunityTag(
                serverId = p.serverId,
                serverName = p.serverName,
                tag = p.tag,
                icon = p.icon,
                color = p.color,
            )
        } else {
            tag
        }
    }

    OrangDialog(
        onDismiss = onDismiss,
        title = "Community Tag",
    ) {
        Column(
            modifier = Modifier.fillMaxWidth(),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            if (loading) {
                Box(
                    modifier = Modifier.fillMaxWidth().padding(vertical = 20.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    CircularProgressIndicator(
                        color = c.ink,
                        strokeWidth = 2.dp,
                        modifier = Modifier.size(22.dp),
                    )
                }
            } else {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(c.surface1, RectangleShape)
                        .border(1.dp, c.borderStrong, RectangleShape)
                        .padding(12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    val iconShape = RoundedCornerShape(OrangRadius.md)
                    val iconUrl = preview?.iconUrl?.takeIf { it.isNotBlank() }?.let(::absoluteUrl)
                    Box(
                        modifier = Modifier
                            .size(48.dp)
                            .clip(iconShape)
                            .background(c.surface3, iconShape)
                            .border(1.dp, c.borderStrong, iconShape),
                        contentAlignment = Alignment.Center,
                    ) {
                        if (iconUrl != null) {
                            AsyncImage(
                                model = iconUrl,
                                contentDescription = displayName,
                                contentScale = ContentScale.Crop,
                                modifier = Modifier.size(48.dp),
                            )
                        } else {
                            Text(
                                text = displayName.take(1).uppercase(Locale.US),
                                color = c.ink,
                                fontSize = 18.sp,
                                fontWeight = FontWeight.Bold,
                            )
                        }
                    }

                    Column(
                        modifier = Modifier.weight(1f),
                        verticalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        Text(
                            text = displayName,
                            color = c.ink,
                            fontSize = 15.sp,
                            fontWeight = FontWeight.SemiBold,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            CommunityTagBadge(tag = displayTag, interactive = false)
                            preview?.let { p ->
                                Text(
                                    text = "${p.memberCount} member${if (p.memberCount == 1) "" else "s"}",
                                    color = c.inkMuted,
                                    fontSize = 11.sp,
                                    fontFamily = FontFamily.Monospace,
                                )
                            }
                        }
                    }
                }
            }

            error?.let { msg ->
                Text(text = msg, color = c.danger, fontSize = 12.sp)
            }

            if (!loading) {
                val isMember = preview?.isMember == true
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    OrangButton(
                        text = "Close",
                        onClick = onDismiss,
                        variant = ButtonVariant.Secondary,
                        modifier = Modifier.weight(1f),
                    )
                    if (isMember) {
                        OrangButton(
                            text = "Open Server",
                            onClick = { onOpenServer(preview!!.serverId) },
                            modifier = Modifier.weight(1f),
                        )
                    } else if (preview != null) {
                        OrangButton(
                            text = if (joining) "Joining..." else "Join Server",
                            enabled = !joining,
                            onClick = {
                                scope.launch {
                                    joining = true
                                    error = null
                                    onJoin(tag.serverId)
                                        .onSuccess { res -> onJoinedServer(res.server.id) }
                                        .onFailure { error = it.message ?: "Could not join server." }
                                    joining = false
                                }
                            },
                            modifier = Modifier.weight(1f),
                        )
                    }
                }
            }
        }
    }
}