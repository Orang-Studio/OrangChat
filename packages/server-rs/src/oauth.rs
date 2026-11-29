use base64::engine::general_purpose::{URL_SAFE, URL_SAFE_NO_PAD};
use base64::Engine as _;
use jsonwebtoken::{Algorithm, EncodingKey, Header};
use serde::Serialize;
use serde_json::{json, Value};
use crate::config::Config;
use crate::error::{AppError, AppResult};
const APPLE_ISSUER: &str = "https://appleid.apple.com";
const APPLE_CLIENT_SECRET_TTL_SECS: i64 = 300;

pub struct OAuthProfile {
    pub provider: String,
    pub provider_id: String,
    pub email: Option<String>,
    pub email_verified: bool,
    pub display_name: String,
    pub avatar_url: Option<String>,
}

const PROVIDERS: [(&str, &str); 5] = [
    ("google", "Google"),
    ("discord", "Discord"),
    ("microsoft", "Microsoft"),
    ("apple", "Apple"),
    ("facebook", "Facebook"),
];

pub fn is_oauth_provider(value: &str) -> bool {
    matches!(
        value,
        "google" | "discord" | "microsoft" | "apple" | "facebook"
    )
}

fn creds<'a>(cfg: &'a Config, provider: &str) -> (Option<&'a String>, Option<&'a String>) {
    match provider {
        "google" => (
            cfg.google_client_id.as_ref(),
            cfg.google_client_secret.as_ref(),
        ),
        "discord" => (
            cfg.discord_client_id.as_ref(),
            cfg.discord_client_secret.as_ref(),
        ),
        "microsoft" => (
            cfg.microsoft_client_id.as_ref(),
            cfg.microsoft_client_secret.as_ref(),
        ),
        "apple" => (
            cfg.apple_client_id.as_ref(),
            cfg.apple_client_secret.as_ref(),
        ),
        "facebook" => (
            cfg.facebook_client_id.as_ref(),
            cfg.facebook_client_secret.as_ref(),
        ),
        _ => (None, None),
    }
}

#[derive(Serialize)]
struct AppleClientSecretClaims<'a> {
    iss: &'a str,
    iat: i64,
    exp: i64,
    aud: &'a str,
    sub: &'a str,
}

fn has_apple_dynamic_creds(cfg: &Config) -> bool {
    cfg.apple_team_id.is_some()
        && cfg.apple_key_id.is_some()
        && cfg.apple_private_key.is_some()
}

fn mint_apple_client_secret(
    team_id: &str,
    key_id: &str,
    client_id: &str,
    private_key_pem: &str,
    now: i64,
) -> AppResult<String> {
    let normalized = private_key_pem.replace("\\n", "\n");
    let key = EncodingKey::from_ec_pem(normalized.as_bytes())
        .map_err(|e| AppError::Internal(format!("Invalid APPLE_PRIVATE_KEY: {e}")))?;
    let mut header = Header::new(Algorithm::ES256);
    header.kid = Some(key_id.to_string());
    let claims = AppleClientSecretClaims {
        iss: team_id,
        iat: now,
        exp: now + APPLE_CLIENT_SECRET_TTL_SECS,
        aud: APPLE_ISSUER,
        sub: client_id,
    };
    jsonwebtoken::encode(&header, &claims, &key)
        .map_err(|e| AppError::Internal(format!("Failed to sign Apple client_secret: {e}")))
}

fn apple_client_secret(cfg: &Config) -> AppResult<String> {
    if let (Some(team_id), Some(key_id), Some(private_key), Some(client_id)) = (
        cfg.apple_team_id.as_deref(),
        cfg.apple_key_id.as_deref(),
        cfg.apple_private_key.as_deref(),
        cfg.apple_client_id.as_deref(),
    ) {
        return mint_apple_client_secret(
            team_id,
            key_id,
            client_id,
            private_key,
            chrono::Utc::now().timestamp(),
        );
    }
    cfg.apple_client_secret
        .clone()
        .ok_or_else(|| AppError::Internal("Apple OAuth client secret not configured".into()))
}

