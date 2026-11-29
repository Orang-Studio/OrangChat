use std::sync::{Arc, RwLock};

use reqwest::cookie::Jar;
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, SET_COOKIE};
use reqwest::{Client, Method, StatusCode};
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::json;
use thiserror::Error;
use url::Url;

use crate::config::StoredSession;

use super::types::{
    Attachment, AuditLogEntry, AuthResult, AuthSession, AuthTokens, Channel, ChannelOverwrite,
    CommunityTagPreview, ConnectionItem, ConnectionProvider, Conversation, DesktopOAuthPoll,
    DesktopOAuthStart, E2eeAddDeviceBody, E2eeChannelState, E2eeDevice, E2eeDeviceList,
    E2eeEmailCodeResponse, E2eeEnrollGenesisBody, E2eeEpoch, E2eeEpochKeysResponse,
    E2eeKeyDeletionStatus, E2eeMintEpochBody, E2eeRevokeDeviceBody, E2eeTransferBlobPutResponse,
    E2eeTransferBlobResponse, E2eeTransferGrant, E2eeTransferGrantBody, E2eeTransferStart, Friend,
    FriendRequests, GifItem, HealthResponse, InstaDownloadResponse, Invite, LoginChallenge,
    Message, MobileApprovalStart, MobileApprovalStatus, OAuthProviderInfo, Page, QrPollResponse,
    QrStartResponse, Role, RoleCreateInput, RoleUpdateInput, SelfUser, Server, ServerBan,
    ServerDetail, ServerEmoji, ServerSound, ServerUpdateInput, TotpEnableResult, TotpSetup,
    TotpStatus, UnreadEntry, UpdateProfileInput, User, UserProfile, VoiceState,
};

