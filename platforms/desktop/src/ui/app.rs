use std::sync::Arc;
use gpui::{div, prelude::*, Context, Entity, FocusHandle, Focusable, KeyDownEvent, Window};
use crate::api::{ApiClient, AuthResult, QrE2eeTransfer};
use crate::config::{AppConfig, StoredSession};
use crate::e2ee::{E2eeManager, PendingQrE2eeSession};
use crate::theme::{Theme, ThemeMode};
use crate::ui::login::{LoginEvent, LoginView};
use crate::ui::settings::{SettingsEvent, SettingsView};
use crate::ui::workspace::{WorkspaceEvent, WorkspaceView};

enum Screen {
    Bootstrapping,
    Login(Entity<LoginView>),
    Workspace {
        view: Entity<WorkspaceView>,
        settings: Option<Entity<SettingsView>>,
        user: Box<crate::api::SelfUser>,
        e2ee: Arc<E2eeManager>,
    },
}

pub struct OrangChatApp {
    focus_handle: FocusHandle,
    config: AppConfig,
    theme: Theme,
    api: ApiClient,
    screen: Screen,
}

impl Focusable for OrangChatApp {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl OrangChatApp {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut config = AppConfig::load();
        if matches!(config.theme_id.as_str(), "obsidian" | "dark") && config.theme == ThemeMode::Light {
            config.theme_id = "light".to_string();
        }
        crate::platform::set_media_presence_enabled(config.orangplayer_presence);
        cx.set_reduce_motion(config.reduced_motion);
        let session = StoredSession::load();
        let theme = Theme::by_id(&config.theme_id);
        let api = ApiClient::new(config.server_url.clone(), &session);

        let mut app = Self {
            focus_handle: cx.focus_handle(),
            config,
            theme,
            api,
            screen: Screen::Bootstrapping,
        };
        app.bootstrap(cx);
        app
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key == "escape" {
            if let Screen::Workspace { settings, .. } = &mut self.screen {
                if settings.is_some() {
                    *settings = None;
                    cx.notify();
                }
            }
        }
    }

