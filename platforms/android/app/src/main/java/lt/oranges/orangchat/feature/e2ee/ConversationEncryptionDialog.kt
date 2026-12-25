package lt.oranges.orangchat.feature.e2ee
import lt.oranges.orangchat.util.AppStrings
import androidx.compose.ui.platform.LocalContext
import lt.oranges.orangchat.R
import androidx.compose.foundation.background
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material.icons.filled.KeyboardArrowUp
import androidx.compose.material.icons.filled.QrCode
import androidx.compose.material.icons.filled.QrCodeScanner
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.style.TextAlign
import lt.oranges.orangchat.feature.settings.SettingsToggleRow
import lt.oranges.orangchat.ui.components.ConfirmDialog
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Lock
import androidx.compose.material.icons.filled.VerifiedUser
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.foundation.text.KeyboardOptions
import lt.oranges.orangchat.crypto.E2ee
import lt.oranges.orangchat.feature.home.AppViewModel
import lt.oranges.orangchat.feature.settings.E2eeQrImage
import lt.oranges.orangchat.ui.components.ButtonVariant
import lt.oranges.orangchat.ui.components.OrangButton
import lt.oranges.orangchat.ui.components.OrangTextField
import lt.oranges.orangchat.ui.components.Text
import lt.oranges.orangchat.ui.theme.OrangRadius
import lt.oranges.orangchat.ui.theme.OrangTheme

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ConversationEncryptionDialog(
    info: AppViewModel.ConversationEncryptionInfo,
    peerName: String?,
    canScan: Boolean,
    onScan: () -> Unit,
    onSetStrict: ((Boolean) -> Unit)?,
    onRelaxStrict: () -> Unit,
    onResetEncryption: (() -> Unit)?,
    onCompareSafetyNumber: ((String, (AppViewModel.SafetyNumberVerdict) -> Unit) -> Unit)? = null,
    onAcceptIdentity: ((String) -> Unit)? = null,
    onDismiss: () -> Unit,
) {
    val c = OrangTheme.colors
    var accepting by remember { mutableStateOf(false) }
    val clipboard = LocalClipboardManager.current
    var explainerOpen by remember { mutableStateOf(false) }
    var showMyCode by remember { mutableStateOf(false) }
    var moreOpen by remember { mutableStateOf(false) }
    var confirmingReset by remember { mutableStateOf(false) }
    var copied by remember { mutableStateOf(false) }

    val who = peerName ?: "them"
    val accent = if (info.verified) c.success else c.primary

    ModalBottomSheet(
        modifier = Modifier.statusBarsPadding(),
        onDismissRequest = onDismiss,
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        containerColor = c.surface1,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp)
                .padding(bottom = 24.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Box(
                modifier = Modifier.size(80.dp).background(accent.copy(alpha = 0.15f), CircleShape),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    if (info.verified) Icons.Default.VerifiedUser else Icons.Default.Lock,
                    contentDescription = null,
                    tint = accent,
                    modifier = Modifier.size(40.dp),
                )
            }
            Spacer(Modifier.height(16.dp))
            Text(
                if (info.verified) "Private and checked" else "Private chat",
                color = c.ink,
                fontSize = 22.sp,
                fontWeight = FontWeight.Bold,
            )
            Spacer(Modifier.height(6.dp))
            Text(
                when {
                    info.group -> "Only people in this group can read these messages."
                    info.verified -> "You checked that this is really $who."
                    else -> "Only you and $who can read these messages."
                },
                color = c.inkSecondary,
                fontSize = 15.sp,
                textAlign = TextAlign.Center,
            )
            Spacer(Modifier.height(8.dp))
            HowEncryptionWorksLink(onClick = { explainerOpen = true })
            Spacer(Modifier.height(24.dp))

            val changed = info.identityChangedFor
            if (changed != null && onAcceptIdentity != null) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(c.danger.copy(alpha = 0.12f), RoundedCornerShape(OrangRadius.xl2))
                        .padding(14.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Text("$who's security code changed", color = c.danger, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                    Text(
                        "Usually it means a new phone. It can also mean someone is trying to read your chat. Ask them in person or on a call first.",
                        color = c.inkSecondary,
                        fontSize = 13.sp,
                    )
                    OrangButton(
                        text = if (accepting) "Accepting…" else "I asked, it's really them",
                        onClick = {
                            accepting = true
                            onAcceptIdentity(changed)
                        },
                        enabled = !accepting,
                        variant = ButtonVariant.Secondary,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
                Spacer(Modifier.height(16.dp))
            }

            if (!info.group && canScan) {
                Text(
                    if (info.verified) "Check $who again" else "Make sure it's really $who",
                    color = c.ink,
                    fontSize = 16.sp,
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier.fillMaxWidth(),
                )
                Text(
                    "When you're together, scan each other's code.",
                    color = c.inkMuted,
                    fontSize = 13.sp,
                    modifier = Modifier.fillMaxWidth().padding(top = 2.dp, bottom = 10.dp),
                )
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    BigAction(Icons.Default.QrCodeScanner, "Scan their code", primary = true, onClick = onScan)
                    if (info.myCode != null) {
                        BigAction(Icons.Default.QrCode, if (showMyCode) "Hide my code" else "Show my code", primary = false) {
                            showMyCode = !showMyCode
                        }
                    }
                }
                if (showMyCode && info.myCode != null) {
                    Spacer(Modifier.height(12.dp))
                    E2eeQrImage(info.myCode, "My code")
                }
                Spacer(Modifier.height(16.dp))
            }

            if (!info.group && onSetStrict != null) {
                SettingsToggleRow(
                    label = "Only send after checking",
                    hint = "Messages wait until you check $who.",
                    checked = info.strictHere,
                    onCheckedChange = { if (it) onSetStrict(true) else onRelaxStrict() },
                )
                Spacer(Modifier.height(8.dp))
            }

            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(OrangRadius.lg))
                    .clickable { moreOpen = !moreOpen }
                    .padding(vertical = 12.dp, horizontal = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text("More options", color = c.inkSecondary, fontSize = 14.sp, modifier = Modifier.weight(1f))
                Icon(
                    if (moreOpen) Icons.Default.KeyboardArrowUp else Icons.Default.KeyboardArrowDown,
                    contentDescription = null,
                    tint = c.inkMuted,
                )
            }

            AnimatedVisibility(visible = moreOpen) {
                Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    if (info.safetyNumber != null) {
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .background(c.surface3, RoundedCornerShape(OrangRadius.lg))
                                .padding(14.dp),
                            verticalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Text("Not together?", color = c.ink, fontSize = 14.sp, fontWeight = FontWeight.Medium)
                            Text(
                                if (info.group) {
                                    "Read these numbers out to each other. They should be the same for everyone."
                                } else {
                                    "Read these numbers to $who on a normal phone call. They should match."
                                },
                                color = c.inkMuted,
                                fontSize = 13.sp,
                            )
                            Text(
                                info.safetyNumber,
                                color = c.ink,
                                fontFamily = FontFamily.Monospace,
                                fontSize = 15.sp,
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .background(c.surface1, RoundedCornerShape(OrangRadius.lg))
                                    .clickable {
                                        clipboard.setText(AnnotatedString(info.safetyNumber))
                                        copied = true
                                    }
                                    .padding(10.dp),
                            )
                            if (copied) Text("Copied", color = c.success, fontSize = 12.sp)
                            if (onCompareSafetyNumber != null) {
                                TypedSafetyNumberCheck(group = info.group, who = who, onCompare = onCompareSafetyNumber)
                            }
                        }
                    }
                    if (onResetEncryption != null) {
                        OrangButton(
                            text = "Make a new key",
                            onClick = { confirmingReset = true },
                            variant = ButtonVariant.Secondary,
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                }
            }

            if (changed == null || onAcceptIdentity == null) info.error?.let {
                Text(it, color = c.danger, fontSize = 13.sp, modifier = Modifier.fillMaxWidth().padding(top = 8.dp))
            }
        }
    }

    if (explainerOpen) {
        EncryptionExplainerDialog(onDismiss = { explainerOpen = false })
    }

    if (confirmingReset && onResetEncryption != null) {
        ConfirmDialog(
            onDismiss = { confirmingReset = false },
            onConfirm = {
                confirmingReset = false
                onResetEncryption()
                onDismiss()
            },
            title = "Make a new key?",
            message = "Old messages stay readable.",
            confirmText = "Make new key",
        )
    }
}

