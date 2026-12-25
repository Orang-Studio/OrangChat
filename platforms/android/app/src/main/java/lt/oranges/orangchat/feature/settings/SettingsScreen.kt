package lt.oranges.orangchat.feature.settings

import android.content.Context
import android.os.Build
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.ContentCopy
import androidx.compose.material3.Icon
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import lt.oranges.orangchat.BuildConfig
import lt.oranges.orangchat.R
import lt.oranges.orangchat.data.model.PresenceStatus
import lt.oranges.orangchat.data.model.SelfUser
import lt.oranges.orangchat.data.model.Server
import lt.oranges.orangchat.feature.profile.ProfileSettingsSection
import lt.oranges.orangchat.feature.report.PendingReport
import lt.oranges.orangchat.feature.report.ReportKind
import lt.oranges.orangchat.feature.report.ReportProblemDialog
import lt.oranges.orangchat.ui.components.ButtonSize
import lt.oranges.orangchat.ui.components.ButtonVariant
import lt.oranges.orangchat.ui.components.ImageField
import lt.oranges.orangchat.ui.components.OrangButton
import lt.oranges.orangchat.ui.components.Text
import lt.oranges.orangchat.ui.theme.OrangTheme
import lt.oranges.orangchat.ui.theme.windowBackdrop
import lt.oranges.orangchat.ui.theme.ThemePreference
import lt.oranges.orangchat.ui.theme.ThemePreset
import lt.oranges.orangchat.util.AppStrings
import lt.oranges.orangchat.util.LocalePreferences
import kotlin.math.roundToInt

private enum class SettingsPage {
    ROOT,
    PROFILE,
    PROFILE_THEMES,
    APPEARANCE,
    PRIVACY,
    SHARING,
    RINGTONE,
    SECURITY,
    DEVICES,
    ENCRYPTION,
    ACCESSIBILITY,
    LANGUAGE,
    SYSTEM,
    ABOUT,
    DEVELOPER,
}

@Composable
fun SettingsScreen(
    self: SelfUser,
    themePreference: ThemePreference,
    onThemeChange: (ThemePreference) -> Unit,
    onStatusChange: (PresenceStatus) -> Unit,
    onBack: () -> Unit,
    onLogout: () -> Unit,
    modifier: Modifier = Modifier,
    servers: List<Server> = emptyList(),
    connected: Boolean = false,
    startOnProfile: Boolean = false,
    themePreset: ThemePreset = ThemePreset.OBSIDIAN,
    onThemePresetChange: (ThemePreset) -> Unit = {},
    settingsViewModel: SettingsViewModel = hiltViewModel(),
) {
    var page by rememberSaveable { mutableStateOf(if (startOnProfile) SettingsPage.PROFILE else SettingsPage.ROOT) }
    var reporting by rememberSaveable { mutableStateOf(false) }
    val toRoot = { page = SettingsPage.ROOT }

    val rootScroll = rememberScrollState()
    val devicePrefs by settingsViewModel.prefs.collectAsStateWithLifecycle()

    BackHandler(enabled = page != SettingsPage.ROOT, onBack = toRoot)

    val themeSummary = if (themePreference == ThemePreference.SYSTEM) {
        "Auto · ${themePreset.displayName}"
    } else {
        themePreset.displayName
    }

    when (page) {
        SettingsPage.ROOT -> SettingsRoot(
            self = self,
            developerMode = devicePrefs.developerMode,
            onOpen = { page = it },
            onBack = onBack,
            onLogout = onLogout,
            onReportProblem = { reporting = true },
            scrollState = rootScroll,
            themeSummary = themeSummary,
            modifier = modifier,
        )
        SettingsPage.PROFILE -> ProfilePage(self, servers, toRoot, modifier)
        SettingsPage.PROFILE_THEMES -> ProfileThemesScreen(self, toRoot, modifier)
        SettingsPage.APPEARANCE -> AppearancePage(
            self = self,
            themePreference = themePreference,
            onThemeChange = onThemeChange,
            themePreset = themePreset,
            onThemePresetChange = onThemePresetChange,
            onBack = toRoot,
            modifier = modifier,
            vm = settingsViewModel,
        )
        SettingsPage.PRIVACY -> PrivacyScreen(self, toRoot)
        SettingsPage.SHARING -> SharingScreen(toRoot)
        SettingsPage.RINGTONE -> RingtonePage(toRoot, modifier)
        SettingsPage.SECURITY -> SecurityScreen(self = self, hasPassword = self.hasPassword, onBack = toRoot)
        SettingsPage.DEVICES -> DevicesScreen(onBack = toRoot)
        SettingsPage.ENCRYPTION -> EncryptionScreen(onBack = toRoot)
        SettingsPage.ACCESSIBILITY -> AccessibilityScreen(toRoot)
        SettingsPage.LANGUAGE -> LanguagePage(toRoot, modifier)
        SettingsPage.SYSTEM -> SystemScreen(connected = connected, onBack = toRoot)
        SettingsPage.ABOUT -> AboutScreen(appIconUrl = self.appIconUrl, onBack = toRoot)
        SettingsPage.DEVELOPER -> DeveloperPage(
            self = self,
            themePreset = themePreset,
            connected = connected,
            onBack = toRoot,
            modifier = modifier,
        )
    }

    if (reporting) {
        ReportProblemDialog(
            report = PendingReport(kind = ReportKind.MANUAL, message = "Manual report"),
            onDismiss = { reporting = false },
        )
    }
}