#[derive(Debug, Error)]
pub enum ApiError {
    #[error("{message}")]
    Http {
        status: u16,
        message: String,
        code: Option<String>,
    },
    #[error("Network error: {0}")]
    Network(#[from] reqwest::Error),
    #[error("Invalid URL: {0}")]
    Url(#[from] url::ParseError),
    #[error("JSON parse error: {0}")]
    Json(#[from] serde_json::Error),
}

impl ApiError {
    #[allow(dead_code)]
    pub fn is_unauthorized(&self) -> bool {
        matches!(self, ApiError::Http { status: 401 | 403, .. })
    }

    pub fn is_2fa_required(&self) -> bool {
        matches!(
            self,
            ApiError::Http { code: Some(c), .. } if c == "2fa_required"
        )
    }
}

#[derive(Clone)]
pub struct ApiClient {
    base_url: Arc<RwLock<String>>,
    http: Client,
    jar: Arc<Jar>,
    access_token: Arc<RwLock<Option<String>>>,
    stored_cookies: Arc<RwLock<Vec<String>>>,
}

impl ApiClient {
    pub fn new(base_url: String, session: &StoredSession) -> Self {
        let jar = Arc::new(Jar::default());
        let normalized = base_url.trim_end_matches('/').to_string();
        if let Ok(url) = Url::parse(&normalized) {
            for cookie in &session.cookies {
                jar.add_cookie_str(cookie, &url);
            }
        }
        let http = Client::builder()
            .https_only(true)
            .cookie_provider(jar.clone())
            .user_agent(format!(
                "OrangChatDesktop/{} (GPUI; {})",
                env!("CARGO_PKG_VERSION"),
                std::env::consts::OS
            ))
            .build()
            .expect("failed to build reqwest client");

        Self {
            base_url: Arc::new(RwLock::new(normalized)),
            http,
            jar,
            access_token: Arc::new(RwLock::new(session.access_token.clone())),
            stored_cookies: Arc::new(RwLock::new(session.cookies.clone())),
        }
    }

    pub fn base_url(&self) -> String {
        self.base_url.read().unwrap().clone()
    }

    pub fn set_base_url(&self, url: String) {
        let normalized = url.trim_end_matches('/').to_string();
        *self.base_url.write().unwrap() = normalized;
    }

    pub fn access_token(&self) -> Option<String> {
        self.access_token.read().unwrap().clone()
    }

    pub fn set_access_token(&self, token: Option<String>) {
        *self.access_token.write().unwrap() = token;
        self.persist_session();
    }

    pub fn clear_session(&self) {
        *self.access_token.write().unwrap() = None;
        self.stored_cookies.write().unwrap().clear();
        StoredSession::clear();
    }

    fn persist_session(&self) {
        let session = StoredSession {
            access_token: self.access_token.read().unwrap().clone(),
            cookies: self.stored_cookies.read().unwrap().clone(),
        };
        let _ = session.save();
    }

    fn capture_set_cookies(&self, headers: &reqwest::header::HeaderMap) {
        let new_cookies: Vec<String> = headers
            .get_all(SET_COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok().map(str::to_string))
            .collect();
        if new_cookies.is_empty() {
            return;
        }
        if let Ok(url) = Url::parse(&self.base_url()) {
            let mut stored = self.stored_cookies.write().unwrap();
            for raw in new_cookies {
                self.jar.add_cookie_str(&raw, &url);
                let name = raw.split('=').next().unwrap_or_default().trim().to_string();
                stored.retain(|existing| {
                    existing.split('=').next().unwrap_or_default().trim() != name
                });
                stored.push(raw);
            }
        }
        self.persist_session();
    }

    fn is_refreshable_path(path: &str) -> bool {
        if !path.starts_with("/auth/") {
            return true;
        }
        let clean = path.split('?').next().unwrap_or(path);
        clean.starts_with("/auth/sessions")
            || matches!(
                clean,
                "/auth/me" | "/auth/lockdown" | "/auth/qr/scan" | "/auth/qr/approve"
            )
    }

    async fn request_raw<B: Serialize>(
        &self,
        method: Method,
        path: &str,
        body: Option<&B>,
        allow_refresh: bool,
    ) -> Result<reqwest::Response, ApiError> {
        let url = format!("{}/api{}", self.base_url(), path);
        let mut req = self
            .http
            .request(method.clone(), &url)
            .header("X-Client-Platform", "desktop")
            .header("X-Client-Version", env!("CARGO_PKG_VERSION"));

        if let Some(token) = self.access_token() {
            req = req.header(AUTHORIZATION, format!("Bearer {token}"));
        }
        if let Some(payload) = body {
            req = req
                .header(CONTENT_TYPE, "application/json")
                .body(serde_json::to_vec(payload)?);
        }

        let res = req.send().await?;
        self.capture_set_cookies(res.headers());

        if res.status() == StatusCode::UNAUTHORIZED
            && allow_refresh
            && Self::is_refreshable_path(path)
            && self.refresh_token_only().await.is_ok()
        {
            return Box::pin(self.request_raw(method, path, body, false)).await;
        }

        if !res.status().is_success() {
            let status = res.status().as_u16();
            let fallback = res
                .status()
                .canonical_reason()
                .unwrap_or("Request failed")
                .to_string();
            let text = res.text().await.unwrap_or_default();
            let (message, code) = serde_json::from_str::<serde_json::Value>(&text)
                .ok()
                .map(|v| {
                    let msg = v
                        .get("message")
                        .or_else(|| v.get("error"))
                        .and_then(|s| s.as_str())
                        .map(str::to_string)
                        .unwrap_or_else(|| fallback.clone());
                    let code = v.get("code").and_then(|s| s.as_str()).map(str::to_string);
                    (msg, code)
                })
                .unwrap_or((if text.is_empty() { fallback } else { text }, None));
            return Err(ApiError::Http {
                status,
                message,
                code,
            });
        }

        Ok(res)
    }

    pub(crate) async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, ApiError> {
        let res = self
            .request_raw::<()>(Method::GET, path, None, true)
            .await?;
        Ok(res.json::<T>().await?)
    }

    pub(crate) async fn post<B: Serialize, T: DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T, ApiError> {
        let res = self
            .request_raw(Method::POST, path, Some(body), true)
            .await?;
        Ok(res.json::<T>().await?)
    }

    pub(crate) async fn patch<B: Serialize, T: DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T, ApiError> {
        let res = self
            .request_raw(Method::PATCH, path, Some(body), true)
            .await?;
        Ok(res.json::<T>().await?)
    }

    pub(crate) async fn put<B: Serialize, T: DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T, ApiError> {
        let res = self
            .request_raw(Method::PUT, path, Some(body), true)
            .await?;
        Ok(res.json::<T>().await?)
    }

    pub(crate) async fn delete_empty(&self, path: &str) -> Result<(), ApiError> {
        let _ = self
            .request_raw::<()>(Method::DELETE, path, None, true)
            .await?;
        Ok(())
    }

    pub async fn upload_file<T: DeserializeOwned>(
        &self, endpoint: &str, path: &std::path::Path, field: Option<(&str, &str)>, limit: usize,
    ) -> Result<T, String> {
        use std::io::Read;
        let path = path.to_owned();
        let filename = path.file_name().ok_or("Choose a file")?.to_string_lossy().into_owned();
        let bytes = tokio::task::spawn_blocking(move || -> Result<Vec<u8>, String> {
            let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
            let mut data = Vec::new();
            file.take(limit as u64 + 1).read_to_end(&mut data).map_err(|e| e.to_string())?;
            if data.len() > limit { return Err(format!("File exceeds the {} KiB limit.", limit / 1024)); }
            Ok(data)
        }).await.map_err(|e| e.to_string())??;
        for attempt in 0..2 {
            let mut form = reqwest::multipart::Form::new();
            if let Some((key,value)) = field { form = form.text(key.to_owned(),value.to_owned()); }
            let form = form
                .part("file", reqwest::multipart::Part::bytes(bytes.clone()).file_name(filename.clone()));
            let mut req = self.http.post(format!("{}/api{endpoint}", self.base_url()))
                .header("X-Client-Platform", "desktop").header("X-Client-Version", env!("CARGO_PKG_VERSION")).multipart(form);
            if let Some(token) = self.access_token() { req = req.bearer_auth(token); }
            let res = req.send().await.map_err(|e| e.to_string())?;
            if res.status() == StatusCode::UNAUTHORIZED && attempt == 0 && self.refresh_token_only().await.is_ok() { continue; }
            if !res.status().is_success() {
                let status = res.status().to_string();
                let body: serde_json::Value = res.json().await.unwrap_or_default();
                return Err(body["error"].as_str().or(body["message"].as_str()).unwrap_or(&status).to_owned());
            }
            return res.json().await.map_err(|e| e.to_string());
        }
        Err("Upload failed".into())
    }

    // unauthenticated health check

    pub async fn health(&self) -> Result<HealthResponse, ApiError> {
        let url = format!("{}/health", self.base_url());
        let res = self.http.get(&url).send().await?;
        if !res.status().is_success() {
            return Err(ApiError::Http {
                status: res.status().as_u16(),
                message: format!("Health check failed ({})", res.status()),
                code: None,
            });
        }
        Ok(res.json::<HealthResponse>().await?)
    }

    // auth

    pub async fn login(
        &self,
        email: &str,
        password: &str,
        totp_code: Option<&str>,
    ) -> Result<LoginChallenge, ApiError> {
        let mut body = json!({
            "email": email.trim(),
            "password": password,
            "skipPasskey": true,
        });
        if let Some(code) = totp_code.filter(|c| !c.trim().is_empty()) {
            body["totpCode"] = json!(code.trim());
        }
        let challenge: LoginChallenge = self.post("/auth/login", &body).await?;
        if let Some(tokens) = &challenge.tokens {
            self.set_access_token(Some(tokens.access_token.clone()));
        }
        Ok(challenge)
    }

    pub async fn verify_email_2fa(
        &self,
        login_token: &str,
        code: &str,
    ) -> Result<AuthResult, ApiError> {
        let body = json!({
            "loginToken": login_token,
            "code": code.trim(),
        });
        let result: AuthResult = self.post("/auth/login/email-2fa", &body).await?;
        self.set_access_token(Some(result.tokens.access_token.clone()));
        Ok(result)
    }

    pub async fn resend_email_2fa(&self, login_token: &str) -> Result<(), ApiError> {
        let body = json!({ "loginToken": login_token });
        let _: serde_json::Value = self.post("/auth/login/email-2fa/resend", &body).await?;
        Ok(())
    }

    pub async fn signup(
        &self,
        email: &str,
        username: &str,
        display_name: &str,
        password: &str,
    ) -> Result<AuthResult, ApiError> {
        let body = json!({
            "email": email.trim(),
            "username": username.trim(),
            "displayName": display_name.trim(),
            "password": password,
        });
        let result: AuthResult = self.post("/auth/signup", &body).await?;
        self.set_access_token(Some(result.tokens.access_token.clone()));
        Ok(result)
    }

    async fn refresh_token_only(&self) -> Result<AuthTokens, ApiError> {
        let url = format!("{}/api/auth/refresh", self.base_url());
        let res = self
            .http
            .post(&url)
            .header("X-Client-Platform", "desktop")
            .header("X-Client-Version", env!("CARGO_PKG_VERSION"))
            .send()
            .await?;
        self.capture_set_cookies(res.headers());
        if !res.status().is_success() {
            return Err(ApiError::Http {
                status: res.status().as_u16(),
                message: "Session refresh failed".into(),
                code: None,
            });
        }
        let val: serde_json::Value = res.json().await?;
        let tokens: AuthTokens = if let Some(t) = val.get("tokens") {
            serde_json::from_value(t.clone())?
        } else {
            serde_json::from_value(val)?
        };
        self.set_access_token(Some(tokens.access_token.clone()));
        Ok(tokens)
    }

    pub async fn restore_session(&self) -> Result<AuthResult, ApiError> {
        if let Ok(tokens) = self.refresh_token_only().await {
            let user = self.get_me().await?;
            return Ok(AuthResult { user, tokens });
        }
        if let Some(token) = self.access_token() {
            let user = self.get_me().await?;
            return Ok(AuthResult {
                user,
                tokens: AuthTokens {
                    access_token: token,
                    expires_in: 900,
                },
            });
        }
        Err(ApiError::Http {
            status: 401,
            message: "No active session".into(),
            code: None,
        })
    }

    pub async fn logout(&self) {
        let _ = self
            .request_raw::<()>(Method::POST, "/auth/logout", None, false)
            .await;
        self.clear_session();
    }

    pub async fn get_me(&self) -> Result<SelfUser, ApiError> {
        self.get("/auth/me").await
    }

    pub async fn update_profile(&self, input: &UpdateProfileInput) -> Result<SelfUser, ApiError> {
        self.patch("/auth/me", input).await
    }


    pub async fn list_servers(&self) -> Result<Vec<Server>, ApiError> {
        self.get("/servers").await
    }

    pub async fn get_server_detail(&self, server_id: &str) -> Result<ServerDetail, ApiError> {
        self.get(&format!("/servers/{server_id}")).await
    }

    pub async fn create_server(&self, name: &str) -> Result<Server, ApiError> {
        self.post("/servers", &json!({ "name": name.trim() })).await
    }

    pub async fn create_channel(
        &self,
        server_id: &str,
        name: &str,
        kind: &str,
        topic: Option<&str>,
    ) -> Result<Channel, ApiError> {
        self.create_channel_with_parent(server_id, name, kind, topic, None)
            .await
    }

    #[allow(dead_code)]
    pub async fn create_channel_with_parent(
        &self,
        server_id: &str,
        name: &str,
        kind: &str,
        topic: Option<&str>,
        parent_category_id: Option<&str>,
    ) -> Result<Channel, ApiError> {
        let mut body = json!({
            "name": name.trim(),
            "type": kind,
        });
        if let Some(t) = topic.map(str::trim).filter(|s| !s.is_empty()) {
            body["topic"] = json!(t);
        }
        if let Some(parent) = parent_category_id.map(str::trim).filter(|s| !s.is_empty()) {
            body["parentCategoryId"] = json!(parent);
        }
        self.post(&format!("/servers/{server_id}/channels"), &body)
            .await
    }

    #[allow(dead_code)]
    pub async fn update_channel(
        &self,
        channel_id: &str,
        name: Option<&str>,
        topic: Option<&str>,
    ) -> Result<Channel, ApiError> {
        let mut body = json!({});
        if let Some(n) = name.map(str::trim).filter(|s| !s.is_empty()) {
            body["name"] = json!(n);
        }
        if let Some(t) = topic {
            let trimmed = t.trim();
            body["topic"] = if trimmed.is_empty() {
                serde_json::Value::Null
            } else {
                json!(trimmed)
            };
        }
        self.patch(&format!("/channels/{channel_id}"), &body).await
    }

    #[allow(dead_code)]
    pub async fn delete_channel(&self, channel_id: &str) -> Result<(), ApiError> {
        self.delete_empty(&format!("/channels/{channel_id}")).await
    }

    pub async fn create_invite(
        &self,
        server_id: &str,
        expires_in_seconds: Option<i64>,
        max_uses: Option<i32>,
    ) -> Result<Invite, ApiError> {
        let mut body = json!({});
        if let Some(exp) = expires_in_seconds {
            body["expiresInSeconds"] = json!(exp);
        }
        if let Some(max) = max_uses {
            body["maxUses"] = json!(max);
        }
        self.post(&format!("/servers/{server_id}/invites"), &body)
            .await
    }

    pub async fn join_invite(&self, raw_code: &str) -> Result<Server, ApiError> {
        let code = normalize_invite_code(raw_code);
        self.post(&format!("/invites/{code}"), &json!({})).await
    }

    pub async fn get_community_tag(&self, server_id: &str) -> Result<CommunityTagPreview, ApiError> {
        self.get(&format!("/servers/{server_id}/community-tag")).await
    }

    pub async fn join_community_tag(&self, server_id: &str) -> Result<Server, ApiError> {
        let val: serde_json::Value = self
            .post(&format!("/servers/{server_id}/community-tag/join"), &json!({}))
            .await?;
        if let Some(srv) = val.get("server") {
            return Ok(serde_json::from_value(srv.clone())?);
        }
        Ok(serde_json::from_value(val)?)
    }

    #[allow(dead_code)]
    pub async fn create_role(
        &self,
        server_id: &str,
        name: &str,
        color: Option<&str>,
    ) -> Result<Role, ApiError> {
        let parsed_color = color.and_then(parse_hex_color);
        let input = RoleCreateInput {
            name: name.trim().to_string(),
            color: parsed_color,
            ..Default::default()
        };
        self.create_role_with_input(server_id, &input).await
    }

    #[allow(dead_code)]
    pub async fn create_role_with_input(
        &self,
        server_id: &str,
        input: &RoleCreateInput,
    ) -> Result<Role, ApiError> {
        self.post(&format!("/servers/{server_id}/roles"), input)
            .await
    }

    pub async fn update_role(
        &self,
        server_id: &str,
        role_id: &str,
        permissions: Option<&str>,
        icon: Option<Option<&str>>,
    ) -> Result<Role, ApiError> {
        let input = RoleUpdateInput {
            permissions: permissions.map(str::to_string),
            icon: icon.map(|ic| {
                ic.map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            }),
            ..Default::default()
        };
        self.update_role_full(server_id, role_id, &input).await
    }

    #[allow(dead_code)]
    pub async fn update_role_full(
        &self,
        server_id: &str,
        role_id: &str,
        input: &RoleUpdateInput,
    ) -> Result<Role, ApiError> {
        self.patch(&format!("/servers/{server_id}/roles/{role_id}"), input)
            .await
    }

    #[allow(dead_code)]
    pub async fn delete_role(&self, server_id: &str, role_id: &str) -> Result<(), ApiError> {
        self.delete_empty(&format!("/servers/{server_id}/roles/{role_id}"))
            .await
    }

    pub async fn list_channel_permissions(
        &self,
        channel_id: &str,
    ) -> Result<Vec<ChannelOverwrite>, ApiError> {
        self.get(&format!("/channels/{channel_id}/permissions")).await
    }

    pub async fn put_channel_permission(
        &self,
        channel_id: &str,
        target_id: &str,
        kind: &str,
        allow: &str,
        deny: &str,
    ) -> Result<ChannelOverwrite, ApiError> {
        let body = json!({
            "type": kind,
            "allow": allow,
            "deny": deny,
        });
        self.put(&format!("/channels/{channel_id}/permissions/{target_id}"), &body)
            .await
    }

    pub async fn get_messages(
        &self,
        channel_id: &str,
        before: Option<&str>,
    ) -> Result<Page<Message>, ApiError> {
        let path = match before {
            Some(cursor) => format!("/channels/{channel_id}/messages?limit=50&before={cursor}"),
            None => format!("/channels/{channel_id}/messages?limit=50"),
        };
        self.get(&path).await
    }

    pub async fn search_messages(
        &self,
        server_id: &str,
        query: &str,
        channel_id: Option<&str>,
    ) -> Result<Page<Message>, ApiError> {
        let mut url = Url::parse(&format!("http://localhost/servers/{server_id}/search"))?;
        {
            let mut pairs = url.query_pairs_mut();
            pairs.append_pair("q", query.trim());
            pairs.append_pair("limit", "25");
            if let Some(cid) = channel_id {
                pairs.append_pair("channelId", cid);
            }
        }
        let path = format!(
            "{}?{}",
            url.path(),
            url.query().unwrap_or_default()
        );
        self.get(&path).await
    }

    pub async fn get_unreads(&self) -> Result<Vec<UnreadEntry>, ApiError> {
        self.get("/me/unreads").await
    }

    pub async fn mark_read(&self, channel_id: &str) -> Result<(), ApiError> {
        let _: serde_json::Value = self
            .post(&format!("/channels/{channel_id}/read"), &json!({}))
            .await?;
        Ok(())
    }

    // dms

    pub async fn list_conversations(&self) -> Result<Vec<Conversation>, ApiError> {
        self.get("/dms").await
    }

    pub async fn create_dm(&self, user_ids: &[String]) -> Result<Conversation, ApiError> {
        self.post("/dms", &json!({ "userIds": user_ids })).await
    }

    pub async fn add_dm_participants(
        &self,
        channel_id: &str,
        user_ids: &[String],
    ) -> Result<Conversation, ApiError> {
        self.post(
            &format!("/dms/{channel_id}/participants"),
            &json!({ "userIds": user_ids }),
        )
        .await
    }

    pub async fn leave_dm(&self, channel_id: &str) -> Result<(), ApiError> {
        self.delete_empty(&format!("/dms/{channel_id}")).await
    }

    // friends

    pub async fn list_friends(&self) -> Result<Vec<Friend>, ApiError> {
        self.get("/friends").await
    }

    pub async fn list_friend_requests(&self) -> Result<FriendRequests, ApiError> {
        self.get("/friends/requests").await
    }

    pub async fn send_friend_request(&self, username: &str) -> Result<serde_json::Value, ApiError> {
        self.post("/friends/requests", &json!({ "username": username.trim() }))
            .await
    }

    pub async fn accept_friend_request(&self, request_id: &str) -> Result<Friend, ApiError> {
        self.post(&format!("/friends/requests/{request_id}/accept"), &json!({}))
            .await
    }

    pub async fn remove_friend_request(&self, request_id: &str) -> Result<(), ApiError> {
        self.delete_empty(&format!("/friends/requests/{request_id}"))
            .await
    }

    pub async fn remove_friend(&self, user_id: &str) -> Result<(), ApiError> {
        self.delete_empty(&format!("/friends/{user_id}")).await
    }

    pub async fn list_oauth_providers(&self) -> Result<Vec<OAuthProviderInfo>, ApiError> {
        let val: serde_json::Value = self.get("/auth/oauth/providers").await?;
        if let Some(arr) = val.get("providers") {
            return Ok(serde_json::from_value(arr.clone())?);
        }
        Ok(serde_json::from_value(val)?)
    }

    pub async fn start_desktop_oauth(&self, provider: &str) -> Result<DesktopOAuthStart, ApiError> {
        let p = provider.trim().to_ascii_lowercase();
        let body = json!({ "provider": p });
        match self.post("/auth/oauth/desktop/start", &body).await {
            Ok(start) => Ok(start),
            Err(ApiError::Http { status: 404, .. }) => {
                self.post(&format!("/auth/oauth/{p}/desktop"), &json!({}))
                    .await
            }
            Err(err) => Err(err),
        }
    }

    pub async fn poll_desktop_oauth(&self, state: &str) -> Result<DesktopOAuthPoll, ApiError> {
        let encoded: String = url::form_urlencoded::byte_serialize(state.as_bytes()).collect();
        let val: serde_json::Value = match self
            .get(&format!("/auth/oauth/desktop/poll?state={encoded}"))
            .await
        {
            Ok(v) => v,
            Err(ApiError::Http { status: 404, .. }) => {
                self.get(&format!("/auth/oauth/desktop/{encoded}")).await?
            }
            Err(err) => return Err(err),
        };
        let mut poll: DesktopOAuthPoll = serde_json::from_value(val.clone())?;
        if poll.access_token.is_none() {
            poll.access_token = val
                .get("tokens")
                .and_then(|t| t.get("accessToken"))
                .and_then(|s| s.as_str())
                .map(str::to_string);
        }
        if poll.status == "approved" {
            if let Some(token) = poll.access_token.clone() {
                self.set_access_token(Some(token));
            }
        }
        Ok(poll)
    }

    pub async fn verify_oauth_2fa(&self, token: &str, code: &str) -> Result<AuthResult, ApiError> {
        let body = json!({
            "token": token.trim(),
            "code": code.trim(),
        });
        let result: AuthResult = self.post("/auth/oauth/2fa", &body).await?;
        self.set_access_token(Some(result.tokens.access_token.clone()));
        Ok(result)
    }

    pub async fn request_mobile_approval(
        &self,
        identifier: Option<&str>,
        password: Option<&str>,
        oauth2fa: Option<&str>,
    ) -> Result<MobileApprovalStart, ApiError> {
        let mut body = json!({
            "deviceLabel": "OrangChat Desktop",
        });
        if let Some(id) = identifier.map(str::trim).filter(|s| !s.is_empty()) {
            body["identifier"] = json!(id);
            body["email"] = json!(id);
        }
        if let Some(pw) = password.filter(|s| !s.is_empty()) {
            body["password"] = json!(pw);
        }
        if let Some(tok) = oauth2fa.map(str::trim).filter(|s| !s.is_empty()) {
            body["oauth2fa"] = json!(tok);
            body["token"] = json!(tok);
        }
        self.post("/auth/2fa/approval/request", &body).await
    }

    pub async fn poll_mobile_approval(
        &self,
        approval_id: &str,
        poll_token: &str,
    ) -> Result<MobileApprovalStatus, ApiError> {
        let encoded_id: String =
            url::form_urlencoded::byte_serialize(approval_id.as_bytes()).collect();
        let encoded_tok: String =
            url::form_urlencoded::byte_serialize(poll_token.as_bytes()).collect();
        let val: serde_json::Value = self
            .get(&format!(
                "/auth/2fa/approval/{encoded_id}/status?pollToken={encoded_tok}"
            ))
            .await?;
        let mut status: MobileApprovalStatus = serde_json::from_value(val.clone())?;
        if status.access_token.is_none() {
            status.access_token = val
                .get("tokens")
                .and_then(|t| t.get("accessToken"))
                .and_then(|s| s.as_str())
                .map(str::to_string);
        }
        if status.status == "approved" {
            if let Some(token) = status.access_token.clone() {
                self.set_access_token(Some(token));
            }
        }
        Ok(status)
    }

    #[allow(dead_code)]
    pub async fn convert_instadownload(
        &self,
        url: &str,
        channel_id: Option<&str>,
    ) -> Result<InstaDownloadResponse, ApiError> {
        let mut body = json!({ "url": url.trim() });
        if let Some(cid) = channel_id.filter(|s| !s.trim().is_empty()) {
            body["channelId"] = json!(cid);
        }
        self.post("/integrations/instadownload", &body).await
    }

    #[allow(dead_code)]
    pub async fn list_server_invites(&self, server_id: &str) -> Result<Vec<Invite>, ApiError> {
        self.get(&format!("/servers/{server_id}/invites")).await
    }

    #[allow(dead_code)]
    pub async fn create_server_invite(
        &self,
        server_id: &str,
        expires_in_seconds: Option<i64>,
        max_uses: Option<i32>,
    ) -> Result<Invite, ApiError> {
        self.create_invite(server_id, expires_in_seconds, max_uses)
            .await
    }

    #[allow(dead_code)]
    pub async fn delete_server_invite(&self, server_id: &str, code: &str) -> Result<(), ApiError> {
        self.delete_empty(&format!("/servers/{server_id}/invites/{code}"))
            .await
    }

    #[allow(dead_code)]
    pub async fn list_server_bans(&self, server_id: &str) -> Result<Vec<ServerBan>, ApiError> {
        self.get(&format!("/servers/{server_id}/bans")).await
    }

    #[allow(dead_code)]
    pub async fn ban_member(
        &self,
        server_id: &str,
        user_id: &str,
        reason: Option<&str>,
    ) -> Result<(), ApiError> {
        let mut body = json!({});
        if let Some(r) = reason.map(str::trim).filter(|s| !s.is_empty()) {
            body["reason"] = json!(r);
        }
        let _ = self
            .request_raw(
                Method::POST,
                &format!("/servers/{server_id}/bans/{user_id}"),
                Some(&body),
                true,
            )
            .await?;
        Ok(())
    }

    #[allow(dead_code)]
    pub async fn unban_member(&self, server_id: &str, user_id: &str) -> Result<(), ApiError> {
        self.delete_empty(&format!("/servers/{server_id}/bans/{user_id}"))
            .await
    }

    #[allow(dead_code)]
    pub async fn list_all_emojis(&self) -> Result<Vec<ServerEmoji>, ApiError> {
        self.get("/emojis").await
    }

    #[allow(dead_code)]
    pub async fn list_server_emojis(&self, server_id: &str) -> Result<Vec<ServerEmoji>, ApiError> {
        self.get(&format!("/servers/{server_id}/emojis")).await
    }

    #[allow(dead_code)]
    pub async fn delete_server_emoji(&self, server_id: &str, emoji_id: &str) -> Result<(), ApiError> {
        self.delete_empty(&format!("/servers/{server_id}/emojis/{emoji_id}"))
            .await
    }

    #[allow(dead_code)]
    pub async fn list_all_sounds(&self) -> Result<Vec<ServerSound>, ApiError> {
        let items: Vec<ServerSound> = self.get("/sounds").await?;
        Ok(items.into_iter().map(ServerSound::normalize).collect())
    }

    #[allow(dead_code)]
    pub async fn list_server_sounds(&self, server_id: &str) -> Result<Vec<ServerSound>, ApiError> {
        let items: Vec<ServerSound> = self.get(&format!("/servers/{server_id}/sounds")).await?;
        Ok(items.into_iter().map(ServerSound::normalize).collect())
    }

    #[allow(dead_code)]
    pub async fn update_server_sound(
        &self,
        server_id: &str,
        sound_id: &str,
        name: Option<&str>,
        volume: Option<f32>,
    ) -> Result<ServerSound, ApiError> {
        let mut body = json!({});
        if let Some(n) = name.map(str::trim).filter(|s| !s.is_empty()) {
            body["name"] = json!(n);
        }
        if let Some(v) = volume {
            body["volume"] = json!(v.clamp(0.0, 1.0));
        }
        let sound: ServerSound = self
            .patch(&format!("/servers/{server_id}/sounds/{sound_id}"), &body)
            .await?;
        Ok(sound.normalize())
    }

    #[allow(dead_code)]
    pub async fn delete_server_sound(&self, server_id: &str, sound_id: &str) -> Result<(), ApiError> {
        self.delete_empty(&format!("/servers/{server_id}/sounds/{sound_id}"))
            .await
    }

    #[allow(dead_code)]
    pub async fn list_audit_logs(
        &self,
        server_id: &str,
        limit: Option<u32>,
        action: Option<&str>,
    ) -> Result<Page<AuditLogEntry>, ApiError> {
        self.list_audit_logs_paged(server_id, limit, action, None)
            .await
    }

    #[allow(dead_code)]
    pub async fn list_audit_logs_paged(
        &self,
        server_id: &str,
        limit: Option<u32>,
        action: Option<&str>,
        offset: Option<u32>,
    ) -> Result<Page<AuditLogEntry>, ApiError> {
        let mut url = Url::parse(&format!("http://localhost/servers/{server_id}/audit-log"))?;
        {
            let mut pairs = url.query_pairs_mut();
            pairs.append_pair("limit", &limit.unwrap_or(50).to_string());
            if let Some(act) = action.map(str::trim).filter(|s| !s.is_empty()) {
                pairs.append_pair("action", act);
            }
            if let Some(off) = offset {
                pairs.append_pair("offset", &off.to_string());
            }
        }
        let path = format!("{}?{}", url.path(), url.query().unwrap_or_default());
        self.get(&path).await
    }

    #[allow(dead_code)]
    pub async fn update_server_community_tag(
        &self,
        server_id: &str,
        tag: Option<&str>,
        icon: Option<&str>,
        color: Option<u32>,
    ) -> Result<Server, ApiError> {
        let body = json!({
            "communityTag": tag.map(str::trim).filter(|s| !s.is_empty()),
            "communityTagIcon": icon.map(str::trim).filter(|s| !s.is_empty()),
            "communityTagColor": color,
        });
        self.patch(&format!("/servers/{server_id}"), &body).await
    }

    #[allow(dead_code)]
    pub async fn update_server_overview(
        &self,
        server_id: &str,
        name: Option<&str>,
        description: Option<Option<&str>>,
    ) -> Result<Server, ApiError> {
        let input = ServerUpdateInput {
            name: name.map(str::trim).filter(|s| !s.is_empty()).map(str::to_string),
            description: description.map(|d| d.map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)),
            ..Default::default()
        };
        self.update_server(server_id, &input).await
    }

    #[allow(dead_code)]
    pub async fn update_server(
        &self,
        server_id: &str,
        input: &ServerUpdateInput,
    ) -> Result<Server, ApiError> {
        self.patch(&format!("/servers/{server_id}"), input).await
    }

    #[allow(dead_code)]
    pub async fn list_channel_pins(&self, channel_id: &str) -> Result<Vec<Message>, ApiError> {
        self.get(&format!("/channels/{channel_id}/pins")).await
    }

    #[allow(dead_code)]
    pub async fn pin_message(&self, channel_id: &str, message_id: &str) -> Result<(), ApiError> {
        let _ = self
            .request_raw(
                Method::PUT,
                &format!("/channels/{channel_id}/pins/{message_id}"),
                Some(&json!({})),
                true,
            )
            .await?;
        Ok(())
    }

    #[allow(dead_code)]
    pub async fn unpin_message(&self, channel_id: &str, message_id: &str) -> Result<(), ApiError> {
        self.delete_empty(&format!("/channels/{channel_id}/pins/{message_id}"))
            .await
    }

    #[allow(dead_code)]
    pub async fn search_channel_messages(
        &self,
        server_id: &str,
        channel_id: &str,
        query: &str,
    ) -> Result<Page<Message>, ApiError> {
        self.search_messages(server_id, query, Some(channel_id))
            .await
    }

    #[allow(dead_code)]
    pub async fn get_totp_status(&self) -> Result<TotpStatus, ApiError> {
        self.get("/security/2fa").await
    }

    #[allow(dead_code)]
    pub async fn setup_totp(&self, password: Option<&str>) -> Result<TotpSetup, ApiError> {
        let mut body = json!({});
        if let Some(pw) = password.filter(|s| !s.is_empty()) {
            body["password"] = json!(pw);
        }
        self.post("/security/2fa/setup", &body).await
    }

    #[allow(dead_code)]
    pub async fn enable_totp(&self, code: &str) -> Result<TotpEnableResult, ApiError> {
        self.post("/security/2fa/enable", &json!({ "code": code.trim() }))
            .await
    }

    #[allow(dead_code)]
    pub async fn disable_totp(
        &self,
        password: Option<&str>,
        code: &str,
    ) -> Result<(), ApiError> {
        let mut body = json!({ "code": code.trim() });
        if let Some(pw) = password.filter(|s| !s.is_empty()) {
            body["password"] = json!(pw);
        }
        let _: serde_json::Value = self.post("/security/2fa/disable", &body).await?;
        Ok(())
    }

    #[allow(dead_code)]
    pub async fn regenerate_backup_codes(
        &self,
        password: Option<&str>,
        code: &str,
    ) -> Result<Vec<String>, ApiError> {
        let mut body = json!({ "code": code.trim() });
        if let Some(pw) = password.filter(|s| !s.is_empty()) {
            body["password"] = json!(pw);
        }
        let val: serde_json::Value = self.post("/security/2fa/backup-codes", &body).await?;
        let codes = val
            .get("backupCodes")
            .cloned()
            .unwrap_or(serde_json::Value::Array(vec![]));
        Ok(serde_json::from_value(codes)?)
    }

    #[allow(dead_code)]
    pub async fn list_sessions(&self) -> Result<Vec<AuthSession>, ApiError> {
        let val: serde_json::Value = self.get("/auth/sessions").await?;
        if let Some(arr) = val.get("sessions") {
            return Ok(serde_json::from_value(arr.clone())?);
        }
        Ok(serde_json::from_value(val)?)
    }

    #[allow(dead_code)]
    pub async fn revoke_session(&self, session_id: &str) -> Result<(), ApiError> {
        self.delete_empty(&format!("/auth/sessions/{session_id}"))
            .await
    }

    #[allow(dead_code)]
    pub async fn revoke_other_sessions(&self) -> Result<u64, ApiError> {
        let res = self
            .request_raw::<()>(Method::DELETE, "/auth/sessions", None, true)
            .await?;
        let val: serde_json::Value = res.json().await.unwrap_or_else(|_| json!({}));
        Ok(val.get("revoked").and_then(|v| v.as_u64()).unwrap_or(0))
    }

    #[allow(dead_code)]
    pub async fn e2ee_my_devices(&self, since: Option<i64>) -> Result<E2eeDeviceList, ApiError> {
        let path = match since {
            Some(s) => format!("/e2ee/devices?since={s}"),
            None => "/e2ee/devices".to_string(),
        };
        self.get(&path).await
    }

    #[allow(dead_code)]
    pub async fn e2ee_peer_devices(
        &self,
        user_id: &str,
        since: Option<i64>,
    ) -> Result<E2eeDeviceList, ApiError> {
        let path = match since {
            Some(s) => format!("/e2ee/users/{user_id}/devices?since={s}"),
            None => format!("/e2ee/users/{user_id}/devices"),
        };
        self.get(&path).await
    }

    #[allow(dead_code)]
    pub async fn e2ee_enroll_genesis(
        &self,
        body: &E2eeEnrollGenesisBody,
    ) -> Result<E2eeDevice, ApiError> {
        self.post("/e2ee/devices/genesis", body).await
    }

    #[allow(dead_code)]
    pub async fn e2ee_add_device(&self, body: &E2eeAddDeviceBody) -> Result<E2eeDevice, ApiError> {
        self.post("/e2ee/devices", body).await
    }

    #[allow(dead_code)]
    pub async fn e2ee_revoke_device(
        &self,
        body: &E2eeRevokeDeviceBody,
    ) -> Result<E2eeDevice, ApiError> {
        self.post("/e2ee/devices/revoke", body).await
    }

    #[allow(dead_code)]
    pub async fn e2ee_mark_seen(&self, device_id: &str) -> Result<(), ApiError> {
        let _: serde_json::Value = self
            .post(&format!("/e2ee/devices/{device_id}/seen"), &json!({}))
            .await?;
        Ok(())
    }

    #[allow(dead_code)]
    pub async fn e2ee_channel_state(&self, channel_id: &str) -> Result<E2eeChannelState, ApiError> {
        self.get(&format!("/e2ee/channels/{channel_id}/state"))
            .await
    }

    #[allow(dead_code)]
    pub async fn e2ee_mint_epoch(
        &self,
        channel_id: &str,
        body: &E2eeMintEpochBody,
    ) -> Result<E2eeEpoch, ApiError> {
        self.post(&format!("/e2ee/channels/{channel_id}/epochs"), body)
            .await
    }

    #[allow(dead_code)]
    pub async fn e2ee_epoch_keys(
        &self,
        channel_id: &str,
        device_id: &str,
        epoch: Option<i32>,
    ) -> Result<E2eeEpochKeysResponse, ApiError> {
        let encoded_id: String =
            url::form_urlencoded::byte_serialize(device_id.as_bytes()).collect();
        let path = match epoch {
            Some(since) => {
                format!("/e2ee/channels/{channel_id}/keys?deviceId={encoded_id}&since={since}")
            }
            None => format!("/e2ee/channels/{channel_id}/keys?deviceId={encoded_id}"),
        };
        self.get(&path).await
    }

    #[allow(dead_code)]
    pub async fn e2ee_create_transfer(&self) -> Result<E2eeTransferStart, ApiError> {
        self.post("/e2ee/transfers", &json!({})).await
    }

    #[allow(dead_code)]
    pub async fn e2ee_store_transfer_blob(
        &self,
        transfer_id: &str,
        slot: &str,
        blob: &str,
    ) -> Result<E2eeTransferBlobPutResponse, ApiError> {
        self.post(
            &format!("/e2ee/transfers/{transfer_id}/blob"),
            &json!({ "blob": blob, "slot": slot }),
        )
        .await
    }

    #[allow(dead_code)]
    pub async fn e2ee_fetch_transfer_blob(
        &self,
        transfer_id: &str,
        slot: &str,
    ) -> Result<E2eeTransferBlobResponse, ApiError> {
        let encoded_slot: String = url::form_urlencoded::byte_serialize(slot.as_bytes()).collect();
        self.get(&format!(
            "/e2ee/transfers/{transfer_id}/blob?slot={encoded_slot}"
        ))
        .await
    }

    #[allow(dead_code)]
    pub async fn e2ee_transfer_grant(
        &self,
        body: &E2eeTransferGrantBody,
    ) -> Result<E2eeTransferGrant, ApiError> {
        self.post("/e2ee/transfer-grant", body).await
    }

    #[allow(dead_code)]
    pub async fn e2ee_request_transfer_email_code(
        &self,
    ) -> Result<E2eeEmailCodeResponse, ApiError> {
        self.post("/e2ee/transfer-grant/email-code", &json!({}))
            .await
    }

    #[allow(dead_code)]
    pub async fn e2ee_key_deletion_status(&self) -> Result<E2eeKeyDeletionStatus, ApiError> {
        self.get("/e2ee/keys/deletion").await
    }

    #[allow(dead_code)]
    pub async fn send_encrypted_message(
        &self,
        channel_id: &str,
        ciphertext: &str,
        enc_epoch: i32,
        enc_version: i32,
        reply_to_id: Option<&str>,
        attachment_ids: &[String],
    ) -> Result<Message, ApiError> {
        let mut body = json!({
            "content": "",
            "ciphertext": ciphertext,
            "encEpoch": enc_epoch,
            "encVersion": enc_version,
            "attachmentIds": attachment_ids,
        });
        if let Some(reply_id) = reply_to_id.filter(|s| !s.trim().is_empty()) {
            body["replyToId"] = json!(reply_id);
        }
        self.post(&format!("/channels/{channel_id}/messages"), &body)
            .await
    }

    #[allow(dead_code)]
    pub async fn send_message_with_attachments(
        &self,
        channel_id: &str,
        content: &str,
        reply_to_id: Option<&str>,
        attachment_ids: &[String],
    ) -> Result<Message, ApiError> {
        let mut body = json!({
            "content": content,
            "attachmentIds": attachment_ids,
        });
        if let Some(reply_id) = reply_to_id.filter(|s| !s.trim().is_empty()) {
            body["replyToId"] = json!(reply_id);
        }
        self.post(&format!("/channels/{channel_id}/messages"), &body)
            .await
    }

    // media uploads

    #[allow(dead_code)]
    pub async fn upload_image(
        &self,
        kind: &str,
        filename: &str,
        bytes: Vec<u8>,
        content_type: &str,
    ) -> Result<String, ApiError> {
        let encoded_kind: String =
            url::form_urlencoded::byte_serialize(kind.trim().as_bytes()).collect();
        let url = format!("{}/api/uploads/image?kind={encoded_kind}", self.base_url());
        for attempt in 0..2 {
            let mut part = reqwest::multipart::Part::bytes(bytes.clone())
                .file_name(filename.to_string());
            if !content_type.trim().is_empty() {
                if let Ok(typed) = part.mime_str(content_type) {
                    part = typed;
                } else {
                    part = reqwest::multipart::Part::bytes(bytes.clone())
                        .file_name(filename.to_string());
                }
            }
            let form = reqwest::multipart::Form::new().part("file", part);
            let mut req = self
                .http
                .post(&url)
                .header("X-Client-Platform", "desktop")
                .header("X-Client-Version", env!("CARGO_PKG_VERSION"))
                .multipart(form);
            if let Some(token) = self.access_token() {
                req = req.header(AUTHORIZATION, format!("Bearer {token}"));
            }
            let res = req.send().await?;
            self.capture_set_cookies(res.headers());
            if res.status() == StatusCode::UNAUTHORIZED
                && attempt == 0
                && self.refresh_token_only().await.is_ok()
            {
                continue;
            }
            if !res.status().is_success() {
                let status = res.status().as_u16();
                let fallback = res
                    .status()
                    .canonical_reason()
                    .unwrap_or("Image upload failed")
                    .to_string();
                let text = res.text().await.unwrap_or_default();
                let message = serde_json::from_str::<serde_json::Value>(&text)
                    .ok()
                    .and_then(|v| {
                        v.get("message")
                            .or_else(|| v.get("error"))
                            .and_then(|s| s.as_str())
                            .map(str::to_string)
                    })
                    .unwrap_or(if text.is_empty() { fallback } else { text });
                return Err(ApiError::Http {
                    status,
                    message,
                    code: None,
                });
            }
            let val: serde_json::Value = res.json().await?;
            let uploaded_url = val
                .get("url")
                .and_then(|v| v.as_str())
                .map(str::to_string)
                .ok_or_else(|| ApiError::Http {
                    status: 500,
                    message: "Missing url in upload response".into(),
                    code: None,
                })?;
            return Ok(uploaded_url);
        }
        Err(ApiError::Http {
            status: 401,
            message: "Image upload unauthorized".into(),
            code: None,
        })
    }

    #[allow(dead_code)]
    pub async fn upload_attachment(
        &self,
        filename: &str,
        bytes: Vec<u8>,
        content_type: &str,
        duration: Option<f64>,
    ) -> Result<Attachment, ApiError> {
        let url = format!("{}/api/uploads/attachment", self.base_url());
        for attempt in 0..2 {
            let mut part = reqwest::multipart::Part::bytes(bytes.clone())
                .file_name(filename.to_string());
            if !content_type.trim().is_empty() {
                if let Ok(typed) = part.mime_str(content_type) {
                    part = typed;
                } else {
                    part = reqwest::multipart::Part::bytes(bytes.clone())
                        .file_name(filename.to_string());
                }
            }
            let mut form = reqwest::multipart::Form::new().part("file", part);
            if let Some(secs) = duration.filter(|d| d.is_finite() && *d > 0.0) {
                form = form.text("duration", format!("{secs:.2}"));
            }
            let mut req = self
                .http
                .post(&url)
                .header("X-Client-Platform", "desktop")
                .header("X-Client-Version", env!("CARGO_PKG_VERSION"))
                .multipart(form);
            if let Some(token) = self.access_token() {
                req = req.header(AUTHORIZATION, format!("Bearer {token}"));
            }
            let res = req.send().await?;
            self.capture_set_cookies(res.headers());
            if res.status() == StatusCode::UNAUTHORIZED
                && attempt == 0
                && self.refresh_token_only().await.is_ok()
            {
                continue;
            }
            if !res.status().is_success() {
                let status = res.status().as_u16();
                let fallback = res
                    .status()
                    .canonical_reason()
                    .unwrap_or("Attachment upload failed")
                    .to_string();
                let text = res.text().await.unwrap_or_default();
                let message = serde_json::from_str::<serde_json::Value>(&text)
                    .ok()
                    .and_then(|v| {
                        v.get("message")
                            .or_else(|| v.get("error"))
                            .and_then(|s| s.as_str())
                            .map(str::to_string)
                    })
                    .unwrap_or(if text.is_empty() { fallback } else { text });
                return Err(ApiError::Http {
                    status,
                    message,
                    code: None,
                });
            }
            return Ok(res.json::<Attachment>().await?);
        }
        Err(ApiError::Http {
            status: 401,
            message: "Attachment upload unauthorized".into(),
            code: None,
        })
    }


    #[allow(dead_code)]
    pub async fn get_user_profile(&self, user_id: &str) -> Result<UserProfile, ApiError> {
        match self.get::<UserProfile>(&format!("/users/{user_id}/profile")).await {
            Ok(profile) => Ok(profile),
            Err(ApiError::Http { status: 404, .. }) => {
                let user: User = self.get(&format!("/users/{user_id}")).await?;
                Ok(UserProfile {
                    user,
                    ..Default::default()
                })
            }
            Err(err) => Err(err),
        }
    }

    #[allow(dead_code)]
    pub async fn list_blocked_users(&self) -> Result<Vec<User>, ApiError> {
        let val: serde_json::Value = self.get("/users/blocks").await?;
        if let Some(items) = val.get("items") {
            return Ok(serde_json::from_value(items.clone())?);
        }
        Ok(serde_json::from_value(val)?)
    }

    #[allow(dead_code)]
    pub async fn block_user(&self, user_id: &str) -> Result<(), ApiError> {
        let _: serde_json::Value = self
            .post(&format!("/users/{user_id}/block"), &json!({}))
            .await?;
        Ok(())
    }

    #[allow(dead_code)]
    pub async fn unblock_user(&self, user_id: &str) -> Result<(), ApiError> {
        self.delete_empty(&format!("/users/{user_id}/block")).await
    }

    // connections

    #[allow(dead_code)]
    pub async fn list_connections(&self) -> Result<Vec<ConnectionItem>, ApiError> {
        let val: serde_json::Value = self.get("/connections").await?;
        if let Some(items) = val.get("items") {
            return Ok(serde_json::from_value(items.clone())?);
        }
        Ok(serde_json::from_value(val)?)
    }

    #[allow(dead_code)]
    pub async fn list_user_connections(&self, user_id: &str) -> Result<Vec<ConnectionItem>, ApiError> {
        let val: serde_json::Value = self.get(&format!("/users/{user_id}/connections")).await?;
        if let Some(items) = val.get("items") {
            return Ok(serde_json::from_value(items.clone())?);
        }
        Ok(serde_json::from_value(val)?)
    }

    #[allow(dead_code)]
    pub async fn list_connection_providers(&self) -> Result<Vec<ConnectionProvider>, ApiError> {
        let val: serde_json::Value = self.get("/connections/providers").await?;
        if let Some(items) = val.get("items") {
            return Ok(serde_json::from_value(items.clone())?);
        }
        Ok(serde_json::from_value(val)?)
    }

    #[allow(dead_code)]
    pub async fn authorize_connection(&self, provider: &str) -> Result<String, ApiError> {
        let encoded: String =
            url::form_urlencoded::byte_serialize(provider.trim().as_bytes()).collect();
        let val: serde_json::Value = self
            .post(&format!("/connections/{encoded}/authorize"), &json!({}))
            .await?;
        val.get("url")
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .ok_or_else(|| ApiError::Http {
                status: 500,
                message: "Missing authorization URL".into(),
                code: None,
            })
    }

    #[allow(dead_code)]
    pub async fn add_custom_connection(
        &self,
        name: &str,
        url: &str,
    ) -> Result<ConnectionItem, ApiError> {
        self.post(
            "/connections/custom",
            &json!({ "name": name.trim(), "url": url.trim() }),
        )
        .await
    }

    #[allow(dead_code)]
    pub async fn update_connection_visibility(
        &self,
        id: &str,
        visible: bool,
    ) -> Result<ConnectionItem, ApiError> {
        self.patch(&format!("/connections/{id}"), &json!({ "visible": visible }))
            .await
    }

    #[allow(dead_code)]
    pub async fn delete_connection(&self, id: &str) -> Result<(), ApiError> {
        self.delete_empty(&format!("/connections/{id}")).await
    }

    // voice

    #[allow(dead_code)]
    pub async fn get_voice_states(&self, channel_id: &str) -> Result<Vec<VoiceState>, ApiError> {
        self.get(&format!("/channels/{channel_id}/voice")).await
    }


    #[allow(dead_code)]
    pub async fn search_gifs(
        &self,
        query: &str,
        api_key: Option<&str>,
    ) -> Result<Vec<GifItem>, ApiError> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return self.trending_gifs(api_key).await;
        }
        self.fetch_gifs(Some(trimmed), api_key).await
    }

