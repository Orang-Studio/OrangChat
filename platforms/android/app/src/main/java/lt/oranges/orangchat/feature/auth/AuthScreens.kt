package lt.oranges.orangchat.feature.auth

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Key
import androidx.compose.material.icons.filled.Public
import androidx.compose.material.icons.filled.Visibility
import androidx.compose.material.icons.filled.VisibilityOff
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import lt.oranges.orangchat.data.model.OAuthProviderInfo
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.withLink
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import lt.oranges.orangchat.R
import lt.oranges.orangchat.ui.components.Text
import lt.oranges.orangchat.ui.theme.LightBarIcons
import lt.oranges.orangchat.ui.theme.windowBackdrop
import lt.oranges.orangchat.util.AppStrings

private object AuthPalette {
    val bgCanvas = Color(0xFF0A0A0A)
    val fieldBg = Color(0xFF050505)
    val surfaceBg = Color(0xFF0F0F0F)
    val surfacePressed = Color(0xFF181818)
    val hairline = Color(0x24F5F5F5)
    val hairlineFocused = Color(0x80F5F5F5)
    val divider = Color(0x1AF5F5F5)
    val fg = Color(0xFFF5F5F5)
    val fgSecondary = Color(0xFFD4D4D4)
    val fgMuted = Color(0x99F5F5F5)
    val fgFaint = Color(0x66F5F5F5)
    val primaryBg = Color(0xFFF5F5F5)
    val primaryBgPressed = Color(0xFFD9D9D9)
    val primaryFg = Color(0xFF0A0A0A)
    val danger = Color(0xFFF0554C)
    val dangerBg = Color(0x1AF0554C)
    val dangerBorder = Color(0x73F0554C)
}

@Composable
fun AuthScreens(viewModel: AuthViewModel = hiltViewModel()) {
    var showSignup by rememberSaveable { mutableStateOf(false) }
    var showOAuthModal by rememberSaveable { mutableStateOf(false) }
    val state by viewModel.state.collectAsStateWithLifecycle()
    val oauthProviders by viewModel.oauthProviders.collectAsStateWithLifecycle()
    val oauthProvidersLoading by viewModel.oauthProvidersLoading.collectAsStateWithLifecycle()
    val context = LocalContext.current

    LightBarIcons()
    Box(
        modifier = Modifier
            .fillMaxSize()
            .windowBackdrop(AuthPalette.bgCanvas)
            .systemBarsPadding()
            .imePadding()
            .padding(horizontal = 24.dp, vertical = 28.dp),
        contentAlignment = Alignment.Center,
    ) {
        Column(
            modifier = Modifier
                .widthIn(max = 380.dp)
                .fillMaxWidth()
                .verticalScroll(rememberScrollState()),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Text(
                text = "OrangChat",
                color = AuthPalette.fg,
                fontSize = 22.sp,
                fontWeight = FontWeight.SemiBold,
                letterSpacing = (-0.3).sp,
            )
            Spacer(Modifier.height(4.dp))
            Text(
                text = "ORANGES.LT",
                color = AuthPalette.fgFaint,
                fontSize = 10.sp,
                fontFamily = FontFamily.Monospace,
                letterSpacing = 2.sp,
            )

            Spacer(Modifier.height(32.dp))

            Column(
                modifier = Modifier.fillMaxWidth(),
                horizontalAlignment = Alignment.Start,
            ) {
                val heading = if (showSignup) {
                    AppStrings.get(context, R.string.catalog_create_your_account_4046b581)
                } else {
                    AppStrings.get(context, R.string.catalog_welcome_back_b807833e)
                }
                val subtitle = when {
                    showSignup -> "Create an account to continue to OrangChat."
                    state.passkeyPrompt != null -> "Confirm with your passkey to continue."
                    state.loginToken != null -> "Enter the sign-in code sent to your email."
                    state.needsTwoFactor -> "Enter your two-factor authentication code."
                    else -> "Sign in to continue to OrangChat."
                }

                Text(
                    text = heading,
                    color = AuthPalette.fg,
                    fontSize = 22.sp,
                    fontWeight = FontWeight.Bold,
                    letterSpacing = (-0.3).sp,
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    text = subtitle,
                    color = AuthPalette.fgMuted,
                    fontSize = 13.sp,
                )

                Spacer(Modifier.height(24.dp))

                if (showSignup) {
                    SignupForm(
                        state = state,
                        onSubmit = viewModel::signup,
                        onChange = viewModel::clearError,
                    )
                } else {
                    LoginForm(
                        state = state,
                        onSubmit = { e, p, code -> viewModel.login(e, p, code) },
                        onChange = viewModel::clearError,
                        onCancelTwoFactor = viewModel::cancelTwoFactor,
                        onVerifyEmailCode = viewModel::verifyEmailCode,
                        onResendEmailCode = viewModel::resendEmailCode,
                        onCancelEmailCode = viewModel::cancelEmailCode,
                        onSignInWithPasskey = { viewModel.signInWithPasskey(context) },
                        onAnswerPasskey = { viewModel.answerPasskey(context) },
                        onEmailCodeInstead = { e, p -> viewModel.login(e, p, skipPasskey = true) },
                        onLostAuthenticator = { e, p -> viewModel.login(e, p, lostAuthenticator = true) },
                        onRequestMobileApproval = { e, p -> viewModel.requestMobileApproval(e, p) },
                        onCancelPasskey = viewModel::cancelPasskey,
                        onOpenOAuth = {
                            viewModel.loadOAuthProviders()
                            showOAuthModal = true
                        },
                    )
                }
            }

            Spacer(Modifier.height(24.dp))

            val footerPrompt = if (showSignup) "Already have an account? " else "Need an account? "
            val footerAction = if (showSignup) "Log in" else "Sign up"
            androidx.compose.material3.Text(
                text = buildAnnotatedString {
                    withStyle(SpanStyle(color = AuthPalette.fgMuted)) {
                        append(footerPrompt)
                    }
                    withStyle(SpanStyle(color = AuthPalette.fg, fontWeight = FontWeight.Medium)) {
                        append(footerAction)
                    }
                },
                fontSize = 13.sp,
                modifier = Modifier
                    .clickable {
                        viewModel.dismissVerificationNotice()
                        showSignup = !showSignup
                    }
                    .padding(vertical = 6.dp, horizontal = 4.dp),
            )
            Spacer(Modifier.height(12.dp))
            LegalNote()
        }
    }

    if (showOAuthModal) {
        OAuthProvidersDialog(
            providers = oauthProviders,
            loading = oauthProvidersLoading,
            onSelect = { provider ->
                showOAuthModal = false
                viewModel.signInWithOAuth(context, provider.id)
            },
            onDismiss = { showOAuthModal = false },
        )
    }
}

