package lt.oranges.orangchat.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Close
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.ModalBottomSheetProperties
import androidx.compose.material3.SheetValue
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import lt.oranges.orangchat.R
import lt.oranges.orangchat.ui.theme.OrangTheme
import lt.oranges.orangchat.util.AppStrings

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun OrangDialog(
    onDismiss: () -> Unit,
    title: String,
    modifier: Modifier = Modifier,
    description: String? = null,
    dismissible: Boolean = true,
    content: @Composable () -> Unit,
) {
    val c = OrangTheme.colors
    val canDismiss by rememberUpdatedState(dismissible)
    val sheetState = rememberModalBottomSheetState(
        skipPartiallyExpanded = true,
        confirmValueChange = remember { { value -> canDismiss || value != SheetValue.Hidden } },
    )
    // A caller can decline dismissal (for example while approving a sign-in).
    // If it keeps composing the dialog after a swipe, restore the hidden sheet.
    var dismissRequests by remember { mutableIntStateOf(0) }
    LaunchedEffect(dismissRequests) {
        if (dismissRequests > 0 && !sheetState.isVisible) sheetState.show()
    }
    ModalBottomSheet(
        modifier = Modifier.statusBarsPadding(),
        onDismissRequest = {
            if (canDismiss) onDismiss()
            dismissRequests++
        },
        sheetState = sheetState,
        properties = ModalBottomSheetProperties(shouldDismissOnBackPress = dismissible),
        shape = RoundedCornerShape(topStart = 20.dp, topEnd = 20.dp),
        containerColor = c.surface2,
        contentColor = c.ink,
        scrimColor = Color.Black.copy(alpha = 0.6f),
        dragHandle = {
            Box(
                Modifier.padding(vertical = 12.dp)
                    .size(36.dp, 4.dp)
                    .background(c.inkMuted.copy(alpha = 0.4f), CircleShape),
            )
        },
    ) {
        Column(
            modifier = modifier
                .fillMaxWidth()
                .navigationBarsPadding()
                .imePadding()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp)
                .padding(bottom = 20.dp),
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Text(
                    text = title,
                    color = c.ink,
                    fontSize = 19.sp,
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier.weight(1f),
                )
                if (dismissible) {
                    Icon(
                        imageVector = Icons.Default.Close,
                        contentDescription = AppStrings.get(LocalContext.current, R.string.report_close),
                        tint = c.inkSecondary,
                        modifier = Modifier.size(32.dp)
                            .clip(CircleShape)
                            .background(c.surface4)
                            .clickable(onClick = onDismiss)
                            .padding(7.dp),
                    )
                }
            }
            if (description != null) {
                Text(
                    text = description,
                    color = c.inkSecondary,
                    fontSize = 14.sp,
                    modifier = Modifier.padding(top = 6.dp),
                )
            }
            Column(
                modifier = Modifier.fillMaxWidth().padding(top = 16.dp),
            ) { content() }
        }
    }
}

@Composable
internal fun DialogActions(
    confirmText: String,
    onConfirm: () -> Unit,
    onDismiss: (() -> Unit)? = null,
    cancelText: String = "Cancel",
    destructive: Boolean = false,
    loading: Boolean = false,
    enabled: Boolean = true,
) {
    val c = OrangTheme.colors
    val shape = RoundedCornerShape(14.dp)
    val button = Modifier.fillMaxWidth().heightIn(min = 48.dp)
    val background = if (destructive) c.danger else c.primary
    val foreground = if (destructive) Color.White else c.inkOnPrimary

    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Button(
            onClick = onConfirm,
            enabled = enabled && !loading,
            modifier = button,
            shape = shape,
            colors = ButtonDefaults.buttonColors(
                containerColor = background,
                contentColor = foreground,
                disabledContainerColor = if (loading) background else c.surface4,
                disabledContentColor = if (loading) foreground else c.inkMuted,
            ),
        ) {
            if (loading) {
                CircularProgressIndicator(
                    modifier = Modifier.padding(end = 8.dp).size(16.dp),
                    color = foreground,
                    strokeWidth = 2.dp,
                )
            }
            Text(confirmText, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
        }
        if (onDismiss != null) {
            Button(
                onClick = onDismiss,
                enabled = !loading,
                modifier = button,
                shape = shape,
                colors = ButtonDefaults.buttonColors(
                    containerColor = c.surface3,
                    contentColor = c.inkSecondary,
                    disabledContainerColor = c.surface3,
                    disabledContentColor = c.inkMuted,
                ),
            ) {
                Text(cancelText, fontSize = 15.sp, fontWeight = FontWeight.Medium)
            }
        }
    }
}

@Composable
fun ConfirmDialog(
    onDismiss: () -> Unit,
    onConfirm: () -> Unit,
    title: String,
    message: String,
    confirmText: String = "Confirm",
    cancelText: String = "Cancel",
    destructive: Boolean = false,
    loading: Boolean = false,
) {
    OrangDialog(
        onDismiss = onDismiss,
        title = title,
        description = message,
        dismissible = !loading,
    ) {
        DialogActions(
            confirmText = confirmText,
            onConfirm = onConfirm,
            onDismiss = onDismiss,
            cancelText = cancelText,
            destructive = destructive,
            loading = loading,
        )
    }
}
