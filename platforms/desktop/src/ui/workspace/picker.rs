use super::*;
use crate::api::Attachment;
use crate::media::VoiceRecorder;
use gpui::{img, Div, RenderImage};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PickerTab {
    Emoji,
    Gif,
}

const UNICODE_EMOJI_CATEGORIES: &[(&str, &[(&str, &str)])] = &[
    (
        "SMILEYS",
        &[
            ("😀", "grinning smile happy"),
            ("😂", "joy laugh tears"),
            ("🤣", "rofl laugh floor"),
            ("😊", "blush smile"),
            ("😍", "heart eyes love"),
            ("🥰", "love hearts"),
            ("😎", "sunglasses cool"),
            ("🤔", "thinking hmm"),
            ("😮", "surprised wow"),
            ("😢", "cry sad"),
            ("😭", "sob crying"),
            ("😤", "angry steam"),
            ("😡", "rage mad"),
            ("🤯", "mind blown"),
            ("🥳", "party celebrate"),
            ("😴", "sleep tired"),
            ("💀", "skull dead"),
            ("🤡", "clown"),
            ("👻", "ghost"),
            ("🤖", "robot bot"),
        ],
    ),
    (
        "GESTURES",
        &[
            ("👍", "thumbs up yes ok"),
            ("👎", "thumbs down no"),
            ("👋", "wave hello hi"),
            ("👏", "clap applause"),
            ("🙌", "hands celebrate"),
            ("🙏", "pray thanks please"),
            ("🤝", "handshake deal"),
            ("✌️", "peace victory"),
            ("🤞", "fingers crossed luck"),
            ("💪", "muscle strong"),
            ("🫡", "salute respect"),
            ("👀", "eyes look"),
        ],
    ),
    (
        "SYMBOLS & HEARTS",
        &[
            ("❤️", "red heart love"),
            ("🧡", "orange heart"),
            ("💛", "yellow heart"),
            ("💚", "green heart"),
            ("💙", "blue heart"),
            ("💜", "purple heart"),
            ("🔥", "fire lit hot"),
            ("✨", "sparkles magic"),
            ("⭐", "star"),
            ("⚡", "bolt zap fast"),
            ("💯", "hundred 100"),
            ("✅", "check done yes"),
            ("❌", "cross no"),
            ("⚠️", "warning alert"),
            ("🎉", "party popper tada"),
            ("🚀", "rocket launch"),
        ],
    ),
    (
        "FOOD & FUN",
        &[
            ("🍊", "orange tangerine citrus"),
            ("☕", "coffee"),
            ("🍕", "pizza"),
            ("🍔", "burger"),
            ("🎮", "gamepad gaming"),
            ("🎵", "music note"),
            ("🎧", "headphones"),
            ("💻", "laptop code"),
            ("📱", "phone mobile"),
            ("🏆", "trophy win"),
            ("👑", "crown king"),
            ("🛡️", "shield"),
        ],
    ),
];

pub(super) fn is_audio_attachment(content_type: &str, filename: &str) -> bool {
    let ct = content_type.to_ascii_lowercase();
    if ct.starts_with("audio/") {
        return true;
    }
    let lower = filename.to_ascii_lowercase();
    lower.ends_with(".ogg")
        || lower.ends_with(".opus")
        || lower.ends_with(".mp3")
        || lower.ends_with(".wav")
        || lower.ends_with(".m4a")
        || lower.ends_with(".flac")
        || (lower.starts_with("voice") && lower.ends_with(".webm"))
}

pub(super) fn format_duration_mmss(secs: f64) -> String {
    let total = secs.max(0.0).round() as u64;
    let mins = total / 60;
    let rem = total % 60;
    format!("{mins}:{rem:02}")
}

impl WorkspaceView {
    pub(super) fn get_or_decode_thumbhash(&mut self, th: &str) -> Option<Arc<RenderImage>> {
        let key = th.trim();
        if key.is_empty() {
            return None;
        }
        if let Some(cached) = self.thumbhash_cache.get(key) {
            return cached.clone();
        }
        let decoded = crate::thumbhash::decode_base64_to_render_image(key);
        self.thumbhash_cache.insert(key.to_string(), decoded.clone());
        decoded
    }