@Composable
private fun LegalNote() {
    val link = TextLinkStyles(SpanStyle(color = AuthPalette.fg))
    androidx.compose.material3.Text(
        text = buildAnnotatedString {
            append("By continuing you agree to the ")
            withLink(LinkAnnotation.Url("https://chat.oranges.lt/terms", link)) { append("Terms") }
            append(" and ")
            withLink(LinkAnnotation.Url("https://chat.oranges.lt/guidelines", link)) { append("Community Guidelines") }
            append(", and that you are 14 or older. ")
            withLink(LinkAnnotation.Url("https://chat.oranges.lt/privacy", link)) { append("Privacy Policy") }
        },
        color = AuthPalette.fgMuted,
        fontSize = 13.sp,
        lineHeight = 19.sp,
        textAlign = TextAlign.Center,
    )
}

private enum class TwoFactorMethod(val label: String) {
    AUTHENTICATOR("Authenticator"),
    BACKUP_CODE("Backup Code"),
    MOBILE_APPROVAL("Mobile"),
}

@Composable
private fun LoginForm(
    state: AuthFormState,
    onSubmit: (String, String, String?) -> Unit,
    onChange: () -> Unit,
    onCancelTwoFactor: () -> Unit,
    onVerifyEmailCode: (String) -> Unit,
    onResendEmailCode: () -> Unit,
    onCancelEmailCode: () -> Unit,
    onSignInWithPasskey: () -> Unit,
    onAnswerPasskey: () -> Unit,
    onEmailCodeInstead: (String, String) -> Unit,
    onLostAuthenticator: (String, String) -> Unit,
    onRequestMobileApproval: (String, String) -> Unit,
    onCancelPasskey: () -> Unit,
    onOpenOAuth: () -> Unit,
) {
    val context = LocalContext.current
    var email by rememberSaveable { mutableStateOf("") }
    var password by rememberSaveable { mutableStateOf("") }
    var code by rememberSaveable { mutableStateOf("") }
    var backupCode by rememberSaveable { mutableStateOf("") }
    var twoFactorMethod by rememberSaveable { mutableStateOf(TwoFactorMethod.AUTHENTICATOR) }
    var emailCode by rememberSaveable { mutableStateOf("") }
    var reveal by remember { mutableStateOf(false) }

    if (state.passkeyPrompt != null) {
        LaunchedEffect(state.passkeyPrompt.ceremonyToken) {
            onAnswerPasskey()
        }
        Column(verticalArrangement = Arrangement.spacedBy(14.dp), modifier = Modifier.fillMaxWidth()) {
            Text(
                AppStrings.get(context, R.string.catalog_confirm_with_your_passkey_to_finish_signing_a7480f38),
                color = AuthPalette.fgMuted,
                fontSize = 14.sp,
            )
            ObsidianErrorBanner(state.error)
            ObsidianPrimaryButton(
                text = AppStrings.get(context, R.string.catalog_use_passkey_a93f1827),
                onClick = onAnswerPasskey,
                loading = state.loading,
                modifier = Modifier.fillMaxWidth(),
            )
            ObsidianOutlineButton(
                text = AppStrings.get(context, R.string.catalog_use_different_methods_06280fea),
                onClick = { onEmailCodeInstead(email, password) },
                enabled = !state.loading,
                modifier = Modifier.fillMaxWidth(),
            )
            ObsidianGhostButton(
                text = "Back",
                onClick = onCancelPasskey,
                enabled = !state.loading,
                modifier = Modifier.fillMaxWidth(),
            )
        }
        return
    }

    if (state.loginToken != null) {
        Column(verticalArrangement = Arrangement.spacedBy(14.dp), modifier = Modifier.fillMaxWidth()) {
            Text(
                AppStrings.get(context, R.string.catalog_we_emailed_you_a_sign_in_code_e283ce1e),
                color = AuthPalette.fgMuted,
                fontSize = 14.sp,
            )
            ObsidianTextField(
                value = emailCode,
                onValueChange = { emailCode = it.take(12); onChange() },
                label = AppStrings.get(context, R.string.catalog_email_code_5cb76e8c),
                placeholder = "123456",
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
            )
            ObsidianNoticeBanner(state.notice)
            ObsidianErrorBanner(state.error)
            ObsidianPrimaryButton(
                text = AppStrings.get(context, R.string.catalog_sign_in_ada2e9e9),
                onClick = { onVerifyEmailCode(emailCode.trim()) },
                enabled = emailCode.isNotBlank(),
                loading = state.loading,
                modifier = Modifier.fillMaxWidth(),
            )
            ObsidianOutlineButton(
                text = AppStrings.get(context, R.string.catalog_send_a_new_code_91904a28),
                onClick = { emailCode = ""; onResendEmailCode() },
                enabled = !state.loading,
                modifier = Modifier.fillMaxWidth(),
            )
            ObsidianGhostButton(
                text = "Back",
                onClick = { emailCode = ""; code = ""; password = ""; onCancelEmailCode() },
                enabled = !state.loading,
                modifier = Modifier.fillMaxWidth(),
            )
        }
        return
    }

    if (state.needsTwoFactor) {
        Column(verticalArrangement = Arrangement.spacedBy(14.dp), modifier = Modifier.fillMaxWidth()) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(AuthPalette.fieldBg, RectangleShape)
                    .border(1.dp, AuthPalette.hairline, RectangleShape)
                    .padding(3.dp),
                horizontalArrangement = Arrangement.spacedBy(3.dp),
            ) {
                TwoFactorMethod.entries.forEach { method ->
                    val selected = twoFactorMethod == method
                    Box(
                        modifier = Modifier
                            .weight(1f)
                            .background(
                                if (selected) AuthPalette.primaryBg else Color.Transparent,
                                RectangleShape,
                            )
                            .clickable(enabled = !state.loading) {
                                twoFactorMethod = method
                                onChange()
                            }
                            .padding(vertical = 8.dp, horizontal = 4.dp),
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            text = method.label,
                            color = if (selected) AuthPalette.primaryFg else AuthPalette.fgMuted,
                            fontSize = 11.sp,
                            fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
                            maxLines = 1,
                        )
                    }
                }
            }

            when (twoFactorMethod) {
                TwoFactorMethod.AUTHENTICATOR -> {
                    ObsidianTextField(
                        value = code,
                        onValueChange = { code = it.filter(Char::isDigit).take(8); onChange() },
                        label = AppStrings.get(context, R.string.catalog_authenticator_code_2908b4e9),
                        placeholder = "123456",
                        hint = "Enter the 6-digit code from Google Authenticator or Ente Auth.",
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                    )
                    ObsidianErrorBanner(state.error)
                    ObsidianPrimaryButton(
                        text = "Verify",
                        onClick = { onSubmit(email, password, code.trim()) },
                        enabled = code.isNotBlank(),
                        loading = state.loading,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }

                TwoFactorMethod.BACKUP_CODE -> {
                    ObsidianTextField(
                        value = backupCode,
                        onValueChange = { backupCode = it.uppercase().take(32); onChange() },
                        label = "BACKUP CODE",
                        placeholder = "XXXX-XXXX",
                        hint = "Enter one of your single-use recovery codes.",
                    )
                    ObsidianErrorBanner(state.error)
                    ObsidianPrimaryButton(
                        text = "Verify backup code",
                        onClick = { onSubmit(email, password, backupCode.trim()) },
                        enabled = backupCode.isNotBlank(),
                        loading = state.loading,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }

                TwoFactorMethod.MOBILE_APPROVAL -> {
                    val approval = state.mobileApproval
                    if (approval == null) {
                        Text(
                            text = "Approve this sign-in from another logged-in OrangChat mobile device.",
                            color = AuthPalette.fgMuted,
                            fontSize = 13.sp,
                        )
                        ObsidianErrorBanner(state.error)
                        ObsidianPrimaryButton(
                            text = "Approve on Mobile",
                            onClick = { onRequestMobileApproval(email, password) },
                            loading = state.loading,
                            modifier = Modifier.fillMaxWidth(),
                        )
                    } else {
                        val pending = state.mobileApprovalStatus == "pending"
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .background(AuthPalette.surfaceBg, RectangleShape)
                                .border(1.dp, AuthPalette.hairline, RectangleShape)
                                .padding(16.dp),
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            Text(
                                text = "VERIFICATION CODE",
                                color = AuthPalette.fgFaint,
                                fontSize = 10.sp,
                                fontFamily = FontFamily.Monospace,
                                letterSpacing = 1.6.sp,
                            )
                            Box(
                                modifier = Modifier
                                    .background(AuthPalette.fieldBg, RectangleShape)
                                    .border(1.dp, AuthPalette.hairlineFocused, RectangleShape)
                                    .padding(horizontal = 24.dp, vertical = 10.dp),
                            ) {
                                Text(
                                    text = approval.code,
                                    color = AuthPalette.fg,
                                    fontSize = 28.sp,
                                    fontFamily = FontFamily.Monospace,
                                    fontWeight = FontWeight.Bold,
                                    letterSpacing = 6.sp,
                                )
                            }
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                if (pending) {
                                    CircularProgressIndicator(
                                        modifier = Modifier.size(14.dp),
                                        color = AuthPalette.fgMuted,
                                        strokeWidth = 1.8.dp,
                                    )
                                }
                                Text(
                                    text = when (state.mobileApprovalStatus) {
                                        "denied" -> "Request denied on your device."
                                        "expired" -> "Request expired."
                                        else -> "Open OrangChat on your phone and tap Yes, it's me."
                                    },
                                    color = AuthPalette.fgMuted,
                                    fontSize = 12.sp,
                                )
                            }
                        }
                        ObsidianErrorBanner(state.error)
                        if (!pending) {
                            ObsidianPrimaryButton(
                                text = "Send new request",
                                onClick = { onRequestMobileApproval(email, password) },
                                loading = state.loading,
                                modifier = Modifier.fillMaxWidth(),
                            )
                        }
                    }
                }
            }

            ObsidianOutlineButton(
                text = AppStrings.get(context, R.string.catalog_lost_your_authenticator_af902070),
                onClick = { code = ""; backupCode = ""; onLostAuthenticator(email, password) },
                enabled = !state.loading,
                modifier = Modifier.fillMaxWidth(),
            )
            ObsidianGhostButton(
                text = "Back",
                onClick = { code = ""; backupCode = ""; onCancelTwoFactor() },
                enabled = !state.loading,
                modifier = Modifier.fillMaxWidth(),
            )
        }
        return
    }

    Column(modifier = Modifier.fillMaxWidth()) {
        ObsidianOutlineButton(
            onClick = onOpenOAuth,
            enabled = !state.loading,
            modifier = Modifier.fillMaxWidth(),
        ) {
            Icon(
                imageVector = Icons.Default.Public,
                contentDescription = null,
                tint = AuthPalette.fg,
                modifier = Modifier.size(17.dp),
            )
            Text(
                text = "Continue with OAuth",
                color = AuthPalette.fg,
                fontSize = 14.sp,
                fontWeight = FontWeight.Medium,
            )
        }

        OrDivider(modifier = Modifier.padding(vertical = 20.dp))

        Column(verticalArrangement = Arrangement.spacedBy(16.dp), modifier = Modifier.fillMaxWidth()) {
            ObsidianTextField(
                value = email,
                onValueChange = { email = it; onChange() },
                label = "EMAIL OR USERNAME",
                placeholder = AppStrings.get(context, R.string.catalog_you_example_com_50e2b46e),
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Email),
            )

            ObsidianTextField(
                value = password,
                onValueChange = { password = it; onChange() },
                label = "PASSWORD",
                isPassword = !reveal,
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
                trailing = { RevealToggle(reveal) { reveal = !reveal } },
            )

            ObsidianNoticeBanner(state.notice)
            ObsidianErrorBanner(state.error)

            ObsidianPrimaryButton(
                text = AppStrings.get(context, R.string.catalog_log_in_f7c400ed),
                onClick = { onSubmit(email, password, null) },
                loading = state.loading,
                modifier = Modifier.fillMaxWidth(),
            )

            ObsidianOutlineButton(
                onClick = onSignInWithPasskey,
                enabled = !state.loading,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Icon(
                    imageVector = Icons.Default.Key,
                    contentDescription = null,
                    tint = AuthPalette.fgSecondary,
                    modifier = Modifier.size(16.dp),
                )
                Text(
                    text = AppStrings.get(context, R.string.catalog_sign_in_with_a_passkey_cf1c7263),
                    color = AuthPalette.fgSecondary,
                    fontSize = 14.sp,
                    fontWeight = FontWeight.Medium,
                )
            }
        }
    }
}

