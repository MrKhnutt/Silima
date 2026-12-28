# ![Alt text](./media/logo/silimaLogoWhite.svg)

## Application

Silima is an open-source, self-hosted platform for collective networked gameplay. It allows groups of users to connect through a browser and collectively control a game running on the host computer. An administrator manages the session through a separate interface. Browser-based gameplay streaming and additional educational features are under development.

Source: https://github.com/MrKhnutt/Silima

License: GPLv3

## Network Activity

Silima is designed to operate over the local network. No internet connection or cloud service is required, and Silima does not send telemetry to external services. An optional update availability check is enabled by default.

| Protocol | Port | Purpose |
|---|---:|---|
| TCP (HTTP / WebSocket) | 42699 | Student interface; first-time setup binds to loopback only |
| TCP (HTTP / WebSocket) | 42614 | Administrator interface |
| UDP | 55400 | RetroArch Network RetroPad destination on the host's loopback address |
| UDP (mDNS) | 5353 | Local multicast service discovery |

The student and administrator services listen on all IPv4 interfaces after first-time setup. Network administrators should allow student devices to reach only TCP 42699 and restrict TCP 42614 to the host and authorized administrative devices. UDP 55400 does not need to be exposed to student devices. mDNS is optional for direct IP connections and may be restricted by network policy.

### Optional GitHub Release Check

After successful administrator authentication, the administrator's browser attempts one outbound HTTPS GET to `https://api.github.com/repos/MrKhnutt/Silima/releases/latest` (TCP 443) per browser tab session. The student interface and the Silima server do not make this request. The installed version is compared locally with the latest regular (non-prerelease) release tag. No student data, gameplay inputs, logs, passwords, or installed version are included in the request; GitHub may receive ordinary request metadata, including the public IP address, browser information, and the CORS Origin (the local administrative URL's scheme, hostname, and port). The request omits credentials and the Referer header.

The check times out after three seconds. If GitHub is unavailable, blocked by institutional policy, or returns an error, Silima does not retry or interrupt the session. Only the administrator's About panel indicates an available update; no updates are automatically downloaded or installed.

To opt out, set `administration.check-for-updates: false` in `config.yaml` and restart Silima before authenticating. Network administrators may block access to GitHub without affecting gameplay. The attempted-check flag and returned release tag, if any, are kept in browser session storage; if that storage is unavailable, the check is limited to once per page load.

## Administrative Access

Administrative WebSocket commands require password authentication. The administrator password is established during first-time setup and stored in `config.yaml` as an Argon2 password verifier derived from a client-generated SHA-256 digest. More than one connection may authenticate using the shared password.

HTTP and WebSocket connections are unencrypted. The digest sent during authentication is a reusable credential, not a substitute for transport encryption. Authentication attempts are not currently rate-limited. Restrict access to the administrative service and do not expose Silima directly to the public internet.

## Local Data and Logging

Students are not required to provide names, email addresses, student identification numbers, or external accounts. Silima assigns temporary numeric client IDs for each running session.

The application writes structured logs to the configured save directory:

- `logs/silima.log` — current session
- `logs/silima.previous.log` — previous session

Entries include timestamps, service/task, severity, numeric code, description, and an optional error source. They may contain temporary client IDs, connection and disconnection events, aggregate voting outcomes, controller input transmissions, errors, and administrative activity. Individual valid student submissions and raw login payloads are not intentionally logged. Passwords and authentication hashes are not intentionally recorded in session logs.

At startup, the current log is rotated to the previous log, replacing the older previous log. Logs are stored locally; Silima does not transmit them to external services. The host should restrict access to the save directory and configuration files and review logs for potentially sensitive information before sharing them.

## Permissions

Silima does not require administrator privileges. The running user must be able to read application resources, write `config.yaml` in the application working directory, and create and write files in the configured save directory.

Silima does not:

- install system services;
- modify startup settings;
- inject code into other applications;
- install browser extensions.

To remove Silima, terminate it and delete the application directory. If the configured save directory is elsewhere, remove its Silima log files separately if they are no longer needed. Remove any manually configured firewall exceptions where applicable.

## External Software

RetroArch is used separately for game execution. A standard web browser is required to access the application. Neither RetroArch nor a browser needs internet access for normal Silima operation.

## Release Verification

Release archives are available from the [GitHub Releases page](https://github.com/MrKhnutt/Silima/releases). The packaged Silima Information Security Reference includes autogenerated release information identifying the version, source commit, and build date. Standalone SHA-256 release checksums and code signing are planned; do not interpret the build's internal source and client hashes as release verification checksums.

## Reporting Security Issues

Potential vulnerabilities may be reported through the repository's [security reporting page](https://github.com/MrKhnutt/Silima/security), where private reporting is available, or through an appropriate private channel. Avoid publishing sensitive vulnerability details, passwords, configuration files containing password verifiers, or unredacted session logs.

For additional detail, see the Silima Information Security Reference (`Silima-Information-Security-Reference.pdf`, included with releases). The [LaTeX source](https://github.com/MrKhnutt/Silima/tree/main/documentation/security) is available in the repository.
