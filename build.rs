//! Cargo build script for source and asset manifests, build fingerprints, and Windows resources.
//!
//! The script recursively enumerates project files, derives short SHA-256 fingerprints for
//! version comparison, and writes JSON manifests for browser assets. Cargo receives rerun
//! directives and build-time environment variables consumed by the application. These short
//! fingerprints are not release archive checksums.

#![allow(non_snake_case)]
#![allow(dead_code)]

use sha2::{Digest, Sha256};
use std::{
    fs, 
    io::Read,
    path::Path,
};

/// Controls which paths are included in a manifest by substring matching.
enum Extensions {
    /// Includes only paths containing the supplied substring.
    One(String),
    /// Excludes paths containing any of the supplied substrings.
    Many(Vec<String>),
}
/// Controls manifest generation and Cargo integration.
struct ManifestOptions {
    /// Exports the generated fingerprint as a Cargo build environment variable when hashing is
    /// enabled.
    save    : bool,
    /// Requests a rebuild when the input directory changes.
    rerun   : bool,
    /// Hashes the sorted paths and their file contents.
    hash    : bool,
    /// Writes a JSON manifest into the input directory.
    write   : bool,
    
    /// Optional path substring filter.
    filter  : Option<Extensions>,
} impl Default for ManifestOptions {
    fn default() -> Self {
        Self {
            save    : true,
            rerun   : true,
            hash    : true,
            write   : true,

            filter : None,
        }
    }
}

/// Recursively appends file paths relative to `root` to `files`.
///
/// Directory entries are traversed without following symbolic links. Path separators are
/// normalized to `/` for platform-independent manifests.
///
/// # Errors
///
/// Returns an I/O error if the directory cannot be read or an entry cannot be inspected.
fn collectFiles(
    root: &Path,
    dir: &Path,
    files: &mut Vec<String>,
) -> std::io::Result<()> {
    // The ? operator unwraps a successful Result; on error it returns that error from collectFiles
    // immediately. Each directory entry is itself a Result.
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let fileType = entry.file_type()?;

        if fileType.is_dir() {
            collectFiles(root, &path, files)?;
        } else if fileType.is_file() {
            // files is a mutable reference (&mut Vec), so recursive calls append to the same vector
            // rather than making a copy. strip_prefix produces a path relative to root.
            files.push(
                path.strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/")
            );
        }
    }

    Ok(())
}