@Composable
private fun SignupForm(
    state: AuthFormState,
    onSubmit: (String, String, String, String) -> Unit,
    onChange: () -> Unit,
) {
    val context = LocalContext.current
    var email by rememberSaveable { mutableStateOf("") }
    var username by rememberSaveable { mutableStateOf("") }
    var displayName by rememberSaveable { mutableStateOf("") }
    var password by rememberSaveable { mutableStateOf("") }
    var reveal by remember { mutableStateOf(false) }

    if (state.verificationSent) {
        Column(verticalArrangement = Arrangement.spacedBy(16.dp), modifier = Modifier.fillMaxWidth()) {
            ObsidianNoticeBanner(
                AppStrings.get(context, R.string.catalog_account_created_check_your_email_for_a_7d4a9ecd) +
                    "you'll need to open it before you can log in.",
            )
        }
        return
    }

    Column(verticalArrangement = Arrangement.spacedBy(16.dp), modifier = Modifier.fillMaxWidth()) {
        ObsidianTextField(
            value = email,
            onValueChange = { email = it; onChange() },
            label = "EMAIL",
            placeholder = AppStrings.get(context, R.string.catalog_you_example_com_50e2b46e),
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Email),
        )
        ObsidianTextField(
            value = username,
            onValueChange = { username = it.lowercase(); onChange() },
            label = "USERNAME",
            hint = AppStrings.get(context, R.string.catalog_lowercase_letters_digits_and_2_to_32_7bec3c28),
        )
        ObsidianTextField(
            value = displayName,
            onValueChange = { displayName = it; onChange() },
            label = AppStrings.get(context, R.string.catalog_display_name_optional_23d1974a),
        )
        ObsidianTextField(
            value = password,
            onValueChange = { password = it; onChange() },
            label = "PASSWORD",
            isPassword = !reveal,
            hint = AppStrings.get(context, R.string.catalog_at_least_8_characters_1fe494b2),
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
            trailing = { RevealToggle(reveal) { reveal = !reveal } },
        )
        ObsidianErrorBanner(state.error)
        ObsidianPrimaryButton(
            text = AppStrings.get(context, R.string.catalog_create_account_aaf37447),
            onClick = { onSubmit(email, username, password, displayName) },
            loading = state.loading,
            modifier = Modifier.fillMaxWidth(),
        )
    }
}

