# Bots

OrangChat bots are user accounts driven by code. They can post messages, add reactions, read channel history, and respond to real-time events. They appear in the member list with a `BOT` label beside the name.

The official SDKs are `@orangchat/bot` for JavaScript/TypeScript and `orangchat` for Python. Neither is required: bots can be written directly against the REST API and the Socket.IO gateway.

## 1. What a bot is

A bot is a `User` row with `isBot = true` and an `ownerId`. This is not an internal detail: bots work everywhere without a parallel API. Message authorship, server membership, roles, and the permission bitfield all key on `User`, so a bot is subject to exactly the same permission checks as a person, and anything expressible with roles can be applied to it.

This has the following consequences:

- A bot has no password and no email address it can receive mail at. It cannot sign in to the apps, reset anything, or be recovered; its token is the only credential it can present.
- A bot **cannot read DMs.** See §5.
- Deleting the owner's account deletes their bots.

## 2. Creating a bot

Select **Developers → New bot**. The Developers page is in the sidebar beside Friends, or directly at `/developers`. The bot and its first token are created in one step. The token is shown **once**; the server stores only a SHA-256 digest and cannot display it again. If it is lost, mint a new one.

An owner may hold up to 25 bots, and each bot may hold up to 5 concurrent tokens. Multiple tokens allow rotation without downtime: mint the new token, deploy it, then revoke the old one.

### Inviting a bot to a server

From the same screen, select a server and add the bot. This requires `MANAGE_SERVER` on the target server. The bot joins with the server's `@everyone` defaults; grant additional permissions from the roles screen as with any other member.

The requested permission bitfield is **intersected with what the inviter holds**. Inviting a bot cannot grant permissions the inviter does not have; this is the same rule that applies when editing a role.

## 3. Authentication

Every request carries the token under the `Bot` scheme:

```http
Authorization: Bot <token>
```

The scheme is `Bot`, not `Bearer`. It identifies the credential type explicitly instead of requiring the server to infer it from the token format, and it is what the SDKs send.

The gateway uses the same string in its handshake:

```js
io('https://orangchat.lt', { auth: { token: `Bot ${token}` } })
```

### What a bot token cannot do

Bot tokens are refused outright on the routes that belong to a person: `/auth/*`, `/security/*`, `/e2ee/*`, `/connections/*`, `/drafts/*`, `/push/*`, and `/friends/*`. A leaked bot token cannot delete the owner's account, read their sessions, touch key material, or mint more bots.

Because `/auth/me` is among those routes, a bot requests **`GET /api/bot/me`** for its own identity instead.

## 4. The gateway

The gateway is the same Socket.IO namespace used by people's clients. On connect, a bot joins the room of every server it is a member of and receives that traffic with no further setup; there is no subscribe step and there are no intents. What a bot can see is determined entirely by where it has been invited and what permissions it holds there.

Events delivered to a bot:

| Event | Meaning |
| --- | --- |
| `message:new` | A message was posted |
| `message:updated` | A message was edited |
| `message:deleted` | A message was deleted |
| `reaction:add` / `reaction:remove` | A reaction changed |
| `typing` | Someone started typing |

Sending, editing, deleting, and reacting are acknowledged emits of the shape `{ ok, data }` / `{ ok: false, error }`:

| Emit | Payload |
| --- | --- |
| `message:send` | `{ channelId, content, replyToId?, attachmentIds? }` |
| `message:edit` | `{ channelId, messageId, content }` |
| `message:delete` | `{ channelId, messageId }` |
| `reaction:add` / `reaction:remove` | `{ channelId, messageId, emoji }` |

Posting is also available over REST as `POST /api/channels/:channelId/messages`, which is what both SDKs use for sending.

### Rate limits

Message sending is capped at 60 per 5 seconds per bot, six times a person's allowance, because answering one trigger with several replies is normal bot traffic rather than abuse. The coarse per-IP API ceiling (600/min) still applies to REST calls. Bucketing those calls on the credential would mean trusting an unverified header to select the bucket, which is a bypass, so REST calls remain bucketed by IP.

## 5. Bots cannot read DMs

Every DM and group DM is end-to-end encrypted with no opt-out ([docs/E2EE.md §1](E2EE.md#1-threat-model)). The server holds only ciphertext and has no key, so it has no plaintext to provide to a bot. A bot added to a DM would receive envelopes it cannot open.

Both SDKs therefore **drop encrypted messages before they reach the handler**, rather than delivering them as blank messages. Server text channels are plaintext and are the entire surface a bot works on.

This is a property of the encryption design, not a limitation that can be lifted later.

## 6. JavaScript / TypeScript

```bash
npm install @orangchat/bot
```

```ts
import { Client } from '@orangchat/bot';

const client = new Client({ token: process.env.BOT_TOKEN! });

client.on('ready', (self) => console.log(`Signed in as @${self.username}`));

client.on('messageCreate', async (message) => {
  if (message.content === '!ping') await message.reply('pong');
});

await client.login();
```

`messageCreate` provides the message plus `reply`, `replyTo`, `react`, and `delete`. Other events: `messageUpdate`, `messageDelete`, `reactionAdd`, `reactionRemove`, `typingStart`, `error`, `disconnect`.

`client.rest` exposes the REST surface directly (`me`, `servers`, `channel`, `sendMessage`, `history`).

## 7. Python

```bash
pip install orangchat
```

```python
import os
from orangchat import Client

client = Client(os.environ["BOT_TOKEN"])

@client.event
async def on_ready(user):
    print(f"Signed in as @{user.username}")

@client.event
async def on_message(message):
    if message.content == "!ping":
        await message.reply("pong")

client.run()
```

Handlers are registered by name: `on_message` handles `message`. Events: `ready`, `message`, `message_update`, `message_delete`, `reaction_add`, `reaction_remove`, `typing`, `disconnect`. Handlers may be synchronous or asynchronous; an exception in one is logged rather than terminating the gateway.

Use `await client.start()` instead of `client.run()` inside an existing event loop.

## 8. Both SDKs ignore the bot's own messages

A bot that replies to itself loops indefinitely; this is a common failure mode for new bots. Both SDKs drop messages authored by the bot before they reach a handler, so the loop cannot occur through a missing check.

If observation of the bot's own output is required, read it back from `client.history(...)` rather than from the event stream.

## 9. Self-hosting

Point the SDK at your own deployment:

```ts
new Client({ token, baseUrl: 'https://chat.example.com' });
```

```python
Client(token, base_url="https://chat.example.com")
```
