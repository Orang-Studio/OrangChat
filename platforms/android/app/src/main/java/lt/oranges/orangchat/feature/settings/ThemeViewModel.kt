package lt.oranges.orangchat.feature.settings

import androidx.lifecycle.ViewModel
import dagger.hilt.android.lifecycle.HiltViewModel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import lt.oranges.orangchat.data.local.TokenStore
import lt.oranges.orangchat.ui.theme.ThemePreference
import lt.oranges.orangchat.ui.theme.ThemePreset
import javax.inject.Inject

@HiltViewModel
class ThemeViewModel @Inject constructor(
    private val tokenStore: TokenStore,
) : ViewModel() {
    private val _preference = MutableStateFlow(tokenStore.themePreference)
    val preference: StateFlow<ThemePreference> = _preference.asStateFlow()

    private val _preset = MutableStateFlow(ThemePreset.fromId(tokenStore.themePresetId))
    val preset: StateFlow<ThemePreset> = _preset.asStateFlow()

    fun setPreset(preset: ThemePreset) {
        tokenStore.themePresetId = preset.id
        val nextPref = if (preset.isDark) ThemePreference.DARK else ThemePreference.LIGHT
        tokenStore.themePreference = nextPref
        _preset.value = preset
        _preference.value = nextPref
    }

    fun setPreference(pref: ThemePreference) {
        tokenStore.themePreference = pref
        _preference.value = pref
        when (pref) {
            ThemePreference.LIGHT -> {
                tokenStore.themePresetId = ThemePreset.LIGHT.id
                _preset.value = ThemePreset.LIGHT
            }
            ThemePreference.DARK -> {
                if (!_preset.value.isDark) {
                    tokenStore.themePresetId = ThemePreset.OBSIDIAN.id
                    _preset.value = ThemePreset.OBSIDIAN
                }
            }
            ThemePreference.SYSTEM -> Unit
        }
    }
}