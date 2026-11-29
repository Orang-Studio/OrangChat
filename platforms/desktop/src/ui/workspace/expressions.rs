use super::*;
use crate::media::AudioPlayer;
use gpui::{img, Div, Image};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Expression {
    id: String,
    name: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    animated: bool,
    #[serde(default)]
    emoji: Option<String>,
    #[serde(default = "default_expr_volume")]
    volume: f32,
    #[serde(default)]
    duration: Option<f64>,
    #[serde(default)]
    duration_ms: Option<u64>,
}

fn default_expr_volume() -> f32 {
    1.0
}

impl Expression {
    fn duration_secs(&self) -> Option<f64> {
        if let Some(d) = self.duration.filter(|v| *v > 0.0) {
            Some(d)
        } else {
            self.duration_ms.filter(|ms| *ms > 0).map(|ms| ms as f64 / 1000.0)
        }
    }
}

pub(super) struct Expressions {
    api: ApiClient,
    server_id: String,
    endpoint: String,
    sound: bool,
    theme: Theme,
    name: Entity<TextInput>,
    items: Vec<Expression>,
    images: HashMap<String, Option<Arc<Image>>>,
    audio_player: AudioPlayer,
    playing_id: Option<String>,
    editing: Option<String>,
    deleting: Option<String>,
    busy: bool,
    error: Option<String>,
}

impl Expressions {
    pub(super) fn new(
        api: ApiClient,
        server: &str,
        tab: ServerSettingsTab,
        theme: Theme,
        cx: &mut Context<Self>,
    ) -> Self {
        let sound = tab == ServerSettingsTab::Sounds;
        let kind = if sound { "sounds" } else { "emojis" };
        let mut panel = Self {
            api,
            server_id: server.to_string(),
            endpoint: format!("/servers/{server}/{kind}"),
            sound,
            theme,
            name: cx.new(|cx| TextInput::new("Name", false, theme, cx)),
            items: vec![],
            images: HashMap::new(),
            audio_player: AudioPlayer::new(),
            playing_id: None,
            editing: None,
            deleting: None,
            busy: false,
            error: None,
        };
        panel.request(|_, _| async { Ok(()) }, cx);
        panel
    }

