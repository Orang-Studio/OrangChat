package lt.oranges.orangchat.ui.components

import androidx.compose.ui.platform.LocalContext
import lt.oranges.orangchat.R
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.MusicNote
import androidx.compose.material.icons.filled.SportsEsports
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil.compose.AsyncImage
import java.time.Instant
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.isActive
import lt.oranges.orangchat.data.model.UserActivity
import lt.oranges.orangchat.ui.theme.OrangRadius
import lt.oranges.orangchat.ui.theme.OrangTheme
import lt.oranges.orangchat.util.AppStrings
import lt.oranges.orangchat.util.absoluteUrl
import lt.oranges.orangchat.util.isListeningKind

private val activityClock = flow {
    while (currentCoroutineContext().isActive) {
        emit(System.currentTimeMillis())
        delay(1_000)
    }
}.stateIn(
    CoroutineScope(SupervisorJob() + Dispatchers.Default),
    SharingStarted.WhileSubscribed(5_000),
    System.currentTimeMillis(),
)

private fun formatElapsed(startedAt: String, now: Long): String? = runCatching {
    clock(now - Instant.parse(startedAt).toEpochMilli())
}.getOrNull()

private fun clock(ms: Long): String {
    val total = (ms / 1_000).coerceAtLeast(0)
    val seconds = total % 60
    val minutes = (total / 60) % 60
    val hours = total / 3_600
    return if (hours > 0) "%d:%02d:%02d".format(hours, minutes, seconds)
    else "%d:%02d".format(minutes, seconds)
}

private fun epochMillis(iso: String?): Long? = iso?.let { runCatching { Instant.parse(it).toEpochMilli() }.getOrNull() }

@Composable
private fun TrackProgress(start: Long, end: Long) {
    val now by activityClock.collectAsState()
    val length = end - start
    val elapsed = (now - start).coerceIn(0, length)
    Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.fillMaxWidth().padding(top = 6.dp)) {
        Text(text = clock(elapsed), color = OrangTheme.colors.inkMuted, fontSize = 11.sp)
        Box(
            modifier = Modifier
                .weight(1f)
                .padding(horizontal = 8.dp)
                .height(4.dp)
                .clip(RoundedCornerShape(2.dp))
                .background(OrangTheme.colors.surface1),
        ) {
            Box(
                Modifier
                    .fillMaxHeight()
                    .fillMaxWidth(elapsed.toFloat() / length)
                    .background(OrangTheme.colors.inkSecondary),
            )
        }
        Text(text = clock(length), color = OrangTheme.colors.inkMuted, fontSize = 11.sp)
    }
}

@Composable
private fun elapsedTime(startedAt: String?): String? {
    if (startedAt.isNullOrBlank()) return null
    val now by activityClock.collectAsState()
    return formatElapsed(startedAt, now)
}

@Composable
fun ActivityStatus(
    activities: List<UserActivity>,
    modifier: Modifier = Modifier,
    compact: Boolean = true,
) {
        val context = LocalContext.current
    val activity = activities.firstOrNull { isListeningKind(it.kind) } ?: activities.firstOrNull() ?: return
    val listening = isListeningKind(activity.kind)
    val elapsed = elapsedTime(activity.startedAt)
    val shape = RoundedCornerShape(OrangRadius.xl)
    val artworkSize = if (compact) 20.dp else 64.dp
    val playingLabel = if (listening) AppStrings.get(context, R.string.catalog_listening_to_b35b0e8e) else "Playing "
    if (compact && !activity.source.isNullOrBlank()) {
        Row(modifier = modifier, verticalAlignment = Alignment.CenterVertically) {
            Icon(
                imageVector = if (listening) Icons.Default.MusicNote else Icons.Default.SportsEsports,
                contentDescription = null,
                tint = OrangTheme.colors.success,
                modifier = Modifier.size(14.dp),
            )
            Spacer(Modifier.width(4.dp))
            Text(
                text = activity.source,
                color = OrangTheme.colors.inkMuted,
                fontWeight = FontWeight.Medium,
                fontSize = 11.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        return
    }
    val start = epochMillis(activity.startedAt)
    val end = epochMillis(activity.endsAt)
    Column(
        modifier = if (compact) {
            modifier
        } else {
            modifier
                .fillMaxWidth()
                .clip(shape)
                .background(OrangTheme.colors.surface2)
                .padding(12.dp)
        },
    ) {
    if (!compact) {
        Text(
            text = (playingLabel + (activity.source ?: "")).trim(),
            color = OrangTheme.colors.inkMuted,
            fontWeight = FontWeight.SemiBold,
            fontSize = 12.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.padding(bottom = 8.dp),
        )
    }
    Row(
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (!activity.imageUrl.isNullOrBlank()) {
            AsyncImage(
                model = absoluteUrl(activity.imageUrl),
                contentDescription = null,
                contentScale = ContentScale.Crop,
                modifier = Modifier.size(artworkSize).clip(RoundedCornerShape(4.dp)),
            )
        } else {
            Box(
                modifier = Modifier
                    .size(artworkSize)
                    .clip(RoundedCornerShape(4.dp))
                    .background(OrangTheme.colors.surface2),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = if (listening) Icons.Default.MusicNote else Icons.Default.SportsEsports,
                    contentDescription = null,
                    tint = OrangTheme.colors.inkMuted,
                    modifier = Modifier.size(if (compact) 12.dp else 28.dp),
                )
            }
        }
        Spacer(Modifier.width(if (compact) 4.dp else 10.dp))
        if (compact) {
            Text(
                text = buildString {
                    append(playingLabel)
                    append(activity.name)
                },
                color = OrangTheme.colors.inkMuted,
                fontWeight = FontWeight.Medium,
                fontSize = 11.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f, fill = false),
            )
        } else {
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = activity.name,
                    color = OrangTheme.colors.ink,
                    fontWeight = FontWeight.Bold,
                    fontSize = 14.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                activity.details?.let {
                    Text(
                        text = it,
                        color = OrangTheme.colors.inkMuted,
                        fontSize = 12.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                activity.album?.let {
                    Text(
                        text = it,
                        color = OrangTheme.colors.inkMuted,
                        fontSize = 12.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                if (start != null && end != null && end > start) {
                    TrackProgress(start, end)
                } else {
                    elapsed?.let {
                        Text(text = "for $it", color = OrangTheme.colors.inkMuted, fontSize = 11.sp)
                    }
                }
            }
        }
    }
    }
}