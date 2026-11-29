package lt.oranges.orangchat.feature.profile

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.canhub.cropper.CropImageView
import lt.oranges.orangchat.R
import lt.oranges.orangchat.data.model.CommunityTag
import lt.oranges.orangchat.data.model.SelfUser
import lt.oranges.orangchat.data.model.Server
import lt.oranges.orangchat.data.model.User
import lt.oranges.orangchat.data.remote.jsonNullable
import lt.oranges.orangchat.ui.components.ButtonVariant
import lt.oranges.orangchat.ui.components.ColorSwatchField
import lt.oranges.orangchat.ui.components.CommunityTagBadge
import lt.oranges.orangchat.ui.components.OrangButton
import lt.oranges.orangchat.ui.components.OrangTabs
import lt.oranges.orangchat.ui.components.OrangTextField
import lt.oranges.orangchat.ui.components.Text
import lt.oranges.orangchat.ui.components.rememberCropImageLauncher
import lt.oranges.orangchat.ui.theme.OrangRadius
import lt.oranges.orangchat.ui.theme.OrangTheme
import lt.oranges.orangchat.ui.theme.UserNameText
import lt.oranges.orangchat.util.AppStrings
import lt.oranges.orangchat.util.PROFILE_CSS_MAX_LEN
import lt.oranges.orangchat.util.resolveWidgetLayout

private val ACCENT_COLORS = listOf(
    0xFF6A1A, 0xE85D04, 0xF0554C, 0xE2AB35,
    0x3FBD6E, 0x4F9FF2, 0x7C6FF0, 0xC45BD6,
)

private val NAME_COLORS = listOf(
    0xFF6A1A, 0xF43F5E, 0xEC4899, 0xA855F7,
    0x6366F1, 0x3B82F6, 0x06B6D4, 0x10B981,
)

private val NAME_GRADIENTS = listOf(
    0xFF6A1A to 0xF43F5E,
    0xEC4899 to 0xA855F7,
    0x06B6D4 to 0x6366F1,
    0x84CC16 to 0x10B981,
    0xEAB308 to 0xF97316,
    0xA855F7 to 0x3B82F6,
)

private const val PANE_IDENTITY = 0
private const val PANE_WIDGETS = 1
private const val PANE_THEME = 2

private const val BANNER_ASPECT_X = 3
private const val BANNER_ASPECT_Y = 1

