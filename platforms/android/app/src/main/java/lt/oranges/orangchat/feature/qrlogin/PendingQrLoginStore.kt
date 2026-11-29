package lt.oranges.orangchat.feature.qrlogin

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import lt.oranges.orangchat.data.remote.QrPendingE2ee
import javax.inject.Inject
import javax.inject.Singleton

data class PendingQrLogin(
    val token: String,
    val pairSecret: String? = null,
)

data class QrLoginDevice(
    val userAgent: String?,
    val ip: String?,
    val e2ee: QrPendingE2ee? = null,
    val willTransferE2ee: Boolean = false,
)

@Singleton
class PendingQrLoginStore @Inject constructor() {
    private val _pending = MutableStateFlow<PendingQrLogin?>(null)
    val pending: StateFlow<PendingQrLogin?> = _pending.asStateFlow()

    fun offer(login: PendingQrLogin) {
        _pending.value = login
    }

    fun offer(token: String, pairSecret: String? = null) {
        _pending.value = PendingQrLogin(token, pairSecret)
    }

    fun consume() {
        _pending.value = null
    }
}