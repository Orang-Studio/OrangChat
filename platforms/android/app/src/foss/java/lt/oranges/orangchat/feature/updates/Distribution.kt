package lt.oranges.orangchat.feature.updates

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import lt.oranges.orangchat.BuildConfig
import lt.oranges.orangchat.R
import lt.oranges.orangchat.data.remote.UpdateGate
import lt.oranges.orangchat.ui.components.ButtonSize
import lt.oranges.orangchat.ui.components.ButtonVariant
import lt.oranges.orangchat.ui.components.OrangButton
import lt.oranges.orangchat.ui.components.Text
import lt.oranges.orangchat.ui.theme.OrangRadius
import lt.oranges.orangchat.ui.theme.OrangTheme
import lt.oranges.orangchat.util.AppStrings
import lt.oranges.orangchat.util.UpdateChannel

const val GALLERY_ACCESS = true

@Composable
fun UpdateHost(gate: UpdateGate) {
    val context = LocalContext.current
    val vm: UpdateViewModel = hiltViewModel()
    val state by vm.state.collectAsStateWithLifecycle()
    val upgradeRequired by gate.upgradeRequired.collectAsStateWithLifecycle()
    var dismissedVersion by rememberSaveable { mutableStateOf<String?>(null) }
    LaunchedEffect(Unit) { vm.check() }

    if (upgradeRequired) {
        UpdateRequiredDialog(
            latestVersion = gate.latestVersion,
            onUpdate = {
                if (vm.canInstall()) vm.check()
                else context.startActivity(vm.installPermissionIntent())
            },
        )
        return
    }
    val available = state as? UpdateUiState.Available ?: return
    if (dismissedVersion == available.manifest.versionName) return
    UpdateAvailableDialog(
        manifest = available.manifest,
        onDismiss = { dismissedVersion = available.manifest.versionName },
        onUpdate = {
            if (vm.canInstall()) vm.download(available.manifest)
            else context.startActivity(vm.installPermissionIntent())
        },
    )
}

@Composable
fun UpdateSection() {
    val c = OrangTheme.colors
    val vm: UpdateViewModel = hiltViewModel()
    val state by vm.state.collectAsStateWithLifecycle()
    val channel by vm.channel.collectAsStateWithLifecycle()
    val context = LocalContext.current

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(c.surface3, RoundedCornerShape(OrangRadius.lg))
            .padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        val status = when (val s = state) {
            is UpdateUiState.Idle -> AppStrings.get(context, R.string.catalog_version_1_s_build_2_s_e3646b68, BuildConfig.VERSION_NAME, BuildConfig.VERSION_CODE)
            is UpdateUiState.Checking -> AppStrings.get(context, R.string.catalog_checking_820d6004)
            is UpdateUiState.UpToDate -> AppStrings.get(context, R.string.catalog_you_re_on_the_latest_version_182b7c69)
            is UpdateUiState.Available -> AppStrings.get(context, R.string.catalog_version_1_s_is_available_e41095b0, s.manifest.versionName)
            is UpdateUiState.Downloading -> AppStrings.get(context, R.string.catalog_downloading_1_s_66b84142, s.manifest.versionName)
            is UpdateUiState.ReadyToInstall -> AppStrings.get(context, R.string.catalog_follow_the_installer_to_finish_updating_2742868e)
            is UpdateUiState.Failed -> s.message
        }
        Text(
            status,
            color = if (state is UpdateUiState.Failed) c.danger else c.inkSecondary,
            fontSize = 13.sp,
        )

        (state as? UpdateUiState.Downloading)?.let { s ->
            LinearProgressIndicator(
                progress = { s.progress },
                color = c.primary,
                trackColor = c.surface1,
                modifier = Modifier.fillMaxWidth().height(3.dp),
            )
        }

        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OrangButton(
                text = AppStrings.get(context, R.string.catalog_update_channel_stable_4f19c2ab),
                variant = if (channel == UpdateChannel.STABLE) ButtonVariant.Primary else ButtonVariant.Secondary,
                size = ButtonSize.Sm,
                onClick = { vm.setChannel(UpdateChannel.STABLE) },
            )
            OrangButton(
                text = AppStrings.get(context, R.string.catalog_update_channel_dev_9d3a71e0),
                variant = if (channel == UpdateChannel.DEV) ButtonVariant.Primary else ButtonVariant.Secondary,
                size = ButtonSize.Sm,
                onClick = { vm.setChannel(UpdateChannel.DEV) },
            )
        }

        when (val s = state) {
            is UpdateUiState.Available ->
                OrangButton(
                    text = if (vm.canInstall()) AppStrings.get(context, R.string.catalog_download_install_7db0bddc) else AppStrings.get(context, R.string.catalog_allow_installs_first_a339d45d),
                    onClick = {
                        if (vm.canInstall()) vm.download(s.manifest)
                        else context.startActivity(vm.installPermissionIntent())
                    },
                )

            is UpdateUiState.Downloading -> Unit

            else ->
                OrangButton(
                    text = AppStrings.get(context, R.string.catalog_check_for_updates_736b9062),
                    variant = ButtonVariant.Secondary,
                    loading = state is UpdateUiState.Checking,
                    onClick = vm::check,
                )
        }
    }
}