pub fn is_provider_configured(cfg: &Config, provider: &str) -> bool {
    if provider == "apple" {
        return cfg.apple_client_id.is_some()
            && (has_apple_dynamic_creds(cfg) || cfg.apple_client_secret.is_some());
    }
    let (id, secret) = creds(cfg, provider);
    id.is_some() && secret.is_some()
}

pub fn list_providers(cfg: &Config) -> Vec<Value> {
    PROVIDERS
        .iter()
        .map(|(id, label)| {
            let configured = is_provider_configured(cfg, id);
            json!({
                "id": id,
                "label": label,
                "configured": configured,
                "note": None::<String>,
            })
        })
        .collect()
}

fn redirect_uri(cfg: &Config, provider: &str) -> String {
    format!(
        "{}/api/auth/oauth/{}/callback",
        cfg.oauth_redirect_base.trim_end_matches('/'),
        provider
    )
}

fn auth_url(cfg: &Config, provider: &str) -> String {
    match provider {
        "google" => "https://accounts.google.com/o/oauth2/v2/auth".into(),
        "discord" => "https://discord.com/oauth2/authorize".into(),
        "microsoft" => format!(
            "https://login.microsoftonline.com/{}/oauth2/v2.0/authorize",
            cfg.microsoft_tenant
        ),
        "apple" => "https://appleid.apple.com/auth/authorize".into(),
        "facebook" => "https://www.facebook.com/v20.0/dialog/oauth".into(),
        _ => String::new(),
    }
}

fn token_url(cfg: &Config, provider: &str) -> String {
    match provider {
        "google" => "https://oauth2.googleapis.com/token".into(),
        "discord" => "https://discord.com/api/oauth2/token".into(),
        "microsoft" => format!(
            "https://login.microsoftonline.com/{}/oauth2/v2.0/token",
            cfg.microsoft_tenant
        ),
        "apple" => "https://appleid.apple.com/auth/token".into(),
        "facebook" => "https://graph.facebook.com/v20.0/oauth/access_token".into(),
        _ => String::new(),
    }
}

fn scopes(provider: &str) -> &'static str {
    match provider {
        "google" => "openid email profile",
        "discord" => "identify email",
        "microsoft" => "openid email profile User.Read",
        "apple" => "name email",
        "facebook" => "email public_profile",
        _ => "",
    }
}

pub fn authorization_url(cfg: &Config, provider: &str, state: &str) -> String {
    let (id, _) = creds(cfg, provider);
    let client_id = id.cloned().unwrap_or_default();
    let mut params: Vec<(&str, String)> = vec![
        ("client_id", client_id),
        ("redirect_uri", redirect_uri(cfg, provider)),
        ("response_type", "code".into()),
        ("scope", scopes(provider).into()),
        ("state", state.to_string()),
    ];
    match provider {
        "google" => {
            params.push(("access_type", "online".into()));
            params.push(("prompt", "select_account".into()));
        }
        "microsoft" => {
            params.push(("response_mode", "query".into()));
            params.push(("prompt", "select_account".into()));
        }
        "apple" => {
            params.push(("response_mode", "form_post".into()));
        }
        _ => {}
    }
    let qs = serde_urlencoded_lite(&params);
    format!("{}?{}", auth_url(cfg, provider), qs)
}

