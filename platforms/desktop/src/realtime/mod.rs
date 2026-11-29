use std::time::Duration;
use async_channel::{Receiver, Sender};
use serde::Deserialize;
use serde_json::json;
use socketio_next::{Client, ClientBuilder, ConnectionState, Event};
use chrono::{Duration as ChronoDuration, Utc};
use crate::api::types::{Channel, Conversation, Friend, FriendRequest, Message, Role, UnreadEntry, User, VoiceJoinResponse, VoiceState,};
use crate::platform;
use crate::platform::media_presence::{self, MediaTrack};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageDeletedPayload {
    pub channel_id: String,
    pub message_id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresencePayload {
    pub user_id: String,
    pub status: String,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TypingPayload {
    pub channel_id: String,
    pub user_id: String,
    #[serde(default)]
    pub text: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReactionEventPayload {
    pub channel_id: String,
    pub message_id: String,
    pub emoji: String,
    pub user_id: String,
    pub added: bool,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnreadActivityPayload {
    pub channel_id: String,
    #[serde(default)]
    pub server_id: Option<String>,
    pub author_id: String,
    #[serde(default)]
    pub mentions: Vec<String>,
    #[serde(default)]
    pub preview: Option<String>,
    #[serde(default)]
    pub author: Option<User>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadStatePayload {
    pub channel_id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelDeletedPayload {
    pub server_id: String,
    pub channel_id: String,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub enum RealtimeCommand {
    VoiceJoin {
        channel_id: String,
    },
    VoiceLeave {
        channel_id: String,
    },
    VoiceUpdate {
        channel_id: String,
        muted: bool,
        deafened: bool,
        video: bool,
        screen_sharing: bool,
    },
    DmCallStart {
        channel_id: String,
        video: bool,
    },
    DmCallRespond {
        channel_id: String,
        accept: bool,
    },
    DmCallCancel {
        channel_id: String,
    },
    DmCallEnd {
        channel_id: String,
    },
    SoundboardPlay {
        channel_id: String,
        sound_id: String,
    },
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub enum RealtimeEvent {
    StateChanged(String),
    MessageNew(Message),
    MessageUpdated(Message),
    MessageDeleted(MessageDeletedPayload),
    Reaction(ReactionEventPayload),
    UnreadActivity(UnreadActivityPayload),
    ReadState(ReadStatePayload),
    UnreadState(UnreadEntry),
    ConversationUpdated(Conversation),
    ParticipantLeft { channel_id: String, user_id: String },
    ChannelUpdated(Channel),
    ChannelCreated(Channel),
    ChannelDeleted(ChannelDeletedPayload),
    RoleCreated(Role),
    RoleUpdated(Role),
    Presence(PresencePayload),
    Typing(TypingPayload),
    FriendRequest(FriendRequest),
    FriendAccepted(Friend),
    E2eeChanged,
    VoiceStateUpdate(VoiceState),
    VoiceForceLeave { channel_id: String },
    VoiceJoined { channel_id: String, token: String, url: String },
    VoiceJoinFailed { channel_id: String, error: String },
    DmCallRinging {
        channel_id: String,
        caller_id: String,
        caller_name: String,
        video: bool,
    },
    DmCallAccepted {
        channel_id: String,
        user_id: String,
    },
    DmCallEnded {
        channel_id: String,
        reason: String,
    },
    SoundboardPlayed {
        channel_id: String,
        sound_id: String,
        user_id: String,
        url: String,
        volume: f32,
    },
    Error(String),
}

#[derive(Clone)]
pub struct RealtimeClient {
    client: Client,
    tx: Sender<RealtimeEvent>,
}

impl RealtimeClient {
    pub async fn connect(
        server_url: String,
        access_token: String,
    ) -> Result<(Self, Receiver<RealtimeEvent>), String> {
        let (tx, rx) = async_channel::unbounded::<RealtimeEvent>();

        let tx_state = tx.clone();
        let tx_new = tx.clone();
        let tx_upd = tx.clone();
        let tx_del = tx.clone();
        let tx_react = tx.clone();
        let tx_unread_act = tx.clone();
        let tx_read_state = tx.clone();
        let tx_unread_state = tx.clone();
        let tx_dm_new = tx.clone();
        let tx_dm_updated = tx.clone();
        let tx_dm_left = tx.clone();
        let tx_ch_updated = tx.clone();
        let tx_ch_created = tx.clone();
        let tx_ch_deleted = tx.clone();
        let tx_role_created = tx.clone();
        let tx_role_updated = tx.clone();
        let tx_pres = tx.clone();
        let tx_typing = tx.clone();
        let tx_freq = tx.clone();
        let tx_facc = tx.clone();
        let tx_e2ee_add = tx.clone();
        let tx_e2ee_rev = tx.clone();
        let tx_e2ee_ep = tx.clone();
        let tx_voice_state = tx.clone();
        let tx_voice_force = tx.clone();
        let tx_call_ringing = tx.clone();
        let tx_call_accepted = tx.clone();
        let tx_call_ended = tx.clone();
        let tx_soundboard = tx.clone();
        let tx_err = tx.clone();

        let client = ClientBuilder::new(server_url)
            .path("/socket.io")
            .auth(json!({
                "token": access_token,
                "device": "desktop",
            }))
            .reconnection(true)
            .reconnection_delay(Duration::from_secs(1))
            .reconnection_delay_max(Duration::from_secs(5))
            .timeout(Duration::from_secs(20))
            .on_state_change(move |state: ConnectionState, _c: Client| {
                let tx = tx_state.clone();
                async move {
                    let label = match state {
                        ConnectionState::Connected { .. } => "connected",
                        ConnectionState::Connecting { .. } => "connecting",
                        ConnectionState::Reconnecting { .. } => "reconnecting",
                        ConnectionState::Disconnected { .. } => "disconnected",
                        _ => "unknown",
                    };
                    let _ = tx.send(RealtimeEvent::StateChanged(label.to_string())).await;
                }
            })
            .on("message:new", move |ev: Event, _c: Client| {
                let tx = tx_new.clone();
                async move {
                    if let Ok(msg) = ev.arg::<Message>(0) {
                        let _ = tx.send(RealtimeEvent::MessageNew(msg)).await;
                    }
                }
            })
            .on("message:updated", move |ev: Event, _c: Client| {
                let tx = tx_upd.clone();
                async move {
                    if let Ok(msg) = ev.arg::<Message>(0) {
                        let _ = tx.send(RealtimeEvent::MessageUpdated(msg)).await;
                    }
                }
            })
            .on("message:deleted", move |ev: Event, _c: Client| {
                let tx = tx_del.clone();
                async move {
                    if let Ok(payload) = ev.arg::<MessageDeletedPayload>(0) {
                        let _ = tx.send(RealtimeEvent::MessageDeleted(payload)).await;
                    }
                }
            })
            .on("reaction", move |ev: Event, _c: Client| {
                let tx = tx_react.clone();
                async move {
                    if let Ok(payload) = ev.arg::<ReactionEventPayload>(0) {
                        let _ = tx.send(RealtimeEvent::Reaction(payload)).await;
                    }
                }
            })
            .on("unread:activity", move |ev: Event, _c: Client| {
                let tx = tx_unread_act.clone();
                async move {
                    if let Ok(payload) = ev.arg::<UnreadActivityPayload>(0) {
                        let _ = tx.send(RealtimeEvent::UnreadActivity(payload)).await;
                    }
                }
            })
            .on("read:state", move |ev: Event, _c: Client| {
                let tx = tx_read_state.clone();
                async move {
                    if let Ok(payload) = ev.arg::<ReadStatePayload>(0) {
                        let _ = tx.send(RealtimeEvent::ReadState(payload)).await;
                    }
                }
            })
            .on("unread:state", move |ev: Event, _c: Client| {
                let tx = tx_unread_state.clone();
                async move {
                    if let Ok(payload) = ev.arg::<UnreadEntry>(0) {
                        let _ = tx.send(RealtimeEvent::UnreadState(payload)).await;
                    }
                }
            })
            .on("dm:created", move |ev: Event, _c: Client| {
                let tx = tx_dm_new.clone();
                async move {
                    if let Ok(value) = ev.arg::<Conversation>(0) { let _ = tx.send(RealtimeEvent::ConversationUpdated(value)).await; }
                }
            })
            .on("dm:updated", move |ev: Event, _c: Client| {
                let tx = tx_dm_updated.clone();
                async move {
                    if let Ok(value) = ev.arg::<Conversation>(0) { let _ = tx.send(RealtimeEvent::ConversationUpdated(value)).await; }
                }
            })
            .on("channel:updated", move |ev: Event, _c: Client| {
                let tx = tx_ch_updated.clone();
                async move {
                    if let Ok(value) = ev.arg::<Channel>(0) { let _ = tx.send(RealtimeEvent::ChannelUpdated(value)).await; }
                }
            })
            .on("dm:participantLeft", move |ev: Event, _c: Client| {
                let tx = tx_dm_left.clone();
                async move {
                    #[derive(Deserialize)]
                    #[serde(rename_all = "camelCase")]
                    struct Left { channel_id: String, user_id: String }
                    if let Ok(Left { channel_id, user_id }) = ev.arg::<Left>(0) {
                        let _ = tx.send(RealtimeEvent::ParticipantLeft { channel_id, user_id }).await;
                    }
                }
            })
            .on("channel:created", move |ev: Event, _c: Client| {
                let tx = tx_ch_created.clone();
                async move {
                    if let Ok(ch) = ev.arg::<Channel>(0) {
                        let _ = tx.send(RealtimeEvent::ChannelCreated(ch)).await;
                    }
                }
            })
            .on("channel:deleted", move |ev: Event, _c: Client| {
                let tx = tx_ch_deleted.clone();
                async move {
                    if let Ok(payload) = ev.arg::<ChannelDeletedPayload>(0) {
                        let _ = tx.send(RealtimeEvent::ChannelDeleted(payload)).await;
                    }
                }
            })
            .on("role:created", move |ev: Event, _c: Client| {
                let tx = tx_role_created.clone();
                async move {
                    if let Ok(role) = ev.arg::<Role>(0) {
                        let _ = tx.send(RealtimeEvent::RoleCreated(role)).await;
                    }
                }
            })
            .on("role:updated", move |ev: Event, _c: Client| {
                let tx = tx_role_updated.clone();
                async move {
                    if let Ok(role) = ev.arg::<Role>(0) {
                        let _ = tx.send(RealtimeEvent::RoleUpdated(role)).await;
                    }
                }
            })
            .on("presence", move |ev: Event, _c: Client| {
                let tx = tx_pres.clone();
                async move {
                    if let Ok(payload) = ev.arg::<PresencePayload>(0) {
                        let _ = tx.send(RealtimeEvent::Presence(payload)).await;
                    }
                }
            })
            .on("typing", move |ev: Event, _c: Client| {
                let tx = tx_typing.clone();
                async move {
                    if let Ok(payload) = ev.arg::<TypingPayload>(0) {
                        let _ = tx.send(RealtimeEvent::Typing(payload)).await;
                    }
                }
            })
            .on("friend:request", move |ev: Event, _c: Client| {
                let tx = tx_freq.clone();
                async move {
                    if let Ok(req) = ev.arg::<FriendRequest>(0) {
                        let _ = tx.send(RealtimeEvent::FriendRequest(req)).await;
                    }
                }
            })
            .on("friend:accepted", move |ev: Event, _c: Client| {
                let tx = tx_facc.clone();
                async move {
                    if let Ok(friend) = ev.arg::<Friend>(0) {
                        let _ = tx.send(RealtimeEvent::FriendAccepted(friend)).await;
                    }
                }
            })
            .on("e2ee:device:added", move |_ev: Event, _c: Client| {
                let tx = tx_e2ee_add.clone();
                async move {
                    let _ = tx.send(RealtimeEvent::E2eeChanged).await;
                }
            })
            .on("e2ee:device:revoked", move |_ev: Event, _c: Client| {
                let tx = tx_e2ee_rev.clone();
                async move {
                    let _ = tx.send(RealtimeEvent::E2eeChanged).await;
                }
            })
            .on("e2ee:epoch", move |_ev: Event, _c: Client| {
                let tx = tx_e2ee_ep.clone();
                async move {
                    let _ = tx.send(RealtimeEvent::E2eeChanged).await;
                }
            })
            .on("voice:state", move |ev: Event, _c: Client| {
                let tx = tx_voice_state.clone();
                async move {
                    if let Ok(state) = ev.arg::<VoiceState>(0) {
                        let _ = tx.send(RealtimeEvent::VoiceStateUpdate(state)).await;
                    }
                }
            })
            .on("voice:force:leave", move |ev: Event, _c: Client| {
                let tx = tx_voice_force.clone();
                async move {
                    let channel_id = ev
                        .arg::<serde_json::Value>(0)
                        .ok()
                        .and_then(|v| {
                            v.as_str()
                                .map(str::to_string)
                                .or_else(|| v.get("channelId").and_then(|c| c.as_str()).map(str::to_string))
                        })
                        .unwrap_or_default();
                    let _ = tx.send(RealtimeEvent::VoiceForceLeave { channel_id }).await;
                }
            })
            .on("dm:call:ringing", move |ev: Event, _c: Client| {
                let tx = tx_call_ringing.clone();
                async move {
                    if let Ok(v) = ev.arg::<serde_json::Value>(0) {
                        let channel_id = v
                            .get("channelId")
                            .and_then(|x| x.as_str())
                            .unwrap_or_default()
                            .to_string();
                        let caller_id = v
                            .get("callerId")
                            .and_then(|x| x.as_str())
                            .unwrap_or_default()
                            .to_string();
                        let caller_name = v
                            .get("caller")
                            .and_then(|c| {
                                c.get("displayName")
                                    .and_then(|x| x.as_str())
                                    .filter(|s| !s.is_empty())
                                    .or_else(|| c.get("username").and_then(|x| x.as_str()))
                            })
                            .or_else(|| v.get("callerName").and_then(|x| x.as_str()))
                            .unwrap_or("Someone")
                            .to_string();
                        let video = v.get("video").and_then(|x| x.as_bool()).unwrap_or(false);
                        if !channel_id.is_empty() {
                            let _ = tx
                                .send(RealtimeEvent::DmCallRinging {
                                    channel_id,
                                    caller_id,
                                    caller_name,
                                    video,
                                })
                                .await;
                        }
                    }
                }
            })
            .on("dm:call:accepted", move |ev: Event, _c: Client| {
                let tx = tx_call_accepted.clone();
                async move {
                    if let Ok(v) = ev.arg::<serde_json::Value>(0) {
                        let channel_id = v
                            .get("channelId")
                            .and_then(|x| x.as_str())
                            .unwrap_or_default()
                            .to_string();
                        let user_id = v
                            .get("userId")
                            .and_then(|x| x.as_str())
                            .or_else(|| {
                                v.get("participants")
                                    .and_then(|p| p.as_array())
                                    .and_then(|arr| arr.last())
                                    .and_then(|x| x.as_str())
                            })
                            .or_else(|| v.get("callerId").and_then(|x| x.as_str()))
                            .unwrap_or_default()
                            .to_string();
                        if !channel_id.is_empty() {
                            let _ = tx
                                .send(RealtimeEvent::DmCallAccepted {
                                    channel_id,
                                    user_id,
                                })
                                .await;
                        }
                    }
                }
            })
            .on("dm:call:ended", move |ev: Event, _c: Client| {
                let tx = tx_call_ended.clone();
                async move {
                    if let Ok(v) = ev.arg::<serde_json::Value>(0) {
                        let channel_id = v
                            .get("channelId")
                            .and_then(|x| x.as_str())
                            .unwrap_or_default()
                            .to_string();
                        let reason = v
                            .get("reason")
                            .and_then(|x| x.as_str())
                            .unwrap_or("ended")
                            .to_string();
                        if !channel_id.is_empty() {
                            let _ = tx
                                .send(RealtimeEvent::DmCallEnded { channel_id, reason })
                                .await;
                        }
                    }
                }
            })
            .on("soundboard:played", move |ev: Event, _c: Client| {
                let tx = tx_soundboard.clone();
                async move {
                    if let Ok(v) = ev.arg::<serde_json::Value>(0) {
                        let channel_id = v
                            .get("channelId")
                            .and_then(|x| x.as_str())
                            .unwrap_or_default()
                            .to_string();
                        let sound_id = v
                            .get("soundId")
                            .and_then(|x| x.as_str())
                            .unwrap_or_default()
                            .to_string();
                        let user_id = v
                            .get("userId")
                            .and_then(|x| x.as_str())
                            .unwrap_or_default()
                            .to_string();
                        let url = v
                            .get("url")
                            .and_then(|x| x.as_str())
                            .unwrap_or_default()
                            .to_string();
                        let volume = v
                            .get("volume")
                            .and_then(|x| x.as_f64())
                            .unwrap_or(1.0) as f32;
                        if !channel_id.is_empty() && !url.is_empty() {
                            let _ = tx
                                .send(RealtimeEvent::SoundboardPlayed {
                                    channel_id,
                                    sound_id,
                                    user_id,
                                    url,
                                    volume,
                                })
                                .await;
                        }
                    }
                }
            })
            .on("error", move |ev: Event, _c: Client| {
                let tx = tx_err.clone();
                async move {
                    let msg = ev
                        .arg::<serde_json::Value>(0)
                        .ok()
                        .and_then(|v| {
                            v.get("message")
                                .and_then(|m| m.as_str())
                                .map(str::to_string)
                        })
                        .unwrap_or_else(|| "Realtime error".to_string());
                    let _ = tx.send(RealtimeEvent::Error(msg)).await;
                }
            })
            .connect()
            .await
            .map_err(|e| format!("Socket.IO connect failed: {e}"))?;

        let _ = client.emit("presence:lifecycle", json!("online"));
        spawn_heartbeat(client.clone(), tx.clone());
        spawn_media_presence_poller(client.clone(), tx.clone());

        Ok((Self { client, tx }, rx))
    }

    pub fn join_channel(&self, channel_id: &str) {
        let _ = self.client.emit("channel:join", json!(channel_id));
    }

    pub fn leave_channel(&self, channel_id: &str) {
        let _ = self.client.emit("channel:leave", json!(channel_id));
    }

    pub async fn send_message(
        &self,
        channel_id: &str,
        content: &str,
        reply_to_id: Option<&str>,
    ) -> Result<Message, String> {
        let mut payload = json!({
            "channelId": channel_id,
            "content": content,
        });
        if let Some(rid) = reply_to_id {
            payload["replyToId"] = json!(rid);
        }
        let ack = self
            .client
            .emit_with_ack("message:send", payload, Duration::from_secs(10))
            .await
            .map_err(|e| format!("Send failed: {e}"))?;

        let val: serde_json::Value = ack
            .arg(0)
            .map_err(|e| format!("Invalid ack payload: {e}"))?;
        if val.get("ok").and_then(|v| v.as_bool()) == Some(true) {
            if let Some(data) = val.get("data") {
                return serde_json::from_value::<Message>(data.clone())
                    .map_err(|e| format!("Failed to parse sent message: {e}"));
            }
        }
        let err = val
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("Server rejected message");
        Err(err.to_string())
    }

    pub async fn edit_message(
        &self,
        channel_id: &str,
        message_id: &str,
        content: &str,
    ) -> Result<Message, String> {
        let payload = json!({
            "channelId": channel_id,
            "messageId": message_id,
            "content": content,
        });
        let ack = self
            .client
            .emit_with_ack("message:edit", payload, Duration::from_secs(10))
            .await
            .map_err(|e| format!("Edit failed: {e}"))?;

        let val: serde_json::Value = ack
            .arg(0)
            .map_err(|e| format!("Invalid ack payload: {e}"))?;
        if val.get("ok").and_then(|v| v.as_bool()) == Some(true) {
            if let Some(data) = val.get("data") {
                return serde_json::from_value::<Message>(data.clone())
                    .map_err(|e| format!("Failed to parse edited message: {e}"));
            }
        }
        let err = val
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("Server rejected edit");
        Err(err.to_string())
    }

    pub async fn delete_message(&self, channel_id: &str, message_id: &str) -> Result<(), String> {
        let payload = json!({
            "channelId": channel_id,
            "messageId": message_id,
        });
        let ack = self
            .client
            .emit_with_ack("message:delete", payload, Duration::from_secs(10))
            .await
            .map_err(|e| format!("Delete failed: {e}"))?;

        let val: serde_json::Value = ack
            .arg(0)
            .map_err(|e| format!("Invalid ack payload: {e}"))?;
        if val.get("ok").and_then(|v| v.as_bool()) == Some(true) {
            return Ok(());
        }
        let err = val
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("Server rejected delete");
        Err(err.to_string())
    }

    pub fn add_reaction(&self, channel_id: &str, message_id: &str, emoji: &str) {
        let _ = self.client.emit(
            "reaction:add",
            json!({
                "channelId": channel_id,
                "messageId": message_id,
                "emoji": emoji,
            }),
        );
    }

    pub fn remove_reaction(&self, channel_id: &str, message_id: &str, emoji: &str) {
        let _ = self.client.emit(
            "reaction:remove",
            json!({
                "channelId": channel_id,
                "messageId": message_id,
                "emoji": emoji,
            }),
        );
    }

    pub fn send_typing(&self, channel_id: &str) {
        let _ = self.client.emit("typing:start", json!(channel_id));
    }

    pub fn report_game_activity(&self, game_id: Option<&str>, name: Option<&str>) {
        let _ = self.client.emit(
            "activity:game",
            json!({
                "gameId": game_id,
                "name": name,
            }),
        );
    }

    #[allow(dead_code)]
    pub fn report_listening_activity(&self, track: Option<&MediaTrack>) {
        let url = track.and_then(|t| t.url.clone());
        emit_listening_activity(&self.client, track, url);
    }

    #[allow(dead_code)]
    pub fn report_listening_activity_with_url(
        &self,
        track: Option<&MediaTrack>,
        url: Option<String>,
    ) {
        emit_listening_activity(&self.client, track, url);
    }

    #[allow(dead_code)]
    pub async fn voice_join(&self, channel_id: &str) -> Result<VoiceJoinResponse, String> {
        let ack = match self
            .client
            .emit_with_ack("voice:join", json!(channel_id), Duration::from_secs(10))
            .await
        {
            Ok(a) => a,
            Err(e) => {
                let err = format!("Voice join failed: {e}");
                let _ = self
                    .tx
                    .send(RealtimeEvent::VoiceJoinFailed {
                        channel_id: channel_id.to_string(),
                        error: err.clone(),
                    })
                    .await;
                return Err(err);
            }
        };

        let val: serde_json::Value = ack
            .arg(0)
            .map_err(|e| format!("Invalid voice join ack: {e}"))?;
        if val.get("ok").and_then(|v| v.as_bool()) == Some(true) {
            if let Some(data) = val.get("data") {
                if let Ok(parsed) = serde_json::from_value::<VoiceJoinResponse>(data.clone()) {
                    let _ = self
                        .tx
                        .send(RealtimeEvent::VoiceJoined {
                            channel_id: channel_id.to_string(),
                            token: parsed.token.clone(),
                            url: parsed.url.clone(),
                        })
                        .await;
                    return Ok(parsed);
                }
            }
        }
        let err = val
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("Server rejected voice join")
            .to_string();
        let _ = self
            .tx
            .send(RealtimeEvent::VoiceJoinFailed {
                channel_id: channel_id.to_string(),
                error: err.clone(),
            })
            .await;
        Err(err)
    }

    #[allow(dead_code)]
    pub fn voice_leave(&self, channel_id: &str) {
        let _ = self.client.emit("voice:leave", json!(channel_id));
    }

    #[allow(dead_code)]
    pub fn voice_update(
        &self,
        channel_id: &str,
        muted: bool,
        deafened: bool,
        video: bool,
        screen_sharing: bool,
    ) {
        let _ = self.client.emit(
            "voice:update",
            json!({
                "channelId": channel_id,
                "muted": muted,
                "deafened": deafened,
                "video": video,
                "screenSharing": screen_sharing,
            }),
        );
    }

    #[allow(dead_code)]
    pub async fn dm_call_start(&self, channel_id: &str, video: bool) -> Result<(), String> {
        let ack = self
            .client
            .emit_with_ack(
                "dm:call:start",
                json!({
                    "channelId": channel_id,
                    "video": video,
                }),
                Duration::from_secs(10),
            )
            .await
            .map_err(|e| format!("Call start failed: {e}"))?;
        let val: serde_json::Value = ack
            .arg(0)
            .map_err(|e| format!("Invalid call start ack: {e}"))?;
        if val.get("ok").and_then(|v| v.as_bool()) == Some(true) {
            return Ok(());
        }
        Err(val
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("Could not start call")
            .to_string())
    }

    #[allow(dead_code)]
    pub async fn dm_call_respond(&self, channel_id: &str, accept: bool) -> Result<(), String> {
        let ack = self
            .client
            .emit_with_ack(
                "dm:call:respond",
                json!({
                    "channelId": channel_id,
                    "accept": accept,
                }),
                Duration::from_secs(10),
            )
            .await
            .map_err(|e| format!("Call respond failed: {e}"))?;
        let val: serde_json::Value = ack
            .arg(0)
            .map_err(|e| format!("Invalid call respond ack: {e}"))?;
        if val.get("ok").and_then(|v| v.as_bool()) == Some(true) {
            return Ok(());
        }
        Err(val
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("Could not respond to call")
            .to_string())
    }

    #[allow(dead_code)]
    pub fn dm_call_cancel(&self, channel_id: &str) {
        let _ = self.client.emit("dm:call:cancel", json!(channel_id));
    }

    #[allow(dead_code)]
    pub fn dm_call_end(&self, channel_id: &str) {
        let _ = self.client.emit("dm:call:end", json!(channel_id));
    }

    #[allow(dead_code)]
    pub fn soundboard_play(&self, channel_id: &str, sound_id: &str) {
        let _ = self.client.emit(
            "soundboard:play",
            json!({
                "channelId": channel_id,
                "soundId": sound_id,
            }),
        );
    }

    #[allow(dead_code)]
    pub async fn execute(&self, cmd: RealtimeCommand) -> Result<(), String> {
        match cmd {
            RealtimeCommand::VoiceJoin { channel_id } => {
                let _ = self.voice_join(&channel_id).await?;
                Ok(())
            }
            RealtimeCommand::VoiceLeave { channel_id } => {
                self.voice_leave(&channel_id);
                Ok(())
            }
            RealtimeCommand::VoiceUpdate {
                channel_id,
                muted,
                deafened,
                video,
                screen_sharing,
            } => {
                self.voice_update(&channel_id, muted, deafened, video, screen_sharing);
                Ok(())
            }
            RealtimeCommand::DmCallStart { channel_id, video } => {
                self.dm_call_start(&channel_id, video).await
            }
            RealtimeCommand::DmCallRespond { channel_id, accept } => {
                self.dm_call_respond(&channel_id, accept).await
            }
            RealtimeCommand::DmCallCancel { channel_id } => {
                self.dm_call_cancel(&channel_id);
                Ok(())
            }
            RealtimeCommand::DmCallEnd { channel_id } => {
                self.dm_call_end(&channel_id);
                Ok(())
            }
            RealtimeCommand::SoundboardPlay {
                channel_id,
                sound_id,
            } => {
                self.soundboard_play(&channel_id, &sound_id);
                Ok(())
            }
        }
    }

    pub fn update_presence(&self, status: &str) {
        let _ = self.client.emit("presence:update", json!(status));
    }

    pub async fn disconnect(&self) {
        emit_listening_activity(&self.client, None, None);
        platform::set_current_media_track(None);
        let _ = self.client.disconnect().await;
    }
}

fn emit_listening_activity(client: &Client, track: Option<&MediaTrack>, url: Option<String>) {
    let payload = match track {
        Some(t) => {
            let now = Utc::now();
            let (started_at, ends_at) = match (t.length_ms, t.position_ms) {
                (Some(len), Some(pos)) if len > 0 => {
                    let start = now - ChronoDuration::milliseconds(pos as i64);
                    let end = start + ChronoDuration::milliseconds(len as i64);
                    (Some(start.to_rfc3339()), Some(end.to_rfc3339()))
                }
                _ => (None, None),
            };
            let image_url = t
                .art_url
                .as_deref()
                .filter(|u| u.starts_with("https://"))
                .map(str::to_string);
            let resolved_url = url
                .or_else(|| t.url.clone())
                .filter(|u| u.starts_with("https://"));
            let details = (!t.artist.trim().is_empty()).then(|| t.artist.clone());
            let album = (!t.album.trim().is_empty()).then(|| t.album.clone());
            json!({
                "kind": "music",
                "activity": {
                    "name": t.title,
                    "details": details,
                    "source": t.app_name,
                    "album": album,
                    "url": resolved_url,
                    "imageUrl": image_url,
                    "startedAt": started_at,
                    "endsAt": ends_at,
                }
            })
        }
        None => json!({
            "kind": "music",
            "activity": serde_json::Value::Null,
        }),
    };
    let _ = client.emit("activity:rpc", payload);
}

fn spawn_media_presence_poller(client: Client, tx: Sender<RealtimeEvent>) {
    crate::runtime::spawn(async move {
        let mut last_key: Option<(String, String, String, String)> = None;
        let mut interval = tokio::time::interval(Duration::from_secs(5));
        loop {
            interval.tick().await;
            if tx.is_closed() {
                break;
            }
            if !platform::is_media_presence_enabled() {
                if last_key.take().is_some() {
                    platform::set_current_media_track(None);
                    emit_listening_activity(&client, None, None);
                }
                continue;
            }
            let track = media_presence::detect_playing_track().await;
            let next_key = track.as_ref().map(MediaTrack::identity_key);
            platform::set_current_media_track(track.clone());
            if next_key != last_key {
                last_key = next_key;
                let url = track.as_ref().and_then(|t| t.url.clone());
                emit_listening_activity(&client, track.as_ref(), url);
            }
        }
    });
}

fn spawn_heartbeat(client: Client, tx: Sender<RealtimeEvent>) {
    crate::runtime::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(60));
        loop {
            interval.tick().await;
            if tx.is_closed() {
                break;
            }
            if client.emit("presence:heartbeat", json!("online")).is_err() {
                break;
            }
        }
    });
}