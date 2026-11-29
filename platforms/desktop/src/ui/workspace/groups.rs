use super::*;
use gpui::Div;

impl WorkspaceView {
    fn dm_dialog(&self, title: &'static str, cx: &mut Context<Self>) -> Div {
        let t = self.theme;
        div()
            .w(px(440.))
            .max_w(gpui::relative(0.94))
            .max_h(gpui::relative(0.92))
            .p(px(24.))
            .border_1()
            .border_color(t.border_strong)
            .bg(t.surface_2)
            .text_color(t.ink)
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_lg()
                            .font_weight(gpui::FontWeight::BOLD)
                            .child(title),
                    )
                    .child(
                        div()
                            .p(px(4.))
                            .hover(|s| s.bg(t.surface_3))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|s, _, _, cx| s.close_modal(cx)),
                            )
                            .child(assets::icon("x", 16., t.ink_muted.into())),
                    ),
            )
    }

    pub(super) fn render_leave_group(&self, cid: String, cx: &mut Context<Self>) -> Div {
        let t = self.theme;
        let name = self
            .conversations
            .iter()
            .find(|c| c.id == cid)
            .map(|c| c.display_title(&self.user.user.id))
            .unwrap_or_else(|| "this conversation".into());
        self.dm_dialog("Leave group?", cx)
            .child(format!(
                "Leave {name}? A member will need to add you to rejoin."
            ))
            .when_some(self.modal_error.clone(), |el, message| {
                el.child(div().text_color(t.danger).child(message))
            })
            .child(
                div()
                    .px(px(14.))
                    .py(px(8.))
                    .bg(t.danger)
                    .text_color(t.ink_on_primary)
                    .text_center()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |s, _, _, cx| s.leave_group_dm(cid.clone(), cx)),
                    )
                    .child(if self.modal_busy {
                        "Leaving…"
                    } else {
                        "Leave group"
                    }),
            )
    }

    pub(super) fn render_new_dm(
        &self,
        group_mode: bool,
        channel: Option<&str>,
        selected: &[String],
        cx: &mut Context<Self>,
    ) -> Div {
        let t = self.theme;
        let current = self
            .conversations
            .iter()
            .find(|c| Some(c.id.as_str()) == channel);
        let limit = current.map_or(14, |c| 15usize.saturating_sub(c.participants.len()));
        let q = self
            .modal_primary_input
            .read(cx)
            .value()
            .trim()
            .to_lowercase();
        let mut friends: Vec<_> = self
            .friends
            .iter()
            .map(|f| &f.user)
            .filter(|u| {
                u.id != self.user.user.id
                    && !current.is_some_and(|c| c.participants.iter().any(|p| p.id == u.id))
            })
            .filter(|u| {
                u.display_name.to_lowercase().contains(&q)
                    || u.username.to_lowercase().contains(&q)
            })
            .collect();
        friends.sort_by_cached_key(|u| u.display_name.to_lowercase());
        let ready = !self.modal_busy
            && selected.len() <= limit
            && selected.len() >= if group_mode { 2 } else { 1 };
        let title = if channel.is_some() {
            "Add people"
        } else if group_mode {
            "New group"
        } else {
            "New direct message"
        };
        let action = if self.modal_busy {
            "Saving…".into()
        } else if channel.is_some() {
            format!("Add friends ({})", selected.len())
        } else if group_mode || selected.len() > 1 {
            format!("Create group ({})", selected.len())
        } else {
            "Start conversation".into()
        };
        self.dm_dialog(title, cx)
            .child(div().text_sm().text_color(t.ink_secondary).child(
                if current.is_some() {
                    format!("{limit} places available in this group.")
                } else if group_mode {
                    "Pick 2 to 14 friends to start a group.".into()
                } else {
                    "Pick a friend to message, or a few to start a group.".into()
                },
            ))
            .child(self.modal_primary_input.clone())
            .child(
                div()
                    .id("dm-friends")
                    .min_h_0()
                    .max_h(px(258.))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .when(friends.is_empty(), |el| {
                        el.child(div().p(px(12.)).text_sm().text_color(t.ink_muted).child(
                            if !q.is_empty() {
                                "No matches."
                            } else if channel.is_some() {
                                "No friends available to add."
                            } else {
                                "Add friends in the Friends tab first."
                            },
                        ))
                    })
                    .children(friends.into_iter().map(|u| {
                        let id = u.id.clone();
                        let checked = selected.contains(&id);
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .px(px(8.))
                            .py(px(6.))
                            .bg(if checked { t.primary_soft } else { t.surface_2 })
                            .when(!self.modal_busy && (checked || selected.len() < limit), |el| {
                                el.cursor_pointer()
                                    .hover(|s| s.bg(t.surface_3))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |s, _, _, cx| {
                                            if let Some(WorkspaceModal::NewDm {
                                                selected_ids,
                                                ..
                                            }) = &mut s.active_modal
                                            {
                                                if selected_ids.contains(&id) {
                                                    selected_ids.retain(|s| s != &id);
                                                } else if selected_ids.len() < limit {
                                                    selected_ids.push(id.clone());
                                                }
                                                s.modal_error = None;
                                                cx.notify();
                                            }
                                        }),
                                    )
                            })
                            .child(self.render_avatar_img(
                                u.avatar_url.as_deref(),
                                &u.display_name,
                                32.,
                                t,
                            ))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .child(div().truncate().text_sm().child(u.display_name.clone()))
                                    .child(
                                        div()
                                            .truncate()
                                            .text_xs()
                                            .text_color(t.ink_muted)
                                            .child(format!("@{}", u.username)),
                                    ),
                            )
                            .when(checked, |el| {
                                el.child(assets::icon("check", 16., t.primary.into()))
                            })
                    })),
            )
            .when_some(self.modal_error.clone(), |el, error| {
                el.child(div().text_sm().text_color(t.danger).child(error))
            })
            .child(
                div()
                    .py(px(9.))
                    .bg(t.primary)
                    .text_center()
                    .text_color(t.ink_on_primary)
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .opacity(if ready { 1. } else { 0.5 })
                    .when(ready, |el| {
                        el.cursor_pointer().on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|s, _, _, cx| s.submit_new_dm(cx)),
                        )
                    })
                    .child(action),
            )
    }
}

