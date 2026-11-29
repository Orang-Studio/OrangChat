package lt.oranges.orangchat.feature.auth

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import javax.inject.Inject
import javax.inject.Singleton

@Singleton
class PendingOAuthStore @Inject constructor() {
    private val _callback = MutableStateFlow<GoogleOAuthCallback?>(null)
    val callback: StateFlow<GoogleOAuthCallback?> = _callback.asStateFlow()

    fun offer(callback: GoogleOAuthCallback) {
        _callback.value = callback
    }

    fun consume() {
        _callback.value = null
    }
}