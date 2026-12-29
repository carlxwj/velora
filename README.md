<div align="center">

<img src="docs/images/logo.png" width="112" alt="Velora logo">

# Velora

**A light, native desktop client for Discord, written in Rust, with a Liquid Glass theme.**

[![Release](https://img.shields.io/github/v/release/carlxwj/velora?label=version&color=6d4aff)](https://github.com/carlxwj/velora/releases/latest)
[![Windows build](https://github.com/carlxwj/velora/actions/workflows/windows.yml/badge.svg)](https://github.com/carlxwj/velora/actions/workflows/windows.yml)
[![Licence](https://img.shields.io/badge/licence-PolyForm%20Noncommercial-6d4aff)](LICENSE)

[Download](#download) · [What Velora adds](#what-velora-adds) · [Features](#features) · [Build from source](#build-from-source) · [Privacy](#privacy) · [Credits](#credits)

<img src="docs/images/liquid-glass.webp" alt="Velora with the Liquid Glass theme: a server's chat on see-through rounded panels">

</div>

> [!WARNING]
> **Velora is unofficial.** It isn't made, endorsed or supported by Discord, and Discord's Terms of Service
> don't allow third-party clients. Using one can get your account limited or banned. You use it at your own
> risk. To look around without an account, start it with `--demo`.

Velora is one program that draws its own interface: no Electron and no browser running behind it. It is a
modified version of [RustCord](https://github.com/VRonGitHub/RustCord) by VRonGitHub, whose work it builds on.

## What Velora adds

Everything in this section is new compared to RustCord 0.4.58. The [changelog](CHANGELOG.md) has the full list.

### Liquid Glass

See-through panels with rounded corners, floating bars and a blurred backdrop: your own picture, or the
desktop behind the window. Pick it in **Settings → Appearance**, beside Classic, macOS and Horizontal.

| Home | Voice |
| --- | --- |
| <img src="docs/images/liquid-glass-home.webp" alt="The friends page in Liquid Glass"> | <img src="docs/images/liquid-glass-voice.webp" alt="A voice channel in Liquid Glass"> |

### Voice and streams

- A redesigned voice page, whose tiles and controls keep their shape in small windows
- Activities in calls: see what is running, start one, or join a friend's
- The preview of your own stream runs at up to 60 fps
- Leaving full screen or changing the theme while you share no longer leaves a black or frozen window

### Profile and music

- Your profile is its own editor: board, activity and wishlist, with a live preview
- A player at the bottom of the sidebar for Spotify, Deezer and Apple Music, with the covers
- Console games with their own icons, and covers for games whose icon is too small

<img src="docs/images/profile.webp" alt="Your own profile, with its board and live preview">

### Also new

- Server welcome pages, and new event and invite cards
- A complete French translation, on top of the 31 other languages
- Its own identity: logo, violet accent, 124 interface icons and every built-in picture
- Four plugins fewer: FakeNitro, FakeMessage, MessageLogger and ShowHiddenChannels are gone. They bypassed
  paid features, faked or kept other people's messages, or showed what an account has no access to.

## Themes

| Classic | macOS |
| --- | --- |
| <img src="docs/images/theme-classic.webp" alt="The Classic theme"> | <img src="docs/images/theme-macos.webp" alt="The macOS theme"> |

Velora also reads Vencord and BetterDiscord theme files, and has light, ash, dark, onyx and gradient colours.

## Features

| | |
| --- | --- |
| **Chat** | Markdown, replies, reactions, emoji, GIFs, stickers, polls, uploads, threads, forums, search, slash commands, scheduled messages, inbox |
| **Servers** | Folders, permissions, events, stages, discovery, server and channel settings, moderation view, onboarding |
| **Voice** | Calls, camera with blurred or picture backgrounds, noise suppression, echo cancellation, soundboard, push to talk, end-to-end encryption (DAVE) |
| **Streaming** | Screen or window with sound, up to 1440p and 60 fps where your account allows it; up to four streams at once |
| **Profiles** | Decorations, nameplates, connections, statuses, Rich Presence |
| **Desktop** | Tray icon, notifications, several accounts, game overlay, global shortcuts, 50 to 200 % zoom |

### Plugins

Rencord is the plugin system Velora inherits from RustCord. It is inspired by Vencord, but its plugins are
written for this client. More than 60 are built in, all in **Settings → Rencord Plugins**, for example:

| Plugin | What it does |
| --- | --- |
| ClearURLs | Strips tracking parameters from the links you send |
| Translate | Translates messages on your PC, with Firefox's offline models |
| CompressToFit | Compresses a file that is over your upload limit before it is sent |
| BetterFolders | Gives an open folder's servers a column of their own |
| TextReplace | Applies your own find-and-replace rules to what you send |
| AnonymiseFileNames | Renames the files you upload |
| BetterSessions | Names your devices and tells you about new sessions |
| MusicRichPresence | Shows what you play from Last.fm or ListenBrainz |

## Download

**Windows 10 (1903 or newer) and Windows 11, 64-bit:** get `VeloraSetup-<version>.exe` from the
[latest release](https://github.com/carlxwj/velora/releases/latest). It installs for your Windows account only,
without administrator rights. To remove it, use **Settings → Apps**.

The installer isn't signed with a paid certificate, so SmartScreen may show "Windows protected your PC". Before you
choose **More info → Run anyway**, you can compare the file with the `.sha256` beside it:

```powershell
Get-FileHash .\VeloraSetup-1.3.0.exe
```

**Linux and macOS:** RustCord's support for them is still in the code, but no Velora build has been tested there.
Build it from source, and expect rough edges.

## Build from source

You need Rust 1.98 or newer, Git, CMake, LLVM, NASM and the Visual Studio C++ Build Tools. Once, in PowerShell:

```powershell
winget install -e --id Rustlang.Rustup
winget install -e --id Git.Git
winget install -e --id Kitware.CMake
winget install -e --id LLVM.LLVM
winget install -e --id NASM.NASM
winget install -e --id Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```

NASM doesn't add itself to PATH. Do it, then open a new terminal:

```powershell
[Environment]::SetEnvironmentVariable("Path", [Environment]::GetEnvironmentVariable("Path", "User") + ";$env:LOCALAPPDATA\bin\NASM", "User")
```

```powershell
git clone https://github.com/carlxwj/velora.git
cd velora
cargo run --release -- --demo   # simulated servers, no account needed
cargo run --release             # log in with your account
```

`.\build-installer.cmd` writes the installer and its checksum to `dist\`.

<details>
<summary>Linux and macOS packages</summary>

`packaging/linux/package.sh` and `packaging/macos/package.sh` build the packages; the comments at the top of each
script say what they need.

</details>

## Privacy

- There is no telemetry: Velora has no server of its own and sends nothing to its author.
- You log in on Discord's own page. The session token is kept in Windows Credential Manager (the
  Keychain on macOS, the desktop's keyring on Linux) and only ever goes to discord.com.
- Velora presents itself to Discord as its web client. That doesn't make it allowed.
- Saved data (servers, recent messages) stays in `%LOCALAPPDATA%\Velora`, encrypted for your Windows account,
  and is deleted when you log out. On Linux and macOS it is in a private folder, not encrypted yet.
- Velora never installs an update by itself. It asks GitHub about new versions only if you switch that on.

<details>
<summary>Everything Velora connects to</summary>

| Host | When |
| --- | --- |
| discord.com, discord.gg, discord.media, Discord's CDN | Always: this is the service it is a client for |
| jsDelivr | Emoji pictures (Twemoji) |
| Hosts of pictures and players in messages (YouTube, Twitch, Tenor…) | When a message shows them |
| hCaptcha, Cloudflare Turnstile | When Discord asks for a captcha; you solve it yourself |
| Spotify's API | The player and Listen Along, if your account is connected to it |
| SoundCloud, Deezer, Apple's iTunes search | To find the page and cover of the song one of them is playing (title and artist are sent). Switch it off in Settings → Activity Privacy |
| Last.fm, ListenBrainz, MusicBrainz | Only with the MusicRichPresence plugin |
| Mozilla's download server | Only with the Translate plugin, once per language |
| usrbg.is-hardly.online | Only with the USRBG plugin |
| Addresses in a theme you add | When you use that theme |
| GitHub | Only with "Check for new versions" on |

</details>

Found a security problem? Please use the private form described in [SECURITY.md](SECURITY.md).

## How it's built

| Folder | What's in it |
| --- | --- |
| `apps/velora` | The app: interface (egui), account data, demo mode |
| `apps/setup` | The Windows installer and uninstaller |
| `crates/discord` | Data models, REST client, gateway |
| `crates/voice` | Calls, camera and screen sharing, with encryption |
| `crates/rencord` | Plugins and the theme translator |
| `crates/nowplaying` | What is playing on the PC |
| `crates/vendor` | Patched versions of egui's window, renderer and text code |
| `packaging` | Linux and macOS packages |

Want to help? Start with [CONTRIBUTING.md](CONTRIBUTING.md).

## Credits

Velora exists because of **[RustCord](https://github.com/VRonGitHub/RustCord)** by
[VRonGitHub](https://github.com/VRonGitHub) and its contributors, who wrote most of its code. Its voice code comes from
[Serein](https://github.com/ViceVerse-cz/Serein), the glass of its Liquid Glass theme from rust-glass by Mohammad Amara, its icons from [Phosphor](https://phosphoricons.com) and
[Simple Icons](https://simpleicons.org), and many plugin ideas from [Vencord](https://github.com/Vendicated/Vencord).
[CREDITS.md](CREDITS.md) names everyone, and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) has the licence texts.

## Licence

[PolyForm Noncommercial License 1.0.0](LICENSE), like RustCord: you may use, change and share Velora for any
noncommercial purpose, with this notice:

> Required Notice: Copyright (c) 2026 VRonGitHub (https://github.com/VRonGitHub/RustCord)

`crates/voice` is under MIT OR Apache-2.0.

Discord is a trademark of Discord Inc. Velora isn't affiliated with it. Other names and logos belong to their owners.