@Composable
private fun SettingsRoot(
    self: SelfUser,
    developerMode: Boolean,
    onOpen: (SettingsPage) -> Unit,
    onBack: () -> Unit,
    onLogout: () -> Unit,
    onReportProblem: () -> Unit,
    scrollState: ScrollState,
    themeSummary: String,
    modifier: Modifier = Modifier,
) {
    val c = OrangTheme.colors
    val context = LocalContext.current
    val uriHandler = LocalUriHandler.current
    Column(modifier = modifier.fillMaxSize().windowBackdrop(c.surface0)) {
        SettingsTopBar(
            title = AppStrings.get(context, R.string.catalog_settings_c7f73bb5),
            subtitle = "@${self.username}",
            onBack = onBack,
        )

        Column(
            modifier = Modifier.verticalScroll(scrollState).padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(20.dp),
        ) {
            SettingSection(AppStrings.get(context, R.string.catalog_account_85dfa32c)) {
                SettingsNavRow(
                    AppStrings.get(context, R.string.catalog_profile_ff4fc027),
                    AppStrings.get(context, R.string.catalog_display_name_avatar_bio_accent_css_e2684739),
                    onClick = { onOpen(SettingsPage.PROFILE) },
                )
                SettingsNavRow(
                    AppStrings.get(context, R.string.catalog_profile_themes_3d7fccd2),
                    AppStrings.get(context, R.string.catalog_ready_made_styles_for_your_profile_card_83af5cba),
                    onClick = { onOpen(SettingsPage.PROFILE_THEMES) },
                )
            }

            SettingSection(AppStrings.get(context, R.string.catalog_privacy_security_9bb6e9c0)) {
                SettingsNavRow(
                    AppStrings.get(context, R.string.catalog_privacy_cf01481f),
                    AppStrings.get(context, R.string.catalog_messages_friend_requests_typing_notifications_17b64746),
                    onClick = { onOpen(SettingsPage.PRIVACY) },
                )
                SettingsNavRow(
                    AppStrings.get(context, R.string.catalog_security_f25ce1b8),
                    if (self.twoFactorEnabled) AppStrings.get(context, R.string.catalog_two_factor_is_on_65e04e1d) else AppStrings.get(context, R.string.catalog_two_factor_authentication_edfd617a),
                    onClick = { onOpen(SettingsPage.SECURITY) },
                    trailing = if (self.twoFactorEnabled) AppStrings.get(context, R.string.catalog_on_e0049a66) else null,
                )
                SettingsNavRow(
                    AppStrings.get(context, R.string.catalog_devices_df485c87),
                    AppStrings.get(context, R.string.catalog_where_you_re_signed_in_af00ae96),
                    onClick = { onOpen(SettingsPage.DEVICES) },
                )
                SettingsNavRow(
                    AppStrings.get(context, R.string.catalog_encryption_0af149c2),
                    AppStrings.get(context, R.string.catalog_keys_device_log_verifying_people_0828f752),
                    onClick = { onOpen(SettingsPage.ENCRYPTION) },
                )
            }

            SettingSection(AppStrings.get(context, R.string.catalog_appearance_41def7a0)) {
                SettingsNavRow(
                    AppStrings.get(context, R.string.catalog_appearance_41def7a0),
                    AppStrings.get(context, R.string.catalog_theme_a797e309),
                    onClick = { onOpen(SettingsPage.APPEARANCE) },
                    trailing = themeSummary,
                )
                SettingsNavRow(
                    AppStrings.get(context, R.string.catalog_accessibility_d660049b),
                    AppStrings.get(context, R.string.catalog_text_size_motion_density_a9cc0369),
                    onClick = { onOpen(SettingsPage.ACCESSIBILITY) },
                )
                SettingsNavRow(
                    AppStrings.get(context, R.string.language_title),
                    AppStrings.get(context, R.string.language_subtitle),
                    onClick = { onOpen(SettingsPage.LANGUAGE) },
                    trailing = LocalePreferences.label(context, LocalePreferences.getTag(context)),
                )
            }

            SettingSection(AppStrings.get(context, R.string.catalog_communication_ade0d50c)) {
                SettingsNavRow(
                    AppStrings.get(context, R.string.catalog_camera_microphone_abf47618),
                    AppStrings.get(context, R.string.catalog_call_sharing_defaults_c39b7d94),
                    onClick = { onOpen(SettingsPage.SHARING) },
                )
                SettingsNavRow(
                    AppStrings.get(context, R.string.catalog_call_ringtone_0618e939),
                    AppStrings.get(context, R.string.catalog_what_incoming_calls_sound_like_5a0f66a3),
                    onClick = { onOpen(SettingsPage.RINGTONE) },
                )
            }

            SettingSection(AppStrings.get(context, R.string.catalog_system_bc0792d8)) {
                SettingsNavRow(
                    AppStrings.get(context, R.string.catalog_system_bc0792d8),
                    AppStrings.get(context, R.string.catalog_connection_and_server_info_b1f3ef22),
                    onClick = { onOpen(SettingsPage.SYSTEM) },
                )
                SettingsNavRow(
                    AppStrings.get(context, R.string.settings_report_problem),
                    AppStrings.get(context, R.string.settings_report_problem_subtitle),
                    onClick = onReportProblem,
                )
                SettingsNavRow(
                    AppStrings.get(context, R.string.catalog_about_6b21fb79),
                    AppStrings.get(context, R.string.catalog_version_and_build_3da1c1d8),
                    onClick = { onOpen(SettingsPage.ABOUT) },
                )
                SettingsNavRow(
                    "Privacy Policy",
                    "chat.oranges.lt/privacy",
                    onClick = { uriHandler.openUri("https://chat.oranges.lt/privacy") },
                )
            }

            if (developerMode) {
                SettingSection("Developer") {
                    SettingsNavRow(
                        label = "Developer Tools",
                        subtitle = "User ID, API endpoints, build & debug bundle",
                        onClick = { onOpen(SettingsPage.DEVELOPER) },
                        trailing = "ON",
                    )
                }
            }

            Spacer(Modifier.height(4.dp))
            OrangButton(
                text = AppStrings.get(context, R.string.catalog_log_out_6e78c91f),
                onClick = onLogout,
                variant = ButtonVariant.Danger,
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(12.dp))
        }
    }
}

