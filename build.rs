use std::{env, fs, path::PathBuf};
fn mix(a: u32, b: u32, t: f64) -> u32 {
    let t = t.clamp(0., 1.);
    [0, 8, 16]
        .iter()
        .map(|&s| {
            let x = ((a >> s) & 255u32) as f64;
            let y = ((b >> s) & 255u32) as f64;
            ((x + (y - x) * t) as u32) << s
        })
        .sum()
}
mod icon;
fn main() {
    println!("cargo:rerun-if-changed=icon.rs");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("youtube.ico"), icon::icon()).unwrap();
    let rc = out.join("icon.rc");
    fs::write(
        &rc,
        format!(
            r#"1 ICON "{}"
1 VERSIONINFO
FILEVERSION 1,1,0,0
PRODUCTVERSION 1,1,0,0
FILEOS 0x40004
FILETYPE 1
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904B0"
        BEGIN
            VALUE "CompanyName", "eren-agalar"
            VALUE "FileDescription", "YouTube Desktop (Unofficial)"
            VALUE "FileVersion", "1.1.0"
            VALUE "OriginalFilename", "YouTube.exe"
            VALUE "ProductName", "YouTube"
            VALUE "ProductVersion", "1.1.0"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x0409, 1200
    END
END
"#,
            out.join("youtube.ico")
                .display()
                .to_string()
                .replace('\\', "/")
        ),
    )
    .unwrap();
    embed_resource::compile(rc, embed_resource::NONE)
        .manifest_required()
        .unwrap();
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:youtube.manifest");
    println!("cargo:rerun-if-changed=youtube.manifest");
    println!("cargo:rerun-if-changed=build.rs");
}
