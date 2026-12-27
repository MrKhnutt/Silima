/**
 * @file Shared browser display helpers.
 */

/**
 * Updates the footer with the server's version and an uppercase client-side asset fingerprint.
 * @param {string} version - Server package version.
 * @param {Promise<string>|string} hash - Client fingerprint (or its pending computation).
 * @returns {Promise<void>}
 */
async function versionUpdate(version, hash) {
    let hashStr = await hash;
    document.querySelector(".silima-version").textContent = "v" + version + ":" + hashStr.toUpperCase();
}