@Composable
private fun ProfilePage(
    self: SelfUser,
    servers: List<Server>,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val c = OrangTheme.colors
    val context = LocalContext.current
    Column(modifier = modifier.fillMaxSize().windowBackdrop(c.surface0)) {
        SettingsTopBar(AppStrings.get(context, R.string.catalog_profile_ff4fc027), onBack)
        Column(
            modifier = Modifier.verticalScroll(rememberScrollState()).padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(20.dp),
        ) {
            ProfileSettingsSection(self = self, servers = servers)
        }
    }
}

@Composable
private fun AppearancePage(
    self: SelfUser,
    themePreference: ThemePreference,
    onThemeChange: (ThemePreference) -> Unit,
    themePreset: ThemePreset,
    onThemePresetChange: (ThemePreset) -> Unit,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
    vm: SettingsViewModel = hiltViewModel(),
) {
    val context = LocalContext.current
    val c = OrangTheme.colors
    val prefs by vm.prefs.collectAsStateWithLifecycle()
    val iconUploading by vm.appIconUploading.collectAsStateWithLifecycle()
    val iconError by vm.appIconError.collectAsStateWithLifecycle()
    val iconPicker = rememberLauncherForActivityResult(
        ActivityResultContracts.PickVisualMedia(),
    ) { uri -> uri?.let(vm::uploadAppIcon) }

    Column(modifier = modifier.fillMaxSize().windowBackdrop(c.surface0)) {
        SettingsTopBar(
            title = AppStrings.get(context, R.string.catalog_appearance_41def7a0),
            subtitle = themePreset.displayName,
            onBack = onBack,
        )
        Column(
            modifier = Modifier.verticalScroll(rememberScrollState()).padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(22.dp),
        ) {
            SettingSection("Theme Mode") {
                SettingsToggleRow(
                    label = "System Auto",
                    hint = "Follow device light/dark mode automatically.",
                    checked = themePreference == ThemePreference.SYSTEM,
                    onCheckedChange = { followSystem ->
                        if (followSystem) {
                            onThemeChange(ThemePreference.SYSTEM)
                        } else {
                            onThemeChange(if (themePreset.isDark) ThemePreference.DARK else ThemePreference.LIGHT)
                        }
                    },
                )
            }

            SettingSection("Color Themes (${ThemePreset.entries.size})") {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    ThemePreset.entries.chunked(2).forEach { rowPresets ->
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            rowPresets.forEach { preset ->
                                val active = preset == themePreset && themePreference != ThemePreference.SYSTEM
                                val isSelectedPreset = preset == themePreset
                                Column(
                                    modifier = Modifier
                                        .weight(1f)
                                        .background(
                                            if (isSelectedPreset) c.surface2 else c.surface1,
                                            RectangleShape,
                                        )
                                        .border(
                                            width = if (isSelectedPreset) 1.5.dp else 1.dp,
                                            color = if (isSelectedPreset) c.ink else c.border,
                                            shape = RectangleShape,
                                        )
                                        .clickable {
                                            onThemePresetChange(preset)
                                            onThemeChange(if (preset.isDark) ThemePreference.DARK else ThemePreference.LIGHT)
                                        }
                                        .padding(12.dp),
                                    verticalArrangement = Arrangement.spacedBy(8.dp),
                                ) {
                                    Row(
                                        modifier = Modifier.fillMaxWidth(),
                                        verticalAlignment = Alignment.CenterVertically,
                                    ) {
                                        Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                                            preset.swatches.take(4).forEach { swatch ->
                                                Box(
                                                    modifier = Modifier
                                                        .size(14.dp)
                                                        .background(swatch, RectangleShape)
                                                        .border(0.5.dp, c.borderStrong, RectangleShape),
                                                )
                                            }
                                        }
                                        Spacer(Modifier.weight(1f))
                                        if (active || isSelectedPreset) {
                                            Icon(
                                                Icons.Default.Check,
                                                contentDescription = null,
                                                tint = c.ink,
                                                modifier = Modifier.size(15.dp),
                                            )
                                        }
                                    }
                                    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                                        Text(
                                            text = preset.displayName,
                                            color = c.ink,
                                            fontSize = 13.sp,
                                            fontWeight = FontWeight.SemiBold,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                        Text(
                                            text = preset.description,
                                            color = c.inkMuted,
                                            fontSize = 11.sp,
                                            maxLines = 2,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                    }
                                }
                            }
                            if (rowPresets.size == 1) {
                                Spacer(Modifier.weight(1f))
                            }
                        }
                    }
                }
            }

            SettingSection("Chat Background Opacity") {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(c.surface1, RectangleShape)
                        .border(1.dp, c.border, RectangleShape)
                        .padding(horizontal = 14.dp, vertical = 12.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = "Background intensity",
                            color = c.ink,
                            fontSize = 14.sp,
                            fontWeight = FontWeight.Medium,
                            modifier = Modifier.weight(1f),
                        )
                        Text(
                            text = "${(prefs.backgroundOpacity * 100).roundToInt()}%",
                            color = c.ink,
                            fontSize = 13.sp,
                            fontFamily = FontFamily.Monospace,
                            fontWeight = FontWeight.SemiBold,
                        )
                    }
                    Text(
                        text = "Controls how strongly custom chat backgrounds show behind messages.",
                        color = c.inkMuted,
                        fontSize = 12.sp,
                    )
                    Slider(
                        value = prefs.backgroundOpacity,
                        onValueChange = vm::setBackgroundOpacity,
                        valueRange = BG_OPACITY_MIN..BG_OPACITY_MAX,
                        colors = SliderDefaults.colors(
                            thumbColor = c.primary,
                            activeTrackColor = c.primary,
                            inactiveTrackColor = c.surface3,
                        ),
                    )
                }
            }

            SettingSection("Advanced") {
                SettingsToggleRow(
                    label = "Developer Mode",
                    hint = "Show Developer Tools in Settings (user ID, API endpoint, diagnostics).",
                    checked = prefs.developerMode,
                    onCheckedChange = vm::setDeveloperMode,
                )
            }

            SettingSection(AppStrings.get(context, R.string.catalog_app_icon_abde7a74)) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(c.surface1, RectangleShape)
                        .border(1.dp, c.border, RectangleShape)
                        .padding(14.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Text(
                        AppStrings.get(context, R.string.catalog_replaces_the_orangchat_mark_for_you_everywhere_109fab70) +
                            AppStrings.get(context, R.string.catalog_android_cannot_repoint_its_own_launcher_icon_cdbe2f10),
                        color = c.inkMuted,
                        fontSize = 12.sp,
                    )
                    ImageField(
                        label = AppStrings.get(context, R.string.catalog_icon_716f63b9),
                        url = self.appIconUrl,
                        height = 72.dp,
                        square = true,
                        busy = iconUploading,
                        onPick = {
                            iconPicker.launch(
                                PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly),
                            )
                        },
                        onRemove = vm::removeAppIcon,
                    )
                    iconError?.let { Text(it, color = c.danger, fontSize = 12.sp) }
                }
            }
            Spacer(Modifier.height(12.dp))
        }
    }
}

