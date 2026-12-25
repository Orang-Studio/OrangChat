package lt.oranges.orangchat.feature.updates

import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext
import lt.oranges.orangchat.R
import lt.oranges.orangchat.ui.components.DialogActions
import lt.oranges.orangchat.ui.components.OrangDialog
import lt.oranges.orangchat.util.AppStrings

@Composable
fun UpdateRequiredDialog(
    latestVersion: String?,
    onUpdate: () -> Unit,
) {
    val context = LocalContext.current
    val instruction = latestVersion?.let { " Update to $it to continue." }
        ?: AppStrings.get(context, R.string.catalog_update_to_continue_27e65968)
    OrangDialog(
        onDismiss = {},
        dismissible = false,
        title = AppStrings.get(context, R.string.catalog_update_required_f440d880),
        description = AppStrings.get(
            context,
            R.string.catalog_this_version_of_orangchat_is_no_longer_91b823d1,
        ) + instruction,
    ) {
        DialogActions(confirmText = "Update", onConfirm = onUpdate)
    }
}
