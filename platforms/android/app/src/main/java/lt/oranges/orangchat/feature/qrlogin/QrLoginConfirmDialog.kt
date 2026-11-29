package lt.oranges.orangchat.feature.qrlogin

import android.os.SystemClock
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.VerifiedUser
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import kotlinx.coroutines.delay
import lt.oranges.orangchat.R
import lt.oranges.orangchat.feature.home.AppViewModel
import lt.oranges.orangchat.feature.settings.describeDevice
import lt.oranges.orangchat.ui.components.ButtonVariant
import lt.oranges.orangchat.ui.components.OrangButton
import lt.oranges.orangchat.ui.components.OrangDialog
import lt.oranges.orangchat.ui.components.Text
import lt.oranges.orangchat.ui.theme.OrangTheme
import lt.oranges.orangchat.util.AppStrings

private const val APPROVE_BLOCK_SECONDS = 3

@Composable
fun QrLoginConfirmDialog(
    pending: PendingQrLogin,
    appViewModel: AppViewModel = hiltViewModel(),
) {
    val context = LocalContext.current
    val c = OrangTheme.colors
    val busy by appViewModel.qrApproving.collectAsStateWithLifecycle()
    val error by appViewModel.qrError.collectAsStateWithLifecycle()
    val device by appViewModel.qrDevice.collectAsStateWithLifecycle()

    LaunchedEffect(pending) { appViewModel.startQrLogin(pending) }

    var blockedFor by remember(pending.token) { mutableIntStateOf(APPROVE_BLOCK_SECONDS) }
    LaunchedEffect(pending.token, device != null) {
        if (device == null) return@LaunchedEffect
        val deadline = SystemClock.elapsedRealtime() + APPROVE_BLOCK_SECONDS * 1000L
        while (true) {
            val remainingMillis = deadline - SystemClock.elapsedRealtime()
            blockedFor = ((remainingMillis + 999L) / 1000L).toInt().coerceAtLeast(0)
            if (blockedFor == 0) break
            delay(100L)
        }
    }

    OrangDialog(
        onDismiss = { if (!busy) appViewModel.clearPendingQrLogin() },
        title = AppStrings.get(context, R.string.catalog_sign_in_on_the_web_94061c18),
        description = AppStrings.get(context, R.string.catalog_someone_scanned_this_account_s_code_to_cd6f3892),
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            device?.let { d ->
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(14.dp))
                        .background(c.surface2)
                        .padding(12.dp),
                    verticalArrangement = Arrangement.spacedBy(2.dp),
                ) {
                    Text(
                        d.e2ee?.deviceName?.takeIf { it.isNotBlank() } ?: describeDevice(context, d.userAgent),
                        color = c.ink,
                        fontSize = 14.sp,
                        fontWeight = FontWeight.Medium,
                    )
                    Text(
                        d.ip ?: AppStrings.get(context, R.string.catalog_unknown_ip_70fef55a),
                        color = c.inkMuted,
                        fontSize = 12.sp,
                    )
                }
                if (d.willTransferE2ee) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(12.dp))
                            .background(c.success.copy(alpha = 0.12f))
                            .border(1.dp, c.success.copy(alpha = 0.35f), RoundedCornerShape(12.dp))
                            .padding(horizontal = 12.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.Top,
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Icon(
                            imageVector = Icons.Default.VerifiedUser,
                            contentDescription = null,
                            tint = c.success,
                            modifier = Modifier.padding(top = 1.dp).size(16.dp),
                        )
                        Text(
                            text = AppStrings.get(context, R.string.qr_e2ee_transfer_notice),
                            color = c.ink,
                            fontSize = 12.sp,
                            modifier = Modifier.weight(1f),
                        )
                    }
                }
            }
            error?.let {
                Text(it, color = c.danger, fontSize = 13.sp, textAlign = TextAlign.Center)
            }
            Row(
                modifier = Modifier.fillMaxWidth().padding(top = 4.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                OrangButton(
                    text = AppStrings.get(context, R.string.catalog_not_me_1ad9a1eb),
                    onClick = { appViewModel.clearPendingQrLogin() },
                    variant = ButtonVariant.Ghost,
                    modifier = Modifier.weight(1f),
                    enabled = !busy,
                )
                OrangButton(
                    text = if (blockedFor > 0) "Approve ($blockedFor)" else "Approve",
                    onClick = {
                        appViewModel.approveQrLogin(pending) { appViewModel.clearPendingQrLogin() }
                    },
                    modifier = Modifier.weight(1f),
                    loading = busy,
                    enabled = device != null && blockedFor == 0 && !busy,
                )
            }
        }
    }
}