# OrangChat

OrangChat is chat platform with end-to-end encrypted DMs. Clients connect to self-hostable Rust backend or to public instance at [chat.oranges.lt](https://chat.oranges.lt).

<p align="center">
  <a href="https://chat.oranges.lt">
    <img src="https://img.shields.io/badge/instance-chat.oranges.lt-2563eb" alt="Public instance">
  </a>
  <a href="https://chat.oranges.lt/download/android">
    <img src="https://img.shields.io/badge/Android%20APK-chat.oranges.lt%2Fdownload%2Fandroid-16a34a" alt="Android APK">
  </a>
  <a href="LICENSE">
    <img src="https://img.shields.io/github/license/Orang-Studio/OrangChat" alt="GPLv3 License">
  </a>
</p>

## Features

- End-to-end encrypted DMs and group DMs
- Servers with channels, roles, invites, member management, and a moderation audit log.
- Reactions, replies, message search, a full-screen media viewer, and voice messages.
- Voice and video calls through LiveKit.
- QR sign-in, TOTP two-factor authentication, and passkey sign-in.
- Bot SDKs for TypeScript and Python, and a marketplace of community plugins and themes.
- Eleven languages plus Pirate and LOLCAT variants. Translation fixes and new locales are served by the server without an app update.
- Native clients for Android and desktop (Rust + GPUI), a web client (React).

Clients require an OrangChat server. Use the public instance at [chat.oranges.lt](https://chat.oranges.lt), or run the backend with the repository's `docker-compose.yml`.

## Usage

1. Open the web client at [chat.oranges.lt](https://chat.oranges.lt), or install the Android APK from Releases or the settings of website.
2. Create an account, or sign in on another device by scanning the QR code under **Settings > Encryption > Add another device**.
3. Create or join a server and start a DM. each device pair has a safety number that can be compared.

## Supported platforms

| Platform            | Details                                                                                                               |
| ------------------- | --------------------------------------------------------------------------------------------------------------------- |
| Android 12+         | Kotlin + Jetpack Compose, Material 3. Signed APK with updates delivered over HTTPS from the server.                   |
| Web                 | Modern Chrome, Firefox, Safari, and Edge (React + Vite).                                                              |
| Desktop (native)    | Rust + GPUI client for Linux and Windows (`platforms/desktop`).                                                       |
| Desktop (Electron)  | Windows/Linux shell that loads the web client, with a tray icon and automatic updates (`platforms/desktop-electron`). |

## Repository layout

| Path                                    | Contents                                                                 |
| --------------------------------------- | ------------------------------------------------------------------------ |
| `platforms/android/`                    | Native Android client (`Kotlin`, Jetpack Compose)                        |
| `platforms/web/`                        | React web client (`@orangchat/client`)                                   |
| `platforms/desktop/`                    | Native client in Rust + GPUI (`orangchat-desktop`)                       |
| `platforms/desktop-electron/`           | Electron desktop shell (`@orangchat/desktop`)                            |
| `packages/server-rs/`                   | Rust backend (`orangchat-server`, axum + Socket.IO)                      |
| `packages/e2ee-rs/`                     | Rust E2EE protocol core (`orangchat-e2ee`)                               |
| `packages/shared/`                      | Shared TypeScript code (`@orangchat/shared`)                             |
| `packages/bot/`, `packages/bot-python/` | Bot SDKs (`@orangchat/bot`, `orangchat`)                                 |
| `packages/marketplace/`                 | Plugin and theme marketplace (`@orangchat/marketplace`, submodule)       |
| `prisma/`                               | Postgres schema and migrations                                           |

## Privacy

OrangChat does not include advertisements, analytics, user tracking, or paid features, and does not depend on third-party cloud. Media, calls, and translation catalogs are provided by the selected server, so self-hosting keeps that data under the operator's control.

## Security limitations

End-to-end encryption protects message content, not metadata. The server operator can see who communicates with whom and when. The design and its limits are documented in. Self-hosting moves that trust boundary to your own server. OrangChat is not affiliated with, endorsed by, or associated with Discord, Meta, or any other platform. We made this platform to combat the EU dumb policies and UK's kids safety obsession. Fuck Meta, fuck Ursula

## Some other info

- [Community translations](https://oranges.lt/translate/) - Weblate translation project
- [GitHub Issues](https://github.com/Orang-Studio/OrangChat/issues) - bugs and feature requests
- [Wiki](https://github.com/Orang-Studio/OrangChat/wiki) - additional documentation

## Star History

<p align="center">
  <a href="https://www.star-history.com/#Orang-Studio/OrangChat&Date">
    <picture>
      <source
        media="(prefers-color-scheme: dark)"
        srcset="https://api.star-history.com/svg?repos=Orang-Studio/OrangChat&type=Date&theme=dark"
      >
      <source
        media="(prefers-color-scheme: light)"
        srcset="https://api.star-history.com/svg?repos=Orang-Studio/OrangChat&type=Date"
      >
      <img
        src="https://api.star-history.com/svg?repos=Orang-Studio/OrangChat&type=Date"
        alt="OrangChat star history chart"
      >
    </picture>
  </a>
</p>

## License

OrangChat whole monorepo is available under the [GPLv3 License](LICENSE).