@Composable
private fun OrDivider(modifier: Modifier = Modifier) {
    Row(
        modifier = modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Box(
            modifier = Modifier
                .weight(1f)
                .height(1.dp)
                .background(AuthPalette.divider),
        )
        Text(
            text = "OR",
            color = AuthPalette.fgFaint,
            fontSize = 10.sp,
            fontFamily = FontFamily.Monospace,
            letterSpacing = 1.4.sp,
        )
        Box(
            modifier = Modifier
                .weight(1f)
                .height(1.dp)
                .background(AuthPalette.divider),
        )
    }
}

@Composable
private fun ObsidianTextField(
    value: String,
    onValueChange: (String) -> Unit,
    label: String,
    modifier: Modifier = Modifier,
    placeholder: String? = null,
    hint: String? = null,
    isPassword: Boolean = false,
    keyboardOptions: KeyboardOptions = KeyboardOptions.Default,
    trailing: (@Composable () -> Unit)? = null,
) {
    val interactionSource = remember { MutableInteractionSource() }
    val focused by interactionSource.collectIsFocusedAsState()
    val borderColor = if (focused) AuthPalette.hairlineFocused else AuthPalette.hairline

    Column(modifier = modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Text(
            text = label.uppercase(),
            color = AuthPalette.fgMuted,
            fontSize = 11.sp,
            fontFamily = FontFamily.Monospace,
            fontWeight = FontWeight.Medium,
            letterSpacing = 1.2.sp,
        )
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .defaultMinSize(minHeight = 46.dp)
                .background(AuthPalette.fieldBg, RectangleShape)
                .border(1.dp, borderColor, RectangleShape)
                .padding(horizontal = 12.dp, vertical = 11.dp),
            contentAlignment = Alignment.CenterStart,
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(modifier = Modifier.weight(1f)) {
                    if (value.isEmpty() && placeholder != null) {
                        Text(
                            text = placeholder,
                            color = AuthPalette.fgFaint,
                            fontSize = 14.sp,
                        )
                    }
                    BasicTextField(
                        value = value,
                        onValueChange = onValueChange,
                        singleLine = true,
                        textStyle = TextStyle(
                            color = AuthPalette.fg,
                            fontSize = 14.sp,
                        ),
                        cursorBrush = SolidColor(AuthPalette.fg),
                        keyboardOptions = keyboardOptions,
                        visualTransformation = if (isPassword) {
                            PasswordVisualTransformation()
                        } else {
                            VisualTransformation.None
                        },
                        interactionSource = interactionSource,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
                if (trailing != null) {
                    Box(modifier = Modifier.padding(start = 6.dp)) {
                        trailing()
                    }
                }
            }
        }
        if (hint != null) {
            Text(
                text = hint,
                color = AuthPalette.fgFaint,
                fontSize = 12.sp,
            )
        }
    }
}

