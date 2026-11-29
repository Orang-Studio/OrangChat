use super::*;
use crate::config::ServerNotificationPref;
use gpui::{Div, Pixels, Point};

#[derive(Clone)]
pub(super) enum ContextMenuTarget {
    Channel {
        server_id: String,
        channel_id: String,
        channel_name: String,
        topic: Option<String>,
        is_category: bool,
    },
    Message {
        msg: Message,
        is_dm: bool,
        is_own: bool,
        can_manage: bool,
    },
    User {
        user: User,
        server_id: Option<String>,
    },
}

#[derive(Clone)]
pub(super) struct ContextMenuState {
    pub position: Point<Pixels>,
    pub target: ContextMenuTarget,
}

pub(super) fn audit_action_label(action: &str) -> String {
    match action {
        "server.update" => "Updated Server".into(),
        "channel.create" => "Created Channel".into(),
        "channel.update" => "Updated Channel".into(),
        "channel.delete" => "Deleted Channel".into(),
        "role.create" => "Created Role".into(),
        "role.update" => "Updated Role".into(),
        "role.delete" => "Deleted Role".into(),
        "member.kick" => "Kicked Member".into(),
        "member.ban" => "Banned Member".into(),
        "member.unban" => "Unbanned Member".into(),
        "member.timeout" => "Timed Out Member".into(),
        "member.role_update" => "Updated Member Roles".into(),
        "emoji.create" => "Added Custom Emoji".into(),
        "emoji.update" => "Updated Custom Emoji".into(),
        "emoji.delete" => "Removed Custom Emoji".into(),
        "sound.create" => "Added Soundboard Sound".into(),
        "sound.update" => "Updated Soundboard Sound".into(),
        "sound.delete" => "Removed Soundboard Sound".into(),
        "bot.add" => "Added Bot".into(),
        "bot.remove" => "Removed Bot".into(),
        other => other.replace('.', " · "),
    }
}

pub(super) fn audit_action_matches_filter(action: &str, filter: &str) -> bool {
    match filter {
        "all" | "" => true,
        "server" => action.starts_with("server."),
        "channels" => action.starts_with("channel."),
        "roles" => action.starts_with("role."),
        "members" => action.starts_with("member.") || action.starts_with("bot."),
        "expressions" => action.starts_with("emoji.") || action.starts_with("sound."),
        _ => true,
    }
}

pub(super) fn format_audit_changes(changes: &serde_json::Value) -> Vec<String> {
    let mut lines = Vec::new();
    match changes {
        serde_json::Value::Object(map) => {
            for (k, v) in map {
                let val_str = match v {
                    serde_json::Value::Object(diff)
                        if diff.contains_key("old") || diff.contains_key("new") =>
                    {
                        let old_v = diff
                            .get("old")
                            .map(short_json_val)
                            .unwrap_or_else(|| "none".into());
                        let new_v = diff
                            .get("new")
                            .map(short_json_val)
                            .unwrap_or_else(|| "none".into());
                        format!("{old_v} -> {new_v}")
                    }
                    other => short_json_val(other),
                };
                lines.push(format!("{k}: {val_str}"));
            }
        }
        serde_json::Value::Array(arr) => {
            for item in arr {
                if let Some(key) = item.get("key").and_then(|k| k.as_str()) {
                    let old_v = item
                        .get("old")
                        .or_else(|| item.get("before"))
                        .map(short_json_val);
                    let new_v = item
                        .get("new")
                        .or_else(|| item.get("after"))
                        .map(short_json_val);
                    match (old_v, new_v) {
                        (Some(o), Some(n)) => lines.push(format!("{key}: {o} -> {n}")),
                        (None, Some(n)) => lines.push(format!("{key}: {n}")),
                        (Some(o), None) => lines.push(format!("{key}: removed ({o})")),
                        (None, None) => lines.push(key.to_string()),
                    }
                }
            }
        }
        _ => {}
    }
    lines
}

