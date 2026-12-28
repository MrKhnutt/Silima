# ![Alt text](./media/logo/silimaLogoWhite.svg)

# Configuration Reference

Silima reads its configuration from `config.yaml` in the application's working directory. The configuration controls server identity, file locations, gameplay timing, voting rules, and optional graphical asset optimization.

This reference describes the intended behavior of the complete configuration schema. Some settings belong to features that are still in development; consult the [README roadmap](README.md#todo-list) for implementation status.

## First-Time Setup

When the configuration is missing, Silima generates a copy of the [default configuration](default-files/config.default.yaml). The local first-time setup page asks the administrator to provide:

- **Server name:** a name for the Silima instance and its local network address.
- **Administrator password:** the shared password used to access the administrator interface.
- **Save directory:** the location for locally generated session logs and other saved files.

The server name, password, and save directory must be nonempty. The password is stored as a password verifier rather than as the original plaintext password. Do not manually enter a plaintext password into the YAML password field.

Stop Silima before editing the file and restart it to apply persistent changes. The dashboard can display the loaded configuration and adjust the voting period and gamemode for the running session; these runtime changes do not rewrite persistent defaults.

If Silima cannot parse or deserialize the configuration, it attempts to preserve the invalid file as `config.yaml.broken` and generate a fresh default configuration. Keep a separate backup of customized settings before updating the application.

## YAML Conventions

- Indent nested keys with spaces, not tabs.
- Use `true` and `false` for Boolean values.
- Use unquoted numbers for numeric settings; keep values defined as strings quoted.
- Keep the names of configuration keys unchanged, including capitalization and hyphens.
- YAML anchors and merge keys may be used to share default settings between gamemodes.

## Administration

| Field | Type | Default | Description |
|---|---|---|---|
| `administration.name` | String | Empty | Name of the server. Used to construct the local mDNS hostname `silima-<name>.local`. Choose a simple name consisting of letters, digits, or hyphens. |
| `administration.password` | String | Empty | Stored administrator password verifier, generated through first-time setup. It is not the administrator's plaintext password. |
| `administration.check-for-updates` | Boolean | `true` | Allow the authenticated administrator's browser to make a single optional GitHub release check per browser tab session. Set to `false` to opt out. Missing keys default to `true`. |

For a server named `classroom`, the student interface can be reached at `http://silima-classroom.local:42699` and the administrator interface at `http://silima-classroom.local:42614`, where mDNS is available. Use the direct IP address displayed at startup if the local hostname does not resolve.

If update checks are enabled, after successful authentication the administrator's browser requests the latest regular release from the public GitHub API. A newer version is indicated by a red About icon and a message in the About panel. The check times out after three seconds, does not retry, and does not download or install updates. Internet access is not required. See [SECURITY.md](SECURITY.md) for the external request and privacy details.

Treat `config.yaml` and any backup containing the password verifier as sensitive. See [SECURITY.md](SECURITY.md) for administrative access and deployment recommendations.

## Paths

| Field | Type | Default | Description |
|---|---|---|---|
| `paths.saves` | String | Empty | Base directory for persistent Silima-generated files. Session logs are stored in its `logs` subdirectory. The running user must be able to create and modify files here. |
| `paths.dir.icons` | String | `media/background/` | Directory containing background SVG assets used by the optional normalization utility. |
| `paths.dir.pyLibs` | String | `libs` | Directory name for Python dependencies, relative to the optional utility's script directory. |
| `paths.files.manifest` | String | `manifest.json` | Filename of the manifest listing SVG assets to process. |

The icon directory should include its trailing path separator. Paths relative to the working directory resolve from the location where Silima or the utility is launched; an absolute path is recommended for the save directory if Silima may be started from different locations.

### Session Logs

Silima uses the following paths beneath `paths.saves`:

```text
logs/
    silima.log
    silima.previous.log
```

Each new application session rotates the current log to the previous log and replaces the older previous log. Both files contain newline-delimited JSON records and can be inspected with a text editor or a JSON-aware log viewer.

## Gamestate

These settings apply to gameplay regardless of the active gamemode.

| Field | Type | Default | Description |
|---|---|---:|---|
| `gamestate.poll-actions` | Non-negative integer | 4 | Maximum number of input choices included in a poll report. The selected input is placed first. |
| `gamestate.ms-input` | Non-negative integer | 40 | Length of a transmitted controller button press in milliseconds. Silima sends the press, waits for this duration, and sends the release. |
| `gamestate.govern-session-length` | Positive integer | 300 | Base duration of a governance session, in seconds, before the next gamemode-voting opportunity. Fractional gamemodes use a shorter duration derived from this value. |

A longer `ms-input` value holds the selected button for longer; it is distinct from the duration of a voting round. Avoid values that cause unnecessary input buildup or holding behavior in the game. A `poll-actions` value of zero produces an empty poll report.

## Gamemode Defaults

The `server-defaults` YAML anchor contains shared settings. Each entry in `gamemode-defaults` may inherit the shared defaults and override them independently.

| Field | Type | Shared default | Description |
|---|---|---:|---|
| `voting-period` | Positive integer | 2000 | Duration of each input selection or voting round, in milliseconds. A value of 2000 gives participants two seconds per round. |
| `votable` | Boolean | `true` | Whether the gamemode is eligible to appear in student gamemode elections. |
| `vote-active` | Boolean | `true` | Whether an eligible gamemode is currently enabled for student election. Both this option and `votable` must permit the mode for it to be offered. |
| `fractional-session` | Boolean | `false` | Whether the mode uses a shortened governance session instead of the full base session length. |
| `fractional-length` | Positive number | 3 | Divisor applied to `gamestate.govern-session-length` when `fractional-session` is enabled. Fractional values such as `1.5` are supported by the schema. |
| `polling` | Boolean | `true` | Whether poll statistics are enabled for the gamemode. |

For example, a governance session length of 300 seconds with `fractional-session: true` and `fractional-length: 1.5` yields an intended session duration of 200 seconds. When `fractional-session` is false, the full governance session length applies.

Use positive voting periods. A period of zero is not a valid Tokio interval and may prevent a mode from starting. Paused mode does not execute gameplay inputs.

### Available Gamemode Settings

The `initial-state` field sets the gamemode at server startup. The default is `0` (Democracy). Unrecognized numeric IDs resolve to Paused.

| ID | Gamemode | Configuration key | Voting or input-selection rule |
|---:|---|---|---|
| 0 | Democracy | `democracy-defaults` | Selects the input receiving the most votes. |
| 1 | Anarchy | `anarchy-defaults` | Executes incoming inputs without democratic aggregation. The current implementation processes the latest valid input at the configured interval. |
| 2 | Paused | `pause-defaults` | Suspends collective gameplay input transmission. |
| 3 | Sortition | `sortition-defaults` | Randomly selects an individual valid vote, so an input's probability of selection is proportional to its vote count. |
| 4 | Hegemony | `hegemony-defaults` | Randomly selects inputs with weights proportional to the square of their vote counts. |
| 5 | Heterodoxy | `heterodoxy-defaults` | Selects the input receiving the fewest nonzero votes. |
| 6 | Polyarchy | `polyarchy-defaults` | Randomly selects inputs with weights inversely proportional to their nonzero vote counts. |
| 7 | Isocracy | `isocracy-defaults` | Weights each participant's vote by their previous success, increasing the influence of unsuccessful voters and reducing the influence of successful voters. |
| 8 | Meritocracy | `meritocracy-defaults` | Grants voting opportunities or influence through typing exercises meeting specified speed and accuracy requirements. |

Ties in deterministic voting systems are resolved randomly. The mode descriptions denote their intended rules; see the roadmap for implemented modes and avoid selecting unfinished modes during a live session.

### Default Overrides

The standard default voting period is 2000 ms. Anarchy uses a shorter period of 50 ms, and the default configuration disables polling for Anarchy and Paused. Anarchy, Heterodoxy, and Polyarchy use fractional governance sessions by default. Anarchy uses a divisor of 1.5 instead of the shared value of 3.

A shortened voting period changes how often gameplay inputs are selected. A shortened governance session changes how long a gamemode remains active before the next gamemode-voting opportunity. These are independent settings.

### Example: Longer Voting Windows

The following excerpt illustrates overriding Democracy's voting period while preserving the remaining shared settings. Merge this excerpt into the existing default configuration; do not replace the entire file with it.

```yaml
server-defaults: &server-defaults
  voting-period: 2000
  votable: true
  vote-active: true
  fractional-session: false
  fractional-length: 3
  polling: true

gamemode-defaults:
  democracy-defaults:
    <<: *server-defaults
    voting-period: 5000
  # Retain the other gamemode defaults from config.yaml.
  initial-state: 0
```

This starts Silima in Democracy and provides five seconds per input voting round.

## SVG Asset Optimization

These settings configure the optional SVG standardization utility, which normalizes graphical assets used by the browser interface. Python and its libraries are required only when running that utility.

### Elements

| Field | Type | Default | Description |
|---|---|---|---|
| `svg.elements.size` | String | `"256"` | Target width and height of normalized SVG assets, in pixels. |
| `svg.elements.precision` | Non-negative integer | 4 | Numeric precision used during SVG optimization. |
| `svg.elements.color` | String | `"#000000"` | Standardized SVG fill color. Quote hex colors so YAML does not interpret the hash as a comment. |
| `svg.elements.opacity` | String | `"1.0"` | Standardized opacity, from `"0.0"` (transparent) to `"1.0"` (opaque). |

### Optimization

| Field | Type | Default | Description |
|---|---|---|---|
| `svg.optimization.remove-metadata` | Boolean | `true` | Remove unnecessary metadata from optimized SVG assets. |
| `svg.optimization.strip-comments` | Boolean | `true` | Remove XML comments during SVG optimization. |

The utility modifies assets in place, so maintain a backup of original artwork before running it.

## Further Information

- [README and development roadmap](README.md)
- [Default configuration](default-files/config.default.yaml)
- [Security overview](SECURITY.md)
- [Accessibility statement](ACCESSIBILITY.md)
