# ![Alt text](./media/logo/silimaLogoWhite.svg)

Silima is an open-source, self-hosted platform for collective networked gameplay. It lets groups of users connect through a browser, vote on or submit controller inputs, view shared gameplay, and interact with trivia and educational content while a host system runs and manages the played game.

> **Status:** Silima is currently being actively developed.

## Quick Start

### Windows
1. Download and extract the latest Windows release.
2. Start RetroArch and enable the Network RetroPad.
3. Run `silima.exe`.
4. Open the address displayed by Silima on student devices connected to the same local network.

### Linux
1. Download and extract the latest Linux release.
2. Start RetroArch and enable the Network RetroPad.
3. Run `./silima`.
4. Open the address displayed by Silima on student devices connected to the same local network.

Silima does not require installation or administrator privileges for normal use.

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

</details>

## Features

- Browser-based game controller
- Real-time communication using WebSockets
- Vote-based input aggregation
- RetroArch network controller integration
- Teacher keyboard control remains available

## Technologies Used

- Rust
- Axum
- Tokio
- HTML / CSS / JavaScript
- WebSockets
- UDP / RetroArch

## Security

Silima is designed to operate entirely within a local network without requiring internet access, administrator privileges, or the collection of student information. Communication currently uses unencrypted HTTP and WebSocket connections, and administrative authentication is still under development. Network administrators should restrict access to the administrative interface accordingly.

## Documentation

Documentation is currently in development. For now, see this README and the source comments for setup and implementation details.

For information about network activity, software dependencies, permissions, and known security limitations, see the Silima Information Security Reference. For information regarding game broadcasting, publisher policies, and copyright considerations, see the Game Content Usage and Copyright Reference.

## License

Silima is free and open-source software licensed under the GNU General Public License, Version 3 (GPLv3).

You are free to use, study, modify, and redistribute Silima. Any modified versions distributed to others must also comply with GPLv3, including its source-code availability requirements.

Silima is provided without warranty or guaranteed technical support.

See LICENSE for the complete license terms.

Note: This license applies to Silima itself. Third-party software, copyrighted games, and associated assets remain subject to their respective licenses.