    fn resolve_url(&self, raw: &str) -> Option<String> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }
        if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
            return Some(trimmed.to_string());
        }
        let base = self.api.base_url();
        let base_trim = base.trim_end_matches('/');
        if trimmed.starts_with('/') {
            Some(format!("{base_trim}{trimmed}"))
        } else {
            Some(format!("{base_trim}/{trimmed}"))
        }
    }

    fn prefetch_emoji_images(&mut self, cx: &mut Context<Self>) {
        if self.sound {
            return;
        }
        let urls: Vec<String> = self
            .items
            .iter()
            .filter_map(|item| self.resolve_url(&item.url))
            .filter(|u| !self.images.contains_key(u))
            .collect();
        for full_url in urls {
            self.images.insert(full_url.clone(), None);
            let url_req = full_url.clone();
            let api_base = self.api.base_url();
            let token = self.api.access_token();
            let (tx, rx) = async_channel::bounded(1);
            crate::runtime::spawn(async move {
                let client = reqwest::Client::new();
                let mut req = client.get(&url_req);
                if url::Url::parse(&url_req)
                    .ok()
                    .zip(url::Url::parse(&api_base).ok())
                    .is_some_and(|(u, b)| u.origin() == b.origin())
                {
                    if let Some(tok) = token {
                        req = req.bearer_auth(tok);
                    }
                }
                let fetched = match req.send().await {
                    Ok(resp) if resp.status().is_success() => {
                        let ct = resp
                            .headers()
                            .get(reqwest::header::CONTENT_TYPE)
                            .and_then(|v| v.to_str().ok())
                            .unwrap_or_default()
                            .to_string();
                        match resp.bytes().await {
                            Ok(bytes) if !bytes.is_empty() && bytes.len() <= 8 * 1024 * 1024 => {
                                let fmt = guess_image_format(&ct, &url_req, &bytes);
                                Some(Arc::new(Image::from_bytes(fmt, bytes.to_vec())))
                            }
                            _ => None,
                        }
                    }
                    _ => None,
                };
                let _ = tx.send((url_req, fetched)).await;
            });
            cx.spawn(async move |this, cx| {
                if let Ok((u, img_opt)) = rx.recv().await {
                    let _ = this.update(cx, |panel, cx| {
                        panel.images.insert(u, img_opt);
                        cx.notify();
                    });
                }
            })
            .detach();
        }
    }

    fn request<F, Fut>(&mut self, action: F, cx: &mut Context<Self>)
    where
        F: FnOnce(ApiClient, String) -> Fut + Send + 'static,
        Fut: std::future::Future<Output = Result<(), String>> + Send + 'static,
    {
        if self.busy {
            return;
        }
        self.busy = true;
        self.error = None;
        let api = self.api.clone();
        let endpoint = self.endpoint.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let result = async {
                action(api.clone(), endpoint.clone()).await?;
                api.get::<Vec<Expression>>(&endpoint)
                    .await
                    .map_err(|e| e.to_string())
            }
            .await;
            let _ = tx.send(result).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(result) = rx.recv().await {
                let _ = this.update(cx, |panel, cx| {
                    panel.busy = false;
                    match result {
                        Ok(items) => {
                            panel.items = items;
                            panel.editing = None;
                            panel.deleting = None;
                            panel.name.update(cx, |i, cx| i.clear(cx));
                            panel.prefetch_emoji_images(cx);
                        }
                        Err(error) => panel.error = Some(error),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
        cx.notify();
    }

    fn toggle_preview_sound(&mut self, id: String, raw_url: String, volume: f32, cx: &mut Context<Self>) {
        if self.audio_player.is_playing() && self.audio_player.current_id().as_deref() == Some(id.as_str()) {
            self.audio_player.stop();
            self.playing_id = None;
            cx.notify();
            return;
        }
        let Some(full_url) = self.resolve_url(&raw_url) else {
            self.error = Some("Sound has no playable URL.".into());
            cx.notify();
            return;
        };
        match self.audio_player.play_url(&id, &full_url, volume.clamp(0.0, 1.0)) {
            Ok(()) => {
                self.playing_id = Some(id);
                self.error = None;
            }
            Err(e) => {
                self.playing_id = None;
                self.error = Some(e);
            }
        }
        cx.notify();
    }

    fn update_sound_volume(&mut self, id: String, volume: f32, cx: &mut Context<Self>) {
        let server_id = self.server_id.clone();
        self.request(
            move |api, _| async move {
                api.update_server_sound(&server_id, &id, None, Some(volume))
                    .await
                    .map(|_| ())
                    .map_err(|e| e.to_string())
            },
            cx,
        );
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let name = self.name.read(cx).value().trim().to_owned();
        if self.busy {
            return;
        }
        if name.is_empty() {
            self.error = Some("Enter a name first.".into());
            cx.notify();
            return;
        }
        if let Some(id) = self.editing.clone() {
            if self.sound {
                let server_id = self.server_id.clone();
                self.request(
                    move |api, _| async move {
                        api.update_server_sound(&server_id, &id, Some(&name), None)
                            .await
                            .map(|_| ())
                            .map_err(|e| e.to_string())
                    },
                    cx,
                );
            } else {
                self.request(
                    move |api, endpoint| async move {
                        api.patch::<_, Expression>(&format!("{endpoint}/{id}"), &json!({ "name": name }))
                            .await
                            .map(|_| ())
                            .map_err(|e| e.to_string())
                    },
                    cx,
                );
            }
            return;
        }
        let limit = if self.sound { 1024 * 1024 } else { 256 * 1024 };
        let paths = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(if self.sound {
                "Choose audio file".into()
            } else {
                "Choose emoji image".into()
            }),
        });
        self.busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = paths.await;
            let _ = this.update(cx, |panel, cx| {
                panel.busy = false;
                match result {
                    Ok(Ok(Some(files))) if !files.is_empty() => {
                        let path = files[0].clone();
                        panel.request(
                            move |api, endpoint| async move {
                                api.upload_file::<Expression>(
                                    &endpoint,
                                    &path,
                                    Some(("name", &name)),
                                    limit,
                                )
                                .await
                                .map(|_| ())
                            },
                            cx,
                        );
                    }
                    Ok(Err(e)) => panel.error = Some(e.to_string()),
                    _ => {}
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn button(
        &self,
        label: &'static str,
        action: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> Div {
        let t = self.theme;
        div()
            .px(px(10.))
            .py(px(6.))
            .bg(t.surface_3)
            .border_1()
            .border_color(t.border_strong)
            .text_xs()
            .text_color(t.ink)
            .child(label)
            .when(!self.busy, |el| {
                el.cursor_pointer()
                    .hover(|s| s.bg(t.surface_4))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |panel, _, _, cx| action(panel, cx)),
                    )
            })
    }
}

impl Render for Expressions {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme;
        let active_playing = if self.audio_player.is_playing() {
            self.audio_player.current_id()
        } else {
            None
        };

        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .text_color(t.ink)
            .child(
                div()
                    .text_sm()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(if self.sound {
                        "Soundboard Sounds"
                    } else {
                        "Custom Emojis"
                    }),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(t.ink_muted)
                    .child(if self.sound {
                        "Upload audio clips (up to 3 seconds / 1 MB). Preview, adjust volume, rename, or remove."
                    } else {
                        "Upload PNG, WEBP, or GIF emojis (up to 256 KB). Use :name: in any server chat."
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(div().flex_1().child(self.name.clone()))
                    .child(self.button(
                        if self.editing.is_some() {
                            "Save Name"
                        } else if self.sound {
                            "Upload Audio"
                        } else {
                            "Upload Emoji"
                        },
                        Self::save,
                        cx,
                    ))
                    .when(self.editing.is_some(), |el| {
                        el.child(self.button(
                            "Cancel",
                            |s, cx| {
                                s.editing = None;
                                s.name.update(cx, |i, cx| i.clear(cx));
                                cx.notify();
                            },
                            cx,
                        ))
                    }),
            )
            .when_some(self.error.clone(), |el, e| {
                el.child(div().text_color(t.danger).text_xs().child(e))
            })
            .when(self.busy, |el| {
                el.child(div().text_xs().text_color(t.ink_muted).child("Loading…"))
            })
            .when(!self.busy && self.items.is_empty(), |el| {
                el.child(
                    div()
                        .text_xs()
                        .text_color(t.ink_muted)
                        .child("Nothing uploaded yet."),
                )
            })
            .children(self.items.iter().map(|item| {
                let id = item.id.clone();
                let edit_id = id.clone();
                let play_id = id.clone();
                let vol_id = id.clone();
                let name = item.name.clone();
                let raw_url = item.url.clone();
                let vol = item.volume.clamp(0.0, 1.0);
                let vol_pct = (vol * 100.0).round() as u32;
                let deleting = self.deleting.as_ref() == Some(&id);
                let is_playing = active_playing.as_deref() == Some(id.as_str());
                let resolved_img = (!self.sound)
                    .then(|| self.resolve_url(&item.url))
                    .flatten()
                    .and_then(|u| self.images.get(&u).and_then(|o| o.clone()));

                div()
                    .flex()
                    .items_center()
                    .py(px(7.))
                    .px(px(6.))
                    .gap(px(8.))
                    .bg(t.surface_2)
                    .border_1()
                    .border_color(t.border)
                    .when(!self.sound, |row| {
                        row.child(
                            div()
                                .size(px(32.))
                                .bg(t.surface_0)
                                .border_1()
                                .border_color(t.border)
                                .flex()
                                .items_center()
                                .justify_center()
                                .overflow_hidden()
                                .flex_shrink_0()
                                .child(if let Some(img_arc) = resolved_img {
                                    img(img_arc)
                                        .size(px(28.))
                                        .object_fit(gpui::ObjectFit::Contain)
                                        .into_any_element()
                                } else {
                                    assets::icon("smile", 14., t.ink_muted.into()).into_any_element()
                                }),
                        )
                    })
                    .when(self.sound, |row| {
                        let p_id = play_id.clone();
                        let p_url = raw_url.clone();
                        row.child(
                            div()
                                .px(px(8.))
                                .py(px(5.))
                                .bg(if is_playing { t.primary } else { t.surface_3 })
                                .border_1()
                                .border_color(if is_playing { t.primary } else { t.border_strong })
                                .text_xs()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(if is_playing { t.ink_on_primary } else { t.ink })
                                .flex()
                                .items_center()
                                .gap(px(4.))
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |s, _, _, cx| {
                                        s.toggle_preview_sound(p_id.clone(), p_url.clone(), vol, cx);
                                    }),
                                )
                                .child(assets::icon(
                                    "volume-2",
                                    12.,
                                    if is_playing {
                                        t.ink_on_primary.into()
                                    } else {
                                        t.ink.into()
                                    },
                                ))
                                .child(if is_playing { "Stop" } else { "Play" }),
                        )
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .child(div().text_sm().font_weight(gpui::FontWeight::MEDIUM).truncate().child(
                                        if self.sound {
                                            match item.emoji.as_deref().filter(|e| !e.trim().is_empty()) {
                                                Some(em) => format!("{em} {}", name),
                                                None => name.clone(),
                                            }
                                        } else {
                                            format!(":{}:", name)
                                        },
                                    ))
                                    .when(item.animated, |el| {
                                        el.child(
                                            div()
                                                .px(px(4.))
                                                .py(px(1.))
                                                .bg(t.surface_3)
                                                .border_1()
                                                .border_color(t.border)
                                                .text_xs()
                                                .text_color(t.ink_muted)
                                                .child("GIF"),
                                        )
                                    }),
                            )
                            .when_some(item.duration_secs(), |col, d| {
                                col.child(
                                    div()
                                        .text_xs()
                                        .text_color(t.ink_muted)
                                        .child(format!("{d:.1}s · Vol {vol_pct}%")),
                                )
                            }),
                    )
                    .when(self.sound, |row| {
                        row.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(2.))
                                .children([0.25f32, 0.5, 0.75, 1.0].into_iter().map(|preset| {
                                    let active = (vol - preset).abs() < 0.08;
                                    let vid = vol_id.clone();
                                    let pct = (preset * 100.0).round() as u32;
                                    div()
                                        .px(px(5.))
                                        .py(px(3.))
                                        .bg(if active { t.primary } else { t.surface_3 })
                                        .border_1()
                                        .border_color(if active { t.primary } else { t.border })
                                        .text_xs()
                                        .text_color(if active {
                                            t.ink_on_primary
                                        } else {
                                            t.ink_muted
                                        })
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |s, _, _, cx| {
                                                s.update_sound_volume(vid.clone(), preset, cx);
                                            }),
                                        )
                                        .child(format!("{pct}%"))
                                })),
                        )
                    })
                    .child(self.button(
                        if deleting { "Cancel" } else { "Rename" },
                        move |s, cx| {
                            s.deleting = None;
                            if !deleting {
                                s.editing = Some(edit_id.clone());
                                s.name.update(cx, |i, cx| i.set_value(name.clone(), cx));
                            }
                            cx.notify();
                        },
                        cx,
                    ))
                    .child(self.button(
                        if deleting { "Confirm Delete" } else { "Delete" },
                        move |s, cx| {
                            if !deleting {
                                s.deleting = Some(id.clone());
                                cx.notify();
                                return;
                            }
                            let id = id.clone();
                            s.request(
                                move |api, endpoint| async move {
                                    api.delete_empty(&format!("{endpoint}/{id}"))
                                        .await
                                        .map_err(|e| e.to_string())
                                },
                                cx,
                            );
                        },
                        cx,
                    ))
            }))
    }
}