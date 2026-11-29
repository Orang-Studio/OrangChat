use super::*;
use crate::api::{RoleUpdateInput, ServerUpdateInput};

pub(super) const ROLE_COLOR_SWATCHES: &[u32] = &[
    0x000000, 0xff7a18, 0xef4444, 0xfb7185, 0xf472b6, 0xa78bfa, 0x818cf8, 0x38bdf8, 0x22d3ee,
    0x34d399, 0x4ade80, 0xfacc15, 0xe5e7eb,
];

fn mime_for_image_path(path: &std::path::Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        _ => "image/jpeg",
    }
}

impl WorkspaceView {
    pub(super) fn upload_server_image(
        &mut self,
        server_id: String,
        is_banner: bool,
        cx: &mut Context<Self>,
    ) {
        if self.modal_busy {
            return;
        }
        let picker = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(if is_banner {
                "Choose server banner image".into()
            } else {
                "Choose server icon image".into()
            }),
        });
        self.modal_busy = true;
        self.modal_error = None;
        cx.notify();
        let api = self.api.clone();
        let sid = server_id.clone();

        cx.spawn(async move |this, cx| {
            let picked = picker
                .await
                .ok()
                .and_then(|r| r.ok())
                .flatten()
                .and_then(|mut v| v.pop());
            let Some(path) = picked else {
                let _ = this.update(cx, |view, cx| {
                    view.modal_busy = false;
                    cx.notify();
                });
                return;
            };

            let (tx, rx) = async_channel::bounded(1);
            crate::runtime::spawn(async move {
                let res = async {
                    let path_read = path.clone();
                    let bytes = tokio::task::spawn_blocking(move || std::fs::read(&path_read))
                        .await
                        .map_err(|e| format!("Failed to read image: {e}"))?
                        .map_err(|e| format!("Failed to read image: {e}"))?;
                    if bytes.len() > 12 * 1024 * 1024 {
                        return Err("Image exceeds 12 MB limit.".to_string());
                    }
                    let filename = path
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| "image.png".into());
                    let ct = mime_for_image_path(&path);
                    let kind = if is_banner { "banner" } else { "server-icon" };
                    let url = api
                        .upload_image(kind, &filename, bytes, ct)
                        .await
                        .map_err(|e| e.to_string())?;
                    let input = if is_banner {
                        ServerUpdateInput {
                            banner_url: Some(Some(url)),
                            ..Default::default()
                        }
                    } else {
                        ServerUpdateInput {
                            icon_url: Some(Some(url)),
                            ..Default::default()
                        }
                    };
                    api.update_server(&sid, &input)
                        .await
                        .map_err(|e| e.to_string())
                }
                .await;
                let _ = tx.send(res).await;
            });

            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.modal_busy = false;
                    match res {
                        Ok(updated) => {
                            let icon_u = updated.icon_url.clone();
                            let banner_u = updated.banner_url.clone();
                            view.prefetch_user_media(icon_u.as_deref(), banner_u.as_deref(), cx);
                            if let Some(s) = view.servers.iter_mut().find(|s| s.id == updated.id) {
                                *s = updated.clone();
                            }
                            if let Some(d) = view.server_details.get_mut(&updated.id) {
                                d.server = updated;
                            }
                            if let Some(WorkspaceModal::ServerSettings { saved_notice, .. }) =
                                &mut view.active_modal
                            {
                                *saved_notice = Some(if is_banner {
                                    "Server banner updated.".into()
                                } else {
                                    "Server icon updated.".into()
                                });
                            }
                        }
                        Err(e) => view.modal_error = Some(e),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(super) fn remove_server_image(
        &mut self,
        server_id: String,
        is_banner: bool,
        cx: &mut Context<Self>,
    ) {
        if self.modal_busy {
            return;
        }
        self.modal_busy = true;
        self.modal_error = None;
        cx.notify();
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let input = if is_banner {
                ServerUpdateInput {
                    banner_url: Some(None),
                    ..Default::default()
                }
            } else {
                ServerUpdateInput {
                    icon_url: Some(None),
                    ..Default::default()
                }
            };
            let res = api.update_server(&server_id, &input).await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.modal_busy = false;
                    match res {
                        Ok(updated) => {
                            if let Some(s) = view.servers.iter_mut().find(|s| s.id == updated.id) {
                                *s = updated.clone();
                            }
                            if let Some(d) = view.server_details.get_mut(&updated.id) {
                                d.server = updated;
                            }
                            if let Some(WorkspaceModal::ServerSettings { saved_notice, .. }) =
                                &mut view.active_modal
                            {
                                *saved_notice = Some(if is_banner {
                                    "Server banner removed.".into()
                                } else {
                                    "Server icon removed.".into()
                                });
                            }
                        }
                        Err(e) => view.modal_error = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(super) fn save_server_default_notifications(
        &mut self,
        server_id: String,
        mode: String,
        cx: &mut Context<Self>,
    ) {
        if self.modal_busy {
            return;
        }
        self.modal_busy = true;
        self.modal_error = None;
        cx.notify();
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let input = ServerUpdateInput {
                default_message_notifications: Some(mode),
                ..Default::default()
            };
            let res = api.update_server(&server_id, &input).await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.modal_busy = false;
                    match res {
                        Ok(updated) => {
                            if let Some(s) = view.servers.iter_mut().find(|s| s.id == updated.id) {
                                *s = updated.clone();
                            }
                            if let Some(d) = view.server_details.get_mut(&updated.id) {
                                d.server = updated;
                            }
                            if let Some(WorkspaceModal::ServerSettings { saved_notice, .. }) =
                                &mut view.active_modal
                            {
                                *saved_notice =
                                    Some("Default server notifications updated.".into());
                            }
                        }
                        Err(e) => view.modal_error = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(super) fn disable_server_vanity(&mut self, server_id: String, cx: &mut Context<Self>) {
        if self.modal_busy {
            return;
        }
        self.modal_busy = true;
        self.modal_error = None;
        cx.notify();
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let input = ServerUpdateInput {
                vanity_code: Some(None),
                ..Default::default()
            };
            let res = api.update_server(&server_id, &input).await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.modal_busy = false;
                    match res {
                        Ok(updated) => {
                            if let Some(s) = view.servers.iter_mut().find(|s| s.id == updated.id) {
                                *s = updated.clone();
                            }
                            if let Some(d) = view.server_details.get_mut(&updated.id) {
                                d.server = updated;
                            }
                            view.server_settings_vanity_input
                                .update(cx, |i, cx| i.clear(cx));
                            if let Some(WorkspaceModal::ServerSettings {
                                vanity_code,
                                saved_notice,
                                ..
                            }) = &mut view.active_modal
                            {
                                *vanity_code = None;
                                *saved_notice = Some("Vanity URL disabled.".into());
                            }
                        }
                        Err(e) => view.modal_error = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(super) fn create_role_in_settings(&mut self, server_id: String, cx: &mut Context<Self>) {
        if self.modal_busy {
            return;
        }
        self.modal_busy = true;
        self.modal_error = None;
        cx.notify();
        let api = self.api.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api.create_role(&server_id, "New Role", Some("#ff7a18")).await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.modal_busy = false;
                    match res {
                        Ok(role) => {
                            if let Some(d) = view.server_details.get_mut(&role.server_id) {
                                if !d.roles.iter().any(|r| r.id == role.id) {
                                    d.roles.push(role.clone());
                                }
                            }
                            view.role_name_input
                                .update(cx, |i, cx| i.set_value(role.name.clone(), cx));
                            if let Some(WorkspaceModal::ServerSettings {
                                selected_role_id,
                                draft_permissions,
                                draft_icon,
                                draft_role_color,
                                draft_role_hoist,
                                draft_role_mentionable,
                                saved_notice,
                                ..
                            }) = &mut view.active_modal
                            {
                                *selected_role_id = role.id;
                                *draft_permissions = parse_permissions(&role.permissions);
                                *draft_icon = role.icon;
                                *draft_role_color = role.color;
                                *draft_role_hoist = role.hoist;
                                *draft_role_mentionable = role.mentionable;
                                *saved_notice = Some("Role created.".into());
                            }
                        }
                        Err(e) => view.modal_error = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(super) fn delete_role_in_settings(
        &mut self,
        server_id: String,
        role_id: String,
        cx: &mut Context<Self>,
    ) {
        if self.modal_busy || role_id.is_empty() {
            return;
        }
        self.modal_busy = true;
        self.modal_error = None;
        cx.notify();
        let api = self.api.clone();
        let sid = server_id.clone();
        let rid = role_id.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api.delete_role(&sid, &rid).await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.modal_busy = false;
                    match res {
                        Ok(()) => {
                            let next_role = if let Some(d) = view.server_details.get_mut(&server_id)
                            {
                                d.roles.retain(|r| r.id != role_id);
                                d.roles.iter().max_by_key(|r| r.position).cloned()
                            } else {
                                None
                            };
                            if let Some(r) = &next_role {
                                view.role_name_input
                                    .update(cx, |i, cx| i.set_value(r.name.clone(), cx));
                            } else {
                                view.role_name_input.update(cx, |i, cx| i.clear(cx));
                            }
                            if let Some(WorkspaceModal::ServerSettings {
                                selected_role_id,
                                draft_permissions,
                                draft_icon,
                                draft_role_color,
                                draft_role_hoist,
                                draft_role_mentionable,
                                saved_notice,
                                ..
                            }) = &mut view.active_modal
                            {
                                match next_role {
                                    Some(r) => {
                                        *selected_role_id = r.id;
                                        *draft_permissions = parse_permissions(&r.permissions);
                                        *draft_icon = r.icon;
                                        *draft_role_color = r.color;
                                        *draft_role_hoist = r.hoist;
                                        *draft_role_mentionable = r.mentionable;
                                    }
                                    None => {
                                        *selected_role_id = String::new();
                                        *draft_permissions = 0;
                                        *draft_icon = None;
                                        *draft_role_color = 0;
                                        *draft_role_hoist = false;
                                        *draft_role_mentionable = false;
                                    }
                                }
                                *saved_notice = Some("Role deleted.".into());
                            }
                        }
                        Err(e) => view.modal_error = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(super) fn save_server_settings_role_full(&mut self, cx: &mut Context<Self>) {
        if self.modal_busy {
            return;
        }
        let Some(WorkspaceModal::ServerSettings {
            server_id,
            selected_role_id,
            draft_permissions,
            draft_icon,
            draft_role_color,
            draft_role_hoist,
            draft_role_mentionable,
            ..
        }) = self.active_modal.clone()
        else {
            return;
        };
        if selected_role_id.is_empty() {
            return;
        }
        let role_name = self.role_name_input.read(cx).value().trim().to_string();
        self.modal_busy = true;
        self.modal_error = None;
        cx.notify();

        let api = self.api.clone();
        let input = RoleUpdateInput {
            name: (!role_name.is_empty()).then_some(role_name),
            color: Some(draft_role_color),
            permissions: Some(draft_permissions.to_string()),
            hoist: Some(draft_role_hoist),
            mentionable: Some(draft_role_mentionable),
            icon: Some(draft_icon),
        };
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api
                .update_role_full(&server_id, &selected_role_id, &input)
                .await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    view.modal_busy = false;
                    match res {
                        Ok(updated) => {
                            if let Some(d) = view.server_details.get_mut(&updated.server_id) {
                                if let Some(r) = d.roles.iter_mut().find(|r| r.id == updated.id) {
                                    *r = updated.clone();
                                }
                            }
                            view.role_name_input
                                .update(cx, |i, cx| i.set_value(updated.name.clone(), cx));
                            if let Some(WorkspaceModal::ServerSettings {
                                draft_permissions,
                                draft_icon,
                                draft_role_color,
                                draft_role_hoist,
                                draft_role_mentionable,
                                saved_notice,
                                ..
                            }) = &mut view.active_modal
                            {
                                *draft_permissions = parse_permissions(&updated.permissions);
                                *draft_icon = updated.icon;
                                *draft_role_color = updated.color;
                                *draft_role_hoist = updated.hoist;
                                *draft_role_mentionable = updated.mentionable;
                                *saved_notice = Some("Role saved.".into());
                            }
                        }
                        Err(e) => view.modal_error = Some(e.to_string()),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(super) fn load_audit_logs_page(
        &mut self,
        server_id: String,
        offset: u32,
        cx: &mut Context<Self>,
    ) {
        if let Some(WorkspaceModal::ServerSettings {
            tab_loading,
            audit_offset,
            ..
        }) = &mut self.active_modal
        {
            *tab_loading = true;
            *audit_offset = offset;
        }
        cx.notify();
        let api = self.api.clone();
        let sid = server_id.clone();
        let (tx, rx) = async_channel::bounded(1);
        crate::runtime::spawn(async move {
            let res = api
                .list_audit_logs_paged(&sid, Some(30), None, Some(offset))
                .await;
            let _ = tx.send(res).await;
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = this.update(cx, |view, cx| {
                    if let Some(WorkspaceModal::ServerSettings {
                        server_id: cur_sid,
                        tab,
                        audit_logs,
                        audit_has_more,
                        tab_loading,
                        ..
                    }) = &mut view.active_modal
                    {
                        if *cur_sid != server_id || *tab != ServerSettingsTab::AuditLog {
                            return;
                        }
                        *tab_loading = false;
                        match res {
                            Ok(page) => {
                                *audit_has_more =
                                    page.items.len() >= 30 || page.next_cursor.is_some();
                                *audit_logs = page.items;
                            }
                            Err(e) => view.modal_error = Some(e.to_string()),
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }
}