@Composable
fun ProfileSettingsSection(
    self: SelfUser,
    modifier: Modifier = Modifier,
    servers: List<Server> = emptyList(),
    vm: ProfileViewModel = hiltViewModel(),
    catalogVm: WidgetCatalogViewModel = hiltViewModel(),
) {
    val context = LocalContext.current
    val c = OrangTheme.colors
    val state by vm.state.collectAsStateWithLifecycle()
    val catalog by catalogVm.state.collectAsStateWithLifecycle()

    val initialCommunityTagServerId = self.communityTagServerId ?: self.communityTag?.serverId
    val taggedServers = remember(servers) { servers.filter { !it.communityTag.isNullOrBlank() } }

    var pane by remember { mutableStateOf(PANE_IDENTITY) }
    var displayName by remember(self.displayName) { mutableStateOf(self.displayName) }
    var username by remember(self.username) { mutableStateOf(self.username) }
    var pronouns by remember(self.pronouns) { mutableStateOf(self.pronouns.orEmpty()) }
    var bio by remember(self.bio) { mutableStateOf(self.bio.orEmpty()) }
    var typingText by remember(self.typingText) { mutableStateOf(self.typingText.orEmpty()) }
    var accentColor by remember(self.accentColor) { mutableStateOf(self.accentColor) }
    var nameColor by remember(self.nameColor) { mutableStateOf(self.nameColor) }
    var nameColorEnd by remember(self.nameColorEnd) { mutableStateOf(self.nameColorEnd) }
    var nameFont by remember(self.nameFont) { mutableStateOf(self.nameFont) }
    var profileCss by remember(self.profileCss) { mutableStateOf(self.profileCss.orEmpty()) }
    var communityTagServerId by remember(initialCommunityTagServerId) {
        mutableStateOf(initialCommunityTagServerId)
    }
    var widgets by remember(self.profileWidgets) {
        mutableStateOf(resolveWidgetLayout(self.profileWidgets))
    }

    val selectedEffect = extractProfileEffect(profileCss)
    val onSelectEffect: (ProfileEffectId) -> Unit = { effect ->
        profileCss = setProfileEffectInCss(profileCss, effect).take(PROFILE_CSS_MAX_LEN)
    }

    val cropAvatar = rememberCropImageLauncher(
        aspectRatioX = 1,
        aspectRatioY = 1,
        cropShape = CropImageView.CropShape.OVAL,
    ) { cropped -> vm.uploadImage(cropped, ImageKind.AVATAR) }

    val cropBanner = rememberCropImageLauncher(
        aspectRatioX = BANNER_ASPECT_X,
        aspectRatioY = BANNER_ASPECT_Y,
    ) { cropped -> vm.uploadImage(cropped, ImageKind.BANNER) }

    val avatarPicker = rememberLauncherForActivityResult(
        ActivityResultContracts.PickVisualMedia(),
    ) { uri -> uri?.let(cropAvatar) }

    val bannerPicker = rememberLauncherForActivityResult(
        ActivityResultContracts.PickVisualMedia(),
    ) { uri -> uri?.let(cropBanner) }

    val imageRequest = PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly)

    val previewCommunityTag = remember(communityTagServerId, taggedServers, self.communityTag) {
        when (val selectedId = communityTagServerId) {
            null -> null
            else -> taggedServers.firstOrNull { it.id == selectedId }?.let { srv ->
                CommunityTag(
                    serverId = srv.id,
                    serverName = srv.name,
                    tag = srv.communityTag.orEmpty(),
                    icon = srv.communityTagIcon ?: "flame",
                    color = srv.communityTagColor,
                )
            } ?: self.communityTag?.takeIf { it.serverId == selectedId }
        }
    }

    val previewUser = self.asUser().copy(
        displayName = displayName.ifBlank { self.displayName },
        username = username.ifBlank { self.username },
        pronouns = pronouns.trim().ifBlank { null },
        bio = bio.trim().ifBlank { null },
        accentColor = accentColor,
        nameColor = nameColor,
        nameColorEnd = nameColorEnd,
        nameFont = nameFont,
        profileCss = profileCss.ifBlank { null },
        profileWidgets = widgets,
        communityTag = previewCommunityTag,
    )
    val baseline = resolveWidgetLayout(self.profileWidgets)
    val dirty = displayName.trim() != self.displayName ||
        username.trim() != self.username ||
        pronouns.trim().ifBlank { null } != self.pronouns ||
        bio.trim().ifBlank { null } != self.bio ||
        typingText.trim().ifBlank { null } != self.typingText ||
        accentColor != self.accentColor ||
        nameColor != self.nameColor ||
        nameColorEnd != self.nameColorEnd ||
        nameFont != self.nameFont ||
        profileCss.ifBlank { null } != self.profileCss ||
        communityTagServerId != initialCommunityTagServerId ||
        widgets != baseline

    Column(modifier = modifier, verticalArrangement = Arrangement.spacedBy(16.dp)) {
        ProfileCard(
            user = previewUser,
            presence = self.status,
            edit = if (pane == PANE_THEME) null else ProfileCardEdit(
                onPickAvatar = { avatarPicker.launch(imageRequest) },
                onPickBanner = { bannerPicker.launch(imageRequest) },
                busy = state.uploading,
            ),
        )

        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Text(
                text = AppStrings.get(context, R.string.profile_preview_hint),
                color = c.inkMuted,
                fontSize = 12.sp,
                modifier = Modifier.weight(1f),
            )
            if (!self.avatarUrl.isNullOrBlank()) {
                Text(
                    text = AppStrings.get(context, R.string.profile_remove_avatar),
                    color = c.inkMuted,
                    fontSize = 12.sp,
                    modifier = Modifier.clickable { vm.removeImage(ImageKind.AVATAR) },
                )
            }
            if (!self.bannerUrl.isNullOrBlank()) {
                Text(
                    text = AppStrings.get(context, R.string.profile_remove_banner),
                    color = c.inkMuted,
                    fontSize = 12.sp,
                    modifier = Modifier.clickable { vm.removeImage(ImageKind.BANNER) },
                )
            }
        }

        OrangTabs(
            tabs = listOf(
                AppStrings.get(context, R.string.profile_pane_identity),
                AppStrings.get(context, R.string.profile_pane_widgets),
                AppStrings.get(context, R.string.profile_pane_theme),
            ),
            selectedIndex = pane,
            onSelect = { pane = it },
        )

        when (pane) {
            PANE_IDENTITY -> IdentityPane(
                displayName = displayName,
                onDisplayName = { displayName = it },
                username = username,
                onUsername = { username = it },
                pronouns = pronouns,
                onPronouns = { pronouns = it },
                bio = bio,
                onBio = { bio = it },
                typingText = typingText,
                onTypingText = { typingText = it },
                accentColor = accentColor,
                onAccentColor = { accentColor = it },
                previewName = displayName.ifBlank { self.displayName },
                nameColor = nameColor,
                onNameColor = { nameColor = it },
                nameColorEnd = nameColorEnd,
                onNameColorEnd = { nameColorEnd = it },
                nameFont = nameFont,
                onNameFont = { nameFont = it },
                selectedEffect = selectedEffect,
                onSelectEffect = onSelectEffect,
                taggedServers = taggedServers,
                selectedCommunityTagServerId = communityTagServerId,
                onSelectCommunityTagServerId = { communityTagServerId = it },
            )

            PANE_WIDGETS -> Column(verticalArrangement = Arrangement.spacedBy(20.dp)) {
                WidgetEditor(
                    value = widgets,
                    onChange = { widgets = it },
                    catalog = catalog,
                )
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    ProfileSectionTitle(AppStrings.get(context, R.string.field_tokens_title))
                    FieldTokensSection(fields = self.profileFields)
                }
            }

            else -> ThemePane(
                selectedEffect = selectedEffect,
                onSelectEffect = onSelectEffect,
                css = profileCss,
                onCss = { profileCss = it },
            )
        }

        state.error?.let { Text(it, color = c.danger, fontSize = 12.sp) }

        if (dirty) {
            Text(
                text = AppStrings.get(context, R.string.profile_unsaved_changes),
                color = c.inkMuted,
                fontSize = 12.sp,
            )
        }

        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OrangButton(
                text = AppStrings.get(context, R.string.catalog_save_profile_f597c0e8),
                onClick = {
                    vm.save(
                        username = username.trim().takeIf { it != self.username },
                        displayName = displayName.trim().ifBlank { null },
                        pronouns = pronouns.trim(),
                        bio = bio.trim(),
                        typingText = typingText.trim(),
                        accentColor = accentColor,
                        nameColor = jsonNullable(nameColor),
                        nameColorEnd = jsonNullable(nameColorEnd),
                        nameFont = jsonNullable(nameFont),
                        profileCss = profileCss,
                        profileWidgets = widgets,
                        communityTagServerId = if (communityTagServerId != initialCommunityTagServerId) {
                            jsonNullable(communityTagServerId)
                        } else {
                            null
                        },
                    )
                },
                loading = state.saving,
                enabled = dirty,
                modifier = Modifier.weight(1f),
            )
            OrangButton(
                text = AppStrings.get(context, R.string.profile_reset),
                onClick = {
                    displayName = self.displayName
                    username = self.username
                    pronouns = self.pronouns.orEmpty()
                    bio = self.bio.orEmpty()
                    typingText = self.typingText.orEmpty()
                    accentColor = self.accentColor
                    nameColor = self.nameColor
                    nameColorEnd = self.nameColorEnd
                    nameFont = self.nameFont
                    profileCss = self.profileCss.orEmpty()
                    communityTagServerId = initialCommunityTagServerId
                    widgets = baseline
                },
                variant = ButtonVariant.Ghost,
                enabled = dirty,
            )
        }
    }
}

