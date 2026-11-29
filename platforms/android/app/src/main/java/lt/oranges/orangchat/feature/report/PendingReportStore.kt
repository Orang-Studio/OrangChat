package lt.oranges.orangchat.feature.report

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import javax.inject.Inject
import javax.inject.Singleton

@Singleton
class PendingReportStore @Inject constructor() {
    private val _report = MutableStateFlow<PendingReport?>(null)
    val report: StateFlow<PendingReport?> = _report.asStateFlow()

    fun offer(report: PendingReport) { _report.value = report }
    fun consume() { _report.value = null }
}