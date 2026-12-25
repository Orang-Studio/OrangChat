package lt.oranges.orangchat.feature.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Download
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import lt.oranges.orangchat.R
import lt.oranges.orangchat.data.model.SelfUser
import lt.oranges.orangchat.data.model.User
import lt.oranges.orangchat.feature.profile.ProfileCard
import lt.oranges.orangchat.feature.profile.ProfileViewModel
import lt.oranges.orangchat.ui.components.OrangTextField
import lt.oranges.orangchat.ui.components.Text
import lt.oranges.orangchat.ui.theme.OrangTheme
import lt.oranges.orangchat.ui.theme.windowBackdrop
import lt.oranges.orangchat.util.AppStrings

@Composable
fun ProfileThemesScreen(
    self: SelfUser,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
    vm: ProfileViewModel = hiltViewModel(),
) {
    val context = LocalContext.current
    val c = OrangTheme.colors
    val state by vm.state.collectAsStateWithLifecycle()
    var query by remember { mutableStateOf("") }
    val previewBase = remember(self) { self.asUser() }

    val filtered = remember(query) {
        val q = query.trim().lowercase()
        if (q.isBlank()) PROFILE_THEMES
        else PROFILE_THEMES.filter {
            it.name.lowercase().contains(q) ||
                it.description.lowercase().contains(q) ||
                it.authors.any { a -> a.lowercase().contains(q) }
        }
    }

    Column(modifier = modifier.fillMaxSize().windowBackdrop(c.surface0)) {
        SettingsTopBar(AppStrings.get(context, R.string.catalog_profile_themes_3d7fccd2), onBack)

        Column(modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp)) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(c.surface1, RectangleShape)
                    .border(1.dp, c.border, RectangleShape)
                    .padding(12.dp),
            ) {
                Text(
                    AppStrings.get(context, R.string.catalog_profile_themes_style_your_public_profile_card_7965d778),
                    color = c.inkSecondary,
                    fontSize = 12.sp,
                )
            }
            Spacer(Modifier.height(12.dp))
            OrangTextField(
                value = query,
                onValueChange = { query = it },
                label = AppStrings.get(context, R.string.catalog_search_bce06414),
                placeholder = AppStrings.get(context, R.string.catalog_search_profile_themes_99f3d314),
            )
            state.error?.let { err ->
                Spacer(Modifier.height(8.dp))
                Text(err, color = c.danger, fontSize = 13.sp)
            }
        }

        if (filtered.isEmpty()) {
            Text(
                AppStrings.get(context, R.string.catalog_no_profile_themes_match_1_s_a67c627c, query),
                color = c.inkMuted,
                fontSize = 14.sp,
                modifier = Modifier.fillMaxWidth().padding(32.dp),
            )
        } else {
            LazyColumn(
                modifier = Modifier.fillMaxSize().padding(horizontal = 16.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                items(filtered, key = { it.id }) { theme ->
                    ThemeCard(
                        theme = theme,
                        preview = previewBase.copy(profileCss = theme.css),
                        active = self.profileCss == theme.css,
                        saving = state.saving,
                        onToggle = { active -> vm.save(profileCss = if (active) "" else theme.css) },
                    )
                }
                item { Spacer(Modifier.height(12.dp)) }
            }
        }
    }
}

@Composable
private fun ThemeCard(
    theme: ProfileTheme,
    preview: User,
    active: Boolean,
    saving: Boolean,
    onToggle: (active: Boolean) -> Unit,
) {
    val context = LocalContext.current
    val c = OrangTheme.colors
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(c.surface1, RectangleShape)
            .border(1.dp, if (active) c.borderStrong else c.border, RectangleShape)
            .padding(12.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(modifier = Modifier.weight(1f)) {
                Text(theme.displayName(context), color = c.ink, fontWeight = FontWeight.SemiBold, fontSize = 15.sp)
                Text(
                    AppStrings.get(context, R.string.catalog_by_1_s_7930f2dd, theme.authors.joinToString(", ")),
                    color = c.inkMuted,
                    fontSize = 12.sp,
                )
            }
            Row(
                modifier = Modifier
                    .background(if (active) c.surface2 else c.primary, RectangleShape)
                    .border(1.dp, if (active) c.borderStrong else c.primary, RectangleShape)
                    .then(
                        if (saving) Modifier
                        else Modifier.clickable(onClick = { onToggle(active) }),
                    )
                    .padding(horizontal = 12.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Icon(
                    if (active) Icons.Default.Check else Icons.Default.Download,
                    contentDescription = null,
                    tint = if (active) c.ink else c.inkOnPrimary,
                    modifier = Modifier.width(15.dp).height(15.dp),
                )
                Spacer(Modifier.width(6.dp))
                Text(
                    if (active) AppStrings.get(context, R.string.catalog_installed_7bb4405c) else AppStrings.get(context, R.string.catalog_install_fd6c3ebf),
                    color = if (active) c.ink else c.inkOnPrimary,
                    fontSize = 13.sp,
                    fontWeight = FontWeight.Medium,
                )
            }
        }
        Spacer(Modifier.height(8.dp))
        Text(theme.displayDescription(context), color = c.inkSecondary, fontSize = 13.sp)
        Spacer(Modifier.height(10.dp))
        ProfileCard(user = preview)
    }
}