@Composable
private fun ObsidianPrimaryButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    loading: Boolean = false,
) {
    val interactionSource = remember { MutableInteractionSource() }
    val pressed by interactionSource.collectIsPressedAsState()
    val active = enabled && !loading
    val bg = when {
        !active -> AuthPalette.primaryBg.copy(alpha = 0.55f)
        pressed -> AuthPalette.primaryBgPressed
        else -> AuthPalette.primaryBg
    }

    Row(
        modifier = modifier
            .height(46.dp)
            .background(bg, RectangleShape)
            .clickable(
                enabled = active,
                interactionSource = interactionSource,
                indication = null,
                onClick = onClick,
            )
            .padding(horizontal = 16.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (loading) {
            CircularProgressIndicator(
                modifier = Modifier.size(16.dp),
                color = AuthPalette.primaryFg,
                strokeWidth = 2.dp,
            )
        }
        Text(
            text = text,
            color = AuthPalette.primaryFg,
            fontSize = 14.sp,
            fontWeight = FontWeight.SemiBold,
        )
    }
}

@Composable
private fun ObsidianOutlineButton(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    content: @Composable () -> Unit,
) {
    val interactionSource = remember { MutableInteractionSource() }
    val pressed by interactionSource.collectIsPressedAsState()
    val bg = if (pressed && enabled) AuthPalette.surfacePressed else AuthPalette.surfaceBg
    val borderColor = if (pressed && enabled) AuthPalette.hairlineFocused else AuthPalette.hairline

    Row(
        modifier = modifier
            .height(44.dp)
            .background(if (enabled) bg else bg.copy(alpha = 0.6f), RectangleShape)
            .border(1.dp, borderColor, RectangleShape)
            .clickable(
                enabled = enabled,
                interactionSource = interactionSource,
                indication = null,
                onClick = onClick,
            )
            .padding(horizontal = 16.dp),
        horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.CenterHorizontally),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        content()
    }
}