    #[allow(dead_code)]
    pub async fn trending_gifs(&self, api_key: Option<&str>) -> Result<Vec<GifItem>, ApiError> {
        self.fetch_gifs(None, api_key).await
    }

    async fn fetch_gifs(
        &self,
        query: Option<&str>,
        api_key: Option<&str>,
    ) -> Result<Vec<GifItem>, ApiError> {
        let resolved_key = api_key
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or_else(|| {
                std::env::var("KLIPY_API_KEY")
                    .ok()
                    .filter(|s| !s.trim().is_empty())
            })
            .or_else(|| {
                std::env::var("VITE_KLIPY_API_KEY")
                    .ok()
                    .filter(|s| !s.trim().is_empty())
            });

        if let Some(key) = resolved_key {
            let encoded_key: String =
                url::form_urlencoded::byte_serialize(key.trim().as_bytes()).collect();
            let endpoint = if query.is_some() { "search" } else { "trending" };
            let mut url = Url::parse(&format!(
                "https://api.klipy.com/api/v1/{encoded_key}/gifs/{endpoint}"
            ))?;
            {
                let mut pairs = url.query_pairs_mut();
                pairs.append_pair("page", "1");
                pairs.append_pair("per_page", "30");
                if let Some(q) = query {
                    pairs.append_pair("q", q);
                }
            }
            if let Ok(resp) = self.http.get(url).send().await {
                if resp.status().is_success() {
                    if let Ok(val) = resp.json::<serde_json::Value>().await {
                        let items = parse_klipy_gifs(&val);
                        if !items.is_empty() {
                            return Ok(items);
                        }
                    }
                }
            }
        }

        let endpoint = if query.is_some() { "search" } else { "trending" };
        let mut tenor_url = Url::parse(&format!("https://g.tenor.com/v1/{endpoint}"))?;
        {
            let mut pairs = tenor_url.query_pairs_mut();
            pairs.append_pair("key", "LIVDSRZULELA");
            pairs.append_pair("limit", "24");
            pairs.append_pair("media_filter", "minimal");
            if let Some(q) = query {
                pairs.append_pair("q", q);
            }
        }
        match self.http.get(tenor_url).send().await {
            Ok(resp) if resp.status().is_success() => {
                let val = resp.json::<serde_json::Value>().await.unwrap_or_default();
                Ok(parse_tenor_gifs(&val))
            }
            _ => Ok(Vec::new()),
        }
    }


