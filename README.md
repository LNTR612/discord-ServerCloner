# ServerCloner

A [Vencord](https://github.com/Vendicated/Vencord), [Equicord](https://github.com/Equicord/Equicord) and [Sunbird](https://github.com/sunbird-tools/sunbird) plugin that copies a Discord server's layout to a new server or to one you already manage.

Right click a server, choose **Copy Server**, pick where it goes and what to copy.

## Features

- Copy to a brand new server, or into any server where you are an administrator
- Choose exactly what gets copied
- Keeps role order, colors and permissions
- Keeps categories, channel settings and channel permissions
- Live progress and a stop button when copying into an existing server
- Never deletes anything

## What gets copied

| Option | Details |
| --- | --- |
| **Name** | The server name |
| **Icon** | The server icon. Animated icons become a still image |
| **Roles** | Names, colors, order and permissions, including `@everyone` |
| **Channels** | Categories, text, voice, announcement, stage, forum and media channels with their settings |
| **Channel Permissions** | Who can see and use each channel. Needs both Roles and Channels |

### What does not get copied

- Messages, members, emojis, stickers and webhooks
- Bot roles and other managed roles
- Role icons and gradient role colors
- Permissions given to a single member, unless that member is already in the target server

## Supported clients

| Client | Supported |
| --- | --- |
| Vencord on Discord Stable, PTB and Canary | Yes |
| Equicord on Discord Stable, PTB and Canary | Yes |
| Vesktop | Yes |
| Equibop | Yes |
| Browser extension and userscript | Yes |
| Sunbird on desktop | Yes, with the Rust version in [`sunbird`](sunbird) |
| BetterDiscord and other mods | No |

It works on Windows, Linux and macOS.

## Installation

### Vencord and Equicord

Custom plugins need a source install of [Vencord](https://docs.vencord.dev/installing/) or [Equicord](https://github.com/Equicord/Equicord#installing--uninstalling). The normal installer does not support them.

1. Open your Vencord or Equicord folder and clone this repository into `src/userplugins`:

   ```sh
   git clone https://github.com/LNTR612/ServerCloner.git src/userplugins/ServerCloner
   ```

2. Build it for your client:

   | Client | What to do |
   | --- | --- |
   | **Discord** | Run `pnpm build`, then `pnpm inject` |
   | **Vesktop** | Run `pnpm build`. In Vesktop's settings press **Open Developer Settings** and set **Vencord Location** to Vencord's `dist` folder |
   | **Equibop** | Run `pnpm build`. In Equibop's settings press **Open Developer Settings** and set **Equicord Location** to Equicord's `dist` folder |
   | **Browser** | Run `pnpm buildWeb` and install the extension from the `dist` folder |

3. Fully restart your client. The plugin is on by default, and you can turn it off in the **Plugins** settings.

#### Updating

```sh
git -C src/userplugins/ServerCloner pull
pnpm build
```

### Sunbird

1. In Discord open **Settings**, then **Sunbird**, then **Plugins**.
2. Press **Install from URL** and paste this link:

   ```
   https://github.com/LNTR612/ServerCloner/blob/main/sunbird/server-cloner.wasm
   ```

You can also download [`server-cloner.wasm`](sunbird/server-cloner.wasm) and use **Install from File**. The right click menu needs the desktop client, so it does not work on Android or iOS.

To build it yourself you need the toolchain in [`rust-toolchain.toml`](sunbird/rust-toolchain.toml) and `wasm-opt` from Binaryen:

```sh
cargo install --locked --git https://github.com/sunbird-tools/sunbird --rev 8e0c24c295da665348d41b80b45263229f375b1c plugin-pack
cd sunbird
plugin-pack server-cloner --out dist
```

## Usage

1. Right click a server in the server list and choose **Copy Server**.
2. Choose **New Server**, or pick one of your servers from the list.
3. Turn the options on or off.
4. Press **Copy**.

## New server or existing server

| | New server | Existing server |
| --- | --- | --- |
| **Requests sent** | One | One per role and channel |
| **Name and icon** | On by default | Off by default |
| **Existing content** | None | Kept, copies are added next to it |
| **Stop button** | No | Yes |

A new server is faster and easier on Discord's rate limits. If Discord asks for a wait of up to a minute, the plugin waits and continues. If the wait is longer, it stops and tells you.

Copying into an existing server again adds everything a second time, so remove the first copy before retrying.

## Good to know

- Announcement, stage and media channels need a Community server. In other servers they become text, voice and forum channels.
- Voice bitrate is lowered to the highest value the target server's boost level allows.
- Copying **Roles** into an existing server replaces its `@everyone` permissions.
- Check role order and permissions before inviting people.

## Disclaimer

Client mods are against Discord's Terms of Service, and copying into an existing server sends many requests from your account. Use it at your own risk, and only copy servers you have the right to copy.

## License

Copyright (c) 2026 LNTR612

Licensed under [GPL-3.0-or-later](LICENSE).
