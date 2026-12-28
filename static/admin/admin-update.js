/**
 * @file Optional release discovery for the authenticated administrator.
 * Performs at most one unauthenticated GitHub API request per browser tab session.
 * No release is downloaded or installed, and failed requests never affect the local session.
 */

const RELEASE_API = "https://api.github.com/repos/MrKhnutt/Silima/releases/latest";
const STORAGE_KEY = "silima.update-check";
const TIMEOUT_MS = 3000;
let releaseCheck;

/**
 * Parses a Cargo version or a v-prefixed GitHub tag. A stable release sorts above a prerelease
 * of the same version; build metadata does not affect precedence.
 */
function parseVersion(value) {
    if (typeof value !== "string") return null;
    const match = /^v?(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?(?:\+[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?$/.exec(value);
    if (!match) return null;
    const parts = match.slice(1, 4).map(Number);
    if (!parts.every(Number.isSafeInteger)) return null;
    return { parts, prerelease: Boolean(match[4]) };
}

/**
 * Compares a regular release tag against the installed version without string ordering.
 * The update channel excludes prereleases.
 */
function isNewerRelease(latest, installed) {
    const remote = parseVersion(latest);
    const local = parseVersion(installed);
    if (!remote || !local || remote.prerelease) return false;
    for (let i = 0; i < remote.parts.length; i++) {
        if (remote.parts[i] !== local.parts[i]) return remote.parts[i] > local.parts[i];
    }
    return local.prerelease;
}

/**
 * Retrieves the latest published regular release once. An empty sessionStorage entry records
 * an attempted check even if it fails. If storage is blocked, the in-memory promise still
 * prevents repeated checks while the page is open.
 */
async function latestRelease() {
    try {
        const cached = sessionStorage.getItem(STORAGE_KEY);
        if (cached !== null) return cached || null;
        sessionStorage.setItem(STORAGE_KEY, "");
    } catch {
        // Storage may be unavailable under school browser policies.
    }

    const controller = new AbortController();
    const timeout = setTimeout(() => controller.abort(), TIMEOUT_MS);
    try {
        const response = await fetch(RELEASE_API, {
            signal: controller.signal,
            credentials: "omit",
            referrerPolicy: "no-referrer",
            redirect: "error",
        });
        if (!response.ok) return null;

        const release = await response.json();
        const version = parseVersion(release?.tag_name);
        if (release?.draft !== false || release?.prerelease !== false || !version || version.prerelease) {
            return null;
        }

        try { sessionStorage.setItem(STORAGE_KEY, release.tag_name); } catch { /* Storage is optional. */ }
        return release.tag_name;
    } catch {
        // Offline, blocked, rate limited, malformed, or timed out: do not retry or interrupt the UI.
        return null;
    } finally {
        clearTimeout(timeout);
    }
}

/**
 * Returns a newer regular release tag or null. The installed version is compared locally,
 * never included in the request. Concurrent callers share the same attempt and result.
 * @param {string} installed - Current server package version.
 * @returns {Promise<string|null>}
 */
export async function checkForUpdate(installed) {
    if (!parseVersion(installed)) return null;
    releaseCheck ??= latestRelease();
    const latest = await releaseCheck;
    return isNewerRelease(latest, installed) ? latest : null;
}