    #[allow(dead_code)]
    pub async fn qr_start_with_e2ee(
        &self,
        ik_sig_pub: Option<&str>,
        ik_dh_pub: Option<&str>,
        device_name: Option<&str>,
        platform: Option<&str>,
    ) -> Result<QrStartResponse, ApiError> {
        let mut body = json!({});
        if let (Some(sig), Some(dh)) = (ik_sig_pub, ik_dh_pub) {
            body["ikSigPub"] = json!(sig);
            body["ikDhPub"] = json!(dh);
            if let Some(name) = device_name.map(str::trim).filter(|s| !s.is_empty()) {
                body["deviceName"] = json!(name);
            }
            if let Some(plat) = platform.map(str::trim).filter(|s| !s.is_empty()) {
                body["platform"] = json!(plat);
            }
        }
        let res = self
            .request_raw(Method::POST, "/auth/qr/start", Some(&body), false)
            .await?;
        Ok(res.json::<QrStartResponse>().await?)
    }

    #[allow(dead_code)]
    pub async fn qr_poll(&self, token: &str) -> Result<QrPollResponse, ApiError> {
        let encoded: String = url::form_urlencoded::byte_serialize(token.as_bytes()).collect();
        let res = self
            .request_raw::<()>(Method::GET, &format!("/auth/qr/poll?token={encoded}"), None, false)
            .await?;
        let parsed: QrPollResponse = res.json().await?;
        if parsed.status == "approved" {
            if let Some(sess) = &parsed.session {
                self.set_access_token(Some(sess.tokens.access_token.clone()));
            }
        }
        Ok(parsed)
    }

