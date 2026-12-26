use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    emit_touch_assets();
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os == "android" {
        // Android 15+ (16 КБ страницы памяти): выравнивание сегментов нативной библиотеки.
        println!("cargo:rustc-link-arg=-Wl,-z,max-page-size=16384");
        // C++-часть C-крейтов (Oboe/AAudio через cpal, Lua и MojoShader собираются cc): нужен libc++_shared.so.
        // Без него dlopen падает с «cannot locate symbol __cxa_pure_virtual». Библиотека кладётся рядом
        // скриптом tools/android/build-lib.sh из NDK sysroot.
        println!("cargo:rustc-link-lib=dylib=c++_shared");
        return;
    }
    if target_os != "windows" {
        return;
    }

    // Загрузка мира и кадр без оптимизации могут занять больше стандартного стека MSVC.
    let reserve = 4 * 1024 * 1024;
    let link_arg = match std::env::var("CARGO_CFG_TARGET_ENV").as_deref() {
        Ok("msvc") => format!("/STACK:{reserve}"),
        Ok("gnu") => format!("-Wl,--stack,{reserve}"),
        _ => return,
    };
    println!("cargo:rustc-link-arg-bin=ferrum-machina={link_arg}");
    compile_icon();
}

/// Спрайты экранных кнопок и стика (`assets/ui/touch/*.png`): встраиваются в бинарник списком
/// `TOUCH_ASSETS` (имя без расширения → PNG). Нет файлов — список пуст, движок рисует процедурные кружки.
fn emit_touch_assets() {
    const DIR: &str = "assets/ui/touch";
    println!("cargo:rerun-if-changed={DIR}");
    let dir = std::path::Path::new(DIR);
    let mut names: Vec<String> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.ends_with(".png") {
                names.push(name);
            }
        }
    }
    names.sort();
    let mut out = String::from("pub const TOUCH_ASSETS: &[(&str, &[u8])] = &[\n");
    for name in &names {
        let stem = name.trim_end_matches(".png");
        out.push_str(&format!("    ({stem:?}, include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/{DIR}/{name}\"))),\n"));
    }
    out.push_str("];\n");
    let path = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR")).join("touch_assets.rs");
    std::fs::write(&path, out).expect("touch_assets.rs");
}

fn compile_icon() {
    const RESOURCE: &str = "ferrum-machina.rc";
    println!("cargo:rerun-if-changed={RESOURCE}");
    println!("cargo:rerun-if-changed=ferrum-machina.ico");

    let target = env::var("TARGET").expect("Cargo должен передать TARGET");
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo должен передать OUT_DIR"));
    let (mut compiler, resource);
    if target.ends_with("msvc") {
        resource = out_dir.join("ferrum-machina.res");
        compiler =
            find_msvc_tools::find(&target, "rc.exe").unwrap_or_else(|| Command::new("rc.exe"));
        compiler
            .arg("/nologo")
            .arg("/fo")
            .arg(&resource)
            .arg(RESOURCE);
    } else {
        resource = out_dir.join("ferrum-machina.o");
        println!("cargo:rerun-if-env-changed=WINDRES");
        let default_windres = if env::var("HOST").as_deref() == Ok(&target) {
            "windres".to_owned()
        } else {
            let arch = target.split('-').next().unwrap();
            format!("{arch}-w64-mingw32-windres")
        };
        compiler = Command::new(env::var_os("WINDRES").unwrap_or_else(|| default_windres.into()));
        compiler
            .args(["-O", "coff", "-i", RESOURCE, "-o"])
            .arg(&resource);
    }
    let status = compiler
        .status()
        .expect("Не удалось запустить компилятор ресурсов Windows");
    assert!(status.success(), "Не удалось собрать иконку EXE: {status}");
    println!("cargo:rustc-link-arg-bin=ferrum-machina={}", resource.display());
}