@Composable
private fun IdentityPane(
    displayName: String,
    onDisplayName: (String) -> Unit,
    username: String,
    onUsername: (String) -> Unit,
    pronouns: String,
    onPronouns: (String) -> Unit,
    bio: String,
    onBio: (String) -> Unit,
    typingText: String,
    onTypingText: (String) -> Unit,
    accentColor: Int?,
    onAccentColor: (Int) -> Unit,
    previewName: String,
    nameColor: Int?,
    onNameColor: (Int?) -> Unit,
    nameColorEnd: Int?,
    onNameColorEnd: (Int?) -> Unit,
    nameFont: String?,
    onNameFont: (String?) -> Unit,
    selectedEffect: ProfileEffectId,
    onSelectEffect: (ProfileEffectId) -> Unit,
    taggedServers: List<Server>,
    selectedCommunityTagServerId: String?,
    onSelectCommunityTagServerId: (String?) -> Unit,
) {
    val context = LocalContext.current
    val c = OrangTheme.colors

    Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
        OrangTextField(
            value = displayName,
            onValueChange = { onDisplayName(it.take(64)) },
            label = AppStrings.get(context, R.string.catalog_display_name_c7874aaa),
            modifier = Modifier.fillMaxWidth(),
        )
        OrangTextField(
            value = username,
            onValueChange = { onUsername(it.lowercase().take(32)) },
            label = AppStrings.get(context, R.string.profile_username),
            hint = AppStrings.get(
                context,
                R.string.catalog_lowercase_letters_numbers_underscores_and_dots_57155ecc,
            ),
            modifier = Modifier.fillMaxWidth(),
        )
        OrangTextField(
            value = pronouns,
            onValueChange = { onPronouns(it.take(40)) },
            label = AppStrings.get(context, R.string.widget_pronouns),
            placeholder = "they/them",
            modifier = Modifier.fillMaxWidth(),
        )
        OrangTextField(
            value = bio,
            onValueChange = { onBio(it.take(4000)) },
            label = AppStrings.get(context, R.string.catalog_about_me_e3ba4ef3),
            singleLine = false,
            modifier = Modifier.fillMaxWidth(),
        )
        OrangTextField(
            value = typingText,
            onValueChange = { onTypingText(it.take(20)) },
            label = AppStrings.get(context, R.string.privacy_typing_text_label),
            placeholder = AppStrings.get(context, R.string.privacy_typing_text_placeholder),
            hint = AppStrings.get(context, R.string.privacy_typing_text_hint),
            modifier = Modifier.fillMaxWidth(),
        )

        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(
                text = AppStrings.get(context, R.string.catalog_accent_color_e49578ed),
                color = c.inkSecondary,
                fontSize = 14.sp,
                fontWeight = FontWeight.Medium,
            )
            Row(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                ACCENT_COLORS.take(6).forEach { color ->
                    val selected = accentColor == color
                    Box(
                        modifier = Modifier
                            .size(30.dp)
                            .clip(CircleShape)
                            .background(Color(color or (0xFF shl 24)))
                            .border(
                                if (selected) 3.dp else 1.dp,
                                if (selected) c.ink else c.borderStrong,
                                CircleShape,
                            )
                            .clickable { onAccentColor(color) },
                    )
                }
                ColorSwatchField(
                    value = accentColor,
                    onValue = { it?.let(onAccentColor) },
                    title = AppStrings.get(context, R.string.catalog_accent_color_e49578ed),
                    presets = ACCENT_COLORS,
                    clearable = false,
                )
            }
        }

        NameStyleEditor(
            name = previewName,
            color = nameColor,
            onColor = onNameColor,
            colorEnd = nameColorEnd,
            onColorEnd = onNameColorEnd,
            font = nameFont,
            onFont = onNameFont,
        )

        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            ProfileSectionTitle("Community Tag")
            Text(
                text = "Display a Community Tag from one of your servers next to your username.",
                color = c.inkMuted,
                fontSize = 12.sp,
            )
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                val noneSelected = selectedCommunityTagServerId == null
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(OrangRadius.sm))
                        .background(if (noneSelected) c.surface2 else c.surface1)
                        .border(
                            if (noneSelected) 1.5.dp else 1.dp,
                            if (noneSelected) c.ink else c.borderStrong,
                            RoundedCornerShape(OrangRadius.sm),
                        )
                        .clickable { onSelectCommunityTagServerId(null) }
                        .padding(horizontal = 12.dp, vertical = 10.dp),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "None",
                        color = c.ink,
                        fontSize = 14.sp,
                        fontWeight = FontWeight.Medium,
                        modifier = Modifier.weight(1f),
                    )
                    if (noneSelected) {
                        Icon(
                            imageVector = Icons.Default.Check,
                            contentDescription = null,
                            tint = c.ink,
                            modifier = Modifier.size(16.dp),
                        )
                    }
                }
                taggedServers.forEach { server ->
                    val selected = selectedCommunityTagServerId == server.id
                    val tagPreview = remember(server) {
                        CommunityTag(
                            serverId = server.id,
                            serverName = server.name,
                            tag = server.communityTag.orEmpty(),
                            icon = server.communityTagIcon ?: "flame",
                            color = server.communityTagColor,
                        )
                    }
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(OrangRadius.sm))
                            .background(if (selected) c.surface2 else c.surface1)
                            .border(
                                if (selected) 1.5.dp else 1.dp,
                                if (selected) c.ink else c.borderStrong,
                                RoundedCornerShape(OrangRadius.sm),
                            )
                            .clickable { onSelectCommunityTagServerId(server.id) }
                            .padding(horizontal = 12.dp, vertical = 10.dp),
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = server.name,
                            color = c.ink,
                            fontSize = 14.sp,
                            fontWeight = FontWeight.Medium,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f),
                        )
                        CommunityTagBadge(tag = tagPreview, interactive = false)
                        if (selected) {
                            Icon(
                                imageVector = Icons.Default.Check,
                                contentDescription = null,
                                tint = c.ink,
                                modifier = Modifier.size(16.dp),
                            )
                        }
                    }
                }
                if (taggedServers.isEmpty()) {
                    Text(
                        text = "None of your servers have a Community Tag set up yet.",
                        color = c.inkMuted,
                        fontSize = 12.sp,
                    )
                }
            }
        }

        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            ProfileSectionTitle("Profile Effect")
            Text(
                text = "Animated ambient effect displayed on your profile card.",
                color = c.inkMuted,
                fontSize = 12.sp,
            )
            ProfileEffectPicker(
                selected = selectedEffect,
                onSelect = onSelectEffect,
            )
        }
    }
}

