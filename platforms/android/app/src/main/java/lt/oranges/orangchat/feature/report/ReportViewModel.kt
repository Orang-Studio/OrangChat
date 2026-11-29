package lt.oranges.orangchat.feature.report

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import dagger.hilt.android.lifecycle.HiltViewModel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import lt.oranges.orangchat.data.repository.DiagnosticsRepository
import javax.inject.Inject

data class ReportUiState(
    val sending: Boolean = false,
    val sent: Boolean = false,
    val failed: Boolean = false,
)

@HiltViewModel
class ReportViewModel @Inject constructor(
    private val diagnostics: DiagnosticsRepository,
) : ViewModel() {
    private val _state = MutableStateFlow(ReportUiState())
    val state: StateFlow<ReportUiState> = _state.asStateFlow()

    fun send(report: PendingReport, details: String, screenshot: ByteArray?) {
        if (_state.value.sending) return
        _state.value = ReportUiState(sending = true)
        viewModelScope.launch {
            val result = diagnostics.submit(
                kind = report.kind,
                message = report.message,
                stackTrace = report.stackTrace,
                details = details,
                screenshot = screenshot,
            )
            _state.value = ReportUiState(
                sent = result.isSuccess,
                failed = result.isFailure,
            )
        }
    }

    fun reset() { _state.value = ReportUiState() }
}