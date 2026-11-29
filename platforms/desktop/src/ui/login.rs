use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui::{
    canvas, div, point, prelude::*, px, rgb, rgba, ClipboardItem, Context, Entity, EventEmitter,
    FocusHandle, Focusable, FontWeight, KeyDownEvent, MouseButton, PathBuilder, Rgba, SharedString,
    Window,
};

use crate::api::{ApiClient, AuthResult, AuthTokens, OAuthProviderInfo, QrE2eeTransfer, QrPollResponse};
use crate::e2ee::PendingQrE2eeSession;
use crate::platform;
use crate::theme::Theme;
use crate::ui::assets;
use crate::ui::qr;
use crate::ui::text_input::{TextInput, TextInputEvent};

pub enum LoginEvent {
    Authenticated {
        auth: Box<AuthResult>,
        qr_e2ee: Option<(Arc<Mutex<Option<PendingQrE2eeSession>>>, QrE2eeTransfer)>,
    },
    ServerUrlChanged(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum TwoFactorSource {
    Password { identifier: String, password: String },
    OAuth { token: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TwoFactorMethod {
    Authenticator,
    BackupCode,
    ApproveOnMobile,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum AuthMode {
    SignIn,
    Register,
    OAuth,
    PhoneQr,
    TwoFactor {
        source: TwoFactorSource,
        method: TwoFactorMethod,
    },
    Email2fa {
        login_token: String,
    },
}

#[derive(Debug, Clone)]
struct OAuthPending {
    provider_label: String,
    url: String,
}

#[derive(Debug, Clone)]
struct MobileApprovalPending {
    code: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum QrPhase {
    Loading,
    Waiting,
    Scanned,
    Expired,
    Error(String),
}

#[derive(Clone)]
struct QrSessionState {
    token: Option<String>,
    qr_uri: Option<String>,
    pending_e2ee: Option<Arc<Mutex<Option<PendingQrE2eeSession>>>>,
    phase: QrPhase,
}

const DEFAULT_OAUTH_PROVIDERS: &[(&str, &str)] = &[
    ("google", "Google"),
    ("discord", "Discord"),
    ("microsoft", "Microsoft"),
    ("facebook", "Facebook"),
];

const LEGAL_LINKS: &[(&str, &str)] = &[
    ("TERMS", "https://chat.oranges.lt/legal/terms"),
    ("PRIVACY", "https://chat.oranges.lt/legal/privacy"),
    ("COOKIES", "https://chat.oranges.lt/legal/cookies"),
    ("GUIDELINES", "https://chat.oranges.lt/legal/guidelines"),
];

pub struct LoginView {
    focus_handle: FocusHandle,
    api: ApiClient,
    theme: Theme,
    mode: AuthMode,
    show_server_edit: bool,
    show_password: bool,
    email_input: Entity<TextInput>,
    password_masked_input: Entity<TextInput>,
    password_plain_input: Entity<TextInput>,
    totp_input: Entity<TextInput>,
    backup_code_input: Entity<TextInput>,
    username_input: Entity<TextInput>,
    display_name_input: Entity<TextInput>,
    email_2fa_input: Entity<TextInput>,
    server_url_input: Entity<TextInput>,
    oauth_providers: Vec<OAuthProviderInfo>,
    oauth_loading: bool,
    oauth_loaded: bool,
    oauth_pending: Option<OAuthPending>,
    oauth_poll_gen: Arc<AtomicU64>,
    mobile_approval: Option<MobileApprovalPending>,
    approval_poll_gen: Arc<AtomicU64>,
    qr_state: Option<QrSessionState>,
    qr_poll_gen: Arc<AtomicU64>,
    busy: bool,
    error: Option<String>,
    info: Option<String>,
}

impl EventEmitter<LoginEvent> for LoginView {}

impl Focusable for LoginView {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl LoginView {
    fn auth_input_theme() -> Theme {
        let mut t = Theme::obsidian();
        t.surface_0 = rgb(0x050505).into();
        t.surface_1 = rgb(0x0a0a0a).into();
        t.surface_2 = rgb(0x0f0f0f).into();
        t.border = rgba(0xf5f5f51f).into();
        t.border_strong = rgba(0xf5f5f538).into();
        t.ink = rgb(0xf5f5f5).into();
        t.ink_secondary = rgb(0x8a8a8a).into();
        t.ink_muted = rgb(0x666666).into();
        t.primary = rgb(0xf5f5f5).into();
        t
    }

    pub fn new(
        api: ApiClient,
        theme: Theme,
        last_email: &str,
        cx: &mut Context<Self>,
    ) -> Self {
        let input_theme = Self::auth_input_theme();
        let email_input = cx.new(|cx| {
            let mut input = TextInput::new("you@example.com or username", false, input_theme, cx);
            if !last_email.is_empty() {
                input.set_value(last_email.to_string(), cx);
            }
            input
        });
        let password_masked_input = cx.new(|cx| TextInput::new("", true, input_theme, cx));
        let password_plain_input = cx.new(|cx| TextInput::new("", false, input_theme, cx));
        let totp_input = cx.new(|cx| TextInput::new("123456", false, input_theme, cx));
        let backup_code_input = cx.new(|cx| TextInput::new("XXXX-XXXX", false, input_theme, cx));
        let username_input = cx.new(|cx| TextInput::new("", false, input_theme, cx));
        let display_name_input = cx.new(|cx| TextInput::new("", false, input_theme, cx));
        let email_2fa_input = cx.new(|cx| TextInput::new("123456", false, input_theme, cx));
        let base_url = api.base_url();
        let server_url_input = cx.new(|cx| {
            let mut input = TextInput::new("https://chat.oranges.lt", false, input_theme, cx);
            input.set_value(base_url, cx);
            input
        });
        for field in [
            &password_masked_input,
            &password_plain_input,
            &totp_input,
            &backup_code_input,
            &email_2fa_input,
        ] {
            cx.subscribe(field, |this, _, ev: &TextInputEvent, cx| match ev {
                TextInputEvent::Submit(_) => this.submit(cx),
                TextInputEvent::Escape => {
                    if this.is_submode() {
                        this.switch_to_signin(cx);
                    }
                }
                TextInputEvent::Changed(_) => {}
            })
            .detach();
        }
        Self {
            focus_handle: cx.focus_handle(),
            api,
            theme,
            mode: AuthMode::SignIn,
            show_server_edit: false,
            show_password: false,
            email_input,
            password_masked_input,
            password_plain_input,
            totp_input,
            backup_code_input,
            username_input,
            display_name_input,
            email_2fa_input,
            server_url_input,
            oauth_providers: Self::default_providers(),
            oauth_loading: false,
            oauth_loaded: false,
            oauth_pending: None,
            oauth_poll_gen: Arc::new(AtomicU64::new(0)),
            mobile_approval: None,
            approval_poll_gen: Arc::new(AtomicU64::new(0)),
            qr_state: None,
            qr_poll_gen: Arc::new(AtomicU64::new(0)),
            busy: false,
            error: None,
            info: None,
        }
    }

    fn is_submode(&self) -> bool {
        matches!(
            self.mode,
            AuthMode::PhoneQr
                | AuthMode::OAuth
                | AuthMode::TwoFactor { .. }
                | AuthMode::Email2fa { .. }
        )
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key == "escape" && self.is_submode() {
            self.switch_to_signin(cx);
        }
    }

    fn default_providers() -> Vec<OAuthProviderInfo> {
        DEFAULT_OAUTH_PROVIDERS
            .iter()
            .map(|(id, label)| OAuthProviderInfo {
                id: (*id).to_string(),
                label: (*label).to_string(),
                configured: true,
                note: None,
            })
            .collect()
    }

    fn merge_providers(remote: Vec<OAuthProviderInfo>) -> Vec<OAuthProviderInfo> {
        let mut out = Vec::with_capacity(DEFAULT_OAUTH_PROVIDERS.len().max(remote.len()));
        for (id, label) in DEFAULT_OAUTH_PROVIDERS {
            if let Some(found) = remote.iter().find(|p| p.id.eq_ignore_ascii_case(id)) {
                let mut item = found.clone();
                if item.label.is_empty() {
                    item.label = (*label).to_string();
                }
                out.push(item);
            } else {
                out.push(OAuthProviderInfo {
                    id: (*id).to_string(),
                    label: (*label).to_string(),
                    configured: false,
                    note: Some("Not configured on server".into()),
                });
            }
        }
        for p in remote {
            if !out.iter().any(|e| e.id.eq_ignore_ascii_case(&p.id)) {
                out.push(p);
            }
        }
        out
    }

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        let input_theme = Self::auth_input_theme();
        for input in [
            &self.email_input,
            &self.password_masked_input,
            &self.password_plain_input,
            &self.totp_input,
            &self.backup_code_input,
            &self.username_input,
            &self.display_name_input,
            &self.email_2fa_input,
            &self.server_url_input,
        ] {
            input.update(cx, |i, cx| i.set_theme(input_theme, cx));
        }
        cx.notify();
    }

    fn active_password_input(&self) -> Entity<TextInput> {
        if self.show_password {
            self.password_plain_input.clone()
        } else {
            self.password_masked_input.clone()
        }
    }

    fn password_value(&self, cx: &Context<Self>) -> String {
        if self.show_password {
            self.password_plain_input.read(cx).value().to_string()
        } else {
            self.password_masked_input.read(cx).value().to_string()
        }
    }

    fn toggle_password(&mut self, cx: &mut Context<Self>) {
        let val = self.password_value(cx);
        self.show_password = !self.show_password;
        if self.show_password {
            self.password_plain_input.update(cx, |i, cx| i.set_value(val, cx));
        } else {
            self.password_masked_input.update(cx, |i, cx| i.set_value(val, cx));
        }
        cx.notify();
    }

    fn switch_to_signin(&mut self, cx: &mut Context<Self>) {
        self.cancel_polls();
        self.mode = AuthMode::SignIn;
        self.error = None;
        self.info = None;
        self.email_input
            .update(cx, |i, cx| i.set_placeholder("you@example.com or username", cx));
        cx.notify();
    }

    fn switch_to_register(&mut self, cx: &mut Context<Self>) {
        self.cancel_polls();
        self.mode = AuthMode::Register;
        self.error = None;
        self.info = None;
        self.email_input.update(cx, |i, cx| i.set_placeholder("", cx));
        cx.notify();
    }

    fn cancel_polls(&mut self) {
        self.oauth_poll_gen.fetch_add(1, Ordering::SeqCst);
        self.approval_poll_gen.fetch_add(1, Ordering::SeqCst);
        self.qr_poll_gen.fetch_add(1, Ordering::SeqCst);
        self.oauth_pending = None;
        self.mobile_approval = None;
        self.qr_state = None;
    }

    fn open_oauth_screen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.cancel_polls();
        self.mode = AuthMode::OAuth;
        self.error = None;
        self.info = None;
        self.oauth_loading = true;
        self.oauth_loaded = false;
        window.focus(&self.focus_handle, cx);
        cx.notify();
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api.list_oauth_providers().await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.oauth_loading = false;
                    view.oauth_loaded = true;
                    match res {
                        Ok(list) if !list.is_empty() => {
                            view.oauth_providers = Self::merge_providers(list);
                        }
                        Ok(_) => {
                            view.oauth_providers = Self::default_providers();
                        }
                        Err(err) => {
                            view.oauth_providers = Self::default_providers();
                            view.error = Some(format!("Could not fetch OAuth providers: {err}"));
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn open_phone_qr(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.cancel_polls();
        self.mode = AuthMode::PhoneQr;
        self.error = None;
        self.info = None;
        window.focus(&self.focus_handle, cx);
        self.start_qr_session(cx);
    }

    fn start_qr_session(&mut self, cx: &mut Context<Self>) {
        let gen = self.qr_poll_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let gen_flag = self.qr_poll_gen.clone();
        let pending_e2ee = PendingQrE2eeSession::generate().ok();
        let ik_sig_pub = pending_e2ee.as_ref().map(PendingQrE2eeSession::ik_sig_pub_b64);
        let ik_dh_pub = pending_e2ee.as_ref().map(PendingQrE2eeSession::ik_dh_pub_b64);
        let device_name = pending_e2ee.as_ref().map(|p| p.device_name.clone());
        let platform = pending_e2ee.as_ref().map(|p| p.platform.clone());
        let pending_slot = pending_e2ee.map(|p| Arc::new(Mutex::new(Some(p))));

        self.qr_state = Some(QrSessionState {
            token: None,
            qr_uri: None,
            pending_e2ee: pending_slot.clone(),
            phase: QrPhase::Loading,
        });
        self.error = None;
        self.info = None;
        cx.notify();
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api
                .qr_start_with_e2ee(
                    ik_sig_pub.as_deref(),
                    ik_dh_pub.as_deref(),
                    device_name.as_deref(),
                    platform.as_deref(),
                )
                .await
                .map(|r| r.token)
                .map_err(|e| format!("QR sign-in unavailable: {e}"));
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    if gen_flag.load(Ordering::SeqCst) != gen {
                        return;
                    }
                    match res {
                        Ok(token) => {
                            let qr_uri = pending_slot
                                .as_ref()
                                .and_then(|slot| {
                                    slot.lock().unwrap().as_ref().map(|p| p.qr_login_uri(&token))
                                })
                                .unwrap_or_else(|| format!("orangchat://login?token={token}"));
                            view.qr_state = Some(QrSessionState {
                                token: Some(token.clone()),
                                qr_uri: Some(qr_uri),
                                pending_e2ee: pending_slot.clone(),
                                phase: QrPhase::Waiting,
                            });
                            view.start_qr_polling(token, gen, cx);
                        }
                        Err(msg) => {
                            view.qr_state = Some(QrSessionState {
                                token: None,
                                qr_uri: None,
                                pending_e2ee: None,
                                phase: QrPhase::Error(msg),
                            });
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn start_qr_polling(&mut self, token: String, gen: u64, cx: &mut Context<Self>) {
        let gen_flag = self.qr_poll_gen.clone();
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded::<QrPollResponse>(4);
        crate::runtime::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(2));
            interval.tick().await;
            for _ in 0..150 {
                interval.tick().await;
                if gen_flag.load(Ordering::SeqCst) != gen {
                    break;
                }
                match api.qr_poll(&token).await {
                    Ok(parsed) => {
                        let done = matches!(parsed.status.as_str(), "approved" | "expired");
                        let _ = tx.send(parsed).await;
                        if done {
                            break;
                        }
                    }
                    Err(crate::api::client::ApiError::Http { status: 410, .. }) => {
                        let _ = tx
                            .send(QrPollResponse {
                                status: "expired".into(),
                                session: None,
                                e2ee_transfer: None,
                            })
                            .await;
                        break;
                    }
                    Err(_) => {}
                }
            }
        });
        cx.spawn(async move |this, cx| {
            while let Ok(poll) = rx.recv().await {
                let keep_going = this
                    .update(cx, |view, cx| {
                        if view.qr_poll_gen.load(Ordering::SeqCst) != gen {
                            return false;
                        }
                        match poll.status.as_str() {
                            "approved" => {
                                if let Some(auth) = poll.session {
                                    view.api
                                        .set_access_token(Some(auth.tokens.access_token.clone()));
                                    let qr_e2ee = view
                                        .qr_state
                                        .as_ref()
                                        .and_then(|st| st.pending_e2ee.clone())
                                        .zip(poll.e2ee_transfer);
                                    cx.emit(LoginEvent::Authenticated {
                                        auth: Box::new(auth),
                                        qr_e2ee,
                                    });
                                } else {
                                    view.error = Some("Incomplete phone sign-in response.".into());
                                }
                                cx.notify();
                                false
                            }
                            "scanned" => {
                                if let Some(st) = &mut view.qr_state {
                                    st.phase = QrPhase::Scanned;
                                }
                                cx.notify();
                                true
                            }
                            "expired" => {
                                if let Some(st) = &mut view.qr_state {
                                    st.phase = QrPhase::Expired;
                                }
                                cx.notify();
                                false
                            }
                            _ => true,
                        }
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        })
        .detach();
    }

    fn start_oauth(&mut self, provider: OAuthProviderInfo, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        if !provider.configured {
            self.error = Some(
                provider
                    .note
                    .unwrap_or_else(|| format!("{} sign-in is not configured on this server.", provider.label)),
            );
            cx.notify();
            return;
        }
        self.cancel_polls();
        self.busy = true;
        self.error = None;
        self.info = None;
        cx.notify();
        let api = self.api.clone();
        let provider_id = provider.id.clone();
        let provider_label = provider.label.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api.start_desktop_oauth(&provider_id).await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.busy = false;
                    match res {
                        Ok(start) => {
                            if let Err(err) = platform::open_external_url(&start.url) {
                                view.error = Some(err);
                                cx.notify();
                                return;
                            }
                            view.oauth_pending = Some(OAuthPending {
                                provider_label,
                                url: start.url,
                            });
                            view.start_oauth_polling(start.state, cx);
                        }
                        Err(e) => {
                            view.error = Some(e.to_string());
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn start_oauth_polling(&mut self, state: String, cx: &mut Context<Self>) {
        let gen = self.oauth_poll_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let gen_flag = self.oauth_poll_gen.clone();
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(4);
        crate::runtime::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_millis(1500));
            interval.tick().await;
            for _ in 0..240 {
                interval.tick().await;
                if gen_flag.load(Ordering::SeqCst) != gen {
                    break;
                }
                match api.poll_desktop_oauth(&state).await {
                    Ok(poll) => {
                        let done = !matches!(poll.status.as_str(), "pending" | "waiting");
                        let _ = tx.send(Ok(poll)).await;
                        if done {
                            break;
                        }
                    }
                    Err(err) => {
                        let _ = tx.send(Err(err.to_string())).await;
                        break;
                    }
                }
            }
        });
        cx.spawn(async move |this, cx| {
            while let Ok(res) = rx.recv().await {
                let keep_going = this
                    .update(cx, |view, cx| {
                        if view.oauth_poll_gen.load(Ordering::SeqCst) != gen {
                            return false;
                        }
                        match res {
                            Ok(poll) => match poll.status.as_str() {
                                "pending" | "waiting" => true,
                                "approved" => {
                                    view.oauth_pending = None;
                                    if let (Some(user), Some(access_token)) =
                                        (poll.user, poll.access_token)
                                    {
                                        cx.emit(LoginEvent::Authenticated {
                                            auth: Box::new(AuthResult {
                                                user,
                                                tokens: AuthTokens {
                                                    access_token,
                                                    expires_in: 900,
                                                },
                                            }),
                                            qr_e2ee: None,
                                        });
                                    } else {
                                        view.error = Some("Incomplete OAuth response from server.".into());
                                    }
                                    cx.notify();
                                    false
                                }
                                "2fa" => {
                                    view.oauth_pending = None;
                                    if let Some(token) = poll.oauth2fa {
                                        view.enter_two_factor(TwoFactorSource::OAuth { token }, cx);
                                    } else {
                                        view.error = Some("Missing OAuth 2FA token.".into());
                                        cx.notify();
                                    }
                                    false
                                }
                                _ => {
                                    view.oauth_pending = None;
                                    view.error = Some(
                                        poll.error.unwrap_or_else(|| {
                                            "Browser sign-in failed or expired.".into()
                                        }),
                                    );
                                    cx.notify();
                                    false
                                }
                            },
                            Err(msg) => {
                                view.oauth_pending = None;
                                view.error = Some(msg);
                                cx.notify();
                                false
                            }
                        }
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        })
        .detach();
    }

    fn enter_two_factor(&mut self, source: TwoFactorSource, cx: &mut Context<Self>) {
        self.cancel_polls();
        self.mode = AuthMode::TwoFactor {
            source,
            method: TwoFactorMethod::Authenticator,
        };
        self.error = None;
        self.info = None;
        self.totp_input.update(cx, |i, cx| i.clear(cx));
        self.backup_code_input.update(cx, |i, cx| i.clear(cx));
        cx.notify();
    }

    fn set_two_factor_method(&mut self, next: TwoFactorMethod, cx: &mut Context<Self>) {
        if let AuthMode::TwoFactor { method, .. } = &mut self.mode {
            if *method != next {
                self.approval_poll_gen.fetch_add(1, Ordering::SeqCst);
                self.mobile_approval = None;
                *method = next;
                self.error = None;
                self.info = None;
                cx.notify();
            }
        }
    }

    fn request_mobile_approval(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let source = match &self.mode {
            AuthMode::TwoFactor { source, .. } => source.clone(),
            _ => return,
        };
        self.approval_poll_gen.fetch_add(1, Ordering::SeqCst);
        self.mobile_approval = None;
        self.busy = true;
        self.error = None;
        self.info = None;
        cx.notify();
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = match source {
                TwoFactorSource::Password {
                    identifier,
                    password,
                } => {
                    api.request_mobile_approval(Some(&identifier), Some(&password), None)
                        .await
                }
                TwoFactorSource::OAuth { token } => {
                    api.request_mobile_approval(None, None, Some(&token)).await
                }
            };
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.busy = false;
                    match res {
                        Ok(start) => {
                            view.mobile_approval = Some(MobileApprovalPending {
                                code: start.code,
                            });
                            view.start_mobile_approval_polling(
                                start.approval_id,
                                start.poll_token,
                                cx,
                            );
                        }
                        Err(e) => {
                            view.error = Some(e.to_string());
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn start_mobile_approval_polling(
        &mut self,
        approval_id: String,
        poll_token: String,
        cx: &mut Context<Self>,
    ) {
        let gen = self.approval_poll_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let gen_flag = self.approval_poll_gen.clone();
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(4);
        crate::runtime::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(2));
            interval.tick().await;
            for _ in 0..150 {
                interval.tick().await;
                if gen_flag.load(Ordering::SeqCst) != gen {
                    break;
                }
                match api.poll_mobile_approval(&approval_id, &poll_token).await {
                    Ok(st) => {
                        let done = !matches!(st.status.as_str(), "pending" | "waiting");
                        let _ = tx.send(Ok(st)).await;
                        if done {
                            break;
                        }
                    }
                    Err(err) => {
                        let _ = tx.send(Err(err.to_string())).await;
                        break;
                    }
                }
            }
        });
        cx.spawn(async move |this, cx| {
            while let Ok(res) = rx.recv().await {
                let keep_going = this
                    .update(cx, |view, cx| {
                        if view.approval_poll_gen.load(Ordering::SeqCst) != gen {
                            return false;
                        }
                        match res {
                            Ok(st) => match st.status.as_str() {
                                "pending" | "waiting" => true,
                                "approved" => {
                                    view.mobile_approval = None;
                                    if let (Some(user), Some(access_token)) =
                                        (st.user, st.access_token)
                                    {
                                        cx.emit(LoginEvent::Authenticated {
                                            auth: Box::new(AuthResult {
                                                user,
                                                tokens: AuthTokens {
                                                    access_token,
                                                    expires_in: 900,
                                                },
                                            }),
                                            qr_e2ee: None,
                                        });
                                    } else {
                                        view.error =
                                            Some("Incomplete approval response from server.".into());
                                    }
                                    cx.notify();
                                    false
                                }
                                "denied" => {
                                    view.mobile_approval = None;
                                    view.error =
                                        Some("Sign-in request was denied on your phone.".into());
                                    cx.notify();
                                    false
                                }
                                _ => {
                                    view.mobile_approval = None;
                                    view.error = Some(
                                        "Approval request expired. Send a new request.".into(),
                                    );
                                    cx.notify();
                                    false
                                }
                            },
                            Err(msg) => {
                                view.mobile_approval = None;
                                view.error = Some(msg);
                                cx.notify();
                                false
                            }
                        }
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        })
        .detach();
    }

    fn apply_server_url(&mut self, cx: &mut Context<Self>) {
        let next = self
            .server_url_input
            .read(cx)
            .value()
            .trim()
            .trim_end_matches('/')
            .to_string();
        if next.starts_with("http://") || next.starts_with("https://") {
            self.api.set_base_url(next.clone());
            cx.emit(LoginEvent::ServerUrlChanged(next));
            self.error = None;
            self.info = Some("Server URL updated.".to_string());
        } else {
            self.error = Some("Server URL must start with http:// or https://".to_string());
        }
        cx.notify();
    }

    fn ping_server(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.error = None;
        self.info = Some("Checking server health...".to_string());
        cx.notify();
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api.health().await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.busy = false;
                    match res {
                        Ok(h) => {
                            let ver = h.version.unwrap_or_else(|| "unknown".into());
                            view.info = Some(format!("Server reachable: {} (v{})", h.status, ver));
                            view.error = None;
                        }
                        Err(e) => {
                            view.info = None;
                            view.error = Some(e.to_string());
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.error = None;
        self.info = None;
        match self.mode.clone() {
            AuthMode::SignIn => {
                let email = self.email_input.read(cx).value().trim().to_string();
                let password = self.password_value(cx);
                if email.is_empty() || password.is_empty() {
                    self.error = Some("Enter both email/username and password.".into());
                    cx.notify();
                    return;
                }
                self.busy = true;
                cx.notify();
                let api = self.api.clone();
                let id_clone = email.clone();
                let pw_clone = password.clone();
                let (tx, rx) = async_channel::bounded(1);
                crate::runtime::spawn(async move {
                    let res = api.login(&email, &password, None).await;
                    let _ = tx.send(res).await;
                });
                cx.spawn(async move |this, cx| {
                    if let Ok(res) = rx.recv().await {
                        let _ = this.update(cx, |view, cx| {
                            view.busy = false;
                            match res {
                                Ok(challenge) => {
                                    if challenge.email2fa_required == Some(true) {
                                        if let Some(token) = challenge.login_token {
                                            view.mode = AuthMode::Email2fa { login_token: token };
                                            view.info = Some(
                                                "Enter the 6-digit verification code sent to your email."
                                                    .into(),
                                            );
                                            view.email_2fa_input.update(cx, |i, cx| i.clear(cx));
                                        } else {
                                            view.error = Some("Missing 2FA login token.".into());
                                        }
                                    } else if let (Some(user), Some(tokens)) =
                                        (challenge.user, challenge.tokens)
                                    {
                                        cx.emit(LoginEvent::Authenticated {
                                            auth: Box::new(AuthResult { user, tokens }),
                                            qr_e2ee: None,
                                        });
                                    } else {
                                        view.error =
                                            Some("Unexpected auth challenge from server.".into());
                                    }
                                }
                                Err(e) if e.is_2fa_required() => {
                                    view.enter_two_factor(
                                        TwoFactorSource::Password {
                                            identifier: id_clone,
                                            password: pw_clone,
                                        },
                                        cx,
                                    );
                                    return;
                                }
                                Err(e) => {
                                    view.error = Some(e.to_string());
                                }
                            }
                            cx.notify();
                        });
                    }
                })
                .detach();
            }
            AuthMode::TwoFactor { source, method } => match method {
                TwoFactorMethod::ApproveOnMobile => {
                    self.request_mobile_approval(cx);
                }
                TwoFactorMethod::Authenticator | TwoFactorMethod::BackupCode => {
                    let code = match method {
                        TwoFactorMethod::Authenticator => {
                            self.totp_input.read(cx).value().trim().to_string()
                        }
                        TwoFactorMethod::BackupCode => {
                            self.backup_code_input.read(cx).value().trim().to_string()
                        }
                        TwoFactorMethod::ApproveOnMobile => String::new(),
                    };
                    if code.is_empty() {
                        self.error = Some(match method {
                            TwoFactorMethod::Authenticator => {
                                "Enter your 6-digit authenticator code.".into()
                            }
                            _ => "Enter a backup code (XXXX-XXXX).".into(),
                        });
                        cx.notify();
                        return;
                    }
                    self.busy = true;
                    cx.notify();
                    let api = self.api.clone();
                    let (tx, rx) = async_channel::bounded(1);
                    crate::runtime::spawn(async move {
                        let res = match source {
                            TwoFactorSource::Password {
                                identifier,
                                password,
                            } => match api.login(&identifier, &password, Some(&code)).await {
                                Ok(ch) => {
                                    if let (Some(user), Some(tokens)) = (ch.user, ch.tokens) {
                                        Ok(AuthResult { user, tokens })
                                    } else {
                                        Err("Incomplete authentication response.".to_string())
                                    }
                                }
                                Err(e) => Err(e.to_string()),
                            },
                            TwoFactorSource::OAuth { token } => api
                                .verify_oauth_2fa(&token, &code)
                                .await
                                .map_err(|e| e.to_string()),
                        };
                        let _ = tx.send(res).await;
                    });
                    cx.spawn(async move |this, cx| {
                        if let Ok(res) = rx.recv().await {
                            let _ = this.update(cx, |view, cx| {
                                view.busy = false;
                                match res {
                                    Ok(auth) => cx.emit(LoginEvent::Authenticated {
                                        auth: Box::new(auth),
                                        qr_e2ee: None,
                                    }),
                                    Err(msg) => view.error = Some(msg),
                                }
                                cx.notify();
                            });
                        }
                    })
                    .detach();
                }
            },
            AuthMode::Email2fa { login_token } => {
                let code = self.email_2fa_input.read(cx).value().trim().to_string();
                if code.is_empty() {
                    self.error = Some("Enter the 6-digit code from your email.".into());
                    cx.notify();
                    return;
                }
                self.busy = true;
                cx.notify();
                let api = self.api.clone();
                let (tx, rx) = async_channel::bounded(1);
                crate::runtime::spawn(async move {
                    let res = api.verify_email_2fa(&login_token, &code).await;
                    let _ = tx.send(res).await;
                });
                cx.spawn(async move |this, cx| {
                    if let Ok(res) = rx.recv().await {
                        let _ = this.update(cx, |view, cx| {
                            view.busy = false;
                            match res {
                                Ok(auth) => cx.emit(LoginEvent::Authenticated {
                                    auth: Box::new(auth),
                                    qr_e2ee: None,
                                }),
                                Err(e) => view.error = Some(e.to_string()),
                            }
                            cx.notify();
                        });
                    }
                })
                .detach();
            }
            AuthMode::Register => {
                let email = self.email_input.read(cx).value().trim().to_string();
                let username = self.username_input.read(cx).value().trim().to_string();
                let raw_display = self.display_name_input.read(cx).value().trim().to_string();
                let display_name = if raw_display.is_empty() {
                    username.clone()
                } else {
                    raw_display
                };
                let password = self.password_value(cx);
                if email.is_empty() || username.is_empty() || password.is_empty() {
                    self.error = Some("Email, username, and password are required.".into());
                    cx.notify();
                    return;
                }
                self.busy = true;
                cx.notify();
                let api = self.api.clone();
                let (tx, rx) = async_channel::bounded(1);
                crate::runtime::spawn(async move {
                    let res = api
                        .signup(&email, &username, &display_name, &password)
                        .await;
                    let _ = tx.send(res).await;
                });
                cx.spawn(async move |this, cx| {
                    if let Ok(res) = rx.recv().await {
                        let _ = this.update(cx, |view, cx| {
                            view.busy = false;
                            match res {
                                Ok(auth) => cx.emit(LoginEvent::Authenticated {
                                    auth: Box::new(auth),
                                    qr_e2ee: None,
                                }),
                                Err(e) => view.error = Some(e.to_string()),
                            }
                            cx.notify();
                        });
                    }
                })
                .detach();
            }
            AuthMode::OAuth | AuthMode::PhoneQr => {}
        }
    }

    fn resend_2fa(&mut self, login_token: String, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.error = None;
        cx.notify();
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api.resend_email_2fa(&login_token).await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.busy = false;
                    match res {
                        Ok(()) => view.info = Some("Verification code resent.".into()),
                        Err(e) => view.error = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn field_label(label: impl Into<SharedString>) -> impl IntoElement {
        div()
            .font_family("Adwaita Mono")
            .text_size(px(10.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(0x8a8a8a))
            .mb(px(6.0))
            .child(label.into())
    }

    fn corner_diamond(left: bool) -> impl IntoElement {
        let el = canvas(
            |_, _, _| (),
            |bounds, _, window, _| {
                let cx = bounds.origin.x + bounds.size.width * 0.5;
                let cy = bounds.origin.y + bounds.size.height * 0.5;
                let r = px(4.5);
                let pts = [
                    point(cx, cy - r),
                    point(cx + r, cy),
                    point(cx, cy + r),
                    point(cx - r, cy),
                ];
                let mut fill = PathBuilder::fill();
                fill.move_to(pts[0]);
                fill.line_to(pts[1]);
                fill.line_to(pts[2]);
                fill.line_to(pts[3]);
                fill.line_to(pts[0]);
                if let Ok(path) = fill.build() {
                    window.paint_path(path, rgb(0x050505));
                }
                let mut stroke = PathBuilder::stroke(px(1.0));
                stroke.move_to(pts[0]);
                stroke.line_to(pts[1]);
                stroke.line_to(pts[2]);
                stroke.line_to(pts[3]);
                stroke.line_to(pts[0]);
                if let Ok(path) = stroke.build() {
                    window.paint_path(path, rgba(0xf5f5f52e));
                }
            },
        )
        .absolute()
        .top(px(-5.0))
        .size(px(10.0));
        if left {
            el.left(px(-5.0))
        } else {
            el.right(px(-5.0))
        }
    }

    fn oauth_trigger_button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let fg: Rgba = rgb(0xf5f5f5);
        let icon_muted: Rgba = rgba(0xf5f5f58c);
        div()
            .w_full()
            .h(px(40.0))
            .px(px(14.0))
            .bg(rgb(0x080808))
            .border_1()
            .border_color(rgba(0xf5f5f524))
            .flex()
            .items_center()
            .justify_between()
            .cursor_pointer()
            .hover(|s| s.bg(rgba(0xf5f5f50a)).border_color(rgba(0xf5f5f545)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| this.open_oauth_screen(window, cx)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(assets::icon("globe", 15.0, rgba(0xf5f5f5b3)))
                    .child(
                        div()
                            .text_size(px(13.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(fg)
                            .child("Continue with OAuth"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(assets::icon("provider-google", 13.0, icon_muted))
                    .child(assets::icon("provider-discord", 13.0, icon_muted))
                    .child(assets::icon("provider-apple", 13.0, icon_muted))
                    .child(assets::icon("provider-microsoft", 13.0, icon_muted))
                    .child(assets::icon("provider-facebook", 13.0, icon_muted)),
            )
    }

    fn or_divider() -> impl IntoElement {
        div()
            .w_full()
            .my(px(2.0))
            .flex()
            .items_center()
            .gap(px(12.0))
            .child(div().flex_1().h(px(1.0)).bg(rgba(0xf5f5f514)))
            .child(
                div()
                    .font_family("Adwaita Mono")
                    .text_size(px(11.0))
                    .text_color(rgb(0x666666))
                    .child("OR"),
            )
            .child(div().flex_1().h(px(1.0)).bg(rgba(0xf5f5f514)))
    }

    fn password_field(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let eye_name = if self.show_password { "eye-off" } else { "eye" };
        div()
            .relative()
            .w_full()
            .child(self.active_password_input())
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .right(px(4.0))
                    .px(px(8.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            this.toggle_password(cx);
                        }),
                    )
                    .child(assets::icon(eye_name, 15.0, rgba(0xf5f5f580))),
            )
    }

    fn back_button(&self, label: &'static str, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap(px(5.0))
            .text_size(px(12.0))
            .text_color(rgb(0x8a8a8a))
            .cursor_pointer()
            .hover(|s| s.text_color(rgb(0xf5f5f5)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.switch_to_signin(cx)),
            )
            .child(assets::icon("arrow-left", 14.0, rgba(0xf5f5f58c)))
            .child(label)
    }

    fn primary_submit_button(&self, label: &'static str, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .w_full()
            .h(px(40.0))
            .bg(rgb(0xf5f5f5))
            .border_1()
            .border_color(rgb(0xf5f5f5))
            .text_color(rgb(0x050505))
            .text_size(px(14.0))
            .font_weight(FontWeight::BOLD)
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(|s| s.bg(rgb(0xe5e5e5)).border_color(rgb(0xe5e5e5)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.submit(cx)),
            )
            .child(if self.busy { "Please wait..." } else { label })
    }
}

impl Render for LoginView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _ = self.theme;
        let is_signin = matches!(self.mode, AuthMode::SignIn);
        let is_register = matches!(self.mode, AuthMode::Register);
        let is_oauth = matches!(self.mode, AuthMode::OAuth);
        let is_phone_qr = matches!(self.mode, AuthMode::PhoneQr);
        let two_factor_method = match &self.mode {
            AuthMode::TwoFactor { method, .. } => Some(*method),
            _ => None,
        };
        let email_2fa_token = match &self.mode {
            AuthMode::Email2fa { login_token } => Some(login_token.clone()),
            _ => None,
        };

        let canvas_bg = rgb(0x0a0a0a);
        let card_bg = rgb(0x0f0f0f);
        let raised = rgb(0x141414);
        let raised_hover = rgb(0x1c1c1c);
        let fg = rgb(0xf5f5f5);
        let fg_muted = rgb(0x8a8a8a);
        let fg_faint = rgb(0x666666);
        let hair = rgba(0xf5f5f514);
        let card_border = rgba(0xf5f5f524);
        let hair_strong = rgba(0xf5f5f524);
        let danger = rgb(0xf87171);
        let danger_bg = rgba(0xf871711f);

        div()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .size_full()
            .bg(canvas_bg)
            .font_family("Adwaita Sans")
            .text_color(fg)
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .p(px(24.0))
            .gap(px(22.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(4.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .text_size(px(20.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(div().text_color(fg).child("Orang"))
                            .child(div().text_color(rgb(0xff7a18)).child("Chat")),
                    )
                    .child(
                        div()
                            .font_family("Adwaita Mono")
                            .text_size(px(10.0))
                            .text_color(rgb(0x737373))
                            .child("ORANGES.LT"),
                    ),
            )
            .child(
                div()
                    .relative()
                    .w(px(380.0)).max_w_full()
                    .bg(card_bg)
                    .border_1()
                    .border_color(card_border)
                    .p(px(24.0))
                    .flex()
                    .flex_col()
                    .gap(px(16.0))
                    .child(Self::corner_diamond(true))
                    .child(Self::corner_diamond(false))
                    .when(is_signin, |card| {
                        card.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(4.0))
                                .child(
                                    div()
                                        .text_size(px(19.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(fg)
                                        .child("Welcome back"),
                                )
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .text_color(fg_muted)
                                        .child("Log in to keep the conversation going."),
                                ),
                        )
                        .child(self.oauth_trigger_button(cx))
                        .child(Self::or_divider())
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(14.0))
                                .child(
                                    div()
                                        .child(Self::field_label("EMAIL OR USERNAME"))
                                        .child(self.email_input.clone()),
                                )
                                .child(
                                    div()
                                        .child(Self::field_label("PASSWORD"))
                                        .child(self.password_field(cx)),
                                ),
                        )
                    })
                    .when(is_register, |card| {
                        card.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(4.0))
                                .child(
                                    div()
                                        .text_size(px(19.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(fg)
                                        .child("Create your account"),
                                )
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .text_color(fg_muted)
                                        .child("Claim your username and start chatting."),
                                ),
                        )
                        .child(self.oauth_trigger_button(cx))
                        .child(Self::or_divider())
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(12.0))
                                .child(
                                    div()
                                        .child(Self::field_label("EMAIL"))
                                        .child(self.email_input.clone()),
                                )
                                .child(
                                    div()
                                        .child(Self::field_label("USERNAME"))
                                        .child(self.username_input.clone())
                                        .child(
                                            div()
                                                .mt(px(5.0))
                                                .text_size(px(11.5))
                                                .text_color(rgb(0x737373))
                                                .child("Lowercase letters, numbers, underscores, and dots."),
                                        ),
                                )
                                .child(
                                    div()
                                        .child(Self::field_label("DISPLAY NAME (OPTIONAL)"))
                                        .child(self.display_name_input.clone()),
                                )
                                .child(
                                    div()
                                        .child(Self::field_label("PASSWORD"))
                                        .child(self.password_field(cx)),
                                ),
                        )
                    })
                    .when(is_oauth, |card| {
                        let pending = self.oauth_pending.clone();
                        let providers = self.oauth_providers.clone();
                        let loading = self.oauth_loading;
                        let loaded = self.oauth_loaded;
                        card.child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(17.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(fg)
                                        .child("Continue with OAuth"),
                                )
                                .child(self.back_button("Back", cx)),
                        )
                        .when_some(pending.clone(), |panel, p| {
                            let reopen_url = p.url.clone();
                            panel.child(
                                div()
                                    .bg(canvas_bg)
                                    .border_1()
                                    .border_color(hair_strong)
                                    .p(px(16.0))
                                    .flex()
                                    .flex_col()
                                    .gap(px(10.0))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(8.0))
                                            .child(assets::icon("globe", 16.0, fg))
                                            .child(
                                                div()
                                                    .text_size(px(13.5))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(fg)
                                                    .child("Waiting for browser sign-in..."),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(fg_muted)
                                            .child(format!(
                                                "Finish signing in with {} in your browser.",
                                                p.provider_label
                                            )),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .gap(px(8.0))
                                            .pt(px(4.0))
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .h(px(36.0))
                                                    .bg(fg)
                                                    .text_color(canvas_bg)
                                                    .text_size(px(12.5))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .gap(px(6.0))
                                                    .cursor_pointer()
                                                    .hover(|s| s.bg(rgb(0xe5e5e5)))
                                                    .on_mouse_down(
                                                        MouseButton::Left,
                                                        cx.listener(move |this, _, _, cx| {
                                                            if let Err(e) =
                                                                platform::open_external_url(
                                                                    &reopen_url,
                                                                )
                                                            {
                                                                this.error = Some(e);
                                                                cx.notify();
                                                            }
                                                        }),
                                                    )
                                                    .child(assets::icon(
                                                        "external-link",
                                                        13.0,
                                                        canvas_bg,
                                                    ))
                                                    .child("Open Browser"),
                                            )
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .h(px(36.0))
                                                    .bg(canvas_bg)
                                                    .border_1()
                                                    .border_color(hair_strong)
                                                    .text_size(px(12.5))
                                                    .text_color(fg_muted)
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .cursor_pointer()
                                                    .hover(|s| s.bg(raised).text_color(fg))
                                                    .on_mouse_down(
                                                        MouseButton::Left,
                                                        cx.listener(|this, _, _, cx| {
                                                            this.cancel_polls();
                                                            this.info = None;
                                                            cx.notify();
                                                        }),
                                                    )
                                                    .child("Cancel"),
                                            ),
                                    ),
                            )
                        })
                        .when(pending.is_none(), |panel| {
                            panel
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .text_color(fg_muted)
                                        .child(if loading && !loaded {
                                            "Loading identity providers..."
                                        } else {
                                            "Choose an identity provider to sign in to OrangChat."
                                        }),
                                )
                                .when(loading && !loaded, |el| {
                                    el.child(
                                        div()
                                            .bg(canvas_bg)
                                            .border_1()
                                            .border_color(hair)
                                            .px(px(14.0))
                                            .py(px(18.0))
                                            .font_family("Adwaita Mono")
                                            .text_size(px(11.0))
                                            .text_color(fg_faint)
                                            .text_center()
                                            .child("CHECKING SERVER PROVIDERS..."),
                                    )
                                })
                                .when(!loading || loaded, |el| {
                                    el.child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(8.0))
                                            .children(providers.into_iter().map(|prov| {
                                                let configured = prov.configured;
                                                let icon_name = assets::provider_icon_name(&prov.id);
                                                let label = if configured {
                                                    format!("Continue with {}", prov.label)
                                                } else {
                                                    prov.label.clone()
                                                };
                                                let click_prov = prov.clone();
                                                div()
                                                    .w_full()
                                                    .h(px(42.0))
                                                    .px(px(14.0))
                                                    .bg(if configured { canvas_bg } else { card_bg })
                                                    .border_1()
                                                    .border_color(if configured {
                                                        hair_strong
                                                    } else {
                                                        hair
                                                    })
                                                    .flex()
                                                    .items_center()
                                                    .justify_between()
                                                    .cursor_pointer()
                                                    .when(configured, |btn| {
                                                        btn.hover(|s| {
                                                            s.bg(rgba(0xf5f5f50a))
                                                                .border_color(rgba(0xf5f5f545))
                                                        })
                                                    })
                                                    .on_mouse_down(
                                                        MouseButton::Left,
                                                        cx.listener(move |this, _, _, cx| {
                                                            this.start_oauth(click_prov.clone(), cx);
                                                        }),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap(px(10.0))
                                                            .child(assets::icon(
                                                                icon_name,
                                                                16.0,
                                                                if configured {
                                                                    fg
                                                                } else {
                                                                    rgba(0xf5f5f555)
                                                                },
                                                            ))
                                                            .child(
                                                                div()
                                                                    .text_size(px(13.5))
                                                                    .font_weight(FontWeight::MEDIUM)
                                                                    .text_color(if configured {
                                                                        fg
                                                                    } else {
                                                                        fg_faint
                                                                    })
                                                                    .child(label),
                                                            ),
                                                    )
                                                    .child(if configured {
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .child(assets::icon(
                                                                "external-link",
                                                                13.0,
                                                                rgba(0xf5f5f573),
                                                            ))
                                                    } else {
                                                        div()
                                                            .font_family("Adwaita Mono")
                                                            .text_size(px(9.5))
                                                            .text_color(fg_faint)
                                                            .border_1()
                                                            .border_color(hair)
                                                            .px(px(6.0))
                                                            .py(px(2.0))
                                                            .child("UNAVAILABLE")
                                                    })
                                            })),
                                    )
                                })
                        })
                    })
                    .when(is_phone_qr, |card| {
                        let qr = self.qr_state.clone();
                        let login_url = format!("{}/login", self.api.base_url());
                        card.child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(17.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(fg)
                                        .child("Sign in with your phone"),
                                )
                                .child(self.back_button("Back", cx)),
                        )
                        .child(
                            div()
                                .bg(canvas_bg)
                                .border_1()
                                .border_color(hair_strong)
                                .p(px(20.0))
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap(px(12.0))
                                .child(match qr.as_ref().map(|q| &q.phase) {
                                    Some(QrPhase::Scanned) => {
                                        assets::icon("smartphone", 28.0, fg)
                                    }
                                    _ => assets::icon("qr-code", 28.0, fg),
                                })
                                .child(
                                    div()
                                        .text_size(px(13.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(fg)
                                        .text_center()
                                        .child(match qr.as_ref().map(|q| &q.phase) {
                                            Some(QrPhase::Loading) | None => {
                                                "Starting phone sign-in session..."
                                            }
                                            Some(QrPhase::Waiting) => {
                                                "Waiting for approval from OrangChat mobile"
                                            }
                                            Some(QrPhase::Scanned) => {
                                                "Scanned - confirm sign-in on your phone"
                                            }
                                            Some(QrPhase::Expired) => "Phone sign-in session expired",
                                            Some(QrPhase::Error(_)) => "Could not start phone sign-in",
                                        }),
                                )
                                .when_some(
                                    qr.as_ref().and_then(|q| {
                                        q.token.clone().map(|tok| {
                                            (
                                                tok.clone(),
                                                q.qr_uri
                                                    .clone()
                                                    .unwrap_or_else(|| format!("orangchat://login?token={tok}")),
                                            )
                                        })
                                    }),
                                    |box_el, (token, deep_link)| {
                                        let short_code: String =
                                            token.chars().take(12).collect::<String>().to_uppercase();
                                        let uri_preview = if deep_link.len() > 44 {
                                            format!("{}...", &deep_link[..41])
                                        } else {
                                            deep_link.clone()
                                        };
                                        let qr_el = qr::render_qr_matrix(
                                            &deep_link,
                                            5.0,
                                            rgb(0x0a0a0a).into(),
                                            rgb(0xffffff).into(),
                                        );
                                        box_el
                                            .child(
                                                div()
                                                    .bg(rgb(0xffffff))
                                                    .border_1()
                                                    .border_color(hair_strong)
                                                    .p(px(4.0))
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .child(qr_el),
                                            )
                                            .child(
                                                div()
                                                    .w_full()
                                                    .bg(card_bg)
                                                    .border_1()
                                                    .border_color(hair)
                                                    .px(px(12.0))
                                                    .py(px(8.0))
                                                    .flex()
                                                    .flex_col()
                                                    .items_center()
                                                    .gap(px(4.0))
                                                    .child(
                                                        div()
                                                            .font_family("Adwaita Mono")
                                                            .text_size(px(12.0))
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(fg)
                                                            .child(short_code),
                                                    )
                                                    .child(
                                                        div()
                                                            .font_family("Adwaita Mono")
                                                            .text_size(px(10.0))
                                                            .text_color(fg_faint)
                                                            .child(uri_preview),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(11.5))
                                                    .text_color(fg_muted)
                                                    .text_center()
                                                    .child("Scan this QR code with the OrangChat mobile app, or copy the login link below."),
                                            )
                                            .child(
                                                div()
                                                    .w_full()
                                                    .flex()
                                                    .gap(px(8.0))
                                                    .pt(px(4.0))
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .h(px(36.0))
                                                            .bg(fg)
                                                            .text_color(canvas_bg)
                                                            .text_size(px(12.5))
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .gap(px(6.0))
                                                            .cursor_pointer()
                                                            .hover(|s| s.bg(rgb(0xe5e5e5)))
                                                            .on_mouse_down(
                                                                MouseButton::Left,
                                                                cx.listener(move |this, _, _, cx| {
                                                                    cx.write_to_clipboard(
                                                                        ClipboardItem::new_string(
                                                                            deep_link.clone(),
                                                                        ),
                                                                    );
                                                                    this.info = Some(
                                                                        "Login link copied to clipboard."
                                                                            .into(),
                                                                    );
                                                                    cx.notify();
                                                                }),
                                                            )
                                                            .child(assets::icon(
                                                                "copy",
                                                                13.0,
                                                                canvas_bg,
                                                            ))
                                                            .child("Copy Link"),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .h(px(36.0))
                                                            .bg(card_bg)
                                                            .border_1()
                                                            .border_color(hair_strong)
                                                            .text_size(px(12.5))
                                                            .text_color(fg)
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .gap(px(6.0))
                                                            .cursor_pointer()
                                                            .hover(|s| s.bg(raised))
                                                            .on_mouse_down(
                                                                MouseButton::Left,
                                                                cx.listener(move |this, _, _, cx| {
                                                                    if let Err(e) =
                                                                        platform::open_external_url(
                                                                            &login_url,
                                                                        )
                                                                    {
                                                                        this.error = Some(e);
                                                                        cx.notify();
                                                                    }
                                                                }),
                                                            )
                                                            .child(assets::icon(
                                                                "external-link",
                                                                13.0,
                                                                fg,
                                                            ))
                                                            .child("Open Web"),
                                                    ),
                                            )
                                    },
                                )
                                .when_some(
                                    qr.as_ref().and_then(|q| match &q.phase {
                                        QrPhase::Error(msg) => Some(msg.clone()),
                                        _ => None,
                                    }),
                                    |box_el, msg| {
                                        box_el.child(
                                            div()
                                                .text_size(px(12.0))
                                                .text_color(danger)
                                                .text_center()
                                                .child(msg),
                                        )
                                    },
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .text_size(px(12.0))
                                        .text_color(fg_muted)
                                        .cursor_pointer()
                                        .hover(|s| s.text_color(fg))
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(|this, _, _, cx| {
                                                this.start_qr_session(cx);
                                            }),
                                        )
                                        .child(assets::icon("refresh-cw", 13.0, rgba(0xf5f5f58c)))
                                        .child("New Session"),
                                ),
                        )
                    })
                    .when_some(two_factor_method, |card, active_method| {
                        let approval = self.mobile_approval.clone();
                        let tabs = [
                            (TwoFactorMethod::Authenticator, "Authenticator", "shield-check"),
                            (TwoFactorMethod::BackupCode, "Backup Code", "key-round"),
                            (TwoFactorMethod::ApproveOnMobile, "Mobile", "smartphone"),
                        ];
                        card.child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(17.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(fg)
                                        .child("Two-Factor Verification"),
                                )
                                .child(self.back_button("Back", cx)),
                        )
                        .child(
                            div()
                                .flex()
                                .bg(canvas_bg)
                                .border_1()
                                .border_color(hair_strong)
                                .children(tabs.into_iter().map(|(m, title, icon_name)| {
                                    let is_active = m == active_method;
                                    let icon_color = if is_active {
                                        canvas_bg
                                    } else {
                                        rgba(0xf5f5f58c)
                                    };
                                    div()
                                        .flex_1()
                                        .h(px(34.0))
                                        .px(px(6.0))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .gap(px(5.0))
                                        .text_size(px(11.5))
                                        .font_weight(if is_active {
                                            FontWeight::SEMIBOLD
                                        } else {
                                            FontWeight::MEDIUM
                                        })
                                        .cursor_pointer()
                                        .bg(if is_active { fg } else { canvas_bg })
                                        .text_color(if is_active { canvas_bg } else { fg_muted })
                                        .when(!is_active, |el| {
                                            el.hover(|s| s.bg(raised).text_color(fg))
                                        })
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.set_two_factor_method(m, cx);
                                            }),
                                        )
                                        .child(assets::icon(icon_name, 14.0, icon_color))
                                        .child(title)
                                })),
                        )
                        .when(active_method == TwoFactorMethod::Authenticator, |body| {
                            body.child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(Self::field_label("AUTHENTICATOR CODE"))
                                    .child(self.totp_input.clone())
                                    .child(
                                        div()
                                            .mt(px(5.0))
                                            .text_size(px(11.5))
                                            .text_color(rgb(0x737373))
                                            .child("Enter the 6-digit code from Google Authenticator or Ente Auth."),
                                    ),
                            )
                        })
                        .when(active_method == TwoFactorMethod::BackupCode, |body| {
                            body.child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(Self::field_label("BACKUP RECOVERY CODE"))
                                    .child(self.backup_code_input.clone())
                                    .child(
                                        div()
                                            .mt(px(5.0))
                                            .text_size(px(11.5))
                                            .text_color(rgb(0x737373))
                                            .child("Enter one of the XXXX-XXXX single-use codes saved during setup."),
                                    ),
                            )
                        })
                        .when(active_method == TwoFactorMethod::ApproveOnMobile, |body| {
                            body.child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(12.0))
                                    .when_some(approval.clone(), |pane, ap| {
                                        pane.child(
                                            div()
                                                .bg(canvas_bg)
                                                .border_1()
                                                .border_color(hair_strong)
                                                .p(px(16.0))
                                                .flex()
                                                .flex_col()
                                                .items_center()
                                                .gap(px(8.0))
                                                .child(
                                                    div()
                                                        .font_family("Adwaita Mono")
                                                        .text_size(px(10.0))
                                                        .text_color(fg_muted)
                                                        .child("VERIFICATION CODE"),
                                                )
                                                .child(
                                                    div()
                                                        .font_family("Adwaita Mono")
                                                        .text_size(px(32.0))
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(fg)
                                                        .child(ap.code),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(12.0))
                                                        .text_color(fg_muted)
                                                        .text_center()
                                                        .child("Open OrangChat on your phone and tap Yes, it's me."),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(11.0))
                                                        .text_color(fg_faint)
                                                        .child("Waiting for approval..."),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .gap(px(8.0))
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .h(px(36.0))
                                                        .bg(raised)
                                                        .border_1()
                                                        .border_color(hair_strong)
                                                        .text_size(px(12.5))
                                                        .text_color(fg)
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .cursor_pointer()
                                                        .hover(|s| s.bg(raised_hover))
                                                        .on_mouse_down(
                                                            MouseButton::Left,
                                                            cx.listener(|this, _, _, cx| {
                                                                this.request_mobile_approval(cx);
                                                            }),
                                                        )
                                                        .child("Resend"),
                                                )
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .h(px(36.0))
                                                        .bg(canvas_bg)
                                                        .border_1()
                                                        .border_color(hair_strong)
                                                        .text_size(px(12.5))
                                                        .text_color(fg_muted)
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .cursor_pointer()
                                                        .hover(|s| s.bg(raised).text_color(fg))
                                                        .on_mouse_down(
                                                            MouseButton::Left,
                                                            cx.listener(|this, _, _, cx| {
                                                                this.approval_poll_gen
                                                                    .fetch_add(1, Ordering::SeqCst);
                                                                this.mobile_approval = None;
                                                                cx.notify();
                                                            }),
                                                        )
                                                        .child("Cancel"),
                                                ),
                                        )
                                    })
                                    .when(approval.is_none(), |pane| {
                                        pane.child(
                                            div()
                                                .text_size(px(12.5))
                                                .text_color(fg_muted)
                                                .child("Approve this sign-in from a phone already signed into OrangChat."),
                                        )
                                        .child(
                                            div()
                                                .w_full()
                                                .h(px(40.0))
                                                .bg(fg)
                                                .border_1()
                                                .border_color(fg)
                                                .text_color(canvas_bg)
                                                .text_size(px(13.5))
                                                .font_weight(FontWeight::BOLD)
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .gap(px(8.0))
                                                .cursor_pointer()
                                                .hover(|s| {
                                                    s.bg(rgb(0xe5e5e5))
                                                        .border_color(rgb(0xe5e5e5))
                                                })
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(|this, _, _, cx| {
                                                        this.request_mobile_approval(cx);
                                                    }),
                                                )
                                                .child(assets::icon(
                                                    "smartphone",
                                                    15.0,
                                                    canvas_bg,
                                                ))
                                                .child(if self.busy {
                                                    "Sending request..."
                                                } else {
                                                    "Send Approval to Mobile"
                                                }),
                                        )
                                    }),
                            )
                        })
                    })
                    .when_some(email_2fa_token.clone(), |card, token| {
                        card.child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.0))
                                        .child(assets::icon("mail", 16.0, fg))
                                        .child(
                                            div()
                                                .text_size(px(17.0))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(fg)
                                                .child("Email Verification"),
                                        ),
                                )
                                .child(self.back_button("Back", cx)),
                        )
                        .child(
                            div()
                                .text_size(px(12.5))
                                .text_color(fg_muted)
                                .child("Check your inbox for the 6-digit verification code."),
                        )
                        .child(
                            div()
                                .child(Self::field_label("EMAIL CODE"))
                                .child(self.email_2fa_input.clone()),
                        )
                        .child(
                            div()
                                .flex()
                                .justify_end()
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(fg_muted)
                                        .cursor_pointer()
                                        .hover(|s| s.text_color(fg))
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.resend_2fa(token.clone(), cx);
                                            }),
                                        )
                                        .child("Resend code"),
                                ),
                        )
                    })
                    .when_some(self.error.clone(), |card, err| {
                        card.child(
                            div()
                                .bg(danger_bg)
                                .border_1()
                                .border_color(danger)
                                .px(px(12.0))
                                .py(px(8.0))
                                .text_size(px(12.0))
                                .text_color(danger)
                                .child(err),
                        )
                    })
                    .when_some(self.info.clone(), |card, info| {
                        card.child(
                            div()
                                .bg(raised)
                                .border_1()
                                .border_color(hair_strong)
                                .px(px(12.0))
                                .py(px(8.0))
                                .text_size(px(12.0))
                                .text_color(fg_muted)
                                .child(info),
                        )
                    })
                    .when(is_signin, |card| {
                        card.child(self.primary_submit_button("Log in", cx)).child(
                            div()
                                .pt(px(2.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(7.0))
                                        .text_size(px(13.0))
                                        .text_color(fg_muted)
                                        .cursor_pointer()
                                        .hover(|s| s.text_color(fg))
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(|this, _, window, cx| {
                                                this.open_phone_qr(window, cx);
                                            }),
                                        )
                                        .child(assets::icon("qr-code", 14.0, rgba(0xf5f5f58c)))
                                        .child("Sign in with your phone"),
                                ),
                        )
                    })
                    .when(is_register, |card| {
                        card.child(self.primary_submit_button("Create account", cx))
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(rgb(0x737373))
                                    .text_center()
                                    .child("By creating an account, you agree to the Terms of Service and Community Guidelines, and acknowledge the Privacy Policy."),
                            )
                    })
                    .when(
                        matches!(
                            two_factor_method,
                            Some(TwoFactorMethod::Authenticator | TwoFactorMethod::BackupCode)
                        ) || email_2fa_token.is_some(),
                        |card| {
                            let label =
                                if two_factor_method == Some(TwoFactorMethod::BackupCode) {
                                    "Verify Backup Code"
                                } else {
                                    "Verify"
                                };
                            card.child(self.primary_submit_button(label, cx))
                        },
                    ),
            )
            .when(is_signin || is_register, |root| {
                root.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .text_size(px(12.5))
                        .child(div().text_color(fg_muted).child(if is_signin {
                            "New to OrangChat?"
                        } else {
                            "Already have an account?"
                        }))
                        .child(
                            div()
                                .text_color(fg)
                                .font_weight(FontWeight::MEDIUM)
                                .cursor_pointer()
                                .hover(|s| s.underline())
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, _, cx| {
                                        if is_signin {
                                            this.switch_to_register(cx);
                                        } else {
                                            this.switch_to_signin(cx);
                                        }
                                    }),
                                )
                                .child(if is_signin {
                                    "Create an account"
                                } else {
                                    "Log in"
                                }),
                        ),
                )
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(18.0))
                    .font_family("Adwaita Mono")
                    .text_size(px(10.0))
                    .text_color(fg_faint)
                    .children(LEGAL_LINKS.iter().map(|(label, url)| {
                        let target = (*url).to_string();
                        div()
                            .cursor_pointer()
                            .hover(|s| s.text_color(fg))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    if let Err(e) = platform::open_external_url(&target) {
                                        this.error = Some(e);
                                        cx.notify();
                                    }
                                }),
                            )
                            .child(*label)
                    })),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .font_family("Adwaita Mono")
                            .text_size(px(10.0))
                            .text_color(rgb(0x4a4a4a))
                            .cursor_pointer()
                            .hover(|s| s.text_color(fg_muted))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.show_server_edit = !this.show_server_edit;
                                    cx.notify();
                                }),
                            )
                            .child(if self.show_server_edit {
                                "Hide Server URL"
                            } else {
                                "Server URL"
                            }),
                    )
                    .when(self.show_server_edit, |el| {
                        el.child(
                            div()
                                .w(px(380.0)).max_w_full()
                                .bg(card_bg)
                                .border_1()
                                .border_color(card_border)
                                .p(px(12.0))
                                .flex()
                                .flex_col()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            div()
                                                .font_family("Adwaita Mono")
                                                .text_size(px(10.0))
                                                .text_color(fg_muted)
                                                .child(format!("SERVER: {}", self.api.base_url())),
                                        )
                                        .child(
                                            div()
                                                .font_family("Adwaita Mono")
                                                .text_size(px(10.0))
                                                .text_color(fg)
                                                .cursor_pointer()
                                                .hover(|s| s.underline())
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(|this, _, _, cx| {
                                                        this.ping_server(cx);
                                                    }),
                                                )
                                                .child("PING"),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .gap(px(8.0))
                                        .child(div().flex_1().child(self.server_url_input.clone()))
                                        .child(
                                            div()
                                                .px(px(14.0))
                                                .bg(raised)
                                                .border_1()
                                                .border_color(hair_strong)
                                                .text_size(px(12.0))
                                                .text_color(fg)
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .cursor_pointer()
                                                .hover(|s| s.bg(raised_hover))
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(|this, _, _, cx| {
                                                        this.apply_server_url(cx);
                                                    }),
                                                )
                                                .child("Apply"),
                                        ),
                                ),
                        )
                    }),
            )
    }
}