@Composable
private fun NameStyleEditor(
    name: String,
    color: Int?,
    onColor: (Int?) -> Unit,
    colorEnd: Int?,
    onColorEnd: (Int?) -> Unit,
    font: String?,
    onFont: (String?) -> Unit,
) {
    val context = LocalContext.current
    val c = OrangTheme.colors
    val catalog = LocalNameFonts.current
    val fonts = remember(catalog) { catalog.values.sortedBy { it.group ?: "zz" } }
    val sample = name.ifBlank { AppStrings.get(context, R.string.name_style_your_name) }

    val previewUser = remember(color, colorEnd, font) {
        User(id = "", username = "", displayName = sample, nameColor = color, nameColorEnd = colorEnd, nameFont = font)
    }

    val startLabel = AppStrings.get(
        context,
        if (colorEnd != null) R.string.name_style_gradient_from else R.string.name_style_color,
    )

    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(
            text = startLabel,
            color = c.inkSecondary,
            fontSize = 14.sp,
            fontWeight = FontWeight.Medium,
        )
        Row(
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            NAME_COLORS.take(6).forEach { preset ->
                val selected = color == preset && colorEnd == null
                Box(
                    modifier = Modifier
                        .size(30.dp)
                        .clip(CircleShape)
                        .background(Color(preset or (0xFF shl 24)))
                        .border(
                            if (selected) 3.dp else 1.dp,
                            if (selected) c.ink else c.borderStrong,
                            CircleShape,
                        )
                        .clickable {
                            onColor(preset)
                            onColorEnd(null)
                        },
                )
            }
            ColorSwatchField(
                value = color,
                onValue = {
                    onColor(it)
                    if (it == null) onColorEnd(null)
                },
                title = startLabel,
                presets = NAME_COLORS,
                clearLabel = AppStrings.get(context, R.string.name_style_clear),
            )
        }

        Text(
            text = AppStrings.get(context, R.string.name_style_gradient),
            color = c.inkMuted,
            fontSize = 12.sp,
            fontWeight = FontWeight.Medium,
        )
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            NAME_GRADIENTS.forEach { (from, to) ->
                val selected = color == from && colorEnd == to
                Box(
                    modifier = Modifier
                        .size(width = 44.dp, height = 26.dp)
                        .clip(CircleShape)
                        .background(
                            Brush.horizontalGradient(
                                listOf(Color(from or (0xFF shl 24)), Color(to or (0xFF shl 24))),
                            ),
                        )
                        .border(
                            if (selected) 3.dp else 1.dp,
                            if (selected) c.ink else c.borderStrong,
                            CircleShape,
                        )
                        .clickable {
                            onColor(from)
                            onColorEnd(to)
                        },
                )
            }
        }

        if (color != null) {
            Row(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = AppStrings.get(context, R.string.name_style_gradient_to),
                    color = c.inkMuted,
                    fontSize = 12.sp,
                )
                ColorSwatchField(
                    value = colorEnd,
                    onValue = onColorEnd,
                    title = AppStrings.get(context, R.string.name_style_gradient_to),
                    presets = NAME_COLORS,
                    clearLabel = AppStrings.get(context, R.string.name_style_clear),
                )
            }
        }

        Text(
            text = AppStrings.get(context, R.string.name_style_font),
            color = c.inkSecondary,
            fontSize = 14.sp,
            fontWeight = FontWeight.Medium,
        )
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            NameFontTile(
                user = previewUser.copy(nameFont = null),
                sample = sample,
                label = AppStrings.get(context, R.string.name_style_app_default),
                selected = font == null,
                onClick = { onFont(null) },
            )
            fonts.forEach { f ->
                NameFontTile(
                    user = previewUser.copy(nameFont = f.slug),
                    sample = sample,
                    label = f.label,
                    selected = font == f.slug,
                    onClick = { onFont(f.slug) },
                )
            }
        }
    }
}

