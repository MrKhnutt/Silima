/**
 * @file Browser-side SHA-256 helpers for password submission and client asset verification.
 * Uses the bundled js-sha256 library. The password digest is sent to the server for credential
 * processing; this is not transport encryption.
 */

/**
 * Computes the hexadecimal SHA-256 digest of the UTF-8 password.
 * @param {string} password - Password entered during setup.
 * @returns {Promise<string>} Full hexadecimal digest.
 */
async function hashPassword(password) {
    let data;
    const hash = sha256.create();
    let encoder = new TextEncoder();

    hash.update(encoder.encode(password));
    return hash.hex();
}

/**
 * Computes the short asset fingerprint expected by the server's build script.
 * Reads the generated manifest without caching, sorts its listed filenames, and hashes each
 * normalized filename followed by its raw contents. The manifest itself must supply a valid
 * files array.
 * @returns {Promise<string|null>} First four hexadecimal characters of the digest, or null on handled manifest or file retrieval failures.
 */
async function hashFiles() {
    let data;
    const hash = sha256.create();
    let encoder = new TextEncoder();

    try {
        const directory  = await fetch("/manifest.json", { cache: "no-store" })
                            .then(response => response.json())
                            .catch(error => {
                                console.error(error);
                                return [];
                            });
        data             = await directory.files;
    } catch (err) {
        console.log("Unable to find /client.dir\n", err);
        return null;
    };

    // Match the deterministic ordering used by build.rs.
    for (let fileName of data.toSorted()) {
        try {
            let bytes = new Uint8Array(await (
                await fetch(fileName, { cache: "no-store" })
            ).arrayBuffer());
            // Normalize the path before hashing to match the build-time relative path.
            fileName = fileName.replace(/^\.?\//, "");
            // console.log(fileName);
            hash.update(encoder.encode(fileName));
            hash.update(bytes);
        } catch (err) {
            console.log("Unable to find ", fileName, "\n", err);
            return null;
        }
    };
    
    return hash.hex().slice(0,4);
};

/**
 * Shared in-flight client fingerprint computation. Callers await the same result instead of
 * hashing every time.
 */
const CLIENT_HASH_PROMISE = hashFiles();