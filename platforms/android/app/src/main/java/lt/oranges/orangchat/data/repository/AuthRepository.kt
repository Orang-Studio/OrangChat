package lt.oranges.orangchat.data.repository

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import lt.oranges.orangchat.data.local.TokenStore
import lt.oranges.orangchat.data.local.OfflineCache
import lt.oranges.orangchat.data.model.AuthResult
import lt.oranges.orangchat.data.model.AuthTokens
import lt.oranges.orangchat.data.model.MintedFieldToken
import lt.oranges.orangchat.data.model.MobileApprovalResponse
import lt.oranges.orangchat.data.model.MobileApprovalStatusResponse
import lt.oranges.orangchat.data.model.OAuthProviderInfo
import lt.oranges.orangchat.data.model.PendingLoginApproval
import lt.oranges.orangchat.data.model.ProfileFieldTokenInfo
import lt.oranges.orangchat.data.model.ProfileWidget
import lt.oranges.orangchat.data.model.SelfUser
import lt.oranges.orangchat.data.remote.ApiService
import lt.oranges.orangchat.data.remote.AccountStanding
import lt.oranges.orangchat.data.remote.ApproveSignInRequest
import lt.oranges.orangchat.data.remote.BackupCodesResult
import lt.oranges.orangchat.data.remote.ChangeEmailRequest
import lt.oranges.orangchat.data.remote.ChangeEmailResult
import lt.oranges.orangchat.data.remote.ChangePasswordRequest
import lt.oranges.orangchat.data.remote.ChangePasswordResult
import lt.oranges.orangchat.data.remote.DeleteAccountRequest
import lt.oranges.orangchat.data.remote.DeleteAccountResult
import lt.oranges.orangchat.data.remote.DeleteAllMessagesRequest
import lt.oranges.orangchat.data.remote.DeleteAllMessagesResult
import lt.oranges.orangchat.data.remote.EmailTwoFactorRequest
import lt.oranges.orangchat.data.remote.MobileApprovalRequest
import lt.oranges.orangchat.data.remote.OAuthTwoFactorRequest
import lt.oranges.orangchat.data.remote.FieldTokenRequest
import lt.oranges.orangchat.data.remote.ResendEmailTwoFactorRequest
import lt.oranges.orangchat.data.remote.LockdownRequest
import lt.oranges.orangchat.data.remote.LockdownResult
import lt.oranges.orangchat.data.remote.QrApproveE2ee
import lt.oranges.orangchat.data.remote.QrApproveRequest
import lt.oranges.orangchat.data.remote.QrTokenRequest
import lt.oranges.orangchat.data.remote.LoginRequest
import lt.oranges.orangchat.data.remote.RevokeResult
import lt.oranges.orangchat.data.remote.SessionsResult
import lt.oranges.orangchat.data.remote.SignupRequest
import lt.oranges.orangchat.data.remote.TwoFactorCodeRequest
import lt.oranges.orangchat.data.model.LoginChallenge
import lt.oranges.orangchat.data.remote.Passkey
import lt.oranges.orangchat.data.remote.PasskeyChallenge
import lt.oranges.orangchat.data.remote.PasskeyFinishRequest
import lt.oranges.orangchat.data.remote.PasskeyListResult
import lt.oranges.orangchat.data.remote.PasskeyNameRequest
import lt.oranges.orangchat.data.remote.PasskeyRegisterFinishRequest
import lt.oranges.orangchat.data.remote.TwoFactorDisableRequest
import lt.oranges.orangchat.data.remote.TwoFactorEnableResult
import lt.oranges.orangchat.data.remote.TwoFactorPasswordRequest
import lt.oranges.orangchat.data.remote.TwoFactorSetup
import lt.oranges.orangchat.data.remote.JwtExpiry
import lt.oranges.orangchat.data.remote.TokenRefresher
import lt.oranges.orangchat.data.remote.TwoFactorStatus
import lt.oranges.orangchat.data.remote.UpdateMeRequest
import lt.oranges.orangchat.data.remote.UploadResponse
import lt.oranges.orangchat.realtime.SocketManager
import lt.oranges.orangchat.notifications.PushTokenRegistrar
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.jsonObject
import okhttp3.MultipartBody
import retrofit2.HttpException
import javax.inject.Inject
import javax.inject.Singleton

sealed interface SessionState {
    data object Loading : SessionState
    data object Unauthenticated : SessionState
    data class Authenticated(val user: SelfUser) : SessionState
}

