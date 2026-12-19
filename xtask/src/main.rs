//! Packaging helper for Kazooyah.
//!
//! - `cargo run -p xtask -- app [--release] [--install]` builds a macOS `Kazooyah.app`
//!   bundle from the standalone `kazooyah` binary (and optionally installs it into
//!   `~/Applications/`).
//! - Any other arguments are forwarded directly to `clap_wrapper_bundler::run()` to
//!   create `.clap`, `.vst3`, and (on macOS) `.component` AUv2 bundles.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("app") {
        if let Err(err) = bundle_macos_app(&args[1..]) {
            eprintln!("error: {err}");
            std::process::exit(1);
        }
        return;
    }
    clap_wrapper_bundler::run();
}

fn bundle_macos_app(args: &[String]) -> Result<(), String> {
    if !cfg!(target_os = "macos") {
        return Err("macOS .app bundling is only supported on macOS".to_owned());
    }

    let release = args.iter().any(|a| a == "--release");
    let install = args.iter().any(|a| a == "--install");
    let profile = if release { "release" } else { "debug" };

    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .ok_or_else(|| "cannot resolve repo root".to_owned())?
        .to_path_buf();
    let target_dir = repo_root.join("target").join(profile);
    let binary_path = target_dir.join("kazooyah");
    if !binary_path.is_file() {
        return Err(format!(
            "standalone binary not found at {}; build kazooyah-standalone first",
            binary_path.display()
        ));
    }

    let app_dir = target_dir.join("Kazooyah.app");
    let contents_dir = app_dir.join("Contents");
    let macos_dir = contents_dir.join("MacOS");
    let resources_dir = contents_dir.join("Resources");

    if app_dir.exists() {
        move_aside(&app_dir)?;
    }
    fs::create_dir_all(&macos_dir).map_err(|e| format!("mkdir MacOS failed: {e}"))?;
    fs::create_dir_all(&resources_dir).map_err(|e| format!("mkdir Resources failed: {e}"))?;

    let dest_bin = macos_dir.join("kazooyah");
    fs::copy(&binary_path, &dest_bin).map_err(|e| format!("copy binary failed: {e}"))?;

    let has_icon = build_icns(&repo_root.join("assets/kazoo.png"), &resources_dir.join("Kazooyah.icns"));
    let icon_entry = if has_icon {
        "\n    <key>CFBundleIconFile</key>\n    <string>Kazooyah</string>"
    } else {
        ""
    };

    let info_plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key>
    <string>Kazooyah</string>
    <key>CFBundleDisplayName</key>
    <string>Kazooyah</string>
    <key>CFBundleIdentifier</key>
    <string>net.intellectronica.kazooyah</string>
    <key>CFBundleVersion</key>
    <string>{version}</string>
    <key>CFBundleShortVersionString</key>
    <string>{version}</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleExecutable</key>
    <string>kazooyah</string>{icon_entry}
    <key>LSMinimumSystemVersion</key>
    <string>13.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSHumanReadableCopyright</key>
    <string>CC0 1.0 Universal — Eleanor Berger &lt;eleanor@intellectronica.net&gt;</string>
    <key>LSApplicationCategoryType</key>
    <string>public.app-category.music</string>
</dict>
</plist>
"#,
        version = env!("CARGO_PKG_VERSION"),
        icon_entry = icon_entry,
    );
    fs::write(contents_dir.join("Info.plist"), info_plist)
        .map_err(|e| format!("write Info.plist failed: {e}"))?;

    codesign_adhoc(&app_dir)?;
    println!("Bundled {}", app_dir.display());

    if install {
        let home = std::env::var_os("HOME")
            .ok_or_else(|| "HOME environment variable is unset".to_owned())?;
        let apps_dir = PathBuf::from(home).join("Applications");
        fs::create_dir_all(&apps_dir).map_err(|e| format!("mkdir ~/Applications failed: {e}"))?;
        let dest = apps_dir.join("Kazooyah.app");
        if dest.exists() {
            move_aside(&dest)?;
        }
        copy_dir_all(&app_dir, &dest)?;
        codesign_adhoc(&dest)?;
        println!("Installed {}", dest.display());
    }

    Ok(())
}

