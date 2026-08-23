use std::env;
use std::fs::{self, File};
use std::io::Cursor;
use std::path::PathBuf;
use reqwest;
use flate2::read::GzDecoder;

fn main() {
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap();
    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let pdfium_dir = out_dir.join("pdfium");

    if !pdfium_dir.exists() {
        fs::create_dir_all(&pdfium_dir).unwrap();
        download_pdfium(&target_os, &target_arch, &pdfium_dir);
    }
    println!("Downloading pdfium...");
    println!("cargo:rustc-link-search=native={}", pdfium_dir.join("lib").display());
    println!("cargo:rustc-env=PDFIUM_LIB_DIR={}", pdfium_dir.join("lib").display());
    println!("cargo:rustc-link-arg=-Wl,-rpath,{}", pdfium_dir.join("lib").display());
    println!("cargo:rerun-if-changed=build.rs");

}

fn download_pdfium(os: &str, arch: &str, dest: &PathBuf) {
    let pdfium_arch = match (os, arch) {
        ("linux", "x86_64") => "linux-x64",
        ("linux", "aarch64") => "linux-arm64",
        ("macos", "x86_64") => "mac-x64",
        ("macos", "aarch64") => "mac-arm64",
        ("windows", "x86_64") => "win-x64",
        ("windows", "x86") => "win-x86",
        _ => panic!("Unsupported target architecture")
    };
    let url = format!("https://github.com/bblanchon/pdfium-binaries/releases/latest/download/pdfium-{}.tgz", pdfium_arch);
    println!("Downloading precompiled pdfium library for {pdfium_arch} from {url}");
    let response = reqwest::blocking::get(&url).expect("Failed to download precompiled pdfium library").bytes().expect("Failed to read response");
    println!("Extracting archive...");
    let gzip_dc = GzDecoder::new(Cursor::new(&response));
   
    let mut archive = tar::Archive::new(gzip_dc);
    archive.unpack(dest).expect("Failed to unpack TAR archive")

}