    pub(super) fn toggle_picker(&mut self, tab: PickerTab, cx: &mut Context<Self>) {
        if self.picker_open == Some(tab) {
            self.picker_open = None;
            cx.notify();
            return;
        }
        self.picker_open = Some(tab);
        self.picker_search_input.update(cx, |i, cx| {
            i.clear(cx);
            i.set_placeholder(
                match tab {
                    PickerTab::Emoji => "Search emojis...",
                    PickerTab::Gif => "Search GIFs...",
                },
                cx,
            );
        });
        match tab {
            PickerTab::Emoji => {
                if self.all_emojis.is_empty() {
                    self.load_all_emojis(cx);
                }
            }
            PickerTab::Gif => {
                if self.gif_results.is_empty() {
                    self.fetch_picker_gifs(String::new(), cx);
                }
            }
        }
        cx.notify();
    }

    pub(super) fn load_all_emojis(&mut self, cx: &mut Context<Self>) {
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api.list_all_emojis().await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(emojis)) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    for e in &emojis {
                        view.ensure_image_loaded(e.url.clone(), String::new(), cx);
                    }
                    view.all_emojis = emojis;
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(super) fn fetch_picker_gifs(&mut self, query: String, cx: &mut Context<Self>) {
        self.gif_loading = true;
        cx.notify();
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = if query.trim().is_empty() {
                api.trending_gifs(None).await
            } else {
                api.search_gifs(&query, None).await
            };
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.gif_loading = false;
                    if let Ok(items) = res {
                        for item in &items {
                            view.ensure_image_loaded(item.preview_url.clone(), String::new(), cx);
                        }
                        view.gif_results = items;
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(super) fn insert_emoji_into_composer(&mut self, token: String, cx: &mut Context<Self>) {
        let current = self.composer_input.read(cx).value().to_string();
        let next = if current.is_empty() || current.ends_with(' ') {
            format!("{current}{token} ")
        } else {
            format!("{current} {token} ")
        };
        self.composer_input
            .update(cx, |i, cx| i.set_value(next.clone(), cx));
        if let Some(cid) = self.active_channel_id().map(str::to_string) {
            self.drafts_by_channel.insert(cid, next);
        }
        cx.notify();
    }

    pub(super) fn send_gif_url(&mut self, url: String, cx: &mut Context<Self>) {
        self.picker_open = None;
        self.composer_input
            .update(cx, |i, cx| i.set_value(url, cx));
        self.send_message(cx);
    }

    pub(super) fn start_voice_recording(&mut self, cx: &mut Context<Self>) {
        if self.voice_recorder.is_some() || self.voice_sending {
            return;
        }
        match VoiceRecorder::start(self.config.audio_input_device.as_deref()) {
            Ok(rec) => {
                self.voice_recorder = Some(rec);
                self.picker_open = None;
                self.start_voice_record_ticker(cx);
                cx.notify();
            }
            Err(err) => {
                self.status_banner = Some(err);
                cx.notify();
            }
        }
    }

    fn start_voice_record_ticker(&mut self, cx: &mut Context<Self>) {
        let stop = self.poller_stop.clone();
        let (tx, rx) = async_channel::bounded::<()>(2);
        crate::runtime::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_millis(250));
            while !stop.load(Ordering::Relaxed) {
                interval.tick().await;
                if tx.try_send(()).is_err() && tx.is_closed() {
                    break;
                }
            }
        });
        cx.spawn(async move |this, cx| {
            while rx.recv().await.is_ok() {
                let keep = this.update(cx, |view, cx| {
                    if view.voice_recorder.is_none() {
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

    pub(super) fn cancel_voice_recording(&mut self, cx: &mut Context<Self>) {
        if let Some(rec) = self.voice_recorder.take() {
            rec.cancel();
        }
        cx.notify();
    }

    pub(super) fn send_voice_recording(&mut self, cx: &mut Context<Self>) {
        let Some(rec) = self.voice_recorder.take() else {
            return;
        };
        let Some(channel_id) = self.active_channel_id().map(str::to_string) else {
            rec.cancel();
            return;
        };
        let reply_to_id = self.replying_to.take().map(|m| m.id);
        self.voice_sending = true;
        self.status_banner = Some("Uploading voice message...".into());
        cx.notify();

        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = async {
                let recorded = tokio::task::spawn_blocking(move || rec.stop())
                    .await
                    .map_err(|e| format!("Voice stop failed: {e}"))??;
                let att = api
                    .upload_attachment(
                        &recorded.filename,
                        recorded.bytes,
                        &recorded.content_type,
                        Some(recorded.duration_secs),
                    )
                    .await
                    .map_err(|e| format!("Voice upload failed: {e}"))?;
                api.send_message_with_attachments(
                    &channel_id,
                    "",
                    reply_to_id.as_deref(),
                    &[att.id],
                )
                .await
                .map_err(|e| format!("Send voice message failed: {e}"))
            }
            .await;
            let _ = tx.send(res).await;
        });

        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.voice_sending = false;
                    match res {
                        Ok(msg) => {
                            view.status_banner = None;
                            let list = view
                                .messages_by_channel
                                .entry(msg.channel_id.clone())
                                .or_default();
                            if !list.iter().any(|m| m.id == msg.id) {
                                list.push(msg);
                                view.message_scroll.scroll_to_bottom();
                            }
                        }
                        Err(e) => view.status_banner = Some(e),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(super) fn toggle_play_audio_attachment(
        &mut self,
        att_id: String,
        full_url: String,
        cx: &mut Context<Self>,
    ) {
        if self.audio_player.is_playing()
            && self.audio_player.current_id().as_deref() == Some(att_id.as_str())
        {
            self.audio_player.stop();
            cx.notify();
            return;
        }
        let vol = self.config.output_volume.clamp(0.0, 1.0);
        if let Err(err) = self.audio_player.play_url(&att_id, &full_url, vol) {
            self.status_banner = Some(err);
        } else {
            let player = self.audio_player.clone();
            let target_id = att_id;
            let (tx, rx) = async_channel::bounded(1);
            crate::runtime::spawn(async move {
                while player.is_playing()
                    && player.current_id().as_deref() == Some(target_id.as_str())
                {
                    tokio::time::sleep(Duration::from_millis(200)).await;
                }
                let _ = tx.send(()).await;
            });
            cx.spawn(async move |this, cx| {
                if rx.recv().await.is_ok() {
                    let _ = this.update(cx, |_, cx| cx.notify());
                }
            })
            .detach();
        }
        cx.notify();
    }

    pub(super) fn render_audio_attachment_player(
        &self,
        att: &Attachment,
        full_url: String,
        t: Theme,
        cx: &mut Context<Self>,
    ) -> Div {
        let is_playing = self.audio_player.is_playing()
            && self.audio_player.current_id().as_deref() == Some(att.id.as_str());
        let att_id = att.id.clone();
        let dur_label = att
            .duration
            .filter(|d| *d > 0.0)
            .map(format_duration_mmss)
            .unwrap_or_else(|| format_bytes(att.size));
        let bars: [f32; 16] = [
            8.0, 14.0, 18.0, 10.0, 20.0, 15.0, 11.0, 19.0, 13.0, 17.0, 9.0, 16.0, 20.0, 12.0,
            14.0, 8.0,
        ];

        div()
            .w(px(300.0))
            .max_w_full()
            .px(px(10.0))
            .py(px(8.0))
            .bg(t.surface_1)
            .border_1()
            .border_color(if is_playing {
                t.primary
            } else {
                t.border_strong
            })
            .flex()
            .items_center()
            .gap(px(10.0))
            .child(
                div()
                    .px(px(9.0))
                    .py(px(6.0))
                    .bg(if is_playing { t.danger } else { t.primary })
                    .text_xs()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(t.ink_on_primary)
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.toggle_play_audio_attachment(att_id.clone(), full_url.clone(), cx);
                        }),
                    )
                    .child(assets::icon(
                        "volume-2",
                        12.0,
                        t.ink_on_primary.into(),
                    ))
                    .child(if is_playing { "Stop" } else { "Play" }),
            )
            .child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .gap(px(2.0))
                    .h(px(22.0))
                    .children(bars.into_iter().enumerate().map(|(i, h)| {
                        let active_bar = is_playing && i < 10;
                        div()
                            .w(px(3.0))
                            .h(px(h))
                            .bg(if active_bar {
                                t.primary
                            } else {
                                t.border_strong
                            })
                    })),
            )
            .child(
                div()
                    .font_family("Adwaita Mono")
                    .text_xs()
                    .text_color(t.ink_secondary)
                    .child(dur_label),
            )
    }

    pub(super) fn render_emoji_gif_picker(
        &self,
        tab: PickerTab,
        cx: &mut Context<Self>,
    ) -> Div {
        let t = self.theme;
        let query = self
            .picker_search_input
            .read(cx)
            .value()
            .trim()
            .to_lowercase();

        div()
            .mx(px(12.0))
            .mb(px(6.0))
            .h(px(310.0))
            .bg(t.surface_1)
            .border_1()
            .border_color(t.border_strong)
            .flex()
            .flex_col()
            // tabs header
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .border_b_1()
                    .border_color(t.border)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .child(
                                div()
                                    .px(px(14.0))
                                    .py(px(8.0))
                                    .bg(if tab == PickerTab::Emoji {
                                        t.surface_3
                                    } else {
                                        t.surface_1
                                    })
                                    .border_b_2()
                                    .border_color(if tab == PickerTab::Emoji {
                                        t.primary
                                    } else {
                                        t.surface_1
                                    })
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(if tab == PickerTab::Emoji {
                                        t.ink
                                    } else {
                                        t.ink_muted
                                    })
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.toggle_picker(PickerTab::Emoji, cx);
                                            if this.picker_open.is_none() {
                                                this.picker_open = Some(PickerTab::Emoji);
                                                cx.notify();
                                            }
                                        }),
                                    )
                                    .child("Emojis"),
                            )
                            .child(
                                div()
                                    .px(px(14.0))
                                    .py(px(8.0))
                                    .bg(if tab == PickerTab::Gif {
                                        t.surface_3
                                    } else {
                                        t.surface_1
                                    })
                                    .border_b_2()
                                    .border_color(if tab == PickerTab::Gif {
                                        t.primary
                                    } else {
                                        t.surface_1
                                    })
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(if tab == PickerTab::Gif {
                                        t.ink
                                    } else {
                                        t.ink_muted
                                    })
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            if this.picker_open != Some(PickerTab::Gif) {
                                                this.toggle_picker(PickerTab::Gif, cx);
                                            }
                                        }),
                                    )
                                    .child("GIFs"),
                            ),
                    )
                    .child(
                        div()
                            .px(px(10.0))
                            .py(px(6.0))
                            .cursor_pointer()
                            .hover(|s| s.bg(t.surface_3))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.picker_open = None;
                                    cx.notify();
                                }),
                            )
                            .child(assets::icon("x", 13.0, t.ink_muted.into())),
                    ),
            )
            // search bar
            .child(
                div()
                    .p(px(8.0))
                    .border_b_1()
                    .border_color(t.border)
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(div().flex_1().child(self.picker_search_input.clone()))
                    .when(tab == PickerTab::Gif, |row| {
                        let q_search = query.clone();
                        row.child(
                            div()
                                .px(px(10.0))
                                .py(px(7.0))
                                .bg(t.primary)
                                .text_xs()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(t.ink_on_primary)
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, _, cx| {
                                        this.fetch_picker_gifs(q_search.clone(), cx);
                                    }),
                                )
                                .child("Search"),
                        )
                    }),
            )
            // body
            .child(
                div()
                    .id("picker-body-scroll")
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_y_scroll()
                    .p(px(10.0))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .when(tab == PickerTab::Emoji, |body| {
                        let custom: Vec<_> = self
                            .all_emojis
                            .iter()
                            .filter(|e| query.is_empty() || e.name.to_lowercase().contains(&query))
                            .cloned()
                            .collect();
                        body.when(!custom.is_empty(), |b| {
                            b.child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(t.ink_muted)
                                            .child(format!("SERVER EMOJIS ({})", custom.len())),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_wrap()
                                            .gap(px(4.0))
                                            .children(custom.into_iter().map(|e| {
                                                let shortcode = format!(":{}:", e.name);
                                                let thumb = self.cached_image(Some(e.url.as_str()));
                                                div()
                                                    .px(px(6.0))
                                                    .py(px(4.0))
                                                    .bg(t.surface_2)
                                                    .border_1()
                                                    .border_color(t.border)
                                                    .hover(|s| s.bg(t.surface_3))
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(4.0))
                                                    .cursor_pointer()
                                                    .on_mouse_down(
                                                        MouseButton::Left,
                                                        cx.listener(move |this, _, _, cx| {
                                                            this.insert_emoji_into_composer(
                                                                shortcode.clone(),
                                                                cx,
                                                            );
                                                        }),
                                                    )
                                                    .when_some(thumb, |el, img_arc| {
                                                        el.child(
                                                            img(img_arc)
                                                                .size(px(20.0))
                                                                .object_fit(gpui::ObjectFit::Contain),
                                                        )
                                                    })
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(t.ink_secondary)
                                                            .child(format!(":{}:", e.name)),
                                                    )
                                            })),
                                    ),
                            )
                        })
                        .children(UNICODE_EMOJI_CATEGORIES.iter().filter_map(|(cat, items)| {
                            let filtered: Vec<_> = items
                                .iter()
                                .filter(|(glyph, keywords)| {
                                    query.is_empty()
                                        || keywords.contains(&query)
                                        || glyph.contains(&query)
                                })
                                .copied()
                                .collect();
                            if filtered.is_empty() {
                                return None;
                            }
                            Some(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.0))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(t.ink_muted)
                                            .child(*cat),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_wrap()
                                            .gap(px(4.0))
                                            .children(filtered.into_iter().map(|(glyph, _)| {
                                                let g = glyph.to_string();
                                                div()
                                                    .size(px(30.0))
                                                    .bg(t.surface_2)
                                                    .border_1()
                                                    .border_color(t.border)
                                                    .hover(|s| s.bg(t.surface_3))
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .text_base()
                                                    .cursor_pointer()
                                                    .on_mouse_down(
                                                        MouseButton::Left,
                                                        cx.listener(move |this, _, _, cx| {
                                                            this.insert_emoji_into_composer(
                                                                g.clone(),
                                                                cx,
                                                            );
                                                        }),
                                                    )
                                                    .child(glyph)
                                            })),
                                    ),
                            )
                        }))
                    })
                    .when(tab == PickerTab::Gif, |body| {
                        body.when(self.gif_loading, |b| {
                            b.child(
                                div()
                                    .text_xs()
                                    .text_color(t.ink_muted)
                                    .child("Loading GIFs..."),
                            )
                        })
                        .when(!self.gif_loading && self.gif_results.is_empty(), |b| {
                            b.child(
                                div()
                                    .text_xs()
                                    .text_color(t.ink_muted)
                                    .child("No GIFs found. Try another search."),
                            )
                        })
                        .when(!self.gif_loading && !self.gif_results.is_empty(), |b| {
                            b.child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap(px(6.0))
                                    .children(self.gif_results.iter().map(|gif| {
                                        let send_url = gif.url.clone();
                                        let thumb = self.cached_image(Some(gif.preview_url.as_str()));
                                        let title = Self::truncate_preview(&gif.title, 20);
                                        div()
                                            .w(px(124.0))
                                            .h(px(88.0))
                                            .bg(t.surface_2)
                                            .border_1()
                                            .border_color(t.border)
                                            .hover(|s| s.border_color(t.primary))
                                            .overflow_hidden()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, _, cx| {
                                                    this.send_gif_url(send_url.clone(), cx);
                                                }),
                                            )
                                            .child(if let Some(img_arc) = thumb {
                                                img(img_arc)
                                                    .w(px(124.0))
                                                    .h(px(88.0))
                                                    .object_fit(gpui::ObjectFit::Cover)
                                                    .into_any_element()
                                            } else {
                                                div()
                                                    .p(px(6.0))
                                                    .text_xs()
                                                    .text_color(t.ink_muted)
                                                    .child(title)
                                                    .into_any_element()
                                            })
                                    })),
                            )
                        })
                    }),
            )
    }
}