pub async fn exchange_code_for_profile(
    cfg: &Config,
    provider: &str,
    code: &str,
    apple_user_json: Option<&str>,
) -> AppResult<OAuthProfile> {
    let (id, secret) = creds(cfg, provider);
    let client_id = id.cloned().unwrap_or_default();
    let client_secret = if provider == "apple" {
        apple_client_secret(cfg)?
    } else {
        secret.cloned().unwrap_or_default()
    };
    let client = reqwest::Client::new();
    let form = [
        ("client_id", client_id.clone()),
        ("client_secret", client_secret),
        ("grant_type", "authorization_code".to_string()),
        ("code", code.to_string()),
        ("redirect_uri", redirect_uri(cfg, provider)),
    ];
    let res = client
        .post(token_url(cfg, provider))
        .header("Accept", "application/json")
        .form(&form)
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("{provider} token exchange failed: {e}")))?;
    if !res.status().is_success() {
        let status = res.status();
        let body = res.text().await.unwrap_or_default();
        let detail: String = body.chars().take(240).collect();
        return Err(AppError::Internal(format!(
            "{provider} token exchange failed: {status} ({detail})"
        )));
    }
    let token: Value = res
        .json()
        .await
        .map_err(|e| AppError::Internal(format!("{provider} token parse: {e}")))?;
    if provider == "apple" {
        let id_token = token
            .get("id_token")
            .and_then(|v| v.as_str())
            .ok_or_else(|| AppError::Internal("missing Apple id_token".into()))?;
        return parse_apple_id_token(
            id_token,
            &client_id,
            apple_user_json,
            chrono::Utc::now().timestamp(),
        );
    }
    let access_token = token
        .get("access_token")
        .and_then(|v| v.as_str())
        .ok_or_else(|| AppError::Internal("missing access_token".into()))?;
    let id_token = token.get("id_token").and_then(|v| v.as_str());
    match provider {
        "google" => fetch_google(&client, access_token).await,
        "discord" => fetch_discord(&client, access_token).await,
        "microsoft" => fetch_microsoft(&client, access_token, id_token).await,
        "facebook" => fetch_facebook(&client, access_token).await,
        _ => Err(AppError::NotFound("Unknown provider".into())),
    }
}

fn decode_jwt_payload(jwt: &str) -> AppResult<Value> {
    let mut parts = jwt.split('.');
    let _header = parts
        .next()
        .ok_or_else(|| AppError::Internal("malformed JWT".into()))?;
    let payload = parts
        .next()
        .ok_or_else(|| AppError::Internal("malformed JWT".into()))?;
    let _sig = parts
        .next()
        .ok_or_else(|| AppError::Internal("malformed JWT".into()))?;
    let trimmed = payload.trim_end_matches('=');
    let bytes = URL_SAFE_NO_PAD
        .decode(trimmed)
        .or_else(|_| URL_SAFE.decode(payload))
        .map_err(|_| AppError::Internal("invalid JWT base64 payload".into()))?;
    serde_json::from_slice(&bytes).map_err(|_| AppError::Internal("invalid JWT JSON payload".into()))
}

fn parse_apple_user_name(raw: Option<&str>) -> Option<String> {
    let parsed: Value = serde_json::from_str(raw?).ok()?;
    let name = parsed.get("name")?;
    let first = name
        .get("firstName")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let last = name
        .get("lastName")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let combined = match (first, last) {
        (Some(f), Some(l)) => format!("{f} {l}"),
        (Some(f), None) => f.to_string(),
        (None, Some(l)) => l.to_string(),
        (None, None) => return None,
    };
    let clipped: String = combined.chars().take(64).collect();
    (!clipped.is_empty()).then_some(clipped)
}

