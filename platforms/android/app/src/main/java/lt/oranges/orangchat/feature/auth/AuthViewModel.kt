package lt.oranges.orangchat.feature.auth

import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import dagger.hilt.android.lifecycle.HiltViewModel
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import lt.oranges.orangchat.BuildConfig
import lt.oranges.orangchat.data.model.MobileApprovalResponse
import lt.oranges.orangchat.data.model.OAuthProviderInfo
import lt.oranges.orangchat.data.remote.PasskeyChallenge
import lt.oranges.orangchat.data.repository.AuthRepository
import retrofit2.HttpException
import javax.inject.Inject

data class AuthFormState(
    val loading: Boolean = false,
    val error: String? = null,
    val needsTwoFactor: Boolean = false,
    val loginToken: String? = null,
    val oauth2faToken: String? = null,
    val passkeyPrompt: PasskeyChallenge? = null,
    val skipPasskey: Boolean = false,
    val notice: String? = null,
    val verificationSent: Boolean = false,
    val mobileApproval: MobileApprovalResponse? = null,
    val mobileApprovalStatus: String? = null,
)

@HiltViewModel
class AuthViewModel @Inject constructor(
    private val authRepository: AuthRepository,
    private val pendingOAuthStore: PendingOAuthStore,
) : ViewModel() {
    private val _state = MutableStateFlow(AuthFormState())
    val state: StateFlow<AuthFormState> = _state.asStateFlow()

    private val _oauthProviders = MutableStateFlow(DEFAULT_OAUTH_PROVIDERS)
    val oauthProviders: StateFlow<List<OAuthProviderInfo>> = _oauthProviders.asStateFlow()

    private val _oauthProvidersLoading = MutableStateFlow(false)
    val oauthProvidersLoading: StateFlow<Boolean> = _oauthProvidersLoading.asStateFlow()

    private var approvalPollJob: Job? = null

    init {
        loadOAuthProviders()
        viewModelScope.launch {
            pendingOAuthStore.callback.collect { callback ->
                callback ?: return@collect
                pendingOAuthStore.consume()
                callback.error?.let {
                    _state.value = AuthFormState(error = oauthError(it))
                    return@collect
                }
                callback.oauth2fa?.let { oauth2fa ->
                    _state.value = AuthFormState(
                        needsTwoFactor = true,
                        oauth2faToken = oauth2fa,
                    )
                    return@collect
                }
                callback.token?.let { token ->
                    run {
                        authRepository.finishOAuthSignIn(token)
                        AuthFormState()
                    }
                }
            }
        }
    }

    fun loadOAuthProviders() {
        if (_oauthProvidersLoading.value) return
        _oauthProvidersLoading.value = true
        viewModelScope.launch {
            runCatching { authRepository.oauthProviders() }
                .onSuccess { remote ->
                    _oauthProviders.value = mergeOAuthProviders(remote)
                }
            _oauthProvidersLoading.value = false
        }
    }

    fun signInWithGoogle(context: Context) = signInWithOAuth(context, "google")

    fun signInWithOAuth(context: Context, provider: String) {
        clearError()
        val intent = Intent(
            Intent.ACTION_VIEW,
            Uri.parse(GoogleOAuth.startUrl(BuildConfig.API_BASE_URL, provider)),
        )
        runCatching { context.startActivity(intent) }
            .onFailure {
                _state.value = AuthFormState(error = "Could not open OAuth sign-in.")
            }
    }

    private fun oauthError(error: String): String = when (error) {
        "totp_required" -> "This account requires two-factor authentication. Sign in with email and password."
        "oauth_state" -> "OAuth sign-in expired. Try again."
        "oauth_cancelled" -> "OAuth sign-in was cancelled."
        "account_locked" -> "This account is locked down. Lift it from a device that's still signed in."
        "email_unverified" -> "Verify your email before signing in. We sent a fresh verification link."
        "oauth_not_configured" -> "This OAuth provider is not configured on the server."
        else -> "OAuth sign-in failed. Try again."
    }

    fun login(
        email: String,
        password: String,
        totpCode: String? = null,
        skipPasskey: Boolean = false,
        lostAuthenticator: Boolean = false,
    ) {
        if (_state.value.loading) return
        stopApprovalPolling()
        val oauth2fa = _state.value.oauth2faToken
        if (oauth2fa != null) {
            run(keepTwoFactor = !lostAuthenticator, keepOAuth2faToken = !lostAuthenticator) {
                val challenge = authRepository.verifyOAuthTwoFactor(
                    token = oauth2fa,
                    code = totpCode.orEmpty(),
                    lostAuthenticator = lostAuthenticator,
                )
                when {
                    challenge.user != null -> AuthFormState()
                    challenge.loginToken.isNotBlank() -> AuthFormState(loginToken = challenge.loginToken)
                    else -> AuthFormState(
                        needsTwoFactor = true,
                        oauth2faToken = oauth2fa,
                        error = "Could not verify that code. Try again.",
                    )
                }
            }
            return
        }
        val needs2fa = _state.value.needsTwoFactor && !lostAuthenticator
        if (!validate(email, password, keepTwoFactor = needs2fa)) return
        val bypassPasskey = skipPasskey || (needs2fa && _state.value.skipPasskey)
        run(keepTwoFactor = needs2fa, skipPasskey = bypassPasskey) {
            val challenge = authRepository.login(email, password, totpCode, bypassPasskey, lostAuthenticator)
            when {
                challenge.user != null -> AuthFormState()
                challenge.passkeyRequired && challenge.ceremonyToken.isNotBlank() && challenge.challenge != null ->
                    AuthFormState(passkeyPrompt = PasskeyChallenge(challenge.challenge, challenge.ceremonyToken))
                challenge.loginToken.isBlank() ->
                    AuthFormState(error = "Could not start the sign-in. Try again.")
                else -> AuthFormState(loginToken = challenge.loginToken)
            }
        }
    }

    fun requestMobileApproval(email: String, password: String) {
        if (_state.value.loading) return
        stopApprovalPolling()
        val oauth2fa = _state.value.oauth2faToken
        val bypassPasskey = _state.value.skipPasskey
        _state.value = _state.value.copy(
            loading = true,
            error = null,
            notice = null,
            mobileApproval = null,
            mobileApprovalStatus = null,
        )
        viewModelScope.launch {
            runCatching {
                authRepository.requestMobileApproval(email, password, oauth2fa)
            }.onSuccess { response ->
                _state.value = AuthFormState(
                    needsTwoFactor = true,
                    oauth2faToken = oauth2fa,
                    skipPasskey = bypassPasskey,
                    mobileApproval = response,
                    mobileApprovalStatus = "pending",
                )
                startApprovalPolling(response)
            }.onFailure { err ->
                val msg = if (err is HttpException) {
                    val body = runCatching { err.response()?.errorBody()?.string() }.getOrNull().orEmpty()
                    extractServerError(body) ?: "Could not send approval request (${err.code()})."
                } else {
                    err.message ?: "Could not send approval request."
                }
                _state.value = AuthFormState(
                    needsTwoFactor = true,
                    oauth2faToken = oauth2fa,
                    skipPasskey = bypassPasskey,
                    error = msg,
                )
            }
        }
    }

    private fun startApprovalPolling(approval: MobileApprovalResponse) {
        stopApprovalPolling()
        approvalPollJob = viewModelScope.launch {
            val deadline = System.currentTimeMillis() + (approval.expiresIn.coerceAtLeast(30L) * 1000L)
            while (isActive && System.currentTimeMillis() < deadline) {
                delay(2_000L)
                val poll = runCatching {
                    authRepository.pollMobileApproval(approval.approvalId, approval.pollToken)
                }.getOrNull() ?: continue
                when (poll.status.lowercase()) {
                    "approved" -> {
                        _state.value = AuthFormState()
                        return@launch
                    }
                    "denied", "rejected" -> {
                        _state.value = _state.value.copy(
                            mobileApprovalStatus = "denied",
                            error = "Sign-in request was denied on your device.",
                        )
                        return@launch
                    }
                    "expired" -> {
                        _state.value = _state.value.copy(
                            mobileApprovalStatus = "expired",
                            error = "Approval request expired. Send a new request.",
                        )
                        return@launch
                    }
                }
            }
            if (isActive && _state.value.mobileApproval?.approvalId == approval.approvalId) {
                _state.value = _state.value.copy(
                    mobileApprovalStatus = "expired",
                    error = "Approval request expired. Send a new request.",
                )
            }
        }
    }

    private fun stopApprovalPolling() {
        approvalPollJob?.cancel()
        approvalPollJob = null
    }

    fun verifyEmailCode(code: String) {
        if (_state.value.loading) return
        val token = _state.value.loginToken ?: return
        run(keepLoginToken = true) {
            authRepository.verifyEmailCode(token, code)
            AuthFormState()
        }
    }

    fun signInWithPasskey(context: Context) {
        if (_state.value.loading) return
        run {
            val started = authRepository.startPasskeySignIn()
            val response = Passkeys.get(context, optionsOf(started))
            authRepository.finishPasskeySignIn(started.ceremonyToken, response)
            AuthFormState()
        }
    }

    fun answerPasskey(context: Context) {
        if (_state.value.loading) return
        val prompt = _state.value.passkeyPrompt ?: return
        run(keepPasskey = true) {
            val response = Passkeys.get(context, optionsOf(prompt))
            authRepository.finishPasskeySignIn(prompt.ceremonyToken, response)
            AuthFormState()
        }
    }

    fun cancelPasskey() { _state.value = AuthFormState() }

    private fun optionsOf(challenge: PasskeyChallenge): String =
        Passkeys.optionsOf(challenge.challenge)
            ?: throw IllegalStateException("The server sent an empty passkey request.")

    fun resendEmailCode() {
        if (_state.value.loading) return
        val token = _state.value.loginToken ?: return
        run(keepLoginToken = true) {
            authRepository.resendEmailCode(token)
            AuthFormState(loginToken = token, notice = "We sent a new code. Check your email.")
        }
    }

    fun signup(email: String, username: String, password: String, displayName: String) {
        if (_state.value.loading) return
        val trimmedEmail = email.trim()
        val trimmedUsername = username.trim()
        when {
            trimmedEmail.isBlank() || password.length < 8 || trimmedUsername.length < 2 -> {
                _state.value = AuthFormState(error = "Check your email, a username (2+ chars), and an 8+ char password.")
                return
            }
        }
        run {
            authRepository.signup(trimmedEmail, trimmedUsername, password, displayName.trim().ifBlank { null })
            AuthFormState(verificationSent = true)
        }
    }

    private fun validate(email: String, password: String, keepTwoFactor: Boolean = false): Boolean {
        if (email.trim().isBlank() || password.isBlank()) {
            _state.value = _state.value.copy(
                needsTwoFactor = keepTwoFactor,
                error = "Enter your email or username and password.",
            )
            return false
        }
        return true
    }

    private fun run(
        keepTwoFactor: Boolean = false,
        keepLoginToken: Boolean = false,
        keepOAuth2faToken: Boolean = false,
        keepPasskey: Boolean = false,
        skipPasskey: Boolean = false,
        block: suspend () -> AuthFormState,
    ) {
        val token = _state.value.loginToken.takeIf { keepLoginToken }
        val oauth2fa = _state.value.oauth2faToken.takeIf { keepOAuth2faToken }
        val prompt = _state.value.passkeyPrompt.takeIf { keepPasskey }
        val bypassPasskey = skipPasskey || (keepTwoFactor && _state.value.skipPasskey)
        _state.value = AuthFormState(
            loading = true,
            needsTwoFactor = keepTwoFactor,
            loginToken = token,
            oauth2faToken = oauth2fa,
            passkeyPrompt = prompt,
            skipPasskey = bypassPasskey,
        )
        viewModelScope.launch {
            try {
                _state.value = block()
            } catch (e: HttpException) {
                val body = runCatching { e.response()?.errorBody()?.string() }.getOrNull().orEmpty()
                val reduced = reduceHttpError(
                    code = e.code(),
                    body = body,
                    keepTwoFactor = keepTwoFactor,
                    loginToken = token,
                    passkeyPrompt = prompt,
                    skipPasskey = bypassPasskey,
                )
                _state.value = if (reduced.needsTwoFactor && oauth2fa != null && e.code() != 403) {
                    reduced.copy(oauth2faToken = oauth2fa)
                } else {
                    reduced
                }
            } catch (e: Passkeys.Cancelled) {
                _state.value = AuthFormState(
                    passkeyPrompt = prompt,
                    error = "That was cancelled. Try again, or use an email code.",
                    skipPasskey = bypassPasskey,
                )
            } catch (e: Passkeys.NoneAvailable) {
                _state.value = AuthFormState(
                    passkeyPrompt = prompt,
                    error = "No passkey for OrangChat on this device. Try again, or use an email code.",
                    skipPasskey = bypassPasskey,
                )
            } catch (e: Exception) {
                _state.value = AuthFormState(
                    needsTwoFactor = keepTwoFactor,
                    loginToken = token,
                    oauth2faToken = oauth2fa,
                    passkeyPrompt = prompt,
                    error = e.message ?: "Something went wrong. Try again.",
                    skipPasskey = bypassPasskey,
                )
            }
        }
    }

    override fun onCleared() {
        stopApprovalPolling()
        super.onCleared()
    }

    companion object {
        val DEFAULT_OAUTH_PROVIDERS = listOf(
            OAuthProviderInfo("google", "Google", configured = true),
            OAuthProviderInfo("discord", "Discord", configured = true),
            OAuthProviderInfo("microsoft", "Microsoft", configured = false, note = "Not configured on this server"),
            OAuthProviderInfo("facebook", "Facebook", configured = false, note = "Not configured on this server"),
        )

        private val EXTRA_OAUTH_LABELS = mapOf("proton" to "Proton Mail")

        internal fun mergeOAuthProviders(remote: List<OAuthProviderInfo>): List<OAuthProviderInfo> {
            val byId = remote.associateBy { it.id.lowercase() }
            val merged = DEFAULT_OAUTH_PROVIDERS.map { fallback ->
                byId[fallback.id]?.copy(label = fallback.label) ?: fallback
            }
            val knownIds = DEFAULT_OAUTH_PROVIDERS.map { it.id }.toSet()
            val extras = remote
                .filter { it.id.lowercase() !in knownIds }
                .map { item ->
                    EXTRA_OAUTH_LABELS[item.id.lowercase()]?.let { item.copy(label = it) } ?: item
                }
            return merged + extras
        }

        internal fun reduceHttpError(
            code: Int,
            body: String,
            keepTwoFactor: Boolean,
            loginToken: String?,
            passkeyPrompt: PasskeyChallenge?,
            skipPasskey: Boolean,
        ): AuthFormState {
            if (code == 401 && body.contains("2fa_required")) {
                val message = if (keepTwoFactor) {
                    extractServerError(body) ?: "That code isn't right. Try the current one."
                } else {
                    null
                }
                return AuthFormState(
                    needsTwoFactor = true,
                    error = message,
                    skipPasskey = skipPasskey,
                )
            }
            val retainedPasskey = passkeyPrompt.takeIf { code == 429 || code >= 500 }
            val message = extractServerError(body) ?: mapHttpCode(code, loginToken != null)
            return AuthFormState(
                needsTwoFactor = keepTwoFactor,
                loginToken = loginToken,
                passkeyPrompt = retainedPasskey,
                error = message,
                skipPasskey = if (keepTwoFactor) skipPasskey else false,
            )
        }

        private fun extractServerError(body: String): String? =
            Regex("\"error\"\\s*:\\s*\"((?:[^\"\\\\]|\\\\.)*)\"").find(body)
                ?.groupValues?.get(1)
                ?.replace("\\\"", "\"")
                ?.takeIf { it.isNotBlank() }

        private fun mapHttpCode(code: Int, verifyingCode: Boolean): String = when (code) {
            400 -> if (verifyingCode) "That code isn't right. Check it and try again." else "Invalid input. Double-check the fields."
            401 -> if (verifyingCode) "That code is wrong or expired. Send a new one." else "Invalid email, username, or password."
            409 -> "That email or username is already taken."
            429 -> "Too many attempts. Wait a moment and try again."
            else -> "Request failed ($code)."
        }
    }

    fun clearError() { _state.value = _state.value.copy(error = null, notice = null) }

    fun cancelTwoFactor() {
        stopApprovalPolling()
        _state.value = AuthFormState()
    }

    fun cancelEmailCode() { _state.value = AuthFormState() }

    fun dismissVerificationNotice() { _state.value = AuthFormState() }
}