fn short_json_val(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::Null => "none".into(),
        serde_json::Value::Bool(b) => b.to_string(),
        serde_json::Value::Number(n) => n.to_string(),
        serde_json::Value::String(s) => WorkspaceView::truncate_preview(s, 48),
        other => WorkspaceView::truncate_preview(&other.to_string(), 48),
    }
}

pub(super) fn activity_open_url(
    is_music: bool,
    url: Option<&str>,
    title: &str,
    artist: Option<&str>,
) -> Option<String> {
    if let Some(u) = url.map(str::trim).filter(|s| s.starts_with("http://") || s.starts_with("https://")) {
        return Some(u.to_string());
    }
    if is_music {
        let query = match artist.map(str::trim).filter(|s| !s.is_empty()) {
            Some(a) => format!("{title} {a}"),
            None => title.to_string(),
        };
        let encoded: String = url::form_urlencoded::byte_serialize(query.trim().as_bytes()).collect();
        if !encoded.is_empty() {
            return Some(format!("https://open.spotify.com/search/{encoded}"));
        }
    }
    None
}

impl WorkspaceView {
    pub(super) fn open_context_menu(
        &mut self,
        position: Point<Pixels>,
        target: ContextMenuTarget,
        cx: &mut Context<Self>,
    ) {
        self.server_dropdown_open = false;
        self.context_menu = Some(ContextMenuState { position, target });
        cx.notify();
    }

    pub(super) fn close_context_menu(&mut self, cx: &mut Context<Self>) {
        if self.context_menu.take().is_some() {
            cx.notify();
        }
    }

    pub(super) fn set_server_notification_level(
        &mut self,
        server_id: &str,
        level: &str,
        cx: &mut Context<Self>,
    ) {
        let entry = self
            .config
            .server_notifications
            .entry(server_id.to_string())
            .or_insert_with(ServerNotificationPref::default);
        entry.level = level.to_string();
        let _ = self.config.save();
        self.status_banner = Some(format!("Server notifications set to: {level}"));
        cx.notify();
    }

    pub(super) fn set_server_mute_duration(
        &mut self,
        server_id: &str,
        duration_secs: Option<i64>,
        cx: &mut Context<Self>,
    ) {
        let entry = self
            .config
            .server_notifications
            .entry(server_id.to_string())
            .or_insert_with(ServerNotificationPref::default);
        entry.muted_until = match duration_secs {
            None => None,
            Some(0) => Some(i64::MAX),
            Some(secs) => Some(chrono::Utc::now().timestamp() + secs),
        };
        let _ = self.config.save();
        self.status_banner = Some(match duration_secs {
            None => "Server unmuted.".into(),
            Some(0) => "Server muted indefinitely.".into(),
            Some(s) => format!("Server muted for {}m.", s / 60),
        });
        cx.notify();
    }

    pub(super) fn is_server_muted(&self, server_id: &str) -> bool {
        self.config
            .server_notifications
            .get(server_id)
            .and_then(|p| p.muted_until)
            .is_some_and(|until| until == i64::MAX || until > chrono::Utc::now().timestamp())
    }

    pub(super) fn server_notif_level(&self, server_id: &str) -> String {
        self.config
            .server_notifications
            .get(server_id)
            .map(|p| p.level.clone())
            .unwrap_or_else(|| "all".into())
    }