@Composable
private fun DeveloperPage(
    self: SelfUser,
    themePreset: ThemePreset,
    connected: Boolean,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val c = OrangTheme.colors
    val clipboard = LocalClipboardManager.current
    var copiedLabel by remember { mutableStateOf<String?>(null) }

    fun copyValue(label: String, value: String) {
        clipboard.setText(AnnotatedString(value))
        copiedLabel = label
    }

    val debugBundle = remember(self.id, self.username, themePreset.id, connected) {
        buildString {
            appendLine("OrangChat Android Debug Bundle")
            appendLine("User ID: ${self.id}")
            appendLine("Username: @${self.username}")
            appendLine("App Version: ${BuildConfig.VERSION_NAME} (${BuildConfig.VERSION_CODE})")
            appendLine("Build Type: ${if (BuildConfig.DEBUG) "debug" else "release"}")
            appendLine("Application ID: ${BuildConfig.APPLICATION_ID}")
            appendLine("API Base URL: ${BuildConfig.API_BASE_URL}")
            appendLine("Socket URL: ${BuildConfig.SOCKET_URL}")
            appendLine("Socket Connected: $connected")
            appendLine("Theme Preset: ${themePreset.id} (${themePreset.displayName})")
            appendLine("Device: ${Build.MANUFACTURER} ${Build.MODEL} (Android ${Build.VERSION.RELEASE}, SDK ${Build.VERSION.SDK_INT})")
        }.trimEnd()
    }

    Column(modifier = modifier.fillMaxSize().windowBackdrop(c.surface0)) {
        SettingsTopBar(
            title = "Developer Tools",
            subtitle = "DIAGNOSTICS",
            onBack = onBack,
        )
        Column(
            modifier = Modifier.verticalScroll(rememberScrollState()).padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(20.dp),
        ) {
            SettingSection("Identity") {
                DevCopyRow(
                    label = "User ID",
                    value = self.id,
                    onCopy = { copyValue("User ID", self.id) },
                )
                DevCopyRow(
                    label = "Username",
                    value = "@${self.username}",
                    onCopy = { copyValue("Username", self.username) },
                )
            }

            SettingSection("Endpoints") {
                DevCopyRow(
                    label = "API Base URL",
                    value = BuildConfig.API_BASE_URL,
                    onCopy = { copyValue("API URL", BuildConfig.API_BASE_URL) },
                )
                DevCopyRow(
                    label = "Socket URL",
                    value = BuildConfig.SOCKET_URL,
                    onCopy = { copyValue("Socket URL", BuildConfig.SOCKET_URL) },
                )
            }

            SettingSection("Build & Runtime") {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(c.surface1, RectangleShape)
                        .border(1.dp, c.border, RectangleShape)
                        .padding(horizontal = 14.dp, vertical = 6.dp),
                ) {
                    DevInfoRow("Version", "${BuildConfig.VERSION_NAME} (${BuildConfig.VERSION_CODE})")
                    DevInfoRow("Build", if (BuildConfig.DEBUG) "DEBUG" else "RELEASE")
                    DevInfoRow("Package", BuildConfig.APPLICATION_ID)
                    DevInfoRow("Theme", themePreset.id)
                    DevInfoRow("Socket", if (connected) "CONNECTED" else "DISCONNECTED")
                    DevInfoRow("Android", "${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT})", last = true)
                }
            }

            SettingSection("Diagnostics") {
                OrangButton(
                    text = "Copy Debug Bundle",
                    onClick = { copyValue("Debug bundle", debugBundle) },
                    variant = ButtonVariant.Secondary,
                    modifier = Modifier.fillMaxWidth(),
                )
                copiedLabel?.let { label ->
                    Text(
                        text = "$label copied to clipboard.",
                        color = c.inkSecondary,
                        fontSize = 12.sp,
                        fontFamily = FontFamily.Monospace,
                    )
                }
            }
        }
    }
}