@Composable
private fun RowScope.BigAction(icon: ImageVector, label: String, primary: Boolean, onClick: () -> Unit) {
    val c = OrangTheme.colors
    Column(
        modifier = Modifier
            .weight(1f)
            .clip(RoundedCornerShape(OrangRadius.xl2))
            .background(if (primary) c.primary else c.surface3)
            .clickable(onClick = onClick)
            .padding(vertical = 16.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Icon(icon, contentDescription = null, tint = if (primary) c.inkOnPrimary else c.ink, modifier = Modifier.size(28.dp))
        Spacer(Modifier.height(6.dp))
        Text(label, color = if (primary) c.inkOnPrimary else c.ink, fontSize = 14.sp, fontWeight = FontWeight.Medium)
    }
}

@Composable
private fun TypedSafetyNumberCheck(
    group: Boolean,
    who: String,
    onCompare: (String, (AppViewModel.SafetyNumberVerdict) -> Unit) -> Unit,
) {
        val context = LocalContext.current
    val c = OrangTheme.colors
    var typed by remember { mutableStateOf("") }
    var verdict by remember { mutableStateOf<AppViewModel.SafetyNumberVerdict?>(null) }
    var comparing by remember { mutableStateOf(false) }

    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        OrangTextField(
            value = typed,
            onValueChange = {
                typed = it
                verdict = null
            },
            label = if (group) {
                "Numbers they read out"
            } else {
                "Numbers $who read out"
            },
            placeholder = "00000 00000 00000 …",
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
            modifier = Modifier.fillMaxWidth(),
        )
        OrangButton(
            text = if (comparing) AppStrings.get(context, R.string.catalog_comparing_ad916050) else "Compare",
            onClick = {
                comparing = true
                onCompare(typed) {
                    verdict = it
                    comparing = false
                }
            },
            enabled = !comparing && typed.isNotBlank(),
            variant = ButtonVariant.Secondary,
            modifier = Modifier.fillMaxWidth(),
        )
        when (verdict) {
            AppViewModel.SafetyNumberVerdict.INCOMPLETE -> Text(
                "Type all ${E2ee.SAFETY_NUMBER_DIGITS} numbers.",
                color = c.inkMuted,
                fontSize = 12.sp,
            )
            AppViewModel.SafetyNumberVerdict.MISMATCH -> Text(
                "They don't match. Check again, and don't send anything until they do.",
                color = c.danger,
                fontSize = 12.sp,
            )
            AppViewModel.SafetyNumberVerdict.MATCH -> Text(
                if (group) {
                    "They match. Everyone here is who they say."
                } else {
                    "They match. It's really $who. Ask them to check on their phone too."
                },
                color = c.success,
                fontSize = 12.sp,
            )
            AppViewModel.SafetyNumberVerdict.UNAVAILABLE -> Text(
                AppStrings.get(context, R.string.catalog_there_is_no_code_to_compare_yet_5ce7929c),
                color = c.inkMuted,
                fontSize = 12.sp,
            )
            null -> Unit
        }
    }
}