impl WorkspaceView {
    pub(super) fn upsert_dm(&mut self, conv: Conversation, cx: &mut Context<Self>) {
        self.prefetch_user_media(conv.icon_url.as_deref(), conv.background_url.as_deref(), cx);
        for user in &conv.participants {
            self.prefetch_user_media(user.avatar_url.as_deref(), None, cx);
        }
        if let Some(old) = self.conversations.iter_mut().find(|c| c.id == conv.id) {
            *old = conv;
        } else {
            self.conversations.insert(0, conv);
        }
    }

    pub(super) fn remove_dm(&mut self, id: &str, cx: &mut Context<Self>) {
        self.conversations.retain(|c| c.id != id);
        self.unreads_by_channel.remove(id);
        self.sync_badge_count();
        if self.active_channel_id() == Some(id) {
            if let Some(rt) = &self.realtime {
                rt.leave_channel(id);
            }
            self.active_joined_channel = None;
            self.pane = MainPane::Friends;
            self.active_modal = None;
            self.search_open = false;
            self.pins_open = false;
            self.modal_busy = false;
            self.replying_to = None;
            self.editing_message = None;
            self.composer_input.update(cx, |i, cx| i.clear(cx));
        }
    }

    pub(super) fn update_dm_media(&mut self, channel: Channel, cx: &mut Context<Self>) {
        self.prefetch_user_media(
            channel.icon_url.as_deref(),
            channel.background_url.as_deref(),
            cx,
        );
        if let Some(c) = self.conversations.iter_mut().find(|c| c.id == channel.id) {
            c.icon_url = channel.icon_url;
            c.background_url = channel.background_url;
        }
    }

