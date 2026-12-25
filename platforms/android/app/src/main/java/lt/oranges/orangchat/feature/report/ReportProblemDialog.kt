package lt.oranges.orangchat.feature.report

import android.widget.Toast
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.filled.Photo
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalTextStyle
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
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import coil.compose.AsyncImage
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import lt.oranges.orangchat.R
import lt.oranges.orangchat.ui.components.DialogActions
import lt.oranges.orangchat.ui.components.OrangDialog
import lt.oranges.orangchat.ui.components.Text
import lt.oranges.orangchat.ui.theme.OrangTheme
import lt.oranges.orangchat.util.AppStrings

@Composable
fun ReportProblemDialog(
    report: PendingReport,
    onDismiss: () -> Unit,
    person: String? = null,
    vm: ReportViewModel = hiltViewModel(),
) {
    val context = LocalContext.current
    val c = OrangTheme.colors
    val state by vm.state.collectAsStateWithLifecycle()
    val scope = rememberCoroutineScope()
    var details by remember(report) { mutableStateOf("") }
    var screenshot by remember(report) { mutableStateOf(report.screenshot) }
    var attaching by remember(report) { mutableStateOf(false) }
    var attachmentFailed by remember(report) { mutableStateOf(false) }

    val picker = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri ->
        if (uri != null) {
            attaching = true
            scope.launch {
                val bytes = withContext(Dispatchers.IO) {
                    runCatching { context.contentResolver.openInputStream(uri)?.use { it.readBytes() } }
                        .getOrNull()
                }
                attachmentFailed = bytes == null || bytes.isEmpty()
                if (bytes != null && bytes.isNotEmpty()) screenshot = bytes
                attaching = false
            }
        }
    }
    val pick = {
        picker.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly))
    }

    LaunchedEffect(state.sent) {
        if (state.sent) {
            Toast.makeText(
                context,
                AppStrings.get(context, R.string.catalog_report_received_2568a541),
                Toast.LENGTH_SHORT,
            ).show()
            vm.reset()
            onDismiss()
        }
    }

    val title = person?.let { "Report $it" } ?: AppStrings.get(
        context,
        when (report.kind) {
            ReportKind.CRASH -> R.string.report_crash_title
            ReportKind.SHAKE -> R.string.report_shake_title
            ReportKind.MANUAL -> R.string.report_problem_title
        },
    )
    val body = if (person != null) "Tell us what they did and where it happened." else AppStrings.get(
        context,
        if (report.kind == ReportKind.CRASH) R.string.report_crash_body
        else R.string.report_problem_body,
    )
    val dismiss = {
        vm.reset()
        onDismiss()
    }
    val shape = RoundedCornerShape(14.dp)
    val canAttach = !state.sending && !attaching

    OrangDialog(
        onDismiss = dismiss,
        dismissible = !state.sending,
        title = title,
        description = body,
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
            BasicTextField(
                value = details,
                onValueChange = { details = it.take(2_000) },
                enabled = !state.sending,
                minLines = 4,
                maxLines = 6,
                textStyle = LocalTextStyle.current.copy(color = c.ink, fontSize = 15.sp),
                cursorBrush = SolidColor(c.primary),
                modifier = Modifier.fillMaxWidth().background(c.surface3, shape).padding(14.dp),
                decorationBox = { input ->
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(
                            AppStrings.get(context, R.string.report_details_label),
                            fontSize = 14.sp,
                            fontWeight = FontWeight.SemiBold,
                            color = c.ink,
                        )
                        Box {
                            if (details.isEmpty()) {
                                Text(
                                    if (person != null) "Spam, threats, harassment..."
                                    else AppStrings.get(context, R.string.report_details_placeholder),
                                    color = c.inkMuted,
                                    fontSize = 15.sp,
                                )
                            }
                            input()
                        }
                    }
                },
            )
            Column(modifier = Modifier.fillMaxWidth().clip(shape).background(c.surface3)) {
                if (screenshot == null) {
                    Row(
                        modifier = Modifier.fillMaxWidth()
                            .clickable(enabled = canAttach, onClick = pick)
                            .padding(14.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        Icon(Icons.Default.Photo, contentDescription = null, tint = c.inkSecondary)
                        Text(
                            AppStrings.get(context, R.string.report_attach_screenshot),
                            modifier = Modifier.weight(1f),
                            color = c.ink,
                            fontSize = 15.sp,
                            fontWeight = FontWeight.Medium,
                        )
                        if (attaching) {
                            CircularProgressIndicator(Modifier.size(18.dp), color = c.primary, strokeWidth = 2.dp)
                        } else {
                            Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, contentDescription = null, tint = c.inkMuted)
                        }
                    }
                } else {
                    AsyncImage(
                        model = screenshot,
                        contentDescription = AppStrings.get(context, R.string.report_screenshot_attached),
                        contentScale = ContentScale.Fit,
                        modifier = Modifier.fillMaxWidth().height(160.dp).background(c.surface1),
                    )
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(10.dp),
                        horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        if (attaching) {
                            CircularProgressIndicator(Modifier.size(18.dp), color = c.primary, strokeWidth = 2.dp)
                        }
                        Text(
                            "Replace",
                            color = c.ink,
                            fontSize = 14.sp,
                            modifier = Modifier.clip(CircleShape).background(c.surface4)
                                .clickable(enabled = canAttach, onClick = pick)
                                .padding(horizontal = 14.dp, vertical = 8.dp),
                        )
                        Text(
                            AppStrings.get(context, R.string.report_remove_screenshot),
                            color = c.danger,
                            fontSize = 14.sp,
                            modifier = Modifier.clip(CircleShape).background(c.danger.copy(alpha = 0.12f))
                                .clickable(enabled = canAttach) {
                                    screenshot = null
                                    attachmentFailed = false
                                }
                                .padding(horizontal = 14.dp, vertical = 8.dp),
                        )
                    }
                }
            }

            if (state.failed || attachmentFailed) {
                Text(
                    if (attachmentFailed) "Couldn’t open that screenshot. Try another image."
                    else AppStrings.get(context, R.string.report_failed),
                    color = c.danger,
                    fontSize = 14.sp,
                    modifier = Modifier.fillMaxWidth().background(c.danger.copy(alpha = 0.12f), shape).padding(12.dp),
                )
            }
            DialogActions(
                confirmText = AppStrings.get(context, if (state.sending) R.string.report_sending else R.string.report_send),
                onConfirm = { vm.send(report, details, screenshot) },
                onDismiss = dismiss,
                cancelText = AppStrings.get(
                    context,
                    if (report.kind == ReportKind.CRASH) R.string.report_not_now else R.string.report_cancel,
                ),
                enabled = !attaching,
                loading = state.sending,
            )
        }
    }
}