    pub(super) fn leave_server(&mut self, server_id: String, cx: &mut Context<Self>) {
        self.server_dropdown_open = false;
        let api = self.api.clone();
        let sid = server_id.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api
                .post::<_, serde_json::Value>(&format!("/servers/{sid}/leave"), &json!({}))
                .await
                .map(|_| ())
                .map_err(|e| e.to_string());
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    match res {
                        Ok(()) => {
                            view.servers.retain(|s| s.id != server_id);
                            view.server_details.remove(&server_id);
                            if view.nav == NavSection::Server(server_id.clone()) {
                                view.nav = NavSection::Home;
                                view.pane = MainPane::Friends;
                            }
                            view.status_banner = Some("Left server.".into());
                        }
                        Err(e) => view.status_banner = Some(format!("Could not leave server: {e}")),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(super) fn open_edit_channel_modal(
        &mut self,
        server_id: String,
        channel_id: String,
        channel_name: String,
        topic: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.modal_busy = false;
        self.modal_error = None;
        self.modal_primary_input.update(cx, |i, cx| {
            i.set_placeholder("channel-name", cx);
            i.set_value(channel_name, cx);
        });
        self.modal_secondary_input.update(cx, |i, cx| {
            i.set_placeholder("Channel topic (optional)", cx);
            i.set_value(topic.unwrap_or_default(), cx);
        });
        self.active_modal = Some(WorkspaceModal::EditChannel {
            server_id,
            channel_id,
        });
        cx.notify();
    }

    pub(super) fn delete_channel_action(
        &mut self,
        server_id: String,
        channel_id: String,
        cx: &mut Context<Self>,
    ) {
        let api = self.api.clone();
        let cid = channel_id.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api.delete_channel(&cid).await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    match res {
                        Ok(()) => {
                            if let Some(detail) = view.server_details.get_mut(&server_id) {
                                detail.channels.retain(|c| c.id != channel_id);
                            }
                            view.messages_by_channel.remove(&channel_id);
                            if view.active_channel_id() == Some(channel_id.as_str()) {
                                view.pane = MainPane::Friends;
                            }
                            view.status_banner = Some("Channel deleted.".into());
                        }
                        Err(e) => view.status_banner = Some(format!("Delete channel failed: {e}")),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(super) fn kick_member_action(
        &mut self,
        server_id: String,
        user_id: String,
        cx: &mut Context<Self>,
    ) {
        let api = self.api.clone();
        let sid = server_id.clone();
        let uid = user_id.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api
                .delete_empty(&format!("/servers/{sid}/members/{uid}"))
                .await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    match res {
                        Ok(()) => {
                            if let Some(d) = view.server_details.get_mut(&server_id) {
                                d.members.retain(|m| m.user.id != user_id);
                            }
                            view.status_banner = Some("Member kicked.".into());
                        }
                        Err(e) => view.status_banner = Some(format!("Kick failed: {e}")),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(super) fn ban_member_action(
        &mut self,
        server_id: String,
        user_id: String,
        cx: &mut Context<Self>,
    ) {
        let api = self.api.clone();
        let sid = server_id.clone();
        let uid = user_id.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api.ban_member(&sid, &uid, None).await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    match res {
                        Ok(()) => {
                            if let Some(d) = view.server_details.get_mut(&server_id) {
                                d.members.retain(|m| m.user.id != user_id);
                            }
                            view.status_banner = Some("Member banned.".into());
                        }
                        Err(e) => view.status_banner = Some(format!("Ban failed: {e}")),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(super) fn toggle_block_user(&mut self, user_id: String, cx: &mut Context<Self>) {
        let already = self.blocked_user_ids.contains(&user_id);
        let api = self.api.clone();
        let uid = user_id.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = if already {
                api.unblock_user(&uid).await
            } else {
                api.block_user(&uid).await
            };
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    match res {
                        Ok(()) => {
                            if already {
                                view.blocked_user_ids.remove(&user_id);
                                view.status_banner = Some("User unblocked.".into());
                            } else {
                                view.blocked_user_ids.insert(user_id);
                                view.status_banner = Some("User blocked.".into());
                            }
                        }
                        Err(e) => view.status_banner = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(super) fn has_server_permission(&self, server_id: &str, bit: u32) -> bool {
        let Some(detail) = self.server_details.get(server_id) else {
            return false;
        };
        if detail.server.owner_id == self.user.user.id {
            return true;
        }
        let Some(member) = detail
            .members
            .iter()
            .find(|m| m.user.id == self.user.user.id)
        else {
            return false;
        };
        let mut perms: u64 = 0;
        for role in &detail.roles {
            if member.role_ids.contains(&role.id) || role.name == "@everyone" {
                perms |= parse_permissions(&role.permissions);
            }
        }
        (perms & 1) != 0 || (perms & (1u64 << bit)) != 0
    }

    pub(super) fn render_server_dropdown(
        &self,
        server_id: String,
        cx: &mut Context<Self>,
    ) -> Div {
        let t = self.theme;
        let is_owner = self.is_server_owner(&server_id, &self.user.user.id);
        let cur_level = self.server_notif_level(&server_id);
        let muted = self.is_server_muted(&server_id);

        let sid_inv = server_id.clone();
        let sid_ch = server_id.clone();
        let sid_cat = server_id.clone();
        let sid_cfg = server_id.clone();
        let sid_leave = server_id.clone();

        let menu_item = |label: &'static str, icon_name: &'static str, danger: bool| {
            div()
                .px(px(10.0))
                .py(px(7.0))
                .hover(|s| s.bg(t.surface_3))
                .flex()
                .items_center()
                .gap(px(8.0))
                .text_xs()
                .text_color(if danger { t.danger } else { t.ink })
                .cursor_pointer()
                .child(assets::icon(
                    icon_name,
                    13.0,
                    if danger {
                        t.danger.into()
                    } else {
                        t.ink_secondary.into()
                    },
                ))
                .child(label)
        };

        div()
            .absolute()
            .inset_0()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.server_dropdown_open = false;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .absolute()
                    .top(px(52.0))
                    .left(px(80.0))
                    .w(px(248.0))
                    .bg(t.surface_1)
                    .border_1()
                    .border_color(t.border_strong)
                    .p(px(6.0))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    .child(menu_item("Invite People", "user-plus", false).on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.server_dropdown_open = false;
                            this.open_create_invite_modal(sid_inv.clone(), cx);
                        }),
                    ))
                    .child(menu_item("Create Channel", "hash", false).on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.server_dropdown_open = false;
                            this.open_create_channel_modal_kind(sid_ch.clone(), "text", cx);
                        }),
                    ))
                    .child(menu_item("Create Category", "folder", false).on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.server_dropdown_open = false;
                            this.open_create_channel_modal_kind(sid_cat.clone(), "category", cx);
                        }),
                    ))
                    .child(menu_item("Server Settings", "settings", false).on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.server_dropdown_open = false;
                            this.open_server_settings_modal(sid_cfg.clone(), cx);
                        }),
                    ))
                    .child(div().h(px(1.0)).my(px(4.0)).bg(t.border))
                    .child(
                        div()
                            .px(px(10.0))
                            .py(px(3.0))
                            .text_xs()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(t.ink_muted)
                            .child("NOTIFICATION SETTINGS"),
                    )
                    .child(
                        div()
                            .px(px(6.0))
                            .py(px(4.0))
                            .flex()
                            .flex_wrap()
                            .gap(px(4.0))
                            .children(
                                [
                                    ("all", "All Messages"),
                                    ("mentions", "Only @mentions"),
                                    ("nothing", "Nothing"),
                                ]
                                .into_iter()
                                .map(|(lvl, label)| {
                                    let active = cur_level == lvl;
                                    let sid_n = server_id.clone();
                                    div()
                                        .px(px(7.0))
                                        .py(px(4.0))
                                        .bg(if active { t.primary } else { t.surface_2 })
                                        .border_1()
                                        .border_color(if active { t.primary } else { t.border })
                                        .text_xs()
                                        .text_color(if active {
                                            t.ink_on_primary
                                        } else {
                                            t.ink_secondary
                                        })
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.set_server_notification_level(&sid_n, lvl, cx);
                                            }),
                                        )
                                        .child(label)
                                }),
                            ),
                    )
                    .child(
                        div()
                            .px(px(6.0))
                            .py(px(4.0))
                            .flex()
                            .flex_wrap()
                            .gap(px(4.0))
                            .when(!muted, |row| {
                                let sid_1h = server_id.clone();
                                let sid_inf = server_id.clone();
                                row.child(
                                    div()
                                        .px(px(7.0))
                                        .py(px(4.0))
                                        .bg(t.surface_2)
                                        .border_1()
                                        .border_color(t.border)
                                        .hover(|s| s.bg(t.surface_3))
                                        .text_xs()
                                        .text_color(t.ink_secondary)
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.set_server_mute_duration(
                                                    &sid_1h,
                                                    Some(3600),
                                                    cx,
                                                );
                                            }),
                                        )
                                        .child("Mute 1h"),
                                )
                                .child(
                                    div()
                                        .px(px(7.0))
                                        .py(px(4.0))
                                        .bg(t.surface_2)
                                        .border_1()
                                        .border_color(t.border)
                                        .hover(|s| s.bg(t.surface_3))
                                        .text_xs()
                                        .text_color(t.ink_secondary)
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.set_server_mute_duration(
                                                    &sid_inf,
                                                    Some(0),
                                                    cx,
                                                );
                                            }),
                                        )
                                        .child("Mute Forever"),
                                )
                            })
                            .when(muted, |row| {
                                let sid_un = server_id.clone();
                                row.child(
                                    div()
                                        .px(px(7.0))
                                        .py(px(4.0))
                                        .bg(t.primary_soft)
                                        .border_1()
                                        .border_color(t.primary)
                                        .text_xs()
                                        .text_color(t.ink)
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.set_server_mute_duration(&sid_un, None, cx);
                                            }),
                                        )
                                        .child("Unmute Server"),
                                )
                            }),
                    )
                    .when(!is_owner, |el| {
                        el.child(div().h(px(1.0)).my(px(4.0)).bg(t.border)).child(
                            menu_item("Leave Server", "log-out", true).on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    this.leave_server(sid_leave.clone(), cx);
                                }),
                            ),
                        )
                    }),
            )
    }

    pub(super) fn render_context_menu(&self, menu: ContextMenuState, cx: &mut Context<Self>) -> Div {
        let t = self.theme;
        let left_px = f32::from(menu.position.x).clamp(8.0, 960.0);
        let top_px = f32::from(menu.position.y).clamp(8.0, 520.0);

        let item = |label: &'static str, icon_name: &'static str, danger: bool| {
            div()
                .px(px(10.0))
                .py(px(6.0))
                .hover(|s| s.bg(t.surface_3))
                .flex()
                .items_center()
                .gap(px(8.0))
                .text_xs()
                .text_color(if danger { t.danger } else { t.ink })
                .cursor_pointer()
                .child(assets::icon(
                    icon_name,
                    12.0,
                    if danger {
                        t.danger.into()
                    } else {
                        t.ink_secondary.into()
                    },
                ))
                .child(label)
        };

        let mut panel = div()
            .absolute()
            .left(px(left_px))
            .top(px(top_px))
            .w(px(216.0))
            .bg(t.surface_1)
            .border_1()
            .border_color(t.border_strong)
            .p(px(5.0))
            .flex()
            .flex_col()
            .gap(px(2.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                cx.stop_propagation();
            });

        match menu.target {
            ContextMenuTarget::Channel {
                server_id,
                channel_id,
                channel_name,
                topic,
                is_category,
            } => {
                let can_manage = self.has_server_permission(&server_id, 3);
                let sid_edit = server_id.clone();
                let cid_edit = channel_id.clone();
                let name_edit = channel_name.clone();
                let topic_edit = topic;

                let sid_perm = server_id.clone();
                let cid_perm = channel_id.clone();
                let name_perm = channel_name;

                let cid_copy = channel_id.clone();
                let sid_del = server_id;
                let cid_del = channel_id;

                if can_manage {
                    panel = panel.child(
                        item(
                            if is_category {
                                "Edit Category"
                            } else {
                                "Edit Channel"
                            },
                            "pencil",
                            false,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.context_menu = None;
                                this.open_edit_channel_modal(
                                    sid_edit.clone(),
                                    cid_edit.clone(),
                                    name_edit.clone(),
                                    topic_edit.clone(),
                                    cx,
                                );
                            }),
                        ),
                    );
                }
                if !is_category && can_manage {
                    panel = panel.child(item("Channel Permissions", "shield", false).on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.context_menu = None;
                            this.open_channel_permissions_modal(
                                sid_perm.clone(),
                                cid_perm.clone(),
                                name_perm.clone(),
                                cx,
                            );
                        }),
                    ));
                }
                panel = panel.child(item("Copy Channel ID", "copy", false).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.context_menu = None;
                        cx.write_to_clipboard(ClipboardItem::new_string(cid_copy.clone()));
                        this.status_banner = Some("Channel ID copied.".into());
                        cx.notify();
                    }),
                ));
                if can_manage {
                    panel = panel.child(div().h(px(1.0)).my(px(3.0)).bg(t.border)).child(
                        item(
                            if is_category {
                                "Delete Category"
                            } else {
                                "Delete Channel"
                            },
                            "trash-2",
                            true,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.context_menu = None;
                                this.delete_channel_action(sid_del.clone(), cid_del.clone(), cx);
                            }),
                        ),
                    );
                }
            }
            ContextMenuTarget::Message {
                msg,
                is_dm,
                is_own,
                can_manage,
            } => {
                let is_enc = msg.is_encrypted();
                let resolved_txt = self
                    .resolved_message_text(&msg)
                    .unwrap_or_else(|| msg.content.clone());
                let base_url = self.api.base_url();
                let msg_link = format!("{base_url}/channels/{}/{}", msg.channel_id, msg.id);
                let msg_id_copy = msg.id.clone();

                // quick react row
                if !is_dm {
                    let qr_ch = msg.channel_id.clone();
                    let qr_mid = msg.id.clone();
                    panel = panel
                        .child(
                            div()
                                .px(px(6.0))
                                .py(px(4.0))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(4.0))
                                .children(["👍", "❤️", "😂", "🔥"].into_iter().map(|em| {
                                    let ch = qr_ch.clone();
                                    let mid = qr_mid.clone();
                                    let emo = em.to_string();
                                    div()
                                        .flex_1()
                                        .py(px(4.0))
                                        .bg(t.surface_2)
                                        .border_1()
                                        .border_color(t.border)
                                        .hover(|s| s.bg(t.surface_3))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_sm()
                                        .cursor_pointer()
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, _, cx| {
                                                this.context_menu = None;
                                                this.toggle_reaction(
                                                    ch.clone(),
                                                    mid.clone(),
                                                    emo.clone(),
                                                    cx,
                                                );
                                            }),
                                        )
                                        .child(em)
                                })),
                        )
                        .child(div().h(px(1.0)).my(px(2.0)).bg(t.border));
                }

                let m_reply = msg.clone();
                panel = panel.child(item("Reply", "reply", false).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.context_menu = None;
                        this.start_reply(m_reply.clone(), cx);
                    }),
                ));

                if !is_dm && is_own && !is_enc {
                    let m_edit = msg.clone();
                    panel = panel.child(item("Edit Message", "pencil", false).on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.context_menu = None;
                            this.start_edit(m_edit.clone(), cx);
                        }),
                    ));
                }

                if !is_dm {
                    let p_ch = msg.channel_id.clone();
                    let p_id = msg.id.clone();
                    let pinned = msg.pinned;
                    panel = panel.child(
                        item(if pinned { "Unpin Message" } else { "Pin Message" }, "pin", false)
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    this.context_menu = None;
                                    this.toggle_pin_message(p_ch.clone(), p_id.clone(), pinned, cx);
                                }),
                            ),
                    );
                }

                let copy_txt = resolved_txt.clone();
                panel = panel
                    .child(item("Copy Text", "copy", false).on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.context_menu = None;
                            cx.write_to_clipboard(ClipboardItem::new_string(copy_txt.clone()));
                            this.status_banner = Some("Message text copied.".into());
                            cx.notify();
                        }),
                    ))
                    .child(item("Copy Message Link", "link", false).on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.context_menu = None;
                            cx.write_to_clipboard(ClipboardItem::new_string(msg_link.clone()));
                            this.status_banner = Some("Message link copied.".into());
                            cx.notify();
                        }),
                    ))
                    .child(item("Copy Message ID", "copy", false).on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.context_menu = None;
                            cx.write_to_clipboard(ClipboardItem::new_string(msg_id_copy.clone()));
                            this.status_banner = Some("Message ID copied.".into());
                            cx.notify();
                        }),
                    ));

                let m_task = msg.clone();
                panel = panel.child(item("Add as OrangTask", "list-todo", false).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.context_menu = None;
                        this.add_message_as_task(&m_task, cx);
                    }),
                ));

                if is_own || can_manage {
                    let d_ch = msg.channel_id;
                    let d_id = msg.id;
                    panel = panel.child(div().h(px(1.0)).my(px(3.0)).bg(t.border)).child(
                        item("Delete Message", "trash-2", true).on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.context_menu = None;
                                this.delete_message(d_ch.clone(), d_id.clone(), cx);
                            }),
                        ),
                    );
                }
            }
            ContextMenuTarget::User { user, server_id } => {
                let is_self = user.id == self.user.user.id;
                let is_blocked = self.blocked_user_ids.contains(&user.id);
                let u_prof = user.clone();
                let sid_prof = server_id.clone();
                let uid_dm = user.id.clone();
                let mention_str = format!("@{}", user.username);
                let uid_copy = user.id.clone();
                let uid_block = user.id.clone();

                panel = panel.child(item("View Profile", "users", false).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.context_menu = None;
                        this.open_profile_popover(u_prof.clone(), sid_prof.clone(), cx);
                    }),
                ));

                if !is_self {
                    panel = panel.child(
                        item("Send Message", "message-square", false).on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.context_menu = None;
                                this.open_dm_with_user(uid_dm.clone(), cx);
                            }),
                        ),
                    );
                }

                panel = panel
                    .child(item("Mention User", "at-sign", false).on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.context_menu = None;
                            this.insert_emoji_into_composer(mention_str.clone(), cx);
                        }),
                    ))
                    .child(item("Copy User ID", "copy", false).on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.context_menu = None;
                            cx.write_to_clipboard(ClipboardItem::new_string(uid_copy.clone()));
                            this.status_banner = Some("User ID copied.".into());
                            cx.notify();
                        }),
                    ));

                if let Some(sid) = server_id {
                    let can_roles = self.has_server_permission(&sid, 2);
                    let can_kick = !is_self && self.has_server_permission(&sid, 5);
                    let can_ban = !is_self && self.has_server_permission(&sid, 6);
                    if can_roles || can_kick || can_ban {
                        panel = panel.child(div().h(px(1.0)).my(px(3.0)).bg(t.border));
                    }
                    if can_roles {
                        let sid_r = sid.clone();
                        panel = panel.child(item("Manage Roles", "shield", false).on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.context_menu = None;
                                this.open_role_settings_modal(sid_r.clone(), cx);
                            }),
                        ));
                    }
                    if can_kick {
                        let sid_k = sid.clone();
                        let uid_k = user.id.clone();
                        panel = panel.child(item("Kick Member", "user-minus", true).on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.context_menu = None;
                                this.kick_member_action(sid_k.clone(), uid_k.clone(), cx);
                            }),
                        ));
                    }
                    if can_ban {
                        let sid_b = sid;
                        let uid_b = user.id.clone();
                        panel = panel.child(item("Ban Member", "ban", true).on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.context_menu = None;
                                this.ban_member_action(sid_b.clone(), uid_b.clone(), cx);
                            }),
                        ));
                    }
                }

                if !is_self {
                    panel = panel.child(div().h(px(1.0)).my(px(3.0)).bg(t.border)).child(
                        item(
                            if is_blocked { "Unblock User" } else { "Block User" },
                            "ban",
                            !is_blocked,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.context_menu = None;
                                this.toggle_block_user(uid_block.clone(), cx);
                            }),
                        ),
                    );
                }
            }
        }

        div()
            .absolute()
            .inset_0()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.close_context_menu(cx)),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _, _, cx| this.close_context_menu(cx)),
            )
            .child(panel)
    }

    pub(super) fn render_quick_switcher_modal(&self, cx: &mut Context<Self>) -> Div {
        let t = self.theme;
        let q = self
            .modal_primary_input
            .read(cx)
            .value()
            .trim()
            .to_lowercase();

        enum SwitchItem {
            Dm { id: String, title: String },
            Channel { server_id: String, server_name: String, channel_id: String, name: String },
            Server { id: String, name: String },
        }

        let mut results: Vec<SwitchItem> = Vec::new();
        for conv in &self.conversations {
            let title = conv.display_title(&self.user.user.id);
            if q.is_empty() || title.to_lowercase().contains(&q) {
                results.push(SwitchItem::Dm {
                    id: conv.id.clone(),
                    title,
                });
            }
        }
        for detail in self.server_details.values() {
            for ch in &detail.channels {
                if ch.kind == "text" {
                    let name = ch.name.clone().unwrap_or_else(|| "channel".into());
                    if q.is_empty()
                        || name.to_lowercase().contains(&q)
                        || detail.server.name.to_lowercase().contains(&q)
                    {
                        results.push(SwitchItem::Channel {
                            server_id: detail.server.id.clone(),
                            server_name: detail.server.name.clone(),
                            channel_id: ch.id.clone(),
                            name,
                        });
                    }
                }
            }
        }
        for srv in &self.servers {
            if q.is_empty() || srv.name.to_lowercase().contains(&q) {
                results.push(SwitchItem::Server {
                    id: srv.id.clone(),
                    name: srv.name.clone(),
                });
            }
        }
        results.truncate(16);

        div()
            .w(px(460.0))
            .bg(t.surface_2)
            .border_1()
            .border_color(t.border_strong)
            .p(px(16.0))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(t.ink)
                            .child("Quick Switcher"),
                    )
                    .child(
                        div()
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| this.close_modal(cx)),
                            )
                            .child(assets::icon("x", 14.0, t.ink_muted.into())),
                    ),
            )
            .child(self.modal_primary_input.clone())
            .child(
                div()
                    .id("quick-switcher-list")
                    .max_h(px(280.0))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .when(results.is_empty(), |el| {
                        el.child(
                            div()
                                .p(px(8.0))
                                .text_xs()
                                .text_color(t.ink_muted)
                                .child("No matching channels, servers, or DMs."),
                        )
                    })
                    .children(results.into_iter().map(|item| match item {
                        SwitchItem::Dm { id, title } => div()
                            .px(px(10.0))
                            .py(px(7.0))
                            .bg(t.surface_1)
                            .hover(|s| s.bg(t.surface_3))
                            .flex()
                            .items_center()
                            .justify_between()
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    this.active_modal = None;
                                    this.nav = NavSection::Home;
                                    this.select_channel(id.clone(), true, cx);
                                }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(assets::icon("at-sign", 12.0, t.ink_muted.into()))
                                    .child(div().text_xs().text_color(t.ink).child(title)),
                            )
                            .child(div().text_xs().text_color(t.ink_muted).child("DM")),
                        SwitchItem::Channel {
                            server_id,
                            server_name,
                            channel_id,
                            name,
                        } => div()
                            .px(px(10.0))
                            .py(px(7.0))
                            .bg(t.surface_1)
                            .hover(|s| s.bg(t.surface_3))
                            .flex()
                            .items_center()
                            .justify_between()
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    this.active_modal = None;
                                    this.nav = NavSection::Server(server_id.clone());
                                    this.select_channel(channel_id.clone(), false, cx);
                                }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(assets::icon("hash", 12.0, t.ink_muted.into()))
                                    .child(div().text_xs().text_color(t.ink).child(name)),
                            )
                            .child(div().text_xs().text_color(t.ink_muted).child(server_name)),
                        SwitchItem::Server { id, name } => div()
                            .px(px(10.0))
                            .py(px(7.0))
                            .bg(t.surface_1)
                            .hover(|s| s.bg(t.surface_3))
                            .flex()
                            .items_center()
                            .justify_between()
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    this.active_modal = None;
                                    this.select_server(id.clone(), cx);
                                }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(assets::icon("compass", 12.0, t.ink_muted.into()))
                                    .child(div().text_xs().text_color(t.ink).child(name)),
                            )
                            .child(div().text_xs().text_color(t.ink_muted).child("Server")),
                    })),
            )
    }
}