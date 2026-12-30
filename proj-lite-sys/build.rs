use flate2::read::GzDecoder;
use std::env;
use std::fs::File;
use std::path::{Path, PathBuf};
use tar::Archive;

const PROJ_VERSION: &str = "9.8.1";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-env-changed=SQLITE3_BIN");
    println!("cargo:rerun-if-changed=vendor/proj-9.8.1.tar.gz");

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?);
    let out_dir = PathBuf::from(env::var("OUT_DIR")?);
    let tarball = manifest_dir
        .join("vendor")
        .join(format!("proj-{PROJ_VERSION}.tar.gz"));
    let src_root = out_dir.join("PROJSRC").join("proj");
    let proj_src = src_root.join(format!("proj-{PROJ_VERSION}"));
    let target = env::var("TARGET").unwrap_or_default();

    // Always build PROJ from the vendored release archive for reproducibility.
    // We intentionally do not probe system PROJ installations.
    unpack_tarball(&tarball, &src_root)?;

    let mut config = cmake::Config::new(&proj_src);
    // Build only the static library needed by proj-lite.
    // All CLI tools/tests are disabled to keep build size/time predictable in CI.
    config.define("BUILD_SHARED_LIBS", "OFF");
    config.define("BUILD_TESTING", "OFF");
    config.define("BUILD_APPS", "OFF");
    config.define("BUILD_CCT", "OFF");
    config.define("BUILD_CS2CS", "OFF");
    config.define("BUILD_GEOD", "OFF");
    config.define("BUILD_GIE", "OFF");
    config.define("BUILD_PROJ", "OFF");
    config.define("BUILD_PROJINFO", "OFF");
    config.define("BUILD_PROJSYNC", "OFF");
    // We want a self-contained browser-friendly build:
    // - disable network/download path (curl/projsync/fetch)
    // - disable TIFF dependency to reduce transitive native surface
    config.define("ENABLE_CURL", "OFF");
    config.define("ENABLE_TIFF", "OFF");
    config.define("ENABLE_EMSCRIPTEN_FETCH", "OFF");
    // Embed PROJ resource files so runtime does not depend on external data files.
    // This is important for browser usage where filesystem access is constrained.
    config.define("EMBED_RESOURCE_FILES", "ON");
    config.define("USE_ONLY_EMBEDDED_RESOURCE_FILES", "ON");

    // PROJ's CMake build requires sqlite3 CLI to generate proj.db at build time.
    // We resolve it explicitly for deterministic behavior across local/CI platforms.
    let sqlite3_exe = match env::var("SQLITE3_BIN") {
        Ok(val) => PathBuf::from(val),
        Err(_) if cfg!(windows) => find_in_path("sqlite3.exe").ok_or_else(|| {
            "sqlite3.exe not found in PATH; set SQLITE3_BIN or install sqlite3".to_string()
        })?,
        Err(_) => find_in_path("sqlite3").ok_or_else(|| {
            "sqlite3 not found in PATH; set SQLITE3_BIN or install sqlite3".to_string()
        })?,
    };
    config.define("EXE_SQLITE3", sqlite3_exe.display().to_string());

    // Prefer sqlite built by libsqlite3-sys and pass exact include/library paths to CMake.
    // This avoids CMake selecting a different host sqlite by accident.
    if let Ok(sqlite_include) = env::var("DEP_SQLITE3_INCLUDE") {
        config.define("SQLite3_INCLUDE_DIR", sqlite_include);
    }
    if let Ok(sqlite_lib_dir) = env::var("DEP_SQLITE3_LIB_DIR") {
        let lib_dir = PathBuf::from(sqlite_lib_dir);
        let sqlite3_msvc = lib_dir.join("sqlite3.lib");
        let sqlite3_gnu = lib_dir.join("libsqlite3.a");
        let sqlite3_lib = if sqlite3_msvc.exists() {
            sqlite3_msvc
        } else {
            sqlite3_gnu
        };
        config.define("SQLite3_LIBRARY", sqlite3_lib.display().to_string());
    }

    if target == "wasm32-unknown-emscripten" {
        // Keep C/C++ object feature set aligned with final Rust+Emscripten link:
        // - CMAKE_POSITION_INDEPENDENT_CODE/-fPIC: required because the Rust
        //   cdylib is linked by Emscripten as a wasm side module.
        // - -pthread/-matomics/-mbulk-memory: coherent Emscripten threading+wasm features
        // - -fwasm-exceptions: required by PROJ 9.8.1 C++ sources using try/catch.
        //   This also avoids unresolved symbols such as __resumeException and
        //   llvm_eh_typeid_for from the legacy JS exception model.
        config.define("CMAKE_POSITION_INDEPENDENT_CODE", "ON");
        let flags = "-fPIC -pthread -matomics -mbulk-memory -fwasm-exceptions";
        config.define("CMAKE_C_FLAGS", flags);
        config.define("CMAKE_CXX_FLAGS", flags);
    }

    if target == "wasm32-unknown-unknown" {
        // wasm32-unknown-unknown has no libc or C++ runtime of its own, so the
        // C/C++ side is compiled against the wasi-sdk sysroot (wasi-libc +
        // libc++/libc++abi/libunwind) and linked into the Rust module as plain
        // static archives. The few WASI syscalls wasi-libc still wants are
        // defined in Rust (see src/wasi_shim.rs), so the final module has no
        // `wasi_snapshot_preview1` or `env` imports.
        let wasi_sdk = wasi_sdk_path()?;
        config.define(
            "CMAKE_TOOLCHAIN_FILE",
            wasi_sdk
                .join("share")
                .join("cmake")
                .join("wasi-sdk-p1.cmake")
                .display()
                .to_string(),
        );
        config.define("WASI_SDK_PREFIX", wasi_sdk.display().to_string());
        // - -fwasm-exceptions: PROJ throws and catches C++ exceptions internally.
        // - -wasm-use-legacy-eh=false: wasi-sdk's prebuilt libc++abi/libunwind use
        //   the standardized (exnref) proposal, so PROJ's objects must match.
        // - _WASI_EMULATED_*: opt in to wasi-libc's emulation of mmap/getpid/
        //   signal/clock APIs referenced by PROJ and SQLite headers.
        let flags =
            format!("-fwasm-exceptions -mllvm -wasm-use-legacy-eh=false {WASI_EMULATION_DEFINES}");
        config.define("CMAKE_C_FLAGS", &flags);
        config.define("CMAKE_CXX_FLAGS", &flags);

        let libdir = wasi_sdk
            .join("share")
            .join("wasi-sysroot")
            .join("lib")
            .join("wasm32-wasip1");
        // The exception-enabled C++ runtime lives in the `eh` subdirectory.
        println!(
            "cargo:rustc-link-search=native={}",
            libdir.join("eh").display()
        );
        println!("cargo:rustc-link-search=native={}", libdir.display());
        for lib in [
            "c++",
            "c++abi",
            "unwind",
            "c",
            "wasi-emulated-mman",
            "wasi-emulated-getpid",
            "wasi-emulated-signal",
            "wasi-emulated-process-clocks",
        ] {
            println!("cargo:rustc-link-lib=static={lib}");
        }
    }

    if target.contains("msvc") {
        config.profile("Release");

        // Keep CMake's CRT runtime model aligned with Rust's target features.
        // cargo-dist commonly enables `+crt-static` on Windows, and if C/C++
        // objects are built with /MD while Rust expects /MT (or vice versa),
        // the final link fails with many unresolved __imp_* CRT symbols.
        let target_features = env::var("CARGO_CFG_TARGET_FEATURE").unwrap_or_default();
        let use_static_crt = target_features
            .split(',')
            .any(|feature| feature.trim() == "crt-static");
        let msvc_runtime = if use_static_crt {
            "MultiThreaded"
        } else {
            "MultiThreadedDLL"
        };
        config.static_crt(use_static_crt);
        config.define("CMAKE_MSVC_RUNTIME_LIBRARY", msvc_runtime);
    }

    let proj = config.build();

    if proj.join("lib").join("proj_d.lib").exists() {
        println!("cargo:rustc-link-lib=static=proj_d");
    } else {
        println!("cargo:rustc-link-lib=static=proj");
    }
    println!(
        "cargo:rustc-link-search=native={}",
        proj.join("lib").display()
    );

    if target.contains("windows") {
        // Required by PROJ on Windows for known-folder and COM allocator APIs.
        println!("cargo:rustc-link-lib=shell32");
        println!("cargo:rustc-link-lib=ole32");
    }

    Ok(())
}