/// Generates a directory manifest and returns its four-character hexadecimal fingerprint.
///
/// The manifest contains sorted relative paths and an optional hash; its own `manifest.json` file
/// is excluded to prevent self-referential fingerprints. If hashing is disabled, the returned
/// fingerprint is empty.
///
/// # Errors
///
/// Returns an I/O error if input files cannot be read or the manifest cannot be written.
fn createManifest(dir: &str, config: ManifestOptions) -> Result<String, std::io::Error>{
    const KB        : usize    = 8192;
    let hashHex     : String;

    // collect all files
    // let mut fileNames = std::fs::read_dir(dir)
    //     .expect("failed to find directory")
    //     .filter_map(Result::ok)
    //     .filter_map(|entry| 
    //             entry.file_name().into_string().ok())
    //     .collect::<Vec<String>>();

    // collect all files recursively
    let mut fileNames: Vec<String> = Vec::new();
    let root = Path::new(dir);

    collectFiles(root, root, &mut fileNames)?;

    // filter out unwanted files
    // Option can be Some(value) or None. Pattern matching also unpacks the Extensions variant,
    // exposing its String or Vec<String> payload.
    match config.filter {
        // keep only the files with extension X
        Some(Extensions::One(value)) => {
            // into_iter() consumes the old vector. filter() keeps matching elements, and collect()
            // builds the replacement vector. The |entry| syntax defines a closure (like a lambda).
            fileNames = fileNames
                .into_iter()
                .filter(|entry| entry.contains(&value))
                .collect();
        }
        // remove the files that have extensions X, Y and Z
        Some(Extensions::Many(values)) => {
            for ext in &values {
                fileNames = fileNames
                    .into_iter()
                    .filter(|entry| !entry.contains(ext))
                    .collect();
            };
        }
        // do nothing
        None => {}
    };
    fileNames.retain(|file| file != "manifest.json");
    fileNames.sort();
    
    // hash all files
    if config.hash {
        let mut hash = Sha256::new();

        for file in &fileNames {
            // [value; length] initializes a fixed-size array with the given repeated value.
            let mut byteBuffer = [0u8; KB];
                let mut bytes = 
                        fs::File::open(
                            std::path::Path::new(dir).join(file)
                        )?;
            // file name THEN contents
            hash.update(file.as_bytes());
            loop {
                let bytesRead = bytes.read(&mut byteBuffer)?;
                
                // EOF
                if bytesRead == 0 
                    { break; }
                
                // only active bytes
                // The slice ..bytesRead excludes its upper bound, so only bytes read this iteration
                // are hashed, not the unused portion of the buffer.
                hash.update(&byteBuffer[..bytesRead]);
            };
        };
        // keep 4 characters
        hashHex = hex::encode(hash.finalize())[..4].to_string();
    } else 
    // No hash generated
    { hashHex = "".to_string(); }

    // setup system variables
    if config.rerun { 
        println!(
            "cargo::rerun-if-changed={}",
            dir
        );
    }
    
    // collect::<Vec<&str>>() explicitly chooses the collection type (the ::<...> syntax is called
    // turbofish). last() returns an Option; unwrap() assumes a last segment exists.
    let symbol = dir.split("/").collect::<Vec<&str>>().last().unwrap().to_uppercase();
    if config.save && config.hash {
        println!(
            "cargo::rustc-env=BUILD_{}_HASH={}",
            // dir.to_uppercase(),
            symbol,
            hashHex,
        );
    }

    // write manifest
    if config.write {
        let manifest = serde_json::json!({
            "hash"  :   hashHex,
            "files" :   fileNames,
        });
        fs::write(
            format!("{dir}/manifest.json"),
            manifest.to_string()
        )?;
    };
    // return that it worked
    Ok(hashHex.to_string())
}

/// Generates manifests for source, student, administrator, and background asset directories.
///
/// Embeds the Windows icon when targeting Windows. Manifest failures are reported to Cargo.
///
/// # Panics
///
/// Panics if compilation of Windows resources fails.
fn main() {
    const SRC_DIR   : &str  = "src";
    const CLIENT_DIR: &str  = "static/client-controller";
    const ADMIN_DIR : &str  = "static/admin";
    const BG_DIR    : &str  = "media/background";

    // The ..Default::default() struct update syntax fills all fields not explicitly overridden
    // using ManifestOptions::default().
    match createManifest(SRC_DIR, ManifestOptions { 
        write: false,
        ..Default::default()
    }){
        Ok(_) => {}
        Err(e) => {
            println!("cargo::error=Manifest failed on {SRC_DIR}: {e}");
        }
    };
    match createManifest(CLIENT_DIR, ManifestOptions { 
        ..Default::default()
    }){
        Ok(_) => {}
        Err(e) => {
            println!("cargo::error=Manifest failed on {CLIENT_DIR}: {e}");
        }
    };
    match createManifest(ADMIN_DIR, ManifestOptions { 
        ..Default::default()
    }){
        Ok(_) => {}
        Err(e) => {
            println!("cargo::error=Manifest failed on {ADMIN_DIR}: {e}");
        }
    };
    match createManifest(BG_DIR, ManifestOptions {
        save    : false,
        hash    : false,
        filter  : Some(Extensions::One("svg".to_string())),
        ..Default::default()
    }){
        Ok(_) => {}
        Err(e) => {
            println!("cargo::error=Manifest failed on {BG_DIR}: {e}");
        }
    };

    // Windows Icon embedding
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();

        res.set_icon("media/logo/icons/silimaWindows.ico");
        res.compile().unwrap();
    }
}