    #[allow(dead_code)]
    pub async fn qr_scan(&self, token: &str) -> Result<serde_json::Value, ApiError> {
        self.post("/auth/qr/scan", &json!({ "token": token.trim() }))
            .await
    }

    #[allow(dead_code)]
    pub async fn qr_approve(
        &self,
        token: &str,
        e2ee: Option<serde_json::Value>,
    ) -> Result<(), ApiError> {
        let mut body = json!({ "token": token.trim() });
        if let Some(payload) = e2ee {
            body["e2ee"] = payload;
        }
        let _: serde_json::Value = self.post("/auth/qr/approve", &body).await?;
        Ok(())
    }
}

fn parse_hex_color(raw: &str) -> Option<u32> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(hex) = trimmed.strip_prefix('#').or_else(|| trimmed.strip_prefix("0x")) {
        u32::from_str_radix(hex, 16).ok().map(|v| v & 0x00ff_ffff)
    } else if trimmed.len() == 6 && trimmed.chars().all(|c| c.is_ascii_hexdigit()) {
        u32::from_str_radix(trimmed, 16).ok().map(|v| v & 0x00ff_ffff)
    } else {
        trimmed.parse::<u32>().ok().map(|v| v & 0x00ff_ffff)
    }
}

fn parse_klipy_gifs(root: &serde_json::Value) -> Vec<GifItem> {
    let Some(arr) = root
        .get("data")
        .and_then(|d| d.get("data"))
        .and_then(|a| a.as_array())
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for raw in arr {
        if raw.get("type").and_then(|v| v.as_str()) != Some("gif") {
            continue;
        }
        let Some(slug) = raw.get("slug").and_then(|v| v.as_str()) else {
            continue;
        };
        let file = raw.get("file");
        let pick = |names: &[&str]| -> Option<(String, u32, u32)> {
            for name in names {
                if let Some(gif) = file.and_then(|f| f.get(*name)).and_then(|n| n.get("gif")) {
                    if let Some(u) = gif.get("url").and_then(|v| v.as_str()) {
                        let w = gif.get("width").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                        let h = gif.get("height").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                        return Some((u.to_string(), w, h));
                    }
                }
            }
            None
        };
        let Some((preview_url, pw, ph)) = pick(&["sm", "xs", "md", "hd"]) else {
            continue;
        };
        let Some((mut full_url, fw, fh)) = pick(&["md", "hd", "sm", "xs"]) else {
            continue;
        };
        let width = if fw > 0 { fw } else { pw.max(1) };
        let height = if fh > 0 { fh } else { ph.max(1) };
        if let Ok(mut parsed) = Url::parse(&full_url) {
            parsed
                .query_pairs_mut()
                .append_pair("ocw", &width.to_string())
                .append_pair("och", &height.to_string());
            full_url = parsed.to_string();
        }
        out.push(GifItem {
            id: slug.to_string(),
            title: raw
                .get("title")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("GIF")
                .to_string(),
            url: full_url,
            preview_url,
            width,
            height,
        });
    }
    out
}