const WASI_EMULATION_DEFINES: &str = "-D_WASI_EMULATED_MMAN -D_WASI_EMULATED_GETPID \
    -D_WASI_EMULATED_SIGNAL -D_WASI_EMULATED_PROCESS_CLOCKS";

fn wasi_sdk_path() -> Result<PathBuf, Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-env-changed=WASI_SDK_PATH");
    let path = env::var_os("WASI_SDK_PATH").map(PathBuf::from).ok_or(
        "WASI_SDK_PATH is not set; building for wasm32-unknown-unknown needs wasi-sdk \
         (33 or later, for the exception-enabled libc++)",
    )?;
    if !path.join("share").join("wasi-sysroot").exists() {
        return Err(format!("WASI_SDK_PATH={} has no share/wasi-sysroot", path.display()).into());
    }
    Ok(path)
}

fn find_in_path(name: &str) -> Option<PathBuf> {
    let path = env::var_os("PATH")?;
    env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.exists())
}

fn unpack_tarball(tarball: &Path, dst: &Path) -> Result<(), Box<dyn std::error::Error>> {
    if !tarball.exists() {
        return Err(format!(
            "missing bundled PROJ tarball: {}. run proj-lite-sys/vendor/update_proj_vendor.sh",
            tarball.display()
        )
        .into());
    }
    if dst.exists() {
        // OUT_DIR can persist across incremental builds; replace tree to avoid stale sources.
        std::fs::remove_dir_all(dst)?;
    }
    std::fs::create_dir_all(dst)?;
    let tar_gz = File::open(tarball)?;
    let tar = GzDecoder::new(tar_gz);
    let mut archive = Archive::new(tar);
    archive.unpack(dst)?;
    Ok(())
}