fn parse_apple_id_token(
    id_token: &str,
    expected_client_id: &str,
    apple_user_json: Option<&str>,
    now: i64,
) -> AppResult<OAuthProfile> {
    let claims = decode_jwt_payload(id_token)?;
    let iss = claims.get("iss").and_then(|v| v.as_str()).unwrap_or_default();
    if iss != APPLE_ISSUER {
        return Err(AppError::Internal("Apple id_token has invalid issuer".into()));
    }
    let aud_matches = match claims.get("aud") {
        Some(Value::String(aud)) => !expected_client_id.is_empty() && aud == expected_client_id,
        Some(Value::Array(arr)) => {
            !expected_client_id.is_empty()
                && arr.iter().any(|v| v.as_str() == Some(expected_client_id))
        }
        _ => false,
    };
    if !aud_matches {
        return Err(AppError::Internal("Apple id_token audience mismatch".into()));
    }
    let exp = claims
        .get("exp")
        .and_then(|v| v.as_i64())
        .ok_or_else(|| AppError::Internal("Apple id_token missing exp".into()))?;
    if exp <= now {
        return Err(AppError::Internal("Apple id_token has expired".into()));
    }
    let sub = claims
        .get("sub")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::Internal("Apple id_token missing sub".into()))?
        .to_string();
    let email = claims
        .get("email")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(String::from);
    let email_verified = match claims.get("email_verified") {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => s.eq_ignore_ascii_case("true"),
        _ => false,
    };
    let display_name = parse_apple_user_name(apple_user_json)
        .or_else(|| {
            email
                .as_ref()
                .and_then(|e| e.split('@').next().filter(|s| !s.is_empty()).map(String::from))
        })
        .unwrap_or_else(|| "Apple User".into());
    Ok(OAuthProfile {
        provider: "apple".into(),
        provider_id: sub,
        email,
        email_verified,
        display_name,
        avatar_url: None,
    })
}

async fn fetch_google(client: &reqwest::Client, access_token: &str) -> AppResult<OAuthProfile> {
    let p: Value = client
        .get("https://openidconnect.googleapis.com/v1/userinfo")
        .bearer_auth(access_token)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| AppError::Internal(format!("Google userinfo failed: {e}")))?
        .json()
        .await
        .map_err(|e| AppError::Internal(format!("Google userinfo parse: {e}")))?;
    let email = p.get("email").and_then(|v| v.as_str()).map(String::from);
    let name = p.get("name").and_then(|v| v.as_str()).map(String::from);
    let display_name = name
        .or_else(|| {
            email
                .as_ref()
                .and_then(|e| e.split('@').next().map(String::from))
        })
        .unwrap_or_else(|| "user".into());
    Ok(OAuthProfile {
        provider: "google".into(),
        provider_id: p
            .get("sub")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .into(),
        email,
        email_verified: p
            .get("email_verified")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        display_name,
        avatar_url: p.get("picture").and_then(|v| v.as_str()).map(String::from),
    })
}

async fn fetch_discord(client: &reqwest::Client, access_token: &str) -> AppResult<OAuthProfile> {
    let p: Value = client
        .get("https://discord.com/api/users/@me")
        .bearer_auth(access_token)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| AppError::Internal(format!("Discord userinfo failed: {e}")))?
        .json()
        .await
        .map_err(|e| AppError::Internal(format!("Discord userinfo parse: {e}")))?;
    let id = p
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let username = p
        .get("username")
        .and_then(|v| v.as_str())
        .unwrap_or("user")
        .to_string();
    let global_name = p
        .get("global_name")
        .and_then(|v| v.as_str())
        .map(String::from);
    let avatar = p.get("avatar").and_then(|v| v.as_str());
    Ok(OAuthProfile {
        provider: "discord".into(),
        provider_id: id.clone(),
        email: p.get("email").and_then(|v| v.as_str()).map(String::from),
        email_verified: p.get("verified").and_then(|v| v.as_bool()).unwrap_or(false),
        display_name: global_name.unwrap_or(username),
        avatar_url: avatar.map(|a| format!("https://cdn.discordapp.com/avatars/{id}/{a}.png")),
    })
}

fn is_external_guest_upn(value: &str) -> bool {
    value.to_ascii_uppercase().contains("#EXT#")
}