@Composable
private fun ObsidianOutlineButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    textColor: Color = AuthPalette.fgSecondary,
) {
    ObsidianOutlineButton(
        onClick = onClick,
        modifier = modifier,
        enabled = enabled,
    ) {
        Text(
            text = text,
            color = if (enabled) textColor else textColor.copy(alpha = 0.6f),
            fontSize = 14.sp,
            fontWeight = FontWeight.Medium,
        )
    }
}

@Composable
private fun ObsidianGhostButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
) {
    val interactionSource = remember { MutableInteractionSource() }
    val pressed by interactionSource.collectIsPressedAsState()

    Row(
        modifier = modifier
            .height(42.dp)
            .background(if (pressed && enabled) AuthPalette.surfaceBg else Color.Transparent, RectangleShape)
            .clickable(
                enabled = enabled,
                interactionSource = interactionSource,
                indication = null,
                onClick = onClick,
            )
            .padding(horizontal = 16.dp),
        horizontalArrangement = Arrangement.Center,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = text,
            color = if (enabled) AuthPalette.fgMuted else AuthPalette.fgFaint,
            fontSize = 13.sp,
            fontWeight = FontWeight.Medium,
        )
    }
}

@Composable
private fun RevealToggle(revealed: Boolean, onToggle: () -> Unit) {
    val context = LocalContext.current
    Icon(
        imageVector = if (revealed) Icons.Default.VisibilityOff else Icons.Default.Visibility,
        contentDescription = if (revealed) {
            AppStrings.get(context, R.string.catalog_hide_password_e40123b4)
        } else {
            AppStrings.get(context, R.string.catalog_show_password_044b852f)
        },
        tint = AuthPalette.fgMuted,
        modifier = Modifier
            .clickable(onClick = onToggle)
            .padding(4.dp),
    )
}

