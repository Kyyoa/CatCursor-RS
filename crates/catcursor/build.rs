use std::env;
use std::path::PathBuf;
use std::process::Command;

fn run(cmd: &mut Command, label: &str) {
    let status = cmd
        .status()
        .unwrap_or_else(|e| panic!("failed to spawn {label}: {e}"));
    if !status.success() {
        panic!("{label} failed with status {status}");
    }
}

fn find_msvc_cl_and_lib() -> (String, String) {
    // Prefer tools already on PATH (e.g. inside vcvars64 / ilammy/msvc-dev-cmd)
    let cl = if Command::new("cl.exe").arg("/?").output().is_ok() {
        "cl.exe".to_string()
    } else {
        "cl".to_string()
    };
    let lib = if Command::new("lib.exe").arg("/?").output().is_ok() {
        "lib.exe".to_string()
    } else {
        "lib".to_string()
    };
    (cl, lib)
}

fn build_linux(cpp_dir: &PathBuf, proto_dir: &PathBuf, out_dir: &PathBuf) {
    let xdg_h = out_dir.join("xdg-shell-client-protocol.h");
    let xdg_c = out_dir.join("xdg-shell-protocol.c");
    let ls_h = out_dir.join("wlr-layer-shell-unstable-v1-client-protocol.h");
    let ls_c = out_dir.join("wlr-layer-shell-unstable-v1-protocol.c");

    run(Command::new("wayland-scanner").args(["client-header"]).arg(proto_dir.join("xdg-shell.xml")).arg(&xdg_h), "wayland-scanner xdg-shell header");
    run(Command::new("wayland-scanner").args(["private-code"]).arg(proto_dir.join("xdg-shell.xml")).arg(&xdg_c), "wayland-scanner xdg-shell code");
    run(Command::new("wayland-scanner").args(["client-header"]).arg(proto_dir.join("wlr-layer-shell-unstable-v1.xml")).arg(&ls_h), "wayland-scanner layer-shell header");
    run(Command::new("wayland-scanner").args(["private-code"]).arg(proto_dir.join("wlr-layer-shell-unstable-v1.xml")).arg(&ls_c), "wayland-scanner layer-shell code");

    let xdg_o = out_dir.join("xdg-shell-protocol.o");
    let ls_o = out_dir.join("wlr-layer-shell-unstable-v1-protocol.o");
    let shim_o = out_dir.join("wl_shim.o");
    let bridge_o = out_dir.join("bridge.o");

    for (src, obj) in [(&xdg_c, &xdg_o), (&ls_c, &ls_o)] {
        run(Command::new("gcc").args(["-O2", "-fPIC", "-I"]).arg(out_dir).args(["-c"]).arg(src).arg("-o").arg(obj), "gcc protocol");
    }
    run(Command::new("gcc").args(["-O2", "-Wall", "-Wextra", "-fPIC", "-I"]).arg(out_dir).arg("-I").arg(cpp_dir).args(["-c"]).arg(cpp_dir.join("wl_shim.c")).arg("-o").arg(&shim_o), "gcc wl_shim.c");
    run(Command::new("g++").args(["-O2", "-std=c++20", "-Wall", "-Wextra", "-Wno-unused-parameter", "-fPIC", "-I"]).arg(cpp_dir).args(["-c"]).arg(cpp_dir.join("bridge.cpp")).arg("-o").arg(&bridge_o), "g++ bridge.cpp");

    let lib = out_dir.join("libcatcursor_native.a");
    run(Command::new("ar").args(["rcs"]).arg(&lib).arg(&bridge_o).arg(&shim_o).arg(&xdg_o).arg(&ls_o), "ar libcatcursor_native.a");

    println!("cargo:rustc-link-search=native={}", out_dir.display());
    println!("cargo:rustc-link-lib=static=catcursor_native");
    println!("cargo:rustc-link-lib=dylib=wayland-client");
    println!("cargo:rustc-link-lib=dylib=stdc++");
    println!("cargo:rustc-link-lib=dylib=m");
}