fn resolve_microsoft_email(graph_user: &Value, id_token_claims: Option<&Value>) -> (Option<String>, bool) {
    let graph_mail = graph_user
        .get("mail")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| s.contains('@') && !is_external_guest_upn(s));

    let oidc_email = id_token_claims
        .and_then(|c| c.get("email"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| s.contains('@') && !is_external_guest_upn(s));

    let oidc_verified = id_token_claims.and_then(|c| {
        if let Some(b) = c.get("email_verified").and_then(Value::as_bool) {
            return Some(b);
        }
        match c.get("xms_edov") {
            Some(Value::Bool(b)) => Some(*b),
            Some(Value::Number(n)) => Some(n.as_i64() == Some(1)),
            _ => None,
        }
    });

    if let Some(mail) = graph_mail {
        return (Some(mail.to_string()), oidc_verified.unwrap_or(true));
    }
    if let Some(email) = oidc_email {
        return (Some(email.to_string()), oidc_verified.unwrap_or(false));
    }

    let upn = graph_user
        .get("userPrincipalName")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| s.contains('@') && !is_external_guest_upn(s));
    (upn.map(String::from), false)
}

async fn fetch_microsoft(
    client: &reqwest::Client,
    access_token: &str,
    id_token: Option<&str>,
) -> AppResult<OAuthProfile> {
    let p: Value = client
        .get("https://graph.microsoft.com/v1.0/me")
        .bearer_auth(access_token)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| AppError::Internal(format!("Microsoft userinfo failed: {e}")))?
        .json()
        .await
        .map_err(|e| AppError::Internal(format!("Microsoft userinfo parse: {e}")))?;
    let id = p
        .get("id")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::Internal("Microsoft userinfo missing id".into()))?
        .to_string();
    let id_token_claims = id_token.and_then(|raw| decode_jwt_payload(raw).ok());
    let (email, email_verified) = resolve_microsoft_email(&p, id_token_claims.as_ref());
    let display_name = p
        .get("displayName")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(String::from)
        .or_else(|| {
            email
                .as_ref()
                .and_then(|e| e.split('@').next().map(String::from))
        })
        .unwrap_or_else(|| "Microsoft User".into());
    Ok(OAuthProfile {
        provider: "microsoft".into(),
        provider_id: id,
        email_verified,
        email,
        display_name,
        avatar_url: None,
    })
}

async fn fetch_facebook(client: &reqwest::Client, access_token: &str) -> AppResult<OAuthProfile> {
    let p: Value = client
        .get("https://graph.facebook.com/v20.0/me?fields=id,name,email,picture.type(large)")
        .bearer_auth(access_token)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| AppError::Internal(format!("Facebook userinfo failed: {e}")))?
        .json()
        .await
        .map_err(|e| AppError::Internal(format!("Facebook userinfo parse: {e}")))?;
    let id = p
        .get("id")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::Internal("Facebook userinfo missing id".into()))?
        .to_string();
    let email = p
        .get("email")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(String::from);
    let display_name = p
        .get("name")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(String::from)
        .or_else(|| {
            email
                .as_ref()
                .and_then(|e| e.split('@').next().map(String::from))
        })
        .unwrap_or_else(|| "Facebook User".into());
    let avatar_url = p
        .get("picture")
        .and_then(|pic| pic.get("data"))
        .and_then(|data| data.get("url"))
        .and_then(|v| v.as_str())
        .map(String::from);
    let email_verified = p
        .get("email_verified")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    Ok(OAuthProfile {
        provider: "facebook".into(),
        provider_id: id,
        email_verified,
        email,
        display_name,
        avatar_url,
    })
}

fn serde_urlencoded_lite(params: &[(&str, String)]) -> String {
    params
        .iter()
        .map(|(k, v)| format!("{}={}", urlencode(k), urlencode(v)))
        .collect::<Vec<_>>()
        .join("&")
}

