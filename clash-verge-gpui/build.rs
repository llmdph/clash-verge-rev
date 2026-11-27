fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../src-tauri/icons/icon.ico");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    embed_windows_resources();
}

fn embed_windows_resources() {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    let is_release = std::env::var("PROFILE").as_deref() == Ok("release");

    let Some(rc_exe) = find_rc_exe() else {
        if is_release {
            panic!(
                "rc.exe not found; release builds require Windows SDK rc.exe to embed icon and version resources"
            );
        }
        println!("cargo:warning=rc.exe not found; skipping Windows icon embedding");
        return;
    };

    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let icon_src = manifest_dir
        .join("..")
        .join("src-tauri")
        .join("icons")
        .join("icon.ico");
    if !icon_src.is_file() {
        if is_release {
            panic!(
                "icon.ico not found at {}; release builds require an embedded icon",
                icon_src.display()
            );
        }
        println!("cargo:warning=icon.ico not found at {}", icon_src.display());
        return;
    }

    // Copy icon into OUT_DIR and invoke rc.exe with cwd=OUT_DIR and pure-ASCII filenames
    // so rc.exe never chokes on non-ASCII workspace paths.
    let icon_dst = out_dir.join("app.ico");
    if let Err(err) = fs::copy(&icon_src, &icon_dst) {
        if is_release {
            panic!(
                "failed to copy {} to {}: {err}",
                icon_src.display(),
                icon_dst.display()
            );
        }
        println!("cargo:warning=failed to copy icon.ico: {err}");
        return;
    }

    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "2.6.0".into());
    let numeric = version.split(['-', '+']).next().unwrap_or("0.0.0");
    let mut parts = numeric
        .split('.')
        .take(4)
        .map(|s| s.parse::<u16>().unwrap_or(0))
        .collect::<Vec<_>>();
    while parts.len() < 4 {
        parts.push(0);
    }
    let ver_comma = format!("{},{},{},{}", parts[0], parts[1], parts[2], parts[3]);
    let ver_dot = format!("{}.{}.{}.{}", parts[0], parts[1], parts[2], parts[3]);

    let rc_content = format!(
        r#"1 ICON "app.ico"

1 VERSIONINFO
FILEVERSION {ver_comma}
PRODUCTVERSION {ver_comma}
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x1L
FILESUBTYPE 0x0L
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904b0"
        BEGIN
            VALUE "CompanyName", "Clash Verge Rev"
            VALUE "FileDescription", "Clash Verge GPUI"
            VALUE "FileVersion", "{ver_dot}"
            VALUE "InternalName", "clash-verge-gpui"
            VALUE "OriginalFilename", "clash-verge-gpui.exe"
            VALUE "ProductName", "Clash Verge GPUI"
            VALUE "ProductVersion", "{version}"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x409, 1200
    END
END
"#
    );

    let rc_path = out_dir.join("app.rc");
    let res_path = out_dir.join("app.res");
    if let Err(err) = fs::write(&rc_path, rc_content) {
        if is_release {
            panic!("failed to write {}: {err}", rc_path.display());
        }
        println!("cargo:warning=failed to write app.rc: {err}");
        return;
    }

    let status = Command::new(&rc_exe)
        .current_dir(&out_dir)
        .args(["/nologo", "/fo", "app.res", "app.rc"])
        .status();

    match status {
        Ok(s) if s.success() && Path::new(&res_path).is_file() => {
            println!("cargo:rustc-link-arg-bins={}", res_path.display());
        }
        Ok(s) => {
            if is_release {
                panic!(
                    "rc.exe failed with status {s} or did not produce {}",
                    res_path.display()
                );
            }
            println!("cargo:warning=rc.exe exited with status {s}");
        }
        Err(err) => {
            if is_release {
                panic!("failed to run rc.exe ({}): {err}", rc_exe.display());
            }
            println!("cargo:warning=failed to run rc.exe: {err}");
        }
    }
}

fn find_rc_exe() -> Option<std::path::PathBuf> {
    use std::path::PathBuf;
    use std::process::Command;

    if Command::new("rc.exe").arg("/?").output().is_ok() {
        return Some(PathBuf::from("rc.exe"));
    }

    let arch = match std::env::consts::ARCH {
        "aarch64" => "arm64",
        "x86" => "x86",
        _ => "x64",
    };

    for root in [
        r"C:\Program Files (x86)\Windows Kits\10\bin",
        r"C:\Program Files\Windows Kits\10\bin",
    ] {
        let Ok(entries) = std::fs::read_dir(root) else {
            continue;
        };
        let mut candidates = entries
            .filter_map(Result::ok)
            .map(|e| e.path().join(arch).join("rc.exe"))
            .filter(|p| p.is_file())
            .collect::<Vec<_>>();
        candidates.sort();
        if let Some(best) = candidates.pop() {
            return Some(best);
        }
    }
    None
}
