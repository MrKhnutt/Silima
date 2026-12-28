# ![Alt text](./media/logo/silimaLogoWhite.svg)

Silima is an open-source, self-hosted platform for collective networked gameplay. Groups of users connect through a browser and collectively control a game running on the host computer by submitting or voting on controller inputs. The host manages the session through a separate administrative interface and presents gameplay on a shared display. Browser-based gameplay streaming, trivia, and additional educational activities are planned features.

> **Status:** Silima is currently being actively developed.

## Quick Start

Silima requires RetroArch on the host computer and a web browser on each participating device. RetroArch must be configured to accept Network RetroPad input. Silima does not require installation or administrator privileges for normal use.

### Windows

1. Download and extract the latest Windows release.
2. Start RetroArch and enable the Network RetroPad.
3. Run `silima.exe` from the extracted application directory.

### Linux

1. Download and extract the latest Linux release.
2. Start RetroArch and enable the Network RetroPad.
3. Run `./silima` from the extracted application directory.

### First-Time Setup

On first launch, Silima opens a local setup page. Choose a server name, an administrator password, and a save directory. Silima uses these settings to generate its configuration and locate its session logs. The setup page is served on the host computer only.

### Joining a Session

After setup, Silima opens the student controller and administrative interface on the host. Student devices must be able to reach the host over the local network.

| Interface | Address (example server name: `classroom`) |
|---|---|
| Student controller | `http://silima-classroom.local:42699` |
| Administrator | `http://silima-classroom.local:42614` |

These names use local mDNS discovery. If the network or a device does not support mDNS, use the host IP addresses displayed in Silima's terminal instead, with the same ports.

Sign in to the administrator interface with the password established during setup. The dashboard displays connected voters, the active gamemode, input polling results, session configuration, and recent server messages. The administrator can change the gamemode, adjust voting intervals, pause or resume collective inputs, and shut down the session. Pausing Silima suspends collective input transmission; it does not pause RetroArch itself.

Persistent settings are managed in `config.yaml`. See the [Configuration Reference](CONFIGURATION.md) for details.

## ToDo List

### Currently Working On:

- 0.2.0 release preparation and runtime verification
- Configuration validation and service recovery
- Student voting on gamemodes (optional for 0.2.0)
- Additional voting modes

### Suspended:

- Thread sync and Alerts
- Build Sync and server/client hash enforcement
- Meritocracy / Typing Trainer
- Configuration migration (consider for 1.0)

<details>

<summary><strong>Full ToDo List</strong></summary>

✅ Implemented · 🔨 In progress / partially implemented · ⬜ Planned · ⏸️ Suspended

### Server Side

- ✅ Atomic Client Identity
- ✅ Per User Voting
- ✅ Shared State Architecture
- ✅ Common Voting Functions
- 🔨 Vote Resolution
    - 🔨 Game Modes
        - ✅ Anarchy (interval-based; immediate input dispatch pending)
        - ✅ Democracy
        - ⬜ Hegemony
        - ✅ Heterodoxy
        - ⬜ Isocracy
        - ⏸️ Meritocracy
        - ✅ Paused
        - ⬜ Polyarchy
        - ✅ Sortition
    - ⬜ Student Game Mode Voting
    - ⏸️ Spam Protection
    - ✅ Polling Behavior Broadcast
- ✅ WebSocket Connection/Disconnection and Graceful Shutdown
- ⬜ WebSocket Reconnection and Service Recovery
- ✅ Build Hashing and Directory Manifest
- ⏸️ Build Sync
- ⏸️ JS Hash Query Strings for Cache Updates
- ⏸️ Build.rs Hash Comparison for Manifest Updates
- ⬜ Unit Testing (planned for 0.2.2)

### Client UI

- Controller Elements
    - ✅ Connection Status
    - ⏸️ Room/Game
    - ⬜ Selected Vote
    - ⬜ Polling Stats
    - ⬜ Gamemode
- ⬜ Controller Themes
    - ⬜ GBC Controller
    - ⬜ N64 Controller
    - ⬜ GBA Controller
- ⬜ Map Buttons to KeyPress

### UX

- ⬜ Randomly Generated Nicknames/Avatars
- ⬜ Limited Chat
- ⬜ Reactions & Explosions
- ⬜ Spectator Mode
- ⬜ Settings and Keybindings in Cache
- ⬜ Frame-per-Action Streaming

### Administration

- ✅ Administration Dashboard and Options Explorer
- ✅ Administrator Authentication
- ✅ Optional GitHub Release Notifications
- ✅ Live Session Status and Voter Registry
- ✅ Sortable Student Table
    - ⬜ Registered Name and Screen Name Data