fn urlencode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_all_five_providers() {
        for p in ["google", "discord", "microsoft", "apple", "facebook"] {
            assert!(is_oauth_provider(p), "{p}");
        }
        assert!(!is_oauth_provider("proton"));
        assert!(!is_oauth_provider("github"));
    }

    #[test]
    fn parses_apple_id_token_payload_and_user_name() {
        let header = URL_SAFE_NO_PAD.encode(r#"{"alg":"RS256"}"#);
        let payload = URL_SAFE_NO_PAD.encode(
            r#"{"iss":"https://appleid.apple.com","aud":"lt.oranges.chat","exp":2000,"sub":"001234.abcd","email":"alex@privaterelay.appleid.com","email_verified":"true"}"#,
        );
        let token = format!("{header}.{payload}.sig");
        let profile = parse_apple_id_token(
            &token,
            "lt.oranges.chat",
            Some(r#"{"name":{"firstName":"Alex","lastName":"Citrus"}}"#),
            1000,
        )
        .unwrap();
        assert_eq!(profile.provider, "apple");
        assert_eq!(profile.provider_id, "001234.abcd");
        assert_eq!(
            profile.email.as_deref(),
            Some("alex@privaterelay.appleid.com")
        );
        assert!(profile.email_verified);
        assert_eq!(profile.display_name, "Alex Citrus");

        let fallback = parse_apple_id_token(&token, "lt.oranges.chat", None, 1000).unwrap();
        assert_eq!(fallback.display_name, "alex");

        assert!(parse_apple_id_token(&token, "wrong.client", None, 1000).is_err());
        assert!(parse_apple_id_token(&token, "lt.oranges.chat", None, 2000).is_err());
    }

    #[test]
    fn microsoft_does_not_mark_guest_upn_verified() {
        let guest = json!({
            "id": "ms-1",
            "userPrincipalName": "alice_gmail.com#EXT#@contoso.onmicrosoft.com"
        });
        let (email, verified) = resolve_microsoft_email(&guest, None);
        assert!(email.is_none());
        assert!(!verified);

        let upn_only = json!({
            "id": "ms-2",
            "userPrincipalName": "alice@contoso.onmicrosoft.com"
        });
        let (email, verified) = resolve_microsoft_email(&upn_only, None);
        assert_eq!(email.as_deref(), Some("alice@contoso.onmicrosoft.com"));
        assert!(!verified);

        let with_mail = json!({
            "id": "ms-3",
            "mail": "alice@contoso.com",
            "userPrincipalName": "alice@contoso.onmicrosoft.com"
        });
        let (email, verified) = resolve_microsoft_email(&with_mail, None);
        assert_eq!(email.as_deref(), Some("alice@contoso.com"));
        assert!(verified);
    }

    #[test]
    fn mints_apple_es256_client_secret_jwt() {
        use p256::elliptic_curve::Generate;
        use p256::pkcs8::EncodePrivateKey;
        let sk = p256::SecretKey::generate_from_rng(&mut rand::rng());
        let pem = sk
            .to_pkcs8_pem(p256::pkcs8::LineEnding::LF)
            .expect("pkcs8 pem");
        let escaped = pem.as_str().replace('\n', "\\n");
        let jwt = mint_apple_client_secret("TEAM123", "KEY456", "lt.oranges.chat", &escaped, 1000)
            .expect("mint apple jwt");
        let header = jsonwebtoken::decode_header(&jwt).expect("decode header");
        assert_eq!(header.alg, Algorithm::ES256);
        assert_eq!(header.kid.as_deref(), Some("KEY456"));
        let claims = decode_jwt_payload(&jwt).expect("decode payload");
        assert_eq!(claims.get("iss").and_then(Value::as_str), Some("TEAM123"));
        assert_eq!(
            claims.get("sub").and_then(Value::as_str),
            Some("lt.oranges.chat")
        );
        assert_eq!(
            claims.get("aud").and_then(Value::as_str),
            Some("https://appleid.apple.com")
        );
        assert_eq!(claims.get("iat").and_then(Value::as_i64), Some(1000));
        assert_eq!(claims.get("exp").and_then(Value::as_i64), Some(1300));
    }
}