@Composable
private fun NameFontTile(
    user: User,
    sample: String,
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
) {
    val c = OrangTheme.colors
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(OrangRadius.sm))
            .background(if (selected) c.surface2 else c.surface1)
            .border(
                if (selected) 1.5.dp else 1.dp,
                if (selected) c.ink else c.borderStrong,
                RoundedCornerShape(OrangRadius.sm),
            )
            .clickable(onClick = onClick)
            .padding(horizontal = 12.dp, vertical = 10.dp),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(modifier = Modifier.weight(1f)) {
            UserNameText(
                user = user,
                text = sample,
                color = c.ink,
                fontSize = 16.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        Text(text = label, color = c.inkMuted, fontSize = 12.sp)
    }
}

@Composable
private fun ThemePane(
    selectedEffect: ProfileEffectId,
    onSelectEffect: (ProfileEffectId) -> Unit,
    css: String,
    onCss: (String) -> Unit,
) {
    val context = LocalContext.current
    val c = OrangTheme.colors

    Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            ProfileSectionTitle("Profile Effect")
            Text(
                text = "Choose an animated effect overlay for your profile card. Saved automatically with your profile.",
                color = c.inkMuted,
                fontSize = 12.sp,
            )
            ProfileEffectPicker(
                selected = selectedEffect,
                onSelect = onSelectEffect,
            )
        }

        Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
            ProfileSectionTitle("Custom Card CSS")
            Text(
                text = AppStrings.get(context, R.string.catalog_style_your_card_for_everyone_who_views_08c9bf5c) +
                    ".oc-profile-card, .oc-pf-banner(-img), .oc-pf-avatar(-frame/-img/-fallback), " +
                    ".oc-pf-body, .oc-pf-head, .oc-pf-name, .oc-pf-identity, .oc-pf-username, " +
                    ".oc-pf-devices/-device, .oc-pf-widgets, .oc-pf-widget[data-widget], " +
                    ".oc-pf-section, .oc-pf-heading, .oc-pf-pronouns, .oc-pf-activity(-name), " +
                    ".oc-pf-badges/-badge(-label), .oc-pf-text, .oc-pf-rows/-row(-label/-value), " +
                    ".oc-pf-links/-link, .oc-pf-image and .oc-pf-divider - plus [data-status] and " +
                    "var(--oc-pf-accent) on the card. @media, @container, @starting-style, " +
                    "@layer and @keyframes work; external images, fonts and @import are blocked. " +
                    "The preview above shows what others see.",
                color = c.inkMuted,
                fontSize = 12.sp,
            )
            OrangTextField(
                value = css,
                onValueChange = { onCss(it.take(PROFILE_CSS_MAX_LEN)) },
                label = "CSS",
                placeholder = AppStrings.get(context, R.string.catalog_oc_pf_name_color_ff6a1a_9442cf4e),
                singleLine = false,
                modifier = Modifier.fillMaxWidth(),
            )
            if (css.isNotBlank()) {
                OrangButton(
                    text = AppStrings.get(context, R.string.catalog_clear_css_6a933bda),
                    onClick = { onCss("") },
                    variant = ButtonVariant.Ghost,
                )
            }
        }
    }
}

@Composable
private fun ProfileSectionTitle(text: String) {
    Text(
        text = text.uppercase(),
        color = OrangTheme.colors.inkMuted,
        fontSize = 11.sp,
        fontWeight = FontWeight.SemiBold,
        letterSpacing = 0.8.sp,
    )
}