fn build_icns(source_png: &Path, dest_icns: &Path) -> bool {
    if !source_png.is_file() {
        return false;
    }
    let tmp_root = std::env::temp_dir().join(format!("kazooyah-icon-{}.iconset", std::process::id()));
    let _ = fs::remove_dir_all(&tmp_root);
    if fs::create_dir_all(&tmp_root).is_err() {
        return false;
    }

    // Pad the kazoo sprite cleanly into a square PNG before generating iconset sizes.
    let square_png = tmp_root.join("_square.png");
    let padded = Command::new("sips")
        .args(["-p", "768", "768", "-s", "format", "png"])
        .arg(source_png)
        .arg("--out")
        .arg(&square_png)
        .status()
        .is_ok_and(|s| s.success());
    let base_src = if padded && square_png.is_file() {
        square_png.as_path()
    } else {
        source_png
    };

    let sizes: &[(u32, &str)] = &[
        (16, "icon_16x16.png"),
        (32, "icon_16x16@2x.png"),
        (32, "icon_32x32.png"),
        (64, "icon_32x32@2x.png"),
        (128, "icon_128x128.png"),
        (256, "icon_128x128@2x.png"),
        (256, "icon_256x256.png"),
        (512, "icon_256x256@2x.png"),
        (512, "icon_512x512.png"),
        (1024, "icon_512x512@2x.png"),
    ];
    for &(px, name) in sizes {
        let ok = Command::new("sips")
            .args(["-z", &px.to_string(), &px.to_string()])
            .arg(base_src)
            .arg("--out")
            .arg(tmp_root.join(name))
            .status()
            .is_ok_and(|s| s.success());
        if !ok {
            let _ = fs::remove_dir_all(&tmp_root);
            return false;
        }
    }
    let _ = fs::remove_file(&square_png);

    let ok = Command::new("iconutil")
        .args(["-c", "icns"])
        .arg(&tmp_root)
        .arg("-o")
        .arg(dest_icns)
        .status()
        .is_ok_and(|s| s.success());
    let _ = fs::remove_dir_all(&tmp_root);
    ok && dest_icns.is_file()
}

fn codesign_adhoc(path: &Path) -> Result<(), String> {
    let status = Command::new("codesign")
        .args(["--force", "--sign", "-", "--deep"])
        .arg(path)
        .status()
        .map_err(|e| format!("failed to run codesign: {e}"))?;
    if !status.success() {
        return Err(format!("codesign failed for {}", path.display()));
    }
    Ok(())
}

fn move_aside(path: &Path) -> Result<(), String> {
    // Prefer macOS `trash` when available, falling back to overwriting via remove_dir_all.
    let trashed = Command::new("trash")
        .arg(path)
        .status()
        .is_ok_and(|s| s.success());
    if trashed && !path.exists() {
        return Ok(());
    }
    fs::remove_dir_all(path).map_err(|e| format!("failed to remove {}: {e}", path.display()))
}

fn copy_dir_all(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| format!("mkdir {} failed: {e}", dst.display()))?;
    for entry in fs::read_dir(src).map_err(|e| format!("readdir {} failed: {e}", src.display()))? {
        let entry = entry.map_err(|e| format!("dir entry error: {e}"))?;
        let ty = entry.file_type().map_err(|e| format!("file_type error: {e}"))?;
        let dst_path = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_all(&entry.path(), &dst_path)?;
        } else {
            fs::copy(entry.path(), &dst_path)
                .map_err(|e| format!("copy {} failed: {e}", entry.path().display()))?;
        }
    }
    Ok(())
}