@Composable
private fun ObsidianNoticeBanner(notice: String?) {
    if (notice != null) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .background(AuthPalette.surfaceBg, RectangleShape)
                .border(1.dp, AuthPalette.hairline, RectangleShape)
                .padding(horizontal = 12.dp, vertical = 10.dp),
        ) {
            Text(
                text = notice,
                color = AuthPalette.fgSecondary,
                fontSize = 13.sp,
            )
        }
    }
}

@Composable
private fun ObsidianErrorBanner(error: String?) {
    if (error != null) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .background(AuthPalette.dangerBg, RectangleShape)
                .border(1.dp, AuthPalette.dangerBorder, RectangleShape)
                .padding(horizontal = 12.dp, vertical = 10.dp),
        ) {
            Text(
                text = error,
                color = AuthPalette.danger,
                fontSize = 13.sp,
            )
        }
    }
}

@Composable
private fun OAuthProvidersDialog(
    providers: List<OAuthProviderInfo>,
    loading: Boolean,
    onSelect: (OAuthProviderInfo) -> Unit,
    onDismiss: () -> Unit,
) {
    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp),
            contentAlignment = Alignment.Center,
        ) {
            Column(
                modifier = Modifier
                    .widthIn(max = 380.dp)
                    .fillMaxWidth()
                    .background(AuthPalette.bgCanvas, RectangleShape)
                    .border(1.dp, AuthPalette.hairline, RectangleShape)
                    .padding(20.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = "Continue with OAuth",
                            color = AuthPalette.fg,
                            fontSize = 17.sp,
                            fontWeight = FontWeight.SemiBold,
                        )
                        Text(
                            text = "Choose a provider to sign in.",
                            color = AuthPalette.fgMuted,
                            fontSize = 12.sp,
                        )
                    }
                    Icon(
                        imageVector = Icons.Default.Close,
                        contentDescription = "Close",
                        tint = AuthPalette.fgMuted,
                        modifier = Modifier
                            .clickable(onClick = onDismiss)
                            .padding(4.dp)
                            .size(18.dp),
                    )
                }

                if (loading && providers.isEmpty()) {
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(vertical = 12.dp),
                        horizontalArrangement = Arrangement.Center,
                    ) {
                        CircularProgressIndicator(
                            modifier = Modifier.size(18.dp),
                            color = AuthPalette.fgMuted,
                            strokeWidth = 2.dp,
                        )
                    }
                } else {
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        providers.forEach { provider ->
                            OAuthProviderRow(
                                provider = provider,
                                onClick = { onSelect(provider) },
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun OAuthProviderRow(
    provider: OAuthProviderInfo,
    onClick: () -> Unit,
) {
    val enabled = provider.configured
    val interactionSource = remember { MutableInteractionSource() }
    val pressed by interactionSource.collectIsPressedAsState()
    val bg = when {
        !enabled -> AuthPalette.fieldBg
        pressed -> AuthPalette.surfacePressed
        else -> AuthPalette.surfaceBg
    }
    val border = when {
        !enabled -> AuthPalette.divider
        pressed -> AuthPalette.hairlineFocused
        else -> AuthPalette.hairline
    }

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .background(bg, RectangleShape)
            .border(1.dp, border, RectangleShape)
            .clickable(
                enabled = enabled,
                interactionSource = interactionSource,
                indication = null,
                onClick = onClick,
            )
            .padding(horizontal = 12.dp, vertical = 11.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        OAuthProviderBadge(providerId = provider.id, enabled = enabled)
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = provider.label,
                color = if (enabled) AuthPalette.fg else AuthPalette.fgMuted,
                fontSize = 14.sp,
                fontWeight = FontWeight.Medium,
            )
            if (!enabled) {
                Text(
                    text = provider.note?.takeIf { it.isNotBlank() } ?: "Not configured",
                    color = AuthPalette.fgFaint,
                    fontSize = 11.sp,
                )
            }
        }
        if (enabled) {
            Icon(
                imageVector = Icons.AutoMirrored.Filled.KeyboardArrowRight,
                contentDescription = null,
                tint = AuthPalette.fgMuted,
                modifier = Modifier.size(18.dp),
            )
        }
    }
}

@Composable
private fun OAuthProviderBadge(providerId: String, enabled: Boolean) {
    val fg = if (enabled) AuthPalette.fg else AuthPalette.fgFaint
    val iconRes = when (providerId.lowercase()) {
        "google" -> R.drawable.ic_google
        "discord" -> R.drawable.ic_oauth_discord
        "microsoft" -> R.drawable.ic_oauth_microsoft
        "apple" -> R.drawable.ic_oauth_apple
        "facebook" -> R.drawable.ic_oauth_facebook
        "proton" -> R.drawable.ic_oauth_proton
        else -> null
    }
    Box(
        modifier = Modifier
            .size(28.dp)
            .background(AuthPalette.fieldBg, RectangleShape)
            .border(1.dp, if (enabled) AuthPalette.hairline else AuthPalette.divider, RectangleShape),
        contentAlignment = Alignment.Center,
    ) {
        if (iconRes != null) {
            Icon(
                painter = painterResource(iconRes),
                contentDescription = null,
                tint = fg,
                modifier = Modifier.size(15.dp),
            )
        } else {
            Text(
                text = providerId.take(1).uppercase(),
                color = fg,
                fontSize = 13.sp,
                fontFamily = FontFamily.Monospace,
                fontWeight = FontWeight.Bold,
            )
        }
    }
}