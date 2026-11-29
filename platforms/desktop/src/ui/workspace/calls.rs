use super::*;
use crate::api::VoiceState;
use gpui::{hsla, img, Div};

#[derive(Debug, Clone)]
pub(super) struct IncomingCallState {
    pub channel_id: String,
    #[allow(dead_code)]
    pub caller_id: String,
    pub caller_name: String,
    pub video: bool,
}

impl WorkspaceView {
    pub(super) fn join_voice_channel(
        &mut self,
        channel_id: String,
        channel_name: String,
        is_dm: bool,
        start_video: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(rt) = self.realtime.clone() else {
            self.status_banner = Some("Not connected to realtime server.".into());
            cx.notify();
            return;
        };
        self.pending_call_meta = Some((channel_id.clone(), channel_name, is_dm, start_video));
        self.status_banner = Some("Connecting to voice channel...".into());
        cx.notify();

        let cid = channel_id.clone();
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let join_res = rt.voice_join(&cid).await;
            let states = if join_res.is_ok() {
                api.get_voice_states(&cid).await.ok()
            } else {
                None
            };
            let _ = tx.send((cid, join_res, states)).await;
        });

        cx.spawn(async move |this, cx| {
            if let Ok((cid, join_res, states)) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    if let Err(err) = join_res {
                        view.status_banner = Some(err);
                    } else if let Some(list) = states {
                        view.call_engine.set_participants(list);
                        if view.call_engine.active_channel_id() == Some(cid.as_str()) {
                            view.status_banner = None;
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(super) fn start_dm_call(&mut self, channel_id: String, video: bool, cx: &mut Context<Self>) {
        let Some(rt) = self.realtime.clone() else {
            self.status_banner = Some("Not connected to realtime server.".into());
            cx.notify();
            return;
        };
        let title = self
            .conversations
            .iter()
            .find(|c| c.id == channel_id)
            .map(|c| c.display_title(&self.user.user.id))
            .unwrap_or_else(|| "Direct Call".into());
        self.pending_call_meta = Some((channel_id.clone(), title.clone(), true, video));
        self.status_banner = Some(if video {
            format!("Starting video call with {title}...")
        } else {
            format!("Calling {title}...")
        });
        cx.notify();

        let cid = channel_id.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = rt.dm_call_start(&cid, video).await;
            let _ = tx.send((cid, res)).await;
        });

        cx.spawn(async move |this, cx| {
            if let Ok((cid, res)) = rx.recv().await {
                let _ = this.update(cx, |view, cx| match res {
                    Ok(()) => {
                        view.join_voice_channel(cid, title.clone(), true, video, cx);
                    }
                    Err(err) => {
                        view.status_banner = Some(err);
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    pub(super) fn respond_dm_call(
        &mut self,
        channel_id: String,
        accept: bool,
        video: bool,
        cx: &mut Context<Self>,
    ) {
        self.incoming_call = None;
        let Some(rt) = self.realtime.clone() else {
            cx.notify();
            return;
        };
        let title = self
            .conversations
            .iter()
            .find(|c| c.id == channel_id)
            .map(|c| c.display_title(&self.user.user.id))
            .unwrap_or_else(|| "Call".into());
        cx.notify();

        let cid = channel_id.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = rt.dm_call_respond(&cid, accept).await;
            let _ = tx.send((cid, res)).await;
        });

        cx.spawn(async move |this, cx| {
            if let Ok((cid, res)) = rx.recv().await {
                let _ = this.update(cx, |view, cx| match res {
                    Ok(()) if accept => {
                        view.join_voice_channel(cid, title.clone(), true, video, cx);
                    }
                    Ok(()) => {}
                    Err(e) => {
                        view.status_banner = Some(e);
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    pub(super) fn handle_voice_joined(
        &mut self,
        channel_id: String,
        token: String,
        url: String,
        cx: &mut Context<Self>,
    ) {
        let (name, is_dm, start_video) = match self.pending_call_meta.take() {
            Some((cid, name, is_dm, vid)) if cid == channel_id => (name, is_dm, vid),
            _ => {
                let is_dm = self.conversations.iter().any(|c| c.id == channel_id);
                let name = if is_dm {
                    self.conversations
                        .iter()
                        .find(|c| c.id == channel_id)
                        .map(|c| c.display_title(&self.user.user.id))
                        .unwrap_or_else(|| "Voice Call".into())
                } else {
                    self.server_details
                        .values()
                        .flat_map(|d| d.channels.iter())
                        .find(|c| c.id == channel_id)
                        .and_then(|c| c.name.clone())
                        .unwrap_or_else(|| "Voice Channel".into())
                };
                (name, is_dm, self.config.join_with_video)
            }
        };

        self.call_engine.join(
            channel_id.clone(),
            name,
            is_dm,
            url,
            token,
            self.config.audio_input_device.clone(),
            self.config.audio_output_device.clone(),
        );
        if self.config.join_muted {
            self.mic_muted = true;
        }
        self.call_engine.set_muted(self.mic_muted);
        self.call_engine.set_deafened(self.deafened);
        if start_video {
            let _ = self
                .call_engine
                .set_camera(true, self.config.camera_device.as_deref());
        }
        self.call_engine.update_voice_state(VoiceState {
            channel_id: channel_id.clone(),
            user_id: self.user.user.id.clone(),
            joined: true,
            muted: self.mic_muted,
            deafened: self.deafened,
            video: start_video,
            screen_sharing: false,
        });
        self.status_banner = None;
        self.sync_call_voice_state(cx);
        self.ensure_call_refresh_ticker(cx);
        self.load_all_sounds(cx);
        cx.notify();
    }

    pub(super) fn leave_active_call(&mut self, cx: &mut Context<Self>) {
        if let Some(snap) = self.call_engine.snapshot() {
            if let Some(rt) = &self.realtime {
                rt.voice_leave(&snap.channel_id);
                if snap.is_dm {
                    rt.dm_call_end(&snap.channel_id);
                }
            }
        }
        self.call_engine.leave();
        self.soundboard_popup_open = false;
        self.call_ticker_running.store(false, Ordering::Relaxed);
        cx.notify();
    }

    pub(super) fn sync_call_voice_state(&mut self, cx: &mut Context<Self>) {
        self.call_engine.set_muted(self.mic_muted);
        self.call_engine.set_deafened(self.deafened);
        if self.deafened {
            self.mic_muted = true;
            self.audio_player.stop();
        }
        if let Some(snap) = self.call_engine.snapshot() {
            if let Some(rt) = &self.realtime {
                rt.voice_update(
                    &snap.channel_id,
                    self.mic_muted,
                    self.deafened,
                    snap.camera_on,
                    snap.screen_sharing,
                );
            }
            self.call_engine.update_voice_state(VoiceState {
                channel_id: snap.channel_id,
                user_id: self.user.user.id.clone(),
                joined: true,
                muted: self.mic_muted,
                deafened: self.deafened,
                video: snap.camera_on,
                screen_sharing: snap.screen_sharing,
            });
        }
        cx.notify();
    }

    pub(super) fn toggle_call_camera(&mut self, cx: &mut Context<Self>) {
        let Some(snap) = self.call_engine.snapshot() else {
            return;
        };
        let next = !snap.camera_on;
        if let Err(err) = self
            .call_engine
            .set_camera(next, self.config.camera_device.as_deref())
        {
            self.status_banner = Some(err);
        }
        self.sync_call_voice_state(cx);
        if next {
            self.ensure_call_refresh_ticker(cx);
        }
    }

    pub(super) fn toggle_call_screen_share(&mut self, cx: &mut Context<Self>) {
        let Some(snap) = self.call_engine.snapshot() else {
            return;
        };
        let next = !snap.screen_sharing;
        if let Err(err) = self.call_engine.set_screen_share(next, None) {
            self.status_banner = Some(err);
        }
        self.sync_call_voice_state(cx);
        if next {
            self.ensure_call_refresh_ticker(cx);
        }
    }

    pub(super) fn ensure_call_refresh_ticker(&mut self, cx: &mut Context<Self>) {
        if self
            .call_ticker_running
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
        }
        let flag = self.call_ticker_running.clone();
        let stop = self.poller_stop.clone();
        let (tx, rx) = async_channel::bounded::<()>(2);
        crate::runtime::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_millis(120));
            while flag.load(Ordering::Relaxed) && !stop.load(Ordering::Relaxed) {
                interval.tick().await;
                if tx.try_send(()).is_err() && tx.is_closed() {
                    break;
                }
            }
        });
        cx.spawn(async move |this, cx| {
            while rx.recv().await.is_ok() {
                let keep = this.update(cx, |view, cx| {
                    if !view.call_engine.is_in_call() {
                        view.call_ticker_running.store(false, Ordering::Relaxed);
                        return false;
                    }
                    cx.notify();
                    true
                });
                if !matches!(keep, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    pub(super) fn load_all_sounds(&mut self, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api.list_all_sounds().await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(sounds)) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.all_sounds = sounds;
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(super) fn play_soundboard_sound(&mut self, sound_id: String, cx: &mut Context<Self>) {
        if let (Some(rt), Some(cid)) = (&self.realtime, self.call_engine.active_channel_id()) {
            rt.soundboard_play(cid, &sound_id);
        }
        self.soundboard_popup_open = false;
        cx.notify();
    }

    fn lookup_user_for_voice(&self, user_id: &str) -> (String, Option<String>) {
        if user_id == self.user.user.id {
            return (
                self.user.user.display_name.clone(),
                self.user.user.avatar_url.clone(),
            );
        }
        for detail in self.server_details.values() {
            if let Some(m) = detail.members.iter().find(|m| m.user.id == user_id) {
                let name = m
                    .nickname
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&m.user.display_name)
                    .to_string();
                return (name, m.user.avatar_url.clone());
            }
        }
        for conv in &self.conversations {
            if let Some(u) = conv.participants.iter().find(|u| u.id == user_id) {
                let name = if u.display_name.is_empty() {
                    u.username.clone()
                } else {
                    u.display_name.clone()
                };
                return (name, u.avatar_url.clone());
            }
        }
        (self.lookup_display_name(user_id), None)
    }

    pub(super) fn render_call_stage(&self, cx: &mut Context<Self>) -> Option<Div> {
        let snap = self.call_engine.snapshot()?;
        let t = self.theme;
        let base_url = self.api.base_url();
        let speaking_local = !snap.muted && snap.mic_level > 0.08;
        let mic_pct = (snap.mic_level * 100.0).clamp(0.0, 100.0);

        Some(
            div()
                .relative()
                .bg(t.surface_0)
                .border_b_1()
                .border_color(t.border_strong)
                .px(px(14.0))
                .py(px(10.0))
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(10.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .size(px(8.0))
                                        .rounded_full()
                                        .bg(t.success),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(t.success)
                                        .child("VOICE CONNECTED"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(t.ink)
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .child(snap.channel_name.clone()),
                                )
                                .child(
                                    div()
                                        .w(px(48.0))
                                        .h(px(4.0))
                                        .bg(t.surface_3)
                                        .border_1()
                                        .border_color(t.border)
                                        .child(
                                            div()
                                                .h_full()
                                                .w(px(mic_pct * 0.46))
                                                .bg(if speaking_local {
                                                    t.success
                                                } else {
                                                    t.ink_muted
                                                }),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .px(px(8.0))
                                        .py(px(4.0))
                                        .bg(t.surface_2)
                                        .border_1()
                                        .border_color(t.border_strong)
                                        .hover(|s| s.bg(t.surface_3))
                                        .flex()
                                        .items_center()
                                        .gap(px(4.0))
                                        .text_xs()
                                        .text_color(t.ink_secondary)
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                if let Err(e) =
                                                    this.call_engine.open_webrtc_bridge(&base_url)
                                                {
                                                    this.status_banner = Some(e);
                                                    cx.notify();
                                                }
                                            }),
                                        )
                                        .child(assets::icon(
                                            "external-link",
                                            11.0,
                                            t.ink_secondary.into(),
                                        ))
                                        .child("Open LiveKit Bridge"),
                                ),
                        ),
                )
                .when(snap.camera_on || snap.screen_sharing, |el| {
                    el.child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(10.0))
                            .when(snap.camera_on, |row| {
                                row.child(
                                    div()
                                        .relative()
                                        .w(px(280.0))
                                        .h(px(158.0))
                                        .bg(t.surface_1)
                                        .border_1()
                                        .border_color(t.border_strong)
                                        .overflow_hidden()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(if let Some(frame) = snap.local_camera_frame.clone() {
                                            img(frame)
                                                .w(px(280.0))
                                                .h(px(158.0))
                                                .object_fit(gpui::ObjectFit::Cover)
                                                .into_any_element()
                                        } else {
                                            div()
                                                .flex()
                                                .flex_col()
                                                .items_center()
                                                .gap(px(4.0))
                                                .child(assets::icon(
                                                    "video",
                                                    20.0,
                                                    t.ink_muted.into(),
                                                ))
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(t.ink_muted)
                                                        .child("Camera starting..."),
                                                )
                                                .into_any_element()
                                        })
                                        .child(
                                            div()
                                                .absolute()
                                                .bottom(px(4.0))
                                                .left(px(4.0))
                                                .px(px(6.0))
                                                .py(px(2.0))
                                                .bg(hsla(0.0, 0.0, 0.0, 0.72))
                                                .text_xs()
                                                .text_color(t.ink)
                                                .child("Your Camera"),
                                        ),
                                )
                            })
                            .when(snap.screen_sharing, |row| {
                                row.child(
                                    div()
                                        .relative()
                                        .w(px(320.0))
                                        .h(px(180.0))
                                        .bg(t.surface_1)
                                        .border_1()
                                        .border_color(t.primary)
                                        .overflow_hidden()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(if let Some(frame) = snap.local_screen_frame.clone() {
                                            img(frame)
                                                .w(px(320.0))
                                                .h(px(180.0))
                                                .object_fit(gpui::ObjectFit::Contain)
                                                .into_any_element()
                                        } else {
                                            div()
                                                .flex()
                                                .flex_col()
                                                .items_center()
                                                .gap(px(4.0))
                                                .child(assets::icon(
                                                    "monitor",
                                                    20.0,
                                                    t.primary.into(),
                                                ))
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(t.ink_muted)
                                                        .child("Screen capture starting..."),
                                                )
                                                .into_any_element()
                                        })
                                        .child(
                                            div()
                                                .absolute()
                                                .bottom(px(4.0))
                                                .left(px(4.0))
                                                .px(px(6.0))
                                                .py(px(2.0))
                                                .bg(hsla(0.0, 0.0, 0.0, 0.72))
                                                .text_xs()
                                                .text_color(t.primary)
                                                .child("LIVE · Screen Share"),
                                        ),
                                )
                            }),
                    )
                })
                // participants grid
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(8.0))
                        .children(snap.participants.iter().map(|p| {
                            let (pname, pavatar) = self.lookup_user_for_voice(&p.user_id);
                            let is_self = p.user_id == self.user.user.id;
                            let speaking = is_self && speaking_local;
                            div()
                                .px(px(10.0))
                                .py(px(7.0))
                                .bg(t.surface_1)
                                .border_1()
                                .border_color(if speaking { t.success } else { t.border })
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .p(px(2.0))
                                        .rounded_full()
                                        .border_2()
                                        .border_color(if speaking {
                                            t.success
                                        } else {
                                            t.surface_1
                                        })
                                        .child(self.render_avatar_img(
                                            pavatar.as_deref(),
                                            &pname,
                                            26.0,
                                            t,
                                        )),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(t.ink)
                                        .child(Self::truncate_preview(&pname, 16)),
                                )
                                .when(p.muted, |r| {
                                    r.child(assets::icon("mic-off", 12.0, t.danger.into()))
                                })
                                .when(p.deafened, |r| {
                                    r.child(assets::icon("headphone-off", 12.0, t.danger.into()))
                                })
                                .when(p.video, |r| {
                                    r.child(assets::icon("video", 12.0, t.primary.into()))
                                })
                                .when(p.screen_sharing, |r| {
                                    r.child(assets::icon("monitor", 12.0, t.success.into()))
                                })
                        })),
                )
                // controls bar
                .child(
                    div()
                        .flex()
                        .items_center()
                        .flex_wrap()
                        .gap(px(6.0))
                        .child(
                            div()
                                .px(px(10.0))
                                .py(px(6.0))
                                .bg(if self.mic_muted { t.danger } else { t.surface_2 })
                                .border_1()
                                .border_color(if self.mic_muted {
                                    t.danger
                                } else {
                                    t.border_strong
                                })
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .text_xs()
                                .text_color(if self.mic_muted {
                                    t.ink_on_primary
                                } else {
                                    t.ink
                                })
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.mic_muted = !this.mic_muted;
                                        this.sync_call_voice_state(cx);
                                    }),
                                )
                                .child(assets::icon(
                                    if self.mic_muted { "mic-off" } else { "mic" },
                                    13.0,
                                    if self.mic_muted {
                                        t.ink_on_primary.into()
                                    } else {
                                        t.ink.into()
                                    },
                                ))
                                .child(if self.mic_muted { "Unmute" } else { "Mute" }),
                        )
                        .child(
                            div()
                                .px(px(10.0))
                                .py(px(6.0))
                                .bg(if self.deafened { t.danger } else { t.surface_2 })
                                .border_1()
                                .border_color(if self.deafened {
                                    t.danger
                                } else {
                                    t.border_strong
                                })
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .text_xs()
                                .text_color(if self.deafened {
                                    t.ink_on_primary
                                } else {
                                    t.ink
                                })
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.deafened = !this.deafened;
                                        this.sync_call_voice_state(cx);
                                    }),
                                )
                                .child(assets::icon(
                                    if self.deafened {
                                        "headphone-off"
                                    } else {
                                        "headphones"
                                    },
                                    13.0,
                                    if self.deafened {
                                        t.ink_on_primary.into()
                                    } else {
                                        t.ink.into()
                                    },
                                ))
                                .child(if self.deafened { "Undeafen" } else { "Deafen" }),
                        )
                        .child(
                            div()
                                .px(px(10.0))
                                .py(px(6.0))
                                .bg(if snap.camera_on { t.primary } else { t.surface_2 })
                                .border_1()
                                .border_color(if snap.camera_on {
                                    t.primary
                                } else {
                                    t.border_strong
                                })
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .text_xs()
                                .text_color(if snap.camera_on {
                                    t.ink_on_primary
                                } else {
                                    t.ink
                                })
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| this.toggle_call_camera(cx)),
                                )
                                .child(assets::icon(
                                    "video",
                                    13.0,
                                    if snap.camera_on {
                                        t.ink_on_primary.into()
                                    } else {
                                        t.ink.into()
                                    },
                                ))
                                .child(if snap.camera_on {
                                    "Camera On"
                                } else {
                                    "Camera"
                                }),
                        )
                        .child(
                            div()
                                .px(px(10.0))
                                .py(px(6.0))
                                .bg(if snap.screen_sharing {
                                    t.primary
                                } else {
                                    t.surface_2
                                })
                                .border_1()
                                .border_color(if snap.screen_sharing {
                                    t.primary
                                } else {
                                    t.border_strong
                                })
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .text_xs()
                                .text_color(if snap.screen_sharing {
                                    t.ink_on_primary
                                } else {
                                    t.ink
                                })
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| this.toggle_call_screen_share(cx)),
                                )
                                .child(assets::icon(
                                    "monitor",
                                    13.0,
                                    if snap.screen_sharing {
                                        t.ink_on_primary.into()
                                    } else {
                                        t.ink.into()
                                    },
                                ))
                                .child(if snap.screen_sharing {
                                    "Stop Share"
                                } else {
                                    "Share Screen"
                                }),
                        )
                        .child(
                            div()
                                .px(px(10.0))
                                .py(px(6.0))
                                .bg(if self.soundboard_popup_open {
                                    t.surface_4
                                } else {
                                    t.surface_2
                                })
                                .border_1()
                                .border_color(t.border_strong)
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .text_xs()
                                .text_color(t.ink)
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        this.soundboard_popup_open = !this.soundboard_popup_open;
                                        if this.soundboard_popup_open && this.all_sounds.is_empty()
                                        {
                                            this.load_all_sounds(cx);
                                        }
                                        cx.notify();
                                    }),
                                )
                                .child(assets::icon("volume-2", 13.0, t.ink.into()))
                                .child("Soundboard"),
                        )
                        .child(div().flex_1())
                        .child(
                            div()
                                .px(px(12.0))
                                .py(px(6.0))
                                .bg(t.danger)
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .text_xs()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(t.ink_on_primary)
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| this.leave_active_call(cx)),
                                )
                                .child(assets::icon("phone-off", 13.0, t.ink_on_primary.into()))
                                .child("Disconnect"),
                        ),
                )
                // soundboard quick popup
                .when(self.soundboard_popup_open, |el| {
                    el.child(
                        div()
                            .p(px(10.0))
                            .bg(t.surface_1)
                            .border_1()
                            .border_color(t.border_strong)
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(t.ink_muted)
                                            .child("SOUNDBOARD"),
                                    )
                                    .child(
                                        div()
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(|this, _, _, cx| {
                                                    this.soundboard_popup_open = false;
                                                    cx.notify();
                                                }),
                                            )
                                            .child(assets::icon("x", 12.0, t.ink_muted.into())),
                                    ),
                            )
                            .when(self.all_sounds.is_empty(), |box_el| {
                                box_el.child(
                                    div()
                                        .text_xs()
                                        .text_color(t.ink_muted)
                                        .child("No soundboard sounds available."),
                                )
                            })
                            .when(!self.all_sounds.is_empty(), |box_el| {
                                box_el.child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .gap(px(6.0))
                                        .children(self.all_sounds.iter().map(|snd| {
                                            let sid = snd.id.clone();
                                            let label = match snd
                                                .emoji
                                                .as_deref()
                                                .filter(|e| !e.trim().is_empty())
                                            {
                                                Some(em) => format!("{em} {}", snd.name),
                                                None => snd.name.clone(),
                                            };
                                            div()
                                                .px(px(8.0))
                                                .py(px(5.0))
                                                .bg(t.surface_2)
                                                .border_1()
                                                .border_color(t.border_strong)
                                                .hover(|s| s.bg(t.surface_3))
                                                .text_xs()
                                                .text_color(t.ink)
                                                .cursor_pointer()
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    cx.listener(move |this, _, _, cx| {
                                                        this.play_soundboard_sound(sid.clone(), cx);
                                                    }),
                                                )
                                                .child(label)
                                        })),
                                )
                            }),
                    )
                }),
        )
    }

    pub(super) fn render_incoming_call_modal(
        &self,
        call: IncomingCallState,
        cx: &mut Context<Self>,
    ) -> Div {
        let t = self.theme;
        let cid_acc = call.channel_id.clone();
        let cid_dec = call.channel_id.clone();
        let is_video = call.video;
        div()
            .absolute()
            .inset_0()
            .bg(hsla(0.0, 0.0, 0.0, 0.65))
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .w(px(360.0))
                    .p(px(22.0))
                    .bg(t.surface_2)
                    .border_1()
                    .border_color(t.border_strong)
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(14.0))
                    .child(
                        div()
                            .size(px(48.0))
                            .bg(t.primary_soft)
                            .border_1()
                            .border_color(t.primary)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(assets::icon(
                                if is_video { "video" } else { "phone" },
                                22.0,
                                t.primary.into(),
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.ink)
                                    .child(call.caller_name),
                            )
                            .child(
                                div()
                                    .px(px(8.0))
                                    .py(px(2.0))
                                    .bg(t.surface_3)
                                    .border_1()
                                    .border_color(t.border)
                                    .text_xs()
                                    .text_color(t.ink_secondary)
                                    .child(if is_video {
                                        "Incoming Video Call"
                                    } else {
                                        "Incoming Voice Call"
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .flex_1()
                                    .py(px(9.0))
                                    .bg(t.danger)
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(t.ink_on_primary)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .gap(px(6.0))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.respond_dm_call(cid_dec.clone(), false, false, cx);
                                        }),
                                    )
                                    .child(assets::icon("phone-off", 14.0, t.ink_on_primary.into()))
                                    .child("Decline"),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .py(px(9.0))
                                    .bg(t.success)
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(t.ink_on_primary)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .gap(px(6.0))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.respond_dm_call(
                                                cid_acc.clone(),
                                                true,
                                                is_video,
                                                cx,
                                            );
                                        }),
                                    )
                                    .child(assets::icon(
                                        if is_video { "video" } else { "phone" },
                                        14.0,
                                        t.ink_on_primary.into(),
                                    ))
                                    .child("Accept"),
                            ),
                    ),
            )
    }
}