    fn change_dm_media(
        &mut self,
        channel: String,
        icon: bool,
        remove: bool,
        cx: &mut Context<Self>,
    ) {
        if self.modal_busy {
            return;
        }
        self.modal_busy = true;
        self.modal_error = None;
        let picker = (!remove).then(|| {
            cx.prompt_for_paths(gpui::PathPromptOptions {
                files: true,
                directories: false,
                multiple: false,
                prompt: Some("Choose an image".into()),
            })
        });
        let api = self.api.clone();
        cx.spawn(async move |this, cx| {
            let (tx, rx) = async_channel::bounded(1);
            let picked = if let Some(picker) = picker {
                picker
                    .await
                    .map_err(|e| e.to_string())
                    .and_then(|r| r.map_err(|e| e.to_string()))
                    .map(|files| files.and_then(|mut paths| paths.pop()))
            } else {
                Ok(None)
            };
            crate::runtime::spawn(async move {
                let result = async {
                    let url = match picked? {
                        Some(path) => {
                            #[derive(serde::Deserialize)]
                            struct Uploaded {
                                url: String,
                            }
                            let kind = if icon { "group-icon" } else { "chat-background" };
                            let res = api
                                .upload_file::<Uploaded>(
                                    &format!("/uploads/image?kind={kind}"),
                                    &path,
                                    None,
                                    12 * 1024 * 1024,
                                )
                                .await?;
                            Some(res.url)
                        }
                        None if remove => None,
                        None => return Ok(None),
                    };
                    let field = if icon { "icon" } else { "background" };
                    api.put::<_, Channel>(
                        &format!("/channels/{channel}/{field}"),
                        &json!({"url":url}),
                    )
                    .await
                    .map(Some)
                    .map_err(|e| e.to_string())
                }
                .await;
                let _ = tx.send(result).await;
            });
            if let Ok(result) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.modal_busy = false;
                    match result {
                        Ok(Some(ch)) => view.update_dm_media(ch, cx),
                        Ok(None) => {}
                        Err(e) => view.modal_error = Some(e),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
        cx.notify();
    }

    pub(super) fn render_conversation_details(&self, cid: &str, cx: &mut Context<Self>) -> Div {
        let t = self.theme;
        let Some(conv) = self.conversations.iter().find(|c| c.id == cid) else {
            return self.dm_dialog("Conversation closed", cx);
        };
        let group = conv.kind == "group_dm";
        let action = |label: &'static str| {
            div()
                .px(px(9.))
                .py(px(6.))
                .bg(t.surface_3)
                .border_1()
                .border_color(t.border_strong)
                .hover(|s| s.bg(t.surface_4))
                .cursor_pointer()
                .text_sm()
                .child(label)
        };
        let add = cid.to_owned();
        let leave = cid.to_owned();
        self.dm_dialog(
            if group {
                "Group details"
            } else {
                "Conversation details"
            },
            cx,
        )
        .child(
            div()
                .text_sm()
                .text_color(t.ink_muted)
                .child(format!("{} members", conv.participants.len())),
        )
        .child(
            div()
                .id("group-members")
                .max_h(px(218.))
                .min_h_0()
                .overflow_y_scroll()
                .children(conv.participants.iter().map(|user| {
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .py(px(4.))
                        .child(self.render_avatar_img(
                            user.avatar_url.as_deref(),
                            &user.display_name,
                            28.,
                            t,
                        ))
                        .child(div().text_sm().child(user.display_name.clone()))
                        .child(
                            div()
                                .text_xs()
                                .text_color(t.ink_muted)
                                .child(format!("@{}", user.username)),
                        )
                })),
        )
        .when(!self.modal_busy, |el| {
            el.child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(6.))
                    .when(group, |row| {
                        row.child(action("Add people").on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |s, _, _, cx| {
                                s.open_new_dm_modal(false, Some(add.clone()), cx)
                            }),
                        ))
                    })
                    .children(
                        [
                            (true, false, "Set group icon"),
                            (true, true, "Remove group icon"),
                            (false, false, "Set chat background"),
                            (false, true, "Remove background"),
                        ]
                        .into_iter()
                        .filter(|(icon, remove, _)| {
                            (!icon || group)
                                && (!remove
                                    || if *icon {
                                        conv.icon_url.is_some()
                                    } else {
                                        conv.background_url.is_some()
                                    })
                        })
                        .map(|(icon, remove, label)| {
                            let id = cid.to_owned();
                            action(label).on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |s, _, _, cx| {
                                    s.change_dm_media(id.clone(), icon, remove, cx)
                                }),
                            )
                        }),
                    )
                    .when(group, |row| {
                        row.child(action("Leave group").text_color(t.danger).on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |s, _, _, cx| {
                                s.modal_error = None;
                                s.active_modal =
                                    Some(WorkspaceModal::LeaveGroup(leave.clone()));
                                cx.notify();
                            }),
                        ))
                    }),
            )
        })
        .when(self.modal_busy, |el| el.child("Saving…"))
        .when_some(self.modal_error.clone(), |el, e| {
            el.child(div().text_sm().text_color(t.danger).child(e))
        })
    }

    pub(super) fn render_group_member_list(
        &self,
        conv: &Conversation,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = self.theme;
        let cid_add = conv.id.clone();
        let cid_leave = conv.id.clone();
        let mut online: Vec<User> = conv
            .participants
            .iter()
            .filter(|u| u.status != "offline")
            .cloned()
            .collect();
        online.sort_by_cached_key(|u| u.display_name.to_lowercase());
        let mut offline: Vec<User> = conv
            .participants
            .iter()
            .filter(|u| u.status == "offline")
            .cloned()
            .collect();
        offline.sort_by_cached_key(|u| u.display_name.to_lowercase());

        let mut sections: Vec<(String, Vec<User>)> = Vec::new();
        if !online.is_empty() {
            sections.push((format!("ONLINE — {}", online.len()), online));
        }
        if !offline.is_empty() {
            sections.push((format!("OFFLINE — {}", offline.len()), offline));
        }

        div()
            .w(px(240.0))
            .h_full()
            .bg(t.surface_1)
            .border_l_1()
            .border_color(t.border)
            .flex()
            .flex_col()
            .child(
                div()
                    .px(px(12.0))
                    .py(px(10.0))
                    .border_b_1()
                    .border_color(t.border)
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(t.ink_muted)
                            .child(format!("GROUP MEMBERS ({})", conv.participants.len())),
                    ),
            )
            .child(
                div()
                    .id("group-member-sidebar-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .px(px(10.0))
                    .py(px(10.0))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .children(sections.into_iter().map(|(heading, users)| {
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .px(px(6.0))
                                    .pb(px(3.0))
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.ink_muted)
                                    .child(heading),
                            )
                            .children(users.into_iter().map(|u| {
                                let label = if u.display_name.is_empty() {
                                    u.username.clone()
                                } else {
                                    u.display_name.clone()
                                };
                                let is_offline = u.status == "offline";
                                let name_color = if is_offline {
                                    t.ink_muted
                                } else {
                                    u.name_color.map(rgb).map(Into::into).unwrap_or(t.ink)
                                };
                                let user_pop = u.clone();
                                let user_ctx = u.clone();
                                let tag = u.community_tag.clone();
                                let listening = if u.id == self.user.user.id
                                    && self.config.orangplayer_presence
                                {
                                    self.current_track.as_ref().map(|tr| {
                                        if tr.artist.trim().is_empty() {
                                            format!(
                                                "Listening to {}",
                                                Self::truncate_preview(&tr.title, 18)
                                            )
                                        } else {
                                            format!(
                                                "{} — {}",
                                                Self::truncate_preview(&tr.title, 12),
                                                Self::truncate_preview(&tr.artist, 10)
                                            )
                                        }
                                    })
                                } else {
                                    u.activities.iter().find_map(|a| {
                                        let k = a.kind.to_ascii_lowercase();
                                        if k == "music" || k == "listening" {
                                            Some(match &a.details {
                                                Some(art) if !art.trim().is_empty() => format!(
                                                    "{} — {}",
                                                    Self::truncate_preview(&a.name, 12),
                                                    Self::truncate_preview(art, 10)
                                                ),
                                                _ => format!(
                                                    "Listening to {}",
                                                    Self::truncate_preview(&a.name, 18)
                                                ),
                                            })
                                        } else {
                                            None
                                        }
                                    })
                                };
                                let playing = if listening.is_none() {
                                    u.activities.iter().find_map(|a| {
                                        let k = a.kind.to_ascii_lowercase();
                                        if k == "game" || k == "playing" {
                                            Some(format!(
                                                "Playing {}",
                                                Self::truncate_preview(&a.name, 18)
                                            ))
                                        } else {
                                            None
                                        }
                                    })
                                } else {
                                    None
                                };

                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(9.0))
                                    .py(px(5.0))
                                    .px(px(6.0))
                                    .hover(|s| s.bg(t.surface_2))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.open_profile_popover(user_pop.clone(), None, cx);
                                        }),
                                    )
                                    .on_mouse_down(
                                        MouseButton::Right,
                                        cx.listener(move |this, ev: &gpui::MouseDownEvent, _, cx| {
                                            this.open_context_menu(
                                                ev.position,
                                                menus::ContextMenuTarget::User {
                                                    user: user_ctx.clone(),
                                                    server_id: None,
                                                },
                                                cx,
                                            );
                                        }),
                                    )
                                    .child(
                                        div()
                                            .relative()
                                            .size(px(32.0))
                                            .flex_shrink_0()
                                            .child(self.render_avatar_img(
                                                u.avatar_url.as_deref(),
                                                &label,
                                                32.0,
                                                t,
                                            ))
                                            .child(
                                                div()
                                                    .absolute()
                                                    .bottom(px(-1.0))
                                                    .right(px(-1.0))
                                                    .size(px(10.0))
                                                    .rounded_full()
                                                    .bg(t.status_color(&u.status))
                                                    .border_2()
                                                    .border_color(t.surface_1),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_col()
                                            .gap(px(1.0))
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(5.0))
                                                    .child(
                                                        div()
                                                            .text_sm()
                                                            .font_weight(gpui::FontWeight::MEDIUM)
                                                            .text_color(name_color)
                                                            .truncate()
                                                            .child(Self::truncate_preview(&label, 16)),
                                                    )
                                                    .when_some(tag, |row, ct| {
                                                        row.child(
                                                            self.render_community_tag_pill(ct, t, cx),
                                                        )
                                                    }),
                                            )
                                            .when_some(listening, |col, line| {
                                                col.child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(4.0))
                                                        .child(assets::icon(
                                                            "music",
                                                            11.0,
                                                            t.ink_muted.into(),
                                                        ))
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(t.ink_muted)
                                                                .child(line),
                                                        ),
                                                )
                                            })
                                            .when_some(playing, |col, line| {
                                                col.child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(4.0))
                                                        .child(assets::icon(
                                                            "gamepad-2",
                                                            11.0,
                                                            t.ink_muted.into(),
                                                        ))
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(t.ink_muted)
                                                                .child(line),
                                                        ),
                                                )
                                            }),
                                    )
                            }))
                    })),
            )
            .child(
                div()
                    .p(px(10.0))
                    .border_t_1()
                    .border_color(t.border)
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .px(px(10.0))
                            .py(px(6.0))
                            .bg(t.surface_3)
                            .border_1()
                            .border_color(t.border_strong)
                            .hover(|s| s.bg(t.surface_4))
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap(px(6.0))
                            .text_xs()
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(t.ink)
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    this.open_new_dm_modal(false, Some(cid_add.clone()), cx);
                                }),
                            )
                            .child(assets::icon("user-plus", 13.0, t.ink.into()))
                            .child("Add Member"),
                    )
                    .child(
                        div()
                            .px(px(10.0))
                            .py(px(6.0))
                            .bg(t.surface_2)
                            .border_1()
                            .border_color(t.border)
                            .hover(|s| s.bg(t.surface_3))
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap(px(6.0))
                            .text_xs()
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(t.danger)
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    this.modal_error = None;
                                    this.active_modal =
                                        Some(WorkspaceModal::LeaveGroup(cid_leave.clone()));
                                    cx.notify();
                                }),
                            )
                            .child(assets::icon("log-out", 13.0, t.danger.into()))
                            .child("Leave Group"),
                    ),
            )
    }
}