- ⬜ Lockable Controls
- ✅ Game Mode Toggle
- ⬜ Theme Selection
- ✅ Input Reporting and Live Poll Results
- ⬜ Kick-Screen
- ⬜ Refreshable Expiring Join Key
- ✅ Pause/Resume
- ✅ Runtime Voting Period Controls
- ⬜ Game Mode Change Vote Threshold and Voting Policy
- ⬜ Frame-per-Action Toggle
- 🔨 Config Work
    - ✅ First-Time Setup and Default Configuration Recovery
    - ✅ Configuration Viewer
    - ⬜ Configuration Validation
    - ⬜ Persistent Settings Editor
    - ⏸️ Configuration Migration
- ✅ Behavior Logging
    - ✅ Admin Log Pane (live server messages)
    - ✅ Structured File Logging via MPSC
    - ✅ Current and Previous Session Log Rotation

### Emulation Integration Layer

- ✅ RetroArch Input Transmission Service
- ✅ Configurable Button Hold Duration
- ⬜ RetroArch Process Detection
- ⬜ Window and Frame Capture & Transmission
- Client Interaction & Trivia Overlays
    - ⬜ Server Reaction (Explosion)
    - ⬜ Server Transmission/Client Capture
    - ⬜ Democracy Trivia
    - ⬜ Anarchy Trivia
- ⬜ Emulation Setting Generation

### Network Integration

- ✅ Network Controller Binding
- ✅ mDNS Registration and Daemon Monitoring
- ⬜ mDNS Discovery Reliability and Service Recovery
- ⬜ Administrative Rate Limiting

### Misc

- ✅ Script to Normalize SVGs
- ⬜ Run Script if Icons Have Changed
- ⬜ Integrate Script into Rust
- ⬜ Manually Invoke Script from Build Command/Admin Menu
- ✅ Windows and Linux Release Packaging
- ⬜ SHA256 Checksum Generation on Releases
- 🔨 Windows Metadata Generation (icon embedded)
- ⬜ OSS Code Signing through SignPath

### Release Verification

- ⬜ Test logging, shutdown, and log rotation with connected clients
- ⬜ Verify mDNS discovery and direct IP connections
- ⬜ Verify voting modes, polling, and RetroArch input timing
- ⬜ Validate Windows and Linux 0.2.0 builds
- ⬜ Verify release notification, opt-out, and offline behavior

</details>

## Features

- Browser-based game controller with per-user voting
- Real-time communication using WebSockets
- Implemented gamemodes: Anarchy (interval-based), Democracy, Heterodoxy, Sortition, and Paused
- Authenticated administration dashboard with live session state, voter registry, and poll reporting
- Optional release availability notification in About (enabled by default; no automatic updates)
- Configurable voting intervals and RetroArch button hold duration
- Local mDNS service discovery, with direct IP connections as an alternative
- Structured, local session logs with current and previous session retention
- RetroArch network controller integration
- Teacher keyboard control remains available

See the ToDo List above for features under development.

## Technologies Used

- Rust
- Axum
- Tokio
- HTML / CSS / JavaScript
- WebSockets
- UDP / RetroArch

## Security

Silima is designed to operate within a local network without requiring internet access, administrator privileges, student accounts, or personally identifying student information. Administrative commands require password authentication. Communication uses unencrypted HTTP and WebSocket connections, however, so the administrator interface should be restricted to trusted devices. Local session logs contain temporary client IDs, connection events, voting outcomes, errors, and administrative activity; Silima does not transmit these logs to an external service. After successful administrator authentication, the administrator's browser optionally checks the public GitHub Releases API once per tab session; this check is enabled by default and can be disabled with `administration.check-for-updates: false`. No student or credential data is deliberately sent, and the check does not affect offline operation. See [SECURITY.md](SECURITY.md) and the Information Security Reference for deployment and data retention details.

## Documentation

- [Configuration Reference](CONFIGURATION.md): setup, YAML settings, gamemode defaults, and log locations.
- [Security Overview](SECURITY.md): network activity, authentication, and local data retention.
- [Accessibility Statement](ACCESSIBILITY.md): current accessibility status and development roadmap.
- **Silima Information Security Reference** (`Silima-Information-Security-Reference.pdf` in releases): detailed deployment and security information for institutional IT reviewers. [LaTeX source](https://github.com/MrKhnutt/Silima/tree/main/documentation/security).
- **Game Content Usage and Copyright Reference** (`Silima-Game-Content-Usage.pdf` in releases): intended gameplay broadcasting functionality, publisher policies, and copyright considerations. [LaTeX source](https://github.com/MrKhnutt/Silima/tree/main/documentation/fair-use).

## License

Silima is free and open-source software licensed under the GNU General Public License, Version 3 (GPLv3).

You are free to use, study, modify, and redistribute Silima. Any modified versions distributed to others must also comply with GPLv3, including its source-code availability requirements.

Silima is provided without warranty or guaranteed technical support.

See LICENSE for the complete license terms.

Note: This license applies to Silima itself. Third-party software, copyrighted games, and associated assets remain subject to their respective licenses.
