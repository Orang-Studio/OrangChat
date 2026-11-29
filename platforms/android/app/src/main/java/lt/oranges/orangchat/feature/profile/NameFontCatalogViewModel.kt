package lt.oranges.orangchat.feature.profile

import androidx.compose.runtime.compositionLocalOf
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import dagger.hilt.android.lifecycle.HiltViewModel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import lt.oranges.orangchat.data.model.NameFont
import lt.oranges.orangchat.data.repository.NameFontCatalogRepository
import javax.inject.Inject

val LocalNameFonts = compositionLocalOf<Map<String, NameFont>> { emptyMap() }

data class NameFontCatalogState(
    val fonts: Map<String, NameFont> = emptyMap(),
    val ordered: List<NameFont> = emptyList(),
)

@HiltViewModel
class NameFontCatalogViewModel @Inject constructor(
    private val repository: NameFontCatalogRepository,
) : ViewModel() {
    private fun mappedState() = repository.catalog.value.let { catalog ->
        NameFontCatalogState(
            fonts = catalog.fonts.associateBy { it.slug },
            ordered = catalog.fonts,
        )
    }

    private val _state = MutableStateFlow(mappedState())
    val state: StateFlow<NameFontCatalogState> = _state.asStateFlow()

    init {
        viewModelScope.launch {
            repository.catalog.collect { catalog ->
                _state.value = NameFontCatalogState(
                    fonts = catalog.fonts.associateBy { it.slug },
                    ordered = catalog.fonts,
                )
            }
        }
        viewModelScope.launch { repository.ensureLoaded() }
    }
}