fn parse_tenor_gifs(root: &serde_json::Value) -> Vec<GifItem> {
    let Some(arr) = root.get("results").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for raw in arr {
        let id = raw
            .get("id")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();
        let title = raw
            .get("content_description")
            .or_else(|| raw.get("title"))
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("GIF")
            .to_string();
        let media = raw
            .get("media")
            .and_then(|v| v.as_array())
            .and_then(|a| a.first());
        let pick = |key: &str| -> Option<(String, u32, u32)> {
            let entry = media.and_then(|m| m.get(key))?;
            let u = entry.get("url").and_then(|v| v.as_str())?.to_string();
            let dims = entry.get("dims").and_then(|v| v.as_array());
            let w = dims
                .and_then(|d| d.first())
                .and_then(|v| v.as_u64())
                .unwrap_or(200) as u32;
            let h = dims
                .and_then(|d| d.get(1))
                .and_then(|v| v.as_u64())
                .unwrap_or(200) as u32;
            Some((u, w, h))
        };
        let Some((url, width, height)) = pick("gif").or_else(|| pick("tinygif")) else {
            continue;
        };
        let preview_url = pick("tinygif")
            .or_else(|| pick("nanogif"))
            .map(|(u, _, _)| u)
            .unwrap_or_else(|| url.clone());
        out.push(GifItem {
            id,
            title,
            url,
            preview_url,
            width,
            height,
        });
    }
    out
}

pub fn normalize_invite_code(raw: &str) -> String {
    let trimmed = raw.trim().trim_end_matches('/');
    if let Some((_, tail)) = trimmed.rsplit_once('/') {
        tail.trim().to_string()
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::normalize_invite_code;

    #[test]
    fn normalizes_invite_urls_and_bare_codes() {
        assert_eq!(normalize_invite_code("abc123"), "abc123");
        assert_eq!(
            normalize_invite_code("https://chat.oranges.lt/invite/XYZ99/"),
            "XYZ99"
        );
    }
}