@Singleton
class AuthRepository @Inject constructor(
    private val api: ApiService,
    private val tokenStore: TokenStore,
    private val socketManager: SocketManager,
    private val pushTokenRegistrar: PushTokenRegistrar,
    private val json: Json,
    private val offlineCache: OfflineCache,
    private val tokenRefresher: TokenRefresher,
) {
    private val _session = MutableStateFlow<SessionState>(SessionState.Loading)
    val session: StateFlow<SessionState> = _session.asStateFlow()
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    init {
        tokenStore.addTokenListener { token ->
            if (token == null) {
                val prevUser = currentUser
                if (prevUser != null) {
                    _session.value = SessionState.Unauthenticated
                    scope.launch { offlineCache.clear(prevUser.id) }
                }
            }
        }
    }

    val currentUser: SelfUser?
        get() = (_session.value as? SessionState.Authenticated)?.user

    suspend fun restoreSession() {
        val cached = cachedUser()
        val needsRefreshFirst =
            tokenStore.accessToken == null ||
                JwtExpiry.isExpiredOrExpiringSoon(tokenStore.accessToken, 60L)

        if (cached != null) {
            _session.value = SessionState.Authenticated(cached)
            if (!needsRefreshFirst) {
                socketManager.connect()
                pushTokenRegistrar.registerCurrentToken()
            }
        } else {
            _session.value = SessionState.Loading
        }

        try {
            if (needsRefreshFirst) {
                val result = withContext(Dispatchers.IO) {
                    tokenRefresher.refresh(tokenStore.accessToken)
                }
                when (result) {
                    is TokenRefresher.Result.Refreshed -> {
                        if (cached != null) {
                            socketManager.connect()
                            pushTokenRegistrar.registerCurrentToken()
                        }
                    }
                    TokenRefresher.Result.Rejected -> {
                        signOutLocally(cached)
                        return
                    }
                    TokenRefresher.Result.Unreachable -> {
                        if (cached == null) _session.value = SessionState.Unauthenticated
                        return
                    }
                }
            }
            onAuthenticated(api.getMe())
        } catch (e: Exception) {
            if (isSessionRejected(e) && tokenStore.accessToken == null) {
                signOutLocally(cached)
            } else if (cached == null) {
                _session.value = SessionState.Unauthenticated
            }
        }
    }

    private suspend fun signOutLocally(cached: SelfUser?) {
        (cached ?: cachedUser())?.id?.let { offlineCache.clear(it) }
        tokenStore.clear()
        _session.value = SessionState.Unauthenticated
    }

    private fun isSessionRejected(e: Exception): Boolean {
        if (e !is HttpException || e.code() != 401) return false
        val body = e.response()?.errorBody() ?: return false
        if (body.contentType()?.subtype?.contains("json", ignoreCase = true) != true) return false
        return runCatching {
            json.parseToJsonElement(body.string()).jsonObject.containsKey("error")
        }.getOrDefault(false)
    }

    private fun cachedUser(): SelfUser? =
        tokenStore.cachedUser?.let {
            runCatching { json.decodeFromString(SelfUser.serializer(), it) }.getOrNull()
        }

    suspend fun login(
        email: String,
        password: String,
        totpCode: String? = null,
        skipPasskey: Boolean = false,
        lostAuthenticator: Boolean = false,
    ): LoginChallenge =
        api.login(
            LoginRequest(
                email = email.trim(),
                password = password,
                totpCode = totpCode?.trim()?.ifBlank { null },
                skipPasskey = true.takeIf { skipPasskey },
                lostAuthenticator = true.takeIf { lostAuthenticator },
            ),
        ).also { challenge ->
            val user = challenge.user
            val tokens = challenge.tokens
            if (user != null && tokens != null) applyAuth(AuthResult(user, tokens))
        }

    suspend fun startPasskeySignIn(): PasskeyChallenge = api.startPasskeySignIn()

    suspend fun finishPasskeySignIn(ceremonyToken: String, response: JsonElement) {
        applyAuth(api.finishPasskeySignIn(PasskeyFinishRequest(ceremonyToken, response)))
    }

    suspend fun finishOAuthSignIn(token: String) {
        val result = api.finishOAuthSignIn(token)
        val session = result.session.takeIf { result.status == "approved" }
            ?: throw IllegalStateException("This OAuth sign-in expired. Try again.")
        applyAuth(session)
    }

    suspend fun oauthProviders(): List<OAuthProviderInfo> = api.getOAuthProviders()

    suspend fun requestMobileApproval(
        email: String?,
        password: String?,
        oauth2faToken: String?,
    ): MobileApprovalResponse = api.requestMobileApproval(
        MobileApprovalRequest(
            email = email?.trim()?.ifBlank { null },
            password = password?.ifBlank { null },
            oauth2fa = oauth2faToken?.trim()?.ifBlank { null },
        ),
    )

    suspend fun pollMobileApproval(
        approvalId: String,
        pollToken: String,
    ): MobileApprovalStatusResponse {
        val result = api.getMobileApprovalStatus(approvalId, pollToken)
        if (result.status == "approved") {
            val token = result.accessToken ?: result.tokens?.accessToken
            val user = result.user
            if (user != null && !token.isNullOrBlank()) {
                applyAuth(AuthResult(user, AuthTokens(token)))
            }
        }
        return result
    }

    suspend fun pendingLoginApprovals(): List<PendingLoginApproval> =
        api.getPendingLoginApprovals()

    suspend fun respondLoginApproval(approvalId: String, approve: Boolean) {
        api.respondLoginApproval(approvalId, ApproveSignInRequest(approve))
    }

    suspend fun verifyOAuthTwoFactor(
        token: String,
        code: String,
        lostAuthenticator: Boolean = false,
    ): LoginChallenge =
        api.verifyOAuthTwoFactor(
            OAuthTwoFactorRequest(
                token = token.trim(),
                code = code.trim(),
                lostAuthenticator = lostAuthenticator,
            ),
        ).also { challenge ->
            val user = challenge.user
            val tokens = challenge.tokens
            if (user != null && tokens != null) applyAuth(AuthResult(user, tokens))
        }

    suspend fun passkeys(): PasskeyListResult = api.getPasskeys()

    suspend fun startPasskeyRegistration(password: String?, code: String): PasskeyChallenge =
        api.startPasskeyRegistration(TwoFactorDisableRequest(password?.ifBlank { null }, code.trim()))

    suspend fun finishPasskeyRegistration(
        ceremonyToken: String,
        name: String,
        response: JsonElement,
    ): Passkey = api.finishPasskeyRegistration(
        PasskeyRegisterFinishRequest(ceremonyToken, name.trim(), response),
    ).passkey

    suspend fun renamePasskey(id: String, name: String): Passkey =
        api.renamePasskey(id, PasskeyNameRequest(name.trim())).passkey

    suspend fun deletePasskey(id: String, password: String?, code: String) {
        api.deletePasskey(id, TwoFactorDisableRequest(password?.ifBlank { null }, code.trim()))
    }

    suspend fun verifyEmailCode(loginToken: String, code: String) {
        applyAuth(api.verifyEmailTwoFactor(EmailTwoFactorRequest(loginToken, code.trim())))
    }

    suspend fun resendEmailCode(loginToken: String) {
        api.resendEmailTwoFactor(ResendEmailTwoFactorRequest(loginToken))
    }

    suspend fun signup(email: String, username: String, password: String, displayName: String?) {
        api.signup(
            SignupRequest(
                email = email.trim(),
                username = username.trim(),
                password = password,
                displayName = displayName?.trim()?.ifBlank { null },
            ),
        )
    }

    suspend fun updateMe(patch: UpdateMeRequest): SelfUser {
        val updated = api.patchMe(patch)
        _session.value = SessionState.Authenticated(updated)
        tokenStore.cachedUser =
            runCatching { json.encodeToString(SelfUser.serializer(), updated) }.getOrNull()
        return updated
    }

    suspend fun updateProfile(
        username: String? = null,
        displayName: String? = null,
        avatarUrl: String? = null,
        bio: String? = null,
        bannerUrl: String? = null,
        accentColor: Int? = null,
        nameColor: JsonElement? = null,
        nameColorEnd: JsonElement? = null,
        nameFont: JsonElement? = null,
        pronouns: String? = null,
        typingText: String? = null,
        profileCss: String? = null,
        profileWidgets: List<ProfileWidget>? = null,
        communityTagServerId: JsonElement? = null,
    ): SelfUser = updateMe(
        UpdateMeRequest(
            username = username,
            displayName = displayName,
            avatarUrl = avatarUrl,
            bio = bio,
            bannerUrl = bannerUrl,
            accentColor = accentColor,
            nameColor = nameColor,
            nameColorEnd = nameColorEnd,
            nameFont = nameFont,
            pronouns = pronouns,
            typingText = typingText,
            profileCss = profileCss,
            profileWidgets = profileWidgets,
            communityTagServerId = communityTagServerId,
        ),
    )

    suspend fun fieldTokens(): List<ProfileFieldTokenInfo> = api.getFieldTokens()

    suspend fun mintFieldToken(label: String): MintedFieldToken =
        api.mintFieldToken(FieldTokenRequest(label))

    suspend fun revokeFieldToken(id: String) {
        api.revokeFieldToken(id)
    }

    suspend fun updatePrivacy(
        dmPrivacy: String? = null,
        friendRequestPrivacy: String? = null,
        typingIndicators: Boolean? = null,
        e2eeStrict: Boolean? = null,
        typingText: String? = null,
    ): SelfUser = updateMe(
        UpdateMeRequest(
            dmPrivacy = dmPrivacy,
            friendRequestPrivacy = friendRequestPrivacy,
            typingIndicators = typingIndicators,
            typingText = typingText,
            e2eeStrict = e2eeStrict,
        ),
    )

    suspend fun uploadImage(part: MultipartBody.Part, kind: String): UploadResponse =
        api.uploadImage(part, kind)

    suspend fun health() = api.health()

    suspend fun twoFactorStatus(): TwoFactorStatus = api.getTwoFactorStatus()

    suspend fun setupTwoFactor(password: String?): TwoFactorSetup =
        api.setupTwoFactor(TwoFactorPasswordRequest(password?.ifBlank { null }))

    suspend fun enableTwoFactor(code: String): TwoFactorEnableResult {
        val result = api.enableTwoFactor(TwoFactorCodeRequest(code.trim()))
        currentUser?.let { _session.value = SessionState.Authenticated(it.copy(twoFactorEnabled = true)) }
        return result
    }

    suspend fun disableTwoFactor(password: String?, code: String): TwoFactorStatus {
        val result = api.disableTwoFactor(TwoFactorDisableRequest(password?.ifBlank { null }, code.trim()))
        currentUser?.let { _session.value = SessionState.Authenticated(it.copy(twoFactorEnabled = false)) }
        return result
    }

    suspend fun regenerateBackupCodes(password: String?, code: String): BackupCodesResult =
        api.regenerateBackupCodes(TwoFactorDisableRequest(password?.ifBlank { null }, code.trim()))

    suspend fun accountStanding(): AccountStanding = api.getAccountStanding()

    suspend fun sessions(): SessionsResult = api.getSessions()

    suspend fun revokeSession(jti: String): RevokeResult = api.revokeSession(jti)

    suspend fun revokeOtherSessions(): RevokeResult = api.revokeOtherSessions()

    suspend fun qrScan(token: String) = api.qrScan(QrTokenRequest(token))

    suspend fun qrApprove(token: String, e2ee: QrApproveE2ee? = null) =
        api.qrApprove(QrApproveRequest(token = token, e2ee = e2ee))

    suspend fun setLockdown(on: Boolean, password: String?): LockdownResult {
        val result = api.setLockdown(LockdownRequest(on, password?.ifBlank { null }))
        currentUser?.let {
            _session.value = SessionState.Authenticated(it.copy(lockdown = result.lockdown))
        }
        return result
    }

    suspend fun changePassword(password: String?, newPassword: String, code: String): ChangePasswordResult {
        val result = api.changePassword(
            ChangePasswordRequest(password?.ifBlank { null }, newPassword, code.trim()),
        )
        currentUser?.let { _session.value = SessionState.Authenticated(it.copy(hasPassword = true)) }
        return result
    }

    suspend fun changeEmail(password: String?, email: String, code: String): ChangeEmailResult {
        val result = api.changeEmail(
            ChangeEmailRequest(password?.ifBlank { null }, email.trim(), code.trim()),
        )
        currentUser?.let { _session.value = SessionState.Authenticated(it.copy(email = result.email)) }
        return result
    }

    suspend fun deleteAllMessages(password: String?, code: String): DeleteAllMessagesResult =
        api.deleteAllMessages(DeleteAllMessagesRequest(password?.ifBlank { null }, code.trim()))

    suspend fun deleteAccount(password: String?, username: String, code: String): DeleteAccountResult {
        val userId = currentUser?.id
        val result = api.deleteAccount(
            DeleteAccountRequest(password?.ifBlank { null }, username.trim(), code.trim()),
        )
        userId?.let { offlineCache.clear(it) }
        tokenStore.clear()
        socketManager.disconnect()
        _session.value = SessionState.Unauthenticated
        return result
    }

    suspend fun logout() {
        val userId = currentUser?.id
        try {
            api.logout()
        } catch (_: Exception) {
        }
        userId?.let { offlineCache.clear(it) }
        tokenStore.clear()
        socketManager.disconnect()
        _session.value = SessionState.Unauthenticated
    }

    private fun applyAuth(result: AuthResult) {
        tokenStore.setAccessToken(result.tokens.accessToken)
        onAuthenticated(result.user)
    }

    private fun onAuthenticated(user: SelfUser) {
        _session.value = SessionState.Authenticated(user)
        tokenStore.cachedUser =
            runCatching { json.encodeToString(SelfUser.serializer(), user) }.getOrNull()
        socketManager.connect()
        pushTokenRegistrar.registerCurrentToken()
    }
}