    fn bootstrap(&mut self, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api.restore_session().await;
            let _ = tx.send(res).await;
        });

        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |app, cx| match res {
                    Ok(auth) => app.enter_workspace(auth, None, cx),
                    Err(_) => app.enter_login(cx),
                });
            }
        })
        .detach();
    }

    fn enter_login(&mut self, cx: &mut Context<Self>) {
        let login = cx.new(|cx| {
            LoginView::new(self.api.clone(), self.theme, &self.config.last_email, cx)
        });
        cx.subscribe(&login, |app, _, ev: &LoginEvent, cx| match ev {
            LoginEvent::Authenticated { auth, qr_e2ee } => {
                app.config.last_email = auth.user.email.clone();
                let _ = app.config.save();
                let transfer_pair = qr_e2ee.as_ref().and_then(|(pending_slot, transfer)| {
                    pending_slot
                        .lock()
                        .unwrap()
                        .take()
                        .map(|pending| (pending, transfer.clone()))
                });
                app.enter_workspace((**auth).clone(), transfer_pair, cx);
            }
            LoginEvent::ServerUrlChanged(url) => {
                app.config.server_url = url.clone();
                let _ = app.config.save();
            }
        })
        .detach();
        self.screen = Screen::Login(login);
        cx.notify();
    }

    fn enter_workspace(
        &mut self,
        auth: AuthResult,
        qr_e2ee: Option<(PendingQrE2eeSession, QrE2eeTransfer)>,
        cx: &mut Context<Self>,
    ) {
        let user = auth.user.clone();
        let token = auth.tokens.access_token.clone();
        let cfg = self.config.clone();
        let e2ee = Arc::new(E2eeManager::new(user.user.id.clone()));
        if let Some((pending, transfer)) = qr_e2ee {
            let api = self.api.clone();
            let e2ee_bg = e2ee.clone();
            crate::runtime::spawn(async move {
                if let Err(err) = e2ee_bg
                    .complete_qr_login_transfer(&api, pending, transfer)
                    .await
                {
                    tracing::warn!("QR E2EE auto-transfer failed: {err}");
                }
            });
        }
        let ws = cx.new(|cx| {
            WorkspaceView::new(
                self.api.clone(),
                user.clone(),
                token,
                e2ee.clone(),
                self.theme,
                cfg,
                cx,
            )
        });
        cx.subscribe(&ws, |app, _, ev: &WorkspaceEvent, cx| match ev {
            WorkspaceEvent::OpenSettings => app.open_settings(cx),
        })
        .detach();
        self.screen = Screen::Workspace {
            view: ws,
            settings: None,
            user: Box::new(user),
            e2ee,
        };
        cx.notify();
    }

    fn open_settings(&mut self, cx: &mut Context<Self>) {
        let (user, detected_game, e2ee) = match &self.screen {
            Screen::Workspace {
                view, user, e2ee, ..
            } => (
                (**user).clone(),
                view.read(cx).detected_game(),
                e2ee.clone(),
            ),
            _ => return,
        };
        let settings = cx.new(|cx| {
            let mut s = SettingsView::new(
                self.api.clone(),
                self.config.clone(),
                user,
                self.theme,
                detected_game,
                cx,
            );
            s.set_e2ee(e2ee.clone());
            s
        });
        cx.subscribe(&settings, |app, _, ev: &SettingsEvent, cx| match ev {
            SettingsEvent::Close => {
                if let Screen::Workspace { settings, .. } = &mut app.screen {
                    *settings = None;
                    cx.notify();
                }
            }
            SettingsEvent::ThemeChanged(mode) => {
                app.set_theme(*mode, cx);
            }
            SettingsEvent::ServerUrlChanged(url) => {
                app.config.server_url = url.clone();
                let _ = app.config.save();
            }
            SettingsEvent::ConfigUpdated(cfg) => {
                cx.set_reduce_motion(cfg.reduced_motion);
                app.config = cfg.clone();
                let _ = app.config.save();
                crate::platform::set_media_presence_enabled(cfg.orangplayer_presence);
                app.apply_theme(Theme::by_id(&cfg.theme_id), cx);
                if let Screen::Workspace { view, .. } = &mut app.screen {
                    view.update(cx, |v, cx| {
                        v.update_config(cfg.clone(), cx);
                    });
                }
            }
            SettingsEvent::ProfileUpdated(updated) => {
                if let Screen::Workspace { view, user, .. } = &mut app.screen {
                    *user = updated.clone();
                    view.update(cx, |v, cx| v.update_user((**updated).clone(), cx));
                }
            }
            SettingsEvent::StatusChanged(status) => {
                if let Screen::Workspace { view, user, .. } = &mut app.screen {
                    user.user.status = status.clone();
                    view.update(cx, |v, cx| v.update_presence(status.clone(), cx));
                }
            }
            SettingsEvent::Logout => {
                app.logout(cx);
            }
        })
        .detach();

        if let Screen::Workspace { settings: slot, .. } = &mut self.screen {
            *slot = Some(settings);
        }
        cx.notify();
    }

    fn apply_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        match &self.screen {
            Screen::Bootstrapping => {}
            Screen::Login(login) => {
                login.update(cx, |v, cx| v.set_theme(self.theme, cx));
            }
            Screen::Workspace { view, settings, .. } => {
                view.update(cx, |v, cx| v.set_theme(self.theme, cx));
                if let Some(s) = settings {
                    s.update(cx, |v, cx| v.set_theme(self.theme, cx));
                }
            }
        }
        cx.notify();
    }

    fn set_theme(&mut self, mode: ThemeMode, cx: &mut Context<Self>) {
        self.config.theme = mode;
        if mode == ThemeMode::Light && self.config.theme_id != "light" {
            self.config.theme_id = "light".to_string();
        } else if mode == ThemeMode::Dark && self.config.theme_id == "light" {
            self.config.theme_id = "obsidian".to_string();
        }
        let _ = self.config.save();
        let next = Theme::by_id(&self.config.theme_id);
        self.apply_theme(next, cx);
    }

    fn logout(&mut self, cx: &mut Context<Self>) {
        if let Screen::Workspace { view, .. } = &self.screen {
            view.update(cx, |v, _| v.disconnect_realtime());
        }
        let api = self.api.clone();
        crate::runtime::spawn(async move {
            api.logout().await;
        });
        self.enter_login(cx);
    }
}

impl Render for OrangChatApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let inner = match &self.screen {
            Screen::Bootstrapping => div()
                .size_full()
                .bg(t.surface_0)
                .text_color(t.ink_secondary)
                .flex()
                .items_center()
                .justify_center()
                .child("Connecting to OrangChat...")
                .into_any_element(),
            Screen::Login(login) => login.clone().into_any_element(),
            Screen::Workspace { view, settings, .. } => {
                if let Some(s) = settings {
                    s.clone().into_any_element()
                } else {
                    view.clone().into_any_element()
                }
            }
        };
        div()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .size_full()
            .font_family("Adwaita Sans")
            .child(inner)
    }
}