@Composable
private fun DevCopyRow(label: String, value: String, onCopy: () -> Unit) {
    val c = OrangTheme.colors
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .background(c.surface1, RectangleShape)
            .border(1.dp, c.border, RectangleShape)
            .clickable(onClick = onCopy)
            .padding(horizontal = 14.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(
                text = label.uppercase(),
                color = c.inkMuted,
                fontSize = 10.sp,
                fontFamily = FontFamily.Monospace,
                letterSpacing = 1.sp,
            )
            Text(
                text = value,
                color = c.ink,
                fontSize = 13.sp,
                fontFamily = FontFamily.Monospace,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
        }
        Row(
            modifier = Modifier
                .background(c.surface2, RectangleShape)
                .border(1.dp, c.borderStrong, RectangleShape)
                .clickable(onClick = onCopy)
                .padding(horizontal = 10.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(5.dp),
        ) {
            Icon(
                Icons.Default.ContentCopy,
                contentDescription = "Copy $label",
                tint = c.inkSecondary,
                modifier = Modifier.size(13.dp),
            )
            Text(
                text = "Copy",
                color = c.ink,
                fontSize = 12.sp,
                fontWeight = FontWeight.Medium,
            )
        }
    }
}

@Composable
private fun DevInfoRow(label: String, value: String, last: Boolean = false) {
    val c = OrangTheme.colors
    Row(
        modifier = Modifier.fillMaxWidth().padding(vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, color = c.inkSecondary, fontSize = 13.sp)
        Spacer(Modifier.weight(1f))
        Text(value, color = c.ink, fontSize = 12.sp, fontFamily = FontFamily.Monospace)
    }
    if (!last) {
        Box(modifier = Modifier.fillMaxWidth().height(1.dp).background(c.border))
    }
}

@Composable
private fun RingtonePage(onBack: () -> Unit, modifier: Modifier = Modifier) {
    val context = LocalContext.current
    val c = OrangTheme.colors
    Column(modifier = modifier.fillMaxSize().windowBackdrop(c.surface0)) {
        SettingsTopBar(AppStrings.get(context, R.string.catalog_call_ringtone_0618e939), onBack)
        Column(
            modifier = Modifier.verticalScroll(rememberScrollState()).padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(20.dp),
        ) {
            SettingSection(AppStrings.get(context, R.string.catalog_call_ringtone_0618e939)) { RingtoneSetting() }
        }
    }
}

@Composable
private fun RingtoneSetting() {
    val context = LocalContext.current
    val c = OrangTheme.colors
    val vm: RingtoneViewModel = hiltViewModel()
    val name by vm.ringtoneName.collectAsStateWithLifecycle()

    val picker = rememberLauncherForActivityResult(
        ActivityResultContracts.OpenDocument(),
    ) { uri -> uri?.let(vm::setRingtone) }

    DisposableEffect(Unit) { onDispose { vm.stopPreview() } }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(c.surface1, RectangleShape)
            .border(1.dp, c.border, RectangleShape)
            .padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text(
            text = name ?: AppStrings.get(context, R.string.catalog_device_default_f9aac6c5),
            color = c.ink,
            fontSize = 14.sp,
            fontWeight = FontWeight.Medium,
        )
        Text(
            text = AppStrings.get(context, R.string.catalog_stored_on_this_device_only_never_uploaded_1373e7ad),
            color = c.inkMuted,
            fontSize = 12.sp,
        )
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OrangButton(
                text = AppStrings.get(context, R.string.catalog_choose_78b7c9f6),
                onClick = { picker.launch(arrayOf("audio/*")) },
                variant = ButtonVariant.Secondary,
                size = ButtonSize.Sm,
            )
            OrangButton(
                text = AppStrings.get(context, R.string.catalog_preview_f1fbb2b4),
                onClick = { vm.previewRingtone() },
                variant = ButtonVariant.Secondary,
                size = ButtonSize.Sm,
            )
            OrangButton(
                text = AppStrings.get(context, R.string.catalog_stop_9e253470),
                onClick = { vm.stopPreview() },
                variant = ButtonVariant.Ghost,
                size = ButtonSize.Sm,
            )
            if (name != null) {
                OrangButton(
                    text = AppStrings.get(context, R.string.catalog_reset_44c57abd),
                    onClick = { vm.useDefaultRingtone() },
                    variant = ButtonVariant.Ghost,
                    size = ButtonSize.Sm,
                )
            }
        }
    }
}

private fun ThemePreference.label(context: Context): String = when (this) {
    ThemePreference.SYSTEM -> AppStrings.get(context, R.string.catalog_system_bc0792d8)
    ThemePreference.DARK -> AppStrings.get(context, R.string.catalog_dark_ae1ef014)
    ThemePreference.LIGHT -> AppStrings.get(context, R.string.catalog_light_a36ef8ab)
}