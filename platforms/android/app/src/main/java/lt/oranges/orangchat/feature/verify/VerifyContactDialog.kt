package lt.oranges.orangchat.feature.verify

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.QrCodeScanner
import androidx.compose.material.icons.filled.VerifiedUser
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import lt.oranges.orangchat.R
import lt.oranges.orangchat.feature.home.AppViewModel
import lt.oranges.orangchat.ui.components.DialogActions
import lt.oranges.orangchat.ui.components.OrangDialog
import lt.oranges.orangchat.ui.components.Text
import lt.oranges.orangchat.ui.theme.OrangTheme
import lt.oranges.orangchat.util.AppStrings

@Composable
fun VerifyContactDialog(raw: String, appViewModel: AppViewModel) {
    val context = LocalContext.current
    val c = OrangTheme.colors
    var busy by remember(raw) { mutableStateOf(false) }
    var error by remember(raw) { mutableStateOf<String?>(null) }
    var done by remember(raw) { mutableStateOf(false) }
    val dismiss: () -> Unit = { appViewModel.clearPendingVerify() }

    OrangDialog(
        onDismiss = dismiss,
        dismissible = !busy,
        title = if (done) "Verified" else AppStrings.get(context, R.string.catalog_verify_this_contact_ee09ef5c),
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth()
                    .background(c.surface3, RoundedCornerShape(14.dp))
                    .padding(14.dp),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                val accent = if (done) c.success else c.primary
                Icon(
                    imageVector = if (done) Icons.Default.VerifiedUser else Icons.Default.QrCodeScanner,
                    contentDescription = null,
                    tint = accent,
                    modifier = Modifier.size(40.dp)
                        .background(accent.copy(alpha = 0.14f), CircleShape)
                        .padding(9.dp),
                )
                Text(
                    text = if (done) {
                        "You verified this contact on this device. To let them verify you, show them your code to scan."
                    } else {
                        "OrangChat will compare the code you scanned with the identity the server provides for this contact and save the verified identity on this device."
                    },
                    color = c.inkSecondary,
                    fontSize = 14.sp,
                )
            }
            error?.let { Text(it, color = c.danger, fontSize = 14.sp) }
            if (done) {
                DialogActions(
                    confirmText = AppStrings.get(context, R.string.catalog_done_e9b450d1),
                    onConfirm = dismiss,
                )
            } else {
                DialogActions(
                    confirmText = "Verify",
                    onConfirm = {
                        busy = true
                        error = null
                        appViewModel.verifyScannedContact(raw) { ok, message ->
                            busy = false
                            if (ok) done = true else error = message ?: "Couldn’t verify this contact."
                        }
                    },
                    onDismiss = dismiss,
                    cancelText = AppStrings.get(context, R.string.catalog_not_now_e4571490),
                    loading = busy,
                )
            }
        }
    }
}
