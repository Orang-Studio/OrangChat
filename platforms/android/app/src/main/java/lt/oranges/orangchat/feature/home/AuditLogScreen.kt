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
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import lt.oranges.orangchat.R
import lt.oranges.orangchat.data.model.AuditLogEntry
import lt.oranges.orangchat.ui.components.Text
import lt.oranges.orangchat.ui.theme.OrangTheme
import lt.oranges.orangchat.util.AppStrings

private val ACTION_LABELS = mapOf(
    "server.update" to "updated the server",
    "channel.create" to "created a channel",
    "channel.update" to "updated a channel",
    "channel.delete" to "deleted a channel",
    "role.create" to "created a role",
    "role.update" to "updated a role",
    "role.delete" to "deleted a role",
    "member.kick" to "kicked a member",
    "member.ban" to "banned a member",
    "member.unban" to "unbanned a member",
    "member.timeout" to "timed out a member",
    "member.role_update" to "changed a member's roles",
)

private enum class AuditFilter(val label: String, val prefix: String?) {
    ALL("All", null),
    SERVER("Server", "server."),
    CHANNELS("Channels", "channel."),
    ROLES("Roles", "role."),
    MEMBERS("Members", "member."),
}

@Composable
fun AuditLogScreen(
    entries: List<AuditLogEntry>,
    loading: Boolean,
    onBack: () -> Unit,
    onLoad: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    val c = OrangTheme.colors
    var filter by remember { mutableStateOf(AuditFilter.ALL) }

    LaunchedEffect(Unit) { onLoad() }

    val filtered = remember(entries, filter) {
        val prefix = filter.prefix
        if (prefix == null) entries else entries.filter { it.action.startsWith(prefix) }
    }

    Column(modifier = modifier.fillMaxSize().background(c.surface0)) {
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
                Column {
                    Text(
                        AppStrings.get(context, R.string.catalog_audit_log_3cfc5f1c),
                        color = c.ink,
                        fontWeight = FontWeight.Bold,
                        fontSize = 17.sp,
                    )
                    Text(
                        "SERVER ACTIVITY",
                        color = c.inkMuted,
                        fontSize = 10.sp,
                        fontFamily = FontFamily.Monospace,
                        letterSpacing = 1.2.sp,
                    )
                }
            }
            Box(modifier = Modifier.fillMaxWidth().height(1.dp).background(c.border))
        }

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState())
                .padding(horizontal = 16.dp, vertical = 12.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            AuditFilter.entries.forEach { option ->
                val selected = filter == option
                Text(
                    text = option.label.uppercase(),
                    color = if (selected) c.inkOnPrimary else c.inkSecondary,
                    fontSize = 11.sp,
                    fontFamily = FontFamily.Monospace,
                    fontWeight = FontWeight.SemiBold,
                    letterSpacing = 0.8.sp,
                    modifier = Modifier
                        .background(if (selected) c.primary else c.surface1, RectangleShape)
                        .border(1.dp, if (selected) c.primary else c.border, RectangleShape)
                        .clickable { filter = option }
                        .padding(horizontal = 12.dp, vertical = 7.dp),
                )
            }
        }

        when {
            loading && entries.isEmpty() -> Box(
                modifier = Modifier.fillMaxSize(),
                contentAlignment = Alignment.Center,
            ) { CircularProgressIndicator(color = c.primary) }

            filtered.isEmpty() -> Box(
                modifier = Modifier.fillMaxSize(),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    if (entries.isEmpty()) AppStrings.get(context, R.string.catalog_nothing_has_been_logged_yet_e4080778)
                    else "No matching audit log entries.",
                    color = c.inkMuted,
                    fontSize = 14.sp,
                )
            }

            else -> LazyColumn(
                modifier = Modifier.fillMaxSize(),
                contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 16.dp, vertical = 4.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                items(filtered, key = { it.id }) { entry -> AuditRow(entry) }
                item { Spacer(Modifier.height(12.dp)) }
            }
        }
    }
}

@Composable
private fun AuditRow(entry: AuditLogEntry) {
    val context = LocalContext.current
    val c = OrangTheme.colors
    val changed = remember(entry.id) { entry.changes.keys.toList() }
    val actor = entry.actor?.displayName ?: AppStrings.get(context, R.string.catalog_a_deleted_account_b1c40a9e)

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(c.surface1, RectangleShape)
            .border(1.dp, c.border, RectangleShape)
            .padding(12.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = entry.action.uppercase(),
                color = c.inkSecondary,
                fontSize = 10.sp,
                fontFamily = FontFamily.Monospace,
                letterSpacing = 0.8.sp,
                modifier = Modifier
                    .background(c.surface2, RectangleShape)
                    .border(1.dp, c.border, RectangleShape)
                    .padding(horizontal = 6.dp, vertical = 2.dp),
            )
            Spacer(Modifier.weight(1f))
            Text(
                text = entry.createdAt.take(10),
                color = c.inkMuted,
                fontSize = 11.sp,
                fontFamily = FontFamily.Monospace,
            )
        }
        Text(
            "$actor ${ACTION_LABELS[entry.action] ?: entry.action}",
            color = c.ink,
            fontSize = 14.sp,
            fontWeight = FontWeight.Medium,
        )
        if (changed.isNotEmpty()) {
            Text("Changed: ${changed.joinToString(", ")}", color = c.inkMuted, fontSize = 12.sp)
        }
        entry.reason?.takeIf { it.isNotBlank() }?.let {
            Text("“$it”", color = c.inkSecondary, fontSize = 12.sp)
        }
    }
}