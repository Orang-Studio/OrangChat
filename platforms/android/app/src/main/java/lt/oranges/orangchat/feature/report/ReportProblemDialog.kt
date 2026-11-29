package lt.oranges.orangchat.feature.report

import android.graphics.BitmapFactory
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import lt.oranges.orangchat.R
import lt.oranges.orangchat.ui.components.OrangTextField
import lt.oranges.orangchat.ui.components.Text
import lt.oranges.orangchat.ui.theme.OrangTheme
import lt.oranges.orangchat.util.AppStrings

@Composable
fun ReportProblemDialog(
    report: PendingReport,
    onDismiss: () -> Unit,
    vm: ReportViewModel = hiltViewModel(),
) {
    val context = LocalContext.current
    val c = OrangTheme.colors
    val state by vm.state.collectAsStateWithLifecycle()

    var details by remember(report) { mutableStateOf("") }
    var screenshot by remember(report) { mutableStateOf(report.screenshot) }

    val picker = rememberLauncherForActivityResult(
        ActivityResultContracts.PickVisualMedia(),
    ) { uri ->
        if (uri != null) {
            screenshot = runCatching {
                context.contentResolver.openInputStream(uri)?.use { it.readBytes() }
            }.getOrNull()
        }
    }

    LaunchedEffect(state.sent) {
        if (state.sent) {
            vm.reset()
            onDismiss()
        }
    }

    val title = AppStrings.get(
        context,
        when (report.kind) {
            ReportKind.CRASH -> R.string.report_crash_title
            ReportKind.SHAKE -> R.string.report_shake_title
            ReportKind.MANUAL -> R.string.report_problem_title
        },
    )
    val body = AppStrings.get(
        context,
        if (report.kind == ReportKind.CRASH) R.string.report_crash_body
        else R.string.report_problem_body,
    )

    val thumbnail = remember(screenshot) {
        screenshot?.let {
            runCatching { BitmapFactory.decodeByteArray(it, 0, it.size) }.getOrNull()
        }
    }

    AlertDialog(
        onDismissRequest = { if (!state.sending) onDismiss() },
        title = { Text(title, color = c.ink) },
        text = {
            Column(
                modifier = Modifier.fillMaxWidth().verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Text(body, color = c.inkSecondary)

                OrangTextField(
                    value = details,
                    onValueChange = { details = it.take(2_000) },
                    label = AppStrings.get(context, R.string.report_details_label),
                    placeholder = AppStrings.get(context, R.string.report_details_placeholder),
                    singleLine = false,
                    enabled = !state.sending,
                )

                if (thumbnail != null) {
                    Image(
                        bitmap = thumbnail.asImageBitmap(),
                        contentDescription = AppStrings.get(
                            context,
                            R.string.report_screenshot_attached,
                        ),
                        contentScale = ContentScale.Crop,
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(160.dp)
                            .clip(RoundedCornerShape(10.dp)),
                    )
                }

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    TextButton(
                        enabled = !state.sending,
                        onClick = {
                            picker.launch(
                                PickVisualMediaRequest(
                                    ActivityResultContracts.PickVisualMedia.ImageOnly,
                                ),
                            )
                        },
                    ) {
                        Text(
                            AppStrings.get(context, R.string.report_attach_screenshot),
                            color = c.primary,
                            fontSize = 13.sp,
                        )
                    }
                    if (screenshot != null) {
                        TextButton(
                            enabled = !state.sending,
                            onClick = { screenshot = null },
                        ) {
                            Text(
                                AppStrings.get(context, R.string.report_remove_screenshot),
                                color = c.inkMuted,
                                fontSize = 13.sp,
                            )
                        }
                    }
                }

                if (state.failed) {
                    Text(
                        AppStrings.get(context, R.string.report_failed),
                        color = c.danger,
                        fontSize = 13.sp,
                        modifier = Modifier.padding(top = 4.dp),
                    )
                }
            }
        },
        dismissButton = {
            TextButton(enabled = !state.sending, onClick = onDismiss) {
                Text(
                    AppStrings.get(
                        context,
                        if (report.kind == ReportKind.CRASH) R.string.report_not_now
                        else R.string.report_cancel,
                    ),
                    color = c.inkSecondary,
                )
            }
        },
        confirmButton = {
            TextButton(
                enabled = !state.sending,
                onClick = { vm.send(report, details, screenshot) },
            ) {
                Text(
                    AppStrings.get(
                        context,
                        if (state.sending) R.string.report_sending else R.string.report_send,
                    ),
                    color = c.primary,
                )
            }
        },
    )
}