fn build_windows(cpp_dir: &PathBuf, out_dir: &PathBuf) {
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_env == "msvc" {
        let (cl, libtool) = find_msvc_cl_and_lib();
        let bridge_obj = out_dir.join("bridge.obj");
        let shim_obj = out_dir.join("win_shim.obj");
        let lib_path = out_dir.join("catcursor_native.lib");

        run(
            Command::new(&cl)
                .args(["/nologo", "/std:c++20", "/EHsc", "/O2", "/MD", "/utf-8", "/DNOMINMAX", "/DNDEBUG", "/c"])
                .arg(format!("/I{}", cpp_dir.display()))
                .arg(format!("/Fo{}", bridge_obj.display()))
                .arg(cpp_dir.join("bridge.cpp")),
            "cl bridge.cpp",
        );
        run(
            Command::new(&cl)
                .args(["/nologo", "/std:c++20", "/EHsc", "/O2", "/MD", "/utf-8", "/DNOMINMAX", "/DUNICODE", "/D_UNICODE", "/DNDEBUG", "/c"])
                .arg(format!("/I{}", cpp_dir.display()))
                .arg(format!("/Fo{}", shim_obj.display()))
                .arg(cpp_dir.join("win_shim.cpp")),
            "cl win_shim.cpp",
        );
        run(
            Command::new(&libtool)
                .arg("/nologo")
                .arg(format!("/OUT:{}", lib_path.display()))
                .arg(&bridge_obj)
                .arg(&shim_obj),
            "lib catcursor_native.lib",
        );
        println!("cargo:rustc-link-search=native={}", out_dir.display());
        println!("cargo:rustc-link-lib=static=catcursor_native");
    } else {
        let bridge_o = out_dir.join("bridge.o");
        let shim_o = out_dir.join("win_shim.o");
        let lib_path = out_dir.join("libcatcursor_native.a");
        run(Command::new("g++").args(["-O2", "-std=c++20", "-DNDEBUG", "-I"]).arg(cpp_dir).args(["-c"]).arg(cpp_dir.join("bridge.cpp")).arg("-o").arg(&bridge_o), "g++ bridge.cpp");
        run(Command::new("g++").args(["-O2", "-std=c++20", "-DUNICODE", "-D_UNICODE", "-DNDEBUG", "-I"]).arg(cpp_dir).args(["-c"]).arg(cpp_dir.join("win_shim.cpp")).arg("-o").arg(&shim_o), "g++ win_shim.cpp");
        run(Command::new("ar").args(["rcs"]).arg(&lib_path).arg(&bridge_o).arg(&shim_o), "ar libcatcursor_native.a");
        println!("cargo:rustc-link-search=native={}", out_dir.display());
        println!("cargo:rustc-link-lib=static=catcursor_native");
        println!("cargo:rustc-link-lib=dylib=stdc++");
    }
    println!("cargo:rustc-link-lib=dylib=user32");
    println!("cargo:rustc-link-lib=dylib=gdi32");
    println!("cargo:rustc-link-lib=dylib=shell32");
}

fn build_macos(cpp_dir: &PathBuf, out_dir: &PathBuf) {
    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_else(|_| "x86_64".into());
    let mac_arch = if target_arch == "aarch64" { "arm64" } else { "x86_64" };
    let bridge_o = out_dir.join("bridge.o");
    let shim_o = out_dir.join("mac_shim.o");
    let lib_path = out_dir.join("libcatcursor_native.a");

    run(
        Command::new("clang++")
            .args(["-O3", "-std=c++20", "-DNDEBUG", "-mmacosx-version-min=12.0", "-arch", mac_arch, "-I"])
            .arg(cpp_dir)
            .args(["-c"])
            .arg(cpp_dir.join("bridge.cpp"))
            .arg("-o")
            .arg(&bridge_o),
        "clang++ bridge.cpp",
    );
    run(
        Command::new("clang++")
            .args(["-O3", "-std=c++20", "-fobjc-arc", "-DNDEBUG", "-mmacosx-version-min=12.0", "-arch", mac_arch, "-I"])
            .arg(cpp_dir)
            .args(["-c"])
            .arg(cpp_dir.join("mac_shim.mm"))
            .arg("-o")
            .arg(&shim_o),
        "clang++ mac_shim.mm",
    );
    run(Command::new("ar").args(["rcs"]).arg(&lib_path).arg(&bridge_o).arg(&shim_o), "ar libcatcursor_native.a");

    println!("cargo:rustc-link-search=native={}", out_dir.display());
    println!("cargo:rustc-link-lib=static=catcursor_native");
    println!("cargo:rustc-link-lib=dylib=c++");
    println!("cargo:rustc-link-lib=framework=Cocoa");
    println!("cargo:rustc-link-lib=framework=CoreGraphics");
    println!("cargo:rustc-link-lib=framework=QuartzCore");
    println!("cargo:rustc-link-lib=framework=ApplicationServices");
}

fn main() {
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR missing"));
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR missing"));
    let root = manifest_dir.parent().unwrap().parent().unwrap();
    let cpp_dir = root.join("cpp");
    let proto_dir = root.join("proto");

    println!("cargo:rerun-if-changed={}", cpp_dir.display());
    println!("cargo:rerun-if-changed={}", proto_dir.display());

    match env::var("CARGO_CFG_TARGET_OS").unwrap_or_default().as_str() {
        "linux" => build_linux(&cpp_dir, &proto_dir, &out_dir),
        "windows" => build_windows(&cpp_dir, &out_dir),
        "macos" => build_macos(&cpp_dir, &out_dir),
        other => panic!("Unsupported target OS: {other}"),
    }
}
