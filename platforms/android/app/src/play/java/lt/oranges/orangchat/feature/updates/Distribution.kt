package lt.oranges.orangchat.feature.updates

import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import lt.oranges.orangchat.BuildConfig
import lt.oranges.orangchat.R
import lt.oranges.orangchat.data.remote.UpdateGate
import lt.oranges.orangchat.ui.components.ButtonVariant
import lt.oranges.orangchat.ui.components.OrangButton
import lt.oranges.orangchat.ui.components.Text
import lt.oranges.orangchat.ui.theme.OrangRadius
import lt.oranges.orangchat.ui.theme.OrangTheme
import lt.oranges.orangchat.util.AppStrings

const val GALLERY_ACCESS = false

@Composable
fun UpdateHost(gate: UpdateGate) {
    val context = LocalContext.current
    val upgradeRequired by gate.upgradeRequired.collectAsStateWithLifecycle()
    if (!upgradeRequired) return
    UpdateRequiredDialog(
        latestVersion = gate.latestVersion,
        onUpdate = {
            openPlayStore(context)
        },
    )
}

@Composable
fun UpdateSection() {
    val c = OrangTheme.colors
    val context = LocalContext.current
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(c.surface3, RoundedCornerShape(OrangRadius.lg))
            .padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Text(
            AppStrings.get(context, R.string.catalog_version_1_s_build_2_s_e3646b68, BuildConfig.VERSION_NAME, BuildConfig.VERSION_CODE),
            color = c.inkSecondary,
            fontSize = 13.sp,
        )
        OrangButton(
            text = AppStrings.get(context, R.string.catalog_update_now_c4cbac00),
            variant = ButtonVariant.Secondary,
            onClick = {
                openPlayStore(context)
            },
        )
    }
}

private fun openPlayStore(context: android.content.Context) {
    context.startActivity(
        Intent(
            Intent.ACTION_VIEW,
            Uri.parse("https://play.google.com/store/apps/details?id=${context.packageName}"),
        ).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
    )
}