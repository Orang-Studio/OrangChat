package lt.oranges.orangchat.feature.auth

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import lt.oranges.orangchat.data.model.PendingLoginApproval
import lt.oranges.orangchat.feature.settings.describeDevice
import lt.oranges.orangchat.ui.components.ButtonVariant
import lt.oranges.orangchat.ui.components.OrangButton
import lt.oranges.orangchat.ui.components.OrangDialog
import lt.oranges.orangchat.ui.components.Text
import lt.oranges.orangchat.ui.theme.OrangTheme

@Composable
fun SignInApprovalDialog(
    approval: PendingLoginApproval,
    busy: Boolean,
    error: String?,
    onApprove: () -> Unit,
    onDeny: () -> Unit,
) {
    val context = LocalContext.current
    val c = OrangTheme.colors
    val deviceLabel = approval.device?.takeIf { it.isNotBlank() }?.let { raw ->
        if (raw.contains("Mozilla") || raw.contains("OrangChat") || raw.contains("Electron")) {
            describeDevice(context, raw)
        } else {
            raw
        }
    } ?: "Unknown device"

    OrangDialog(
        onDismiss = { if (!busy) onDeny() },
        title = "Sign-in request",
        description = "Are you signing in to OrangChat?",
    ) {
        Column(
            modifier = Modifier.fillMaxWidth(),
            verticalArrangement = Arrangement.spacedBy(14.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(c.surface1, RectangleShape)
                    .border(1.dp, c.borderStrong, RectangleShape)
                    .padding(vertical = 14.dp, horizontal = 12.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Text(
                    text = "VERIFICATION CODE",
                    color = c.inkMuted,
                    fontSize = 10.sp,
                    fontFamily = FontFamily.Monospace,
                    letterSpacing = 1.6.sp,
                )
                Box(
                    modifier = Modifier
                        .background(c.surface0, RectangleShape)
                        .border(1.dp, c.borderStrong, RectangleShape)
                        .padding(horizontal = 24.dp, vertical = 10.dp),
                ) {
                    Text(
                        text = approval.code,
                        color = c.ink,
                        fontSize = 30.sp,
                        fontFamily = FontFamily.Monospace,
                        fontWeight = FontWeight.Bold,
                        letterSpacing = 6.sp,
                    )
                }
            }

            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(c.surface1, RectangleShape)
                    .border(1.dp, c.border, RectangleShape)
                    .padding(12.dp),
                verticalArrangement = Arrangement.spacedBy(3.dp),
            ) {
                Text(
                    text = deviceLabel,
                    color = c.ink,
                    fontSize = 14.sp,
                    fontWeight = FontWeight.Medium,
                )
                if (!approval.ip.isNullOrBlank()) {
                    Text(
                        text = approval.ip,
                        color = c.inkMuted,
                        fontSize = 12.sp,
                        fontFamily = FontFamily.Monospace,
                    )
                }
            }

            if (!error.isNullOrBlank()) {
                Text(
                    text = error,
                    color = c.danger,
                    fontSize = 12.sp,
                    textAlign = TextAlign.Center,
                )
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                OrangButton(
                    text = "Deny",
                    onClick = onDeny,
                    variant = ButtonVariant.Secondary,
                    enabled = !busy,
                    modifier = Modifier.weight(1f),
                )
                OrangButton(
                    text = "Yes, it's me",
                    onClick = onApprove,
                    variant = ButtonVariant.Primary,
                    loading = busy,
                    enabled = !busy,
                    modifier = Modifier.weight(1f),
                )
            }
        }
    }
}