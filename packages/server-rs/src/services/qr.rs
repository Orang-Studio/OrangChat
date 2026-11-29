use redis::AsyncCommands;
use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};
use crate::services::e2ee::LogEntryInput;
use crate::state::AppState;

const TTL_SECONDS: i64 = 120;

fn key(token: &str) -> String {
    format!("qrlogin:{token}")
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum QrState {
    Pending,
    Scanned,
    Approved,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QrE2eeRequest {
    pub transfer_id: String,
    pub ik_sig_pub: String,
    pub ik_dh_pub: String,
    #[serde(default)]
    pub device_name: Option<String>,
    #[serde(default)]
    pub platform: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QrE2eeTransfer {
    pub transfer_id: String,
    pub grant: String,
    pub authorized_by: String,
    pub authorization_sig: String,
    pub log: LogEntryInput,
    #[serde(default)]
    pub device_name: Option<String>,
    #[serde(default)]
    pub platform: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct QrRecord {
    state: QrState,
    user_id: Option<String>,
    #[serde(default)]
    user_agent: Option<String>,
    #[serde(default)]
    ip: Option<String>,
    #[serde(default)]
    e2ee_request: Option<QrE2eeRequest>,
    #[serde(default)]
    e2ee_transfer: Option<QrE2eeTransfer>,
}

pub struct QrScanResult {
    pub user_agent: Option<String>,
    pub ip: Option<String>,
    pub e2ee_request: Option<QrE2eeRequest>,
}

async fn read(state: &AppState, token: &str) -> AppResult<Option<QrRecord>> {
    let mut con = state.rd();
    let raw: Option<String> = con.get(key(token)).await?;
    Ok(raw.and_then(|r| serde_json::from_str(&r).ok()))
}

async fn consume(state: &AppState, token: &str) -> AppResult<Option<QrRecord>> {
    let mut con = state.rd();
    let raw: Option<String> = con.get_del(key(token)).await?;
    Ok(raw.and_then(|r| serde_json::from_str(&r).ok()))
}

async fn write(state: &AppState, token: &str, record: &QrRecord) -> AppResult<()> {
    let mut con = state.rd();
    let ttl: i64 = con.ttl(key(token)).await?;
    if ttl <= 0 {
        return Err(AppError::NotFound("This code has expired".into()));
    }
    let encoded =
        serde_json::to_string(record).map_err(|e| AppError::Internal(format!("qr: {e}")))?;
    let _: () = con.set_ex(key(token), encoded, ttl as u64).await?;
    Ok(())
}

pub async fn start(
    state: &AppState,
    user_agent: Option<String>,
    ip: Option<String>,
    e2ee_request: Option<QrE2eeRequest>,
) -> AppResult<(String, i64)> {
    let token = uuid::Uuid::new_v4().to_string();
    let record = QrRecord {
        state: QrState::Pending,
        user_id: None,
        user_agent,
        ip,
        e2ee_request,
        e2ee_transfer: None,
    };
    let encoded =
        serde_json::to_string(&record).map_err(|e| AppError::Internal(format!("qr: {e}")))?;
    let mut con = state.rd();
    let _: () = con.set_ex(key(&token), encoded, TTL_SECONDS as u64).await?;
    Ok((token, TTL_SECONDS))
}

pub async fn grant(state: &AppState, user_id: &str) -> AppResult<String> {
    let token = uuid::Uuid::new_v4().to_string();
    let record = QrRecord {
        state: QrState::Approved,
        user_id: Some(user_id.to_string()),
        user_agent: None,
        ip: None,
        e2ee_request: None,
        e2ee_transfer: None,
    };
    let encoded =
        serde_json::to_string(&record).map_err(|e| AppError::Internal(format!("qr: {e}")))?;
    let mut con = state.rd();
    let _: () = con.set_ex(key(&token), encoded, TTL_SECONDS as u64).await?;
    Ok(token)
}

pub async fn scan(state: &AppState, token: &str, user_id: &str) -> AppResult<QrScanResult> {
    let record = read(state, token)
        .await?
        .ok_or_else(|| AppError::NotFound("This code has expired".into()))?;
    if record.state == QrState::Approved {
        return Err(AppError::Conflict("This code was already used".into()));
    }
    write(
        state,
        token,
        &QrRecord {
            state: QrState::Scanned,
            user_id: Some(user_id.to_string()),
            user_agent: record.user_agent.clone(),
            ip: record.ip.clone(),
            e2ee_request: record.e2ee_request.clone(),
            e2ee_transfer: record.e2ee_transfer.clone(),
        },
    )
    .await?;
    Ok(QrScanResult {
        user_agent: record.user_agent,
        ip: record.ip,
        e2ee_request: record.e2ee_request,
    })
}

pub async fn read_pending_e2ee_request(
    state: &AppState,
    token: &str,
) -> AppResult<Option<QrE2eeRequest>> {
    let record = read(state, token)
        .await?
        .ok_or_else(|| AppError::NotFound("This code has expired".into()))?;
    if record.state == QrState::Approved {
        return Err(AppError::Conflict("This code was already used".into()));
    }
    Ok(record.e2ee_request)
}

pub async fn approve(
    state: &AppState,
    token: &str,
    user_id: &str,
    e2ee_transfer: Option<QrE2eeTransfer>,
) -> AppResult<()> {
    let record = read(state, token)
        .await?
        .ok_or_else(|| AppError::NotFound("This code has expired".into()))?;
    if record.state == QrState::Approved {
        return Err(AppError::Conflict("This code was already used".into()));
    }
    write(
        state,
        token,
        &QrRecord {
            state: QrState::Approved,
            user_id: Some(user_id.to_string()),
            user_agent: record.user_agent,
            ip: record.ip,
            e2ee_request: record.e2ee_request,
            e2ee_transfer,
        },
    )
    .await
}

pub enum PollResult {
    Pending,
    Scanned,
    Approved {
        user_id: String,
        e2ee_transfer: Option<QrE2eeTransfer>,
    },
    Expired,
}

pub async fn poll(state: &AppState, token: &str) -> AppResult<PollResult> {
    let Some(record) = read(state, token).await? else {
        return Ok(PollResult::Expired);
    };
    match record.state {
        QrState::Pending => Ok(PollResult::Pending),
        QrState::Scanned => Ok(PollResult::Scanned),
        QrState::Approved => {
            let Some(record) = consume(state, token).await? else {
                return Ok(PollResult::Expired);
            };
            let user_id = record
                .user_id
                .ok_or_else(|| AppError::Internal("approved code without a user".into()))?;
            Ok(PollResult::Approved {
                user_id,
                e2ee_transfer: record.e2ee_transfer,
            })
        }
    }
}