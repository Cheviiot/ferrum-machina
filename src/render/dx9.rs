//! Перевод игрового DX9-байткода в обычный модуль Naga.
//!
//! На Windows `.fx` компилирует системный `d3dcompiler_47.dll` (`D3DCompileFromFile`), а `.asm` собирает
//! `D3DAssemble`. На Linux/Unix `.fx` компилирует `libvkd3d-shader` (подключается во время работы, если
//! установлена), а `ps_1_1`-ассемблер для игрового `post_composite_ps20.asm` встроен ниже.

use anyhow::{bail, Context, Result};
use spirv::{Decoration, Op, StorageClass};
use std::path::Path;

#[cfg(windows)]
mod windows_dx9 {
    use super::*;
    use std::ffi::{c_void, CStr};
    use std::os::windows::ffi::OsStrExt;
    use windows::core::HRESULT;
    use windows::Win32::Graphics::Direct3D::{Fxc::{D3DCOMPILE_ENABLE_BACKWARDS_COMPATIBILITY, D3DCOMPILE_NO_PRESHADER}, ID3DBlob};

    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryA(name: *const u8) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const u8) -> *const c_void;
    }

    fn compiler_proc(name: &CStr) -> Option<*const c_void> {
        static COMPILER: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
        let dll = *COMPILER.get_or_init(|| unsafe { LoadLibraryA(c"d3dcompiler_47.dll".as_ptr().cast()) as usize });
        (dll != 0).then(|| unsafe { GetProcAddress(dll as *mut c_void, name.as_ptr().cast()) }).filter(|p| !p.is_null())
    }

    fn blob(blob: &ID3DBlob) -> &[u8] {
        unsafe { std::slice::from_raw_parts(blob.GetBufferPointer().cast(), blob.GetBufferSize()) }
    }

    pub fn assemble(path: &Path) -> Result<(naga::Module, Vec<usize>)> {
        type Assemble = unsafe extern "system" fn(
            *const u8, usize, *const u8, *const c_void, *const c_void, u32,
            *mut Option<ID3DBlob>, *mut Option<ID3DBlob>,
        ) -> HRESULT;
        static ASSEMBLE: std::sync::OnceLock<Option<Assemble>> = std::sync::OnceLock::new();
        let assemble = ASSEMBLE.get_or_init(|| compiler_proc(c"D3DAssemble")
            .map(|entry| unsafe { std::mem::transmute::<_, Assemble>(entry) })).context("D3DAssemble недоступен")?;
        let source = std::fs::read(path)?;
        let (mut code, mut errors) = (None, None);
        let hr = unsafe {
            assemble(source.as_ptr(), source.len(), std::ptr::null(), std::ptr::null(), std::ptr::null(),
                0, &mut code, &mut errors)
        };
        if let Err(error) = hr.ok() {
            bail!("{error}: {}", errors.as_ref().map_or_else(String::new, |e| String::from_utf8_lossy(blob(e)).trim_end_matches('\0').to_owned()));
        }
        super::translate(blob(&code.context("D3DAssemble не вернул байткод")?))
    }

    pub fn compile_effect(path: &Path) -> Result<mojoshader::Effect> {
        type Compile = unsafe extern "system" fn(
            *const u16, *const c_void, *const c_void, *const u8, *const u8, u32, u32,
            *mut Option<ID3DBlob>, *mut Option<ID3DBlob>,
        ) -> HRESULT;
        static COMPILE: std::sync::OnceLock<Option<Compile>> = std::sync::OnceLock::new();
        let compile = COMPILE.get_or_init(|| compiler_proc(c"D3DCompileFromFile")
            .map(|entry| unsafe { std::mem::transmute::<_, Compile>(entry) })).context("D3DCompileFromFile недоступен")?;
        let path: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        let (mut code, mut errors) = (None, None);
        // Системный обработчик #include относительно файла. /Op оставляет вычисления в GPU-шейдере.
        let hr = unsafe {
            compile(path.as_ptr(), std::ptr::null(), std::ptr::without_provenance(1), std::ptr::null(),
                c"fx_2_0".as_ptr().cast(), D3DCOMPILE_NO_PRESHADER | D3DCOMPILE_ENABLE_BACKWARDS_COMPATIBILITY, 0, &mut code, &mut errors)
        };
        if let Err(error) = hr.ok() {
            bail!("{error}: {}", errors.as_ref().map_or_else(String::new, |e| String::from_utf8_lossy(blob(e)).trim_end_matches('\0').to_owned()));
        }
        mojoshader::Effect::parse(blob(&code.context("D3DCompile не вернул байткод")?)).context("некорректный FX")
    }
}

#[cfg(windows)]
pub use windows_dx9::{assemble, compile_effect};

/// MojoShader выдаёт совмещённые текстуры и сэмплеры, а wgpu привязывает их отдельно.
/// В незалинкованном экранном шейдере входы назначаем последовательно.
fn split_samplers(bytes: &[u8]) -> Result<Vec<u32>> {
    use std::collections::HashMap;
    let words: Vec<u32> = bytes.chunks_exact(4).map(|w| u32::from_le_bytes(w.try_into().unwrap())).collect();
    let mut out = words.get(..5).context("нет заголовка SPIR-V")?.to_vec();
    let mut next_id = out[3];
    let mut id = || { let allocated = next_id; next_id += 1; allocated };
    let mut input = &words[5..];
    let mut ops = Vec::new();
    while let Some(&head) = input.first() {
        let len = (head >> 16) as usize;
        if len == 0 || len > input.len() { bail!("повреждённая инструкция SPIR-V"); }
        ops.push((head & 0xffff, &input[1..len]));
        input = &input[len..];
    }
    let images: HashMap<_, _> = ops.iter().filter(|(op, _)| *op == Op::TypeSampledImage as u32)
        .map(|(_, args)| (args[0], args[1])).collect();
    let pointers: HashMap<_, _> = ops.iter().filter(|(op, _)| *op == Op::TypePointer as u32)
        .filter_map(|(_, args)| Some((args[0], *images.get(&args[2])?))).collect();
    let samplers: HashMap<_, _> = ops.iter().filter(|(op, args)| *op == Op::Variable as u32 && pointers.contains_key(&args[0]))
        .map(|(_, args)| (args[1], id())).collect();
    let mut sampler_type = Some((id(), id()));
    let (ty, ptr) = sampler_type.unwrap();
    let mut location = 0;
    let emit = |out: &mut Vec<u32>, op, args: &[u32]| {
        out.push(((args.len() as u32 + 1) << 16) | op);
        out.extend_from_slice(args);
    };
    for (op, args) in ops {
        match Op::from_u32(op) {
            Some(Op::Decorate) if args.get(1) == Some(&(Decoration::Location as u32)) && args.get(2) == Some(&0xdeadbeef) => {
                emit(&mut out, op, &[args[0], args[1], location]);
                location += 1;
            }
            Some(Op::Decorate) if args[1] == Decoration::Binding as u32 || args[1] == Decoration::DescriptorSet as u32 => {
                if let Some(&sampler) = samplers.get(&args[0]) {
                    let offset = if args[1] == Decoration::Binding as u32 { 16 } else { 0 };
                    emit(&mut out, op, &[sampler, args[1], args[2] + offset]);
                }
                emit(&mut out, op, args);
            }
            Some(Op::TypePointer) if pointers.contains_key(&args[0]) => {
                if sampler_type.take().is_some() {
                    emit(&mut out, Op::TypeSampler as u32, &[ty]);
                    emit(&mut out, op, &[ptr, StorageClass::UniformConstant as u32, ty]);
                }
                emit(&mut out, op, &[args[0], args[1], pointers[&args[0]]]);
            }
            Some(Op::Variable) if samplers.contains_key(&args[1]) => {
                emit(&mut out, op, &[ptr, samplers[&args[1]], args[2]]);
                emit(&mut out, op, args);
            }
            Some(Op::Load) if samplers.contains_key(&args[2]) => {
                let (image, sampler) = (id(), id());
                emit(&mut out, op, &[images[&args[0]], image, args[2]]);
                emit(&mut out, op, &[ty, sampler, samplers[&args[2]]]);
                emit(&mut out, Op::SampledImage as u32, &[args[0], args[1], image, sampler]);
            }
            _ => emit(&mut out, op, args),
        }
    }
    out[3] = next_id;
    Ok(out)
}

fn translate(bytecode: &[u8]) -> Result<(naga::Module, Vec<usize>)> {
    let translation = mojoshader::translate(bytecode).context("MojoShader не смог перевести DX9-шейдер")?;
    let mut module = parse_spirv(translation.code())?;
    // У ps_1_x выход — регистр r0, в профиле SPIR-V он приходит без номера цветовой цели.
    if bytecode.get(1) == Some(&1) {
        for entry in &mut module.entry_points {
            if entry.stage == naga::ShaderStage::Fragment {
                if let Some(result) = &mut entry.function.result {
                    result.binding.get_or_insert(naga::Binding::Location {
                        location: 0, second_blend_source: false, interpolation: None, sampling: None,
                    });
                }
            }
        }
    }
    Ok((module, translation.float_registers().collect()))
}

pub fn parse_spirv(bytes: &[u8]) -> Result<naga::Module> {
    let words = split_samplers(bytes)?;
    // MojoShader без FLIP_VIEWPORT оставляет координаты D3D, которые уже совпадают с координатами wgpu.
    let options = naga::front::spv::Options { adjust_coordinate_space: false, ..Default::default() };
    Ok(naga::front::spv::parse_u8_slice(bytemuck::cast_slice(&words), &options)?)
}

#[cfg(not(windows))]
mod unix_dx9 {
    use super::*;
    use std::ffi::{c_char, c_void, CStr, CString};
    use std::path::PathBuf;

    // ---------------------------------------------------------------------------------------------
    // Сборка `ps_1_1` (игровой `data/shaders/post_composite_ps20.asm`, блум).
    // ---------------------------------------------------------------------------------------------

    /// Мини-ассемблер `ps_1_1`: операнды `r#`, `t#`, `v#`, `c#`; маска и сдвиг результата
    /// (`mul_x2`, `_sat`, `.w`), отрицание источника `-`. Возвращает D3D9-байткод (little-endian u32).
    fn assemble_ps11(text: &str) -> Result<Vec<u8>> {
        let mut words = vec![0xFFFF_0101u32]; // D3DPS_VERSION(1, 1)
        let mut version = false;
        for (index, raw) in text.lines().enumerate() {
            let line_no = index + 1;
            let line = raw.split("//").next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            if !version {
                if line.eq_ignore_ascii_case("ps_1_1") {
                    version = true;
                    continue;
                }
                bail!("строка {line_no}: поддерживается только ps_1_1, встречено «{line}»");
            }
            let mut parts = line.split(|c: char| c.is_whitespace() || c == ',').filter(|s| !s.is_empty());
            let mnemonic = parts.next().context("пустая инструкция")?.to_ascii_lowercase();
            let args: Vec<&str> = parts.collect();
            let (op, modifiers) = match mnemonic.split_once('_') {
                Some((op, mods)) => (op, mods),
                None => (mnemonic.as_str(), ""),
            };
            let opcode = match op {
                "nop" => 0, "mov" => 1, "add" => 2, "sub" => 3, "mad" => 4, "mul" => 5,
                "rcp" => 6, "rsq" => 7, "dp3" => 8, "dp4" => 9, "min" => 10, "max" => 11,
                "slt" => 12, "sge" => 13, "frc" => 19, "tex" | "texld" => 66,
                _ => bail!("строка {line_no}: неизвестная инструкция {mnemonic}"),
            };
            let (mut result_mod, mut result_shift) = (0u32, 0u32);
            for modifier in modifiers.split('_').filter(|m| !m.is_empty()) {
                match modifier {
                    "sat" => result_mod |= 0x01,
                    "x2" => result_shift = 1,
                    "x4" => result_shift = 2,
                    "x8" => result_shift = 3,
                    "d2" => result_shift = 0xF,
                    "d4" => result_shift = 0xE,
                    "d8" => result_shift = 0xD,
                    other => bail!("строка {line_no}: неизвестный модификатор _{other}"),
                }
            }
            if op == "nop" {
                words.push(opcode);
                continue;
            }
            let dst = args.first().with_context(|| format!("строка {line_no}: нет приёмника"))?;
            let (regtype, regnum, mask) = parse_ps11_dest(dst).with_context(|| format!("строка {line_no}: приёмник {dst}"))?;
            let dest = 0x8000_0000
                | (regnum & 0x7ff)
                | ((regtype & 0x7) << 28)
                | ((regtype & 0x18) << 8)
                | (mask << 16)
                | (result_mod << 20)
                | (result_shift << 24);
            words.push(opcode);
            words.push(dest);
            if (op == "tex" || op == "texld") && args.len() > 1 {
                bail!("строка {line_no}: tex в ps_1_1 принимает только приёмник");
            }
            for src in &args[1..] {
                words.push(parse_ps11_src(src).with_context(|| format!("строка {line_no}: источник {src}"))?);
            }
        }
        if !version {
            bail!("нет строки ps_1_1");
        }
        words.push(0x0000_FFFF); // D3DSIO_END
        Ok(words.iter().flat_map(|w| w.to_le_bytes()).collect())
    }

    fn parse_ps11_dest(text: &str) -> Result<(u32, u32, u32)> {
        let (reg, suffix) = match text.split_once('.') {
            Some((r, s)) => (r, Some(s)),
            None => (text, None),
        };
        let (letter, digits) = reg.split_at(1);
        let regnum: u32 = digits.parse().with_context(|| "не номер регистра")?;
        let regtype = match letter {
            "r" => 0,
            "t" => 3,
            _ => bail!("регистр приёмника {reg} не поддерживается"),
        };
        let mask = match suffix {
            None => 0xF,
            Some(s) => {
                let mut mask = 0u32;
                for c in s.chars() {
                    mask |= match c {
                        'x' | 'r' => 0x1, 'y' | 'g' => 0x2, 'z' | 'b' => 0x4, 'w' | 'a' => 0x8,
                        _ => bail!("маска {s} не поддерживается"),
                    };
                }
                mask
            }
        };
        Ok((regtype, regnum, mask))
    }

    fn parse_ps11_src(text: &str) -> Result<u32> {
        let (negate, text) = match text.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        let (reg, swizzle) = match text.split_once('.') {
            Some((r, s)) => (r, Some(s)),
            None => (text, None),
        };
        let (letter, digits) = reg.split_at(1);
        let regnum: u32 = digits.parse().with_context(|| "не номер регистра")?;
        let regtype = match letter {
            "r" => 0,
            "v" => 1,
            "c" => 2,
            "t" => 3,
            _ => bail!("регистр {reg} не поддерживается"),
        };
        let swizzle = match swizzle {
            None => 0xE4,
            Some(s) => {
                let component = |c: char| match c {
                    'x' | 'r' => Some(0u32), 'y' | 'g' => Some(1), 'z' | 'b' => Some(2), 'w' | 'a' => Some(3),
                    _ => None,
                };
                let comps: Vec<u32> = s.chars().map(|c| component(c).with_context(|| format!("свизл {s}"))).collect::<Result<_>>()?;
                let full: [u32; 4] = match comps.as_slice() {
                    [x] => [*x; 4],
                    [x, y, z] => [*x, *y, *z, 3],
                    [x, y, z, w] => [*x, *y, *z, *w],
                    _ => bail!("свизл {s} не поддерживается"),
                };
                full[0] | (full[1] << 2) | (full[2] << 4) | (full[3] << 6)
            }
        };
        let src_mod = if negate { 1u32 << 24 } else { 0 };
        Ok(0x8000_0000 | (regnum & 0x7ff) | ((regtype & 0x7) << 28) | ((regtype & 0x18) << 8) | (swizzle << 16) | src_mod)
    }

    pub fn assemble(path: &Path) -> Result<(naga::Module, Vec<usize>)> {
        let source = std::fs::read(path).with_context(|| format!("не открыть {}", path.display()))?;
        let text = String::from_utf8_lossy(&source);
        let bytecode = assemble_ps11(&text).with_context(|| format!("сборка {}", path.display()))?;
        translate(&bytecode).with_context(|| format!("перевод {}", path.display()))
    }

    // ---------------------------------------------------------------------------------------------
    // Компиляция `.fx` через libvkd3d-shader (dlopen).
    // ---------------------------------------------------------------------------------------------

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct ShaderCode {
        code: *const c_void,
        size: usize,
    }

    const STRUCTURE_COMPILE_INFO: i32 = 0;
    const STRUCTURE_HLSL_SOURCE_INFO: i32 = 6;
    const STRUCTURE_PREPROCESS_INFO: i32 = 7;
    const SOURCE_HLSL: i32 = 2;
    const TARGET_FX: i32 = 7;
    const LOG_INFO: i32 = 3;

    #[repr(C)]
    struct CompileInfo {
        type_: i32,
        next: *const c_void,
        source: ShaderCode,
        source_type: i32,
        target_type: i32,
        options: *const c_void,
        option_count: u32,
        log_level: i32,
        source_name: *const c_char,
    }

    #[repr(C)]
    struct HlslSourceInfo {
        type_: i32,
        next: *const c_void,
        entry_point: *const c_char,
        secondary_code: ShaderCode,
        profile: *const c_char,
    }

    type OpenIncludeFn = unsafe extern "C" fn(*const c_char, bool, *const c_char, *mut c_void, *mut ShaderCode) -> i32;
    type CloseIncludeFn = unsafe extern "C" fn(*const ShaderCode, *mut c_void);

    #[repr(C)]
    struct PreprocessInfo {
        type_: i32,
        next: *const c_void,
        macros: *const c_void,
        macro_count: u32,
        pfn_open_include: Option<OpenIncludeFn>,
        pfn_close_include: Option<CloseIncludeFn>,
        include_context: *mut c_void,
    }

    type CompileFn = unsafe extern "C" fn(*const CompileInfo, *mut ShaderCode, *mut *mut c_char) -> i32;
    type FreeMessagesFn = unsafe extern "C" fn(*mut c_char);
    type FreeCodeFn = unsafe extern "C" fn(*mut ShaderCode);

    struct Vkd3d {
        _lib: libloading::Library,
        compile: CompileFn,
        free_messages: FreeMessagesFn,
        free_code: FreeCodeFn,
    }

    fn load_vkd3d(name: &str) -> Option<Vkd3d> {
        let lib = unsafe { libloading::Library::new(name).ok()? };
        unsafe {
            let compile: CompileFn = *lib.get(b"vkd3d_shader_compile\0").ok()?;
            let free_messages: FreeMessagesFn = *lib.get(b"vkd3d_shader_free_messages\0").ok()?;
            let free_code: FreeCodeFn = *lib.get(b"vkd3d_shader_free_shader_code\0").ok()?;
            Some(Vkd3d { _lib: lib, compile, free_messages, free_code })
        }
    }

    fn vkd3d() -> Option<&'static Vkd3d> {
        static LIB: std::sync::OnceLock<Option<Vkd3d>> = std::sync::OnceLock::new();
        LIB.get_or_init(|| {
            let mut names: Vec<String> = Vec::new();
            if let Ok(path) = std::env::var("EXM_VKD3D_SHADER") {
                names.push(path);
            }
            for name in ["libvkd3d-shader.so.1", "libvkd3d-shader.so", "libvkd3d-shader.1.dylib", "libvkd3d-shader.dylib"] {
                names.push(name.to_string());
            }
            names.iter().find_map(|name| load_vkd3d(name))
        })
        .as_ref()
    }

    /// Текст HLSL в UTF-8: файлы игры в cp1251 (комментарии), vkd3d ждёт UTF-8.
    fn decode_source(raw: Vec<u8>) -> Vec<u8> {
        if std::str::from_utf8(&raw).is_ok() {
            raw
        } else {
            encoding_rs::WINDOWS_1251.decode(&raw).0.into_owned().into_bytes()
        }
    }

    struct IncludeCtx {
        dir: PathBuf,
        root: PathBuf,
    }

    unsafe extern "C" fn open_include(
        filename: *const c_char, _local: bool, _parent_data: *const c_char, context: *mut c_void, out: *mut ShaderCode,
    ) -> i32 {
        if filename.is_null() || context.is_null() || out.is_null() {
            return -1;
        }
        let name = CStr::from_ptr(filename).to_string_lossy().replace('\\', "/");
        let ctx = &*(context as *const IncludeCtx);
        let mut candidates = Vec::new();
        let path = Path::new(&name);
        if path.is_absolute() {
            candidates.push(path.to_path_buf());
        }
        candidates.push(ctx.dir.join(&name));
        candidates.push(ctx.root.join(&name));
        candidates.push(ctx.root.join("data/shaders").join(&name));
        for candidate in candidates {
            let resolved = crate::ci::resolve(&candidate);
            if let Ok(raw) = std::fs::read(&resolved) {
                let bytes = decode_source(raw).into_boxed_slice();
                let size = bytes.len();
                let ptr = Box::into_raw(bytes) as *mut u8;
                (*out).code = ptr as *const c_void;
                (*out).size = size;
                return 0;
            }
        }
        -1
    }

    unsafe extern "C" fn close_include(code: *const ShaderCode, _context: *mut c_void) {
        if code.is_null() {
            return;
        }
        let code = &*code;
        if !code.code.is_null() {
            drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(code.code as *mut u8, code.size)));
        }
    }

    fn vkd3d_compile_effect(path: &Path) -> Result<Vec<u8>> {
        let lib = vkd3d().context(
            "libvkd3d-shader не найдена: для .fx на Linux установите vkd3d (libvkd3d-shader.so.1) или задайте EXM_VKD3D_SHADER",
        )?;
        let path = crate::ci::resolve(path);
        let raw = std::fs::read(&path).with_context(|| format!("не открыть {}", path.display()))?;
        let source = decode_source(raw);
        let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
        // Корень игры — папка над `data` (если путь внутри неё), иначе текущий каталог.
        let root = path
            .ancestors()
            .find(|a| a.file_name().is_some_and(|n| n == "data"))
            .and_then(Path::parent)
            .map(Path::to_path_buf)
            .unwrap_or_default();
        let mut include_ctx = IncludeCtx { dir, root };
        let profile = CString::new("fx_2_0")?;
        let mut preprocess = PreprocessInfo {
            type_: STRUCTURE_PREPROCESS_INFO,
            next: std::ptr::null(),
            macros: std::ptr::null(),
            macro_count: 0,
            pfn_open_include: Some(open_include),
            pfn_close_include: Some(close_include),
            include_context: &mut include_ctx as *mut IncludeCtx as *mut c_void,
        };
        let hlsl = HlslSourceInfo {
            type_: STRUCTURE_HLSL_SOURCE_INFO,
            next: &mut preprocess as *mut PreprocessInfo as *const c_void,
            entry_point: std::ptr::null(),
            secondary_code: ShaderCode { code: std::ptr::null(), size: 0 },
            profile: profile.as_ptr(),
        };
        let source_name = CString::new(path.to_string_lossy().replace('\\', "/")).unwrap_or_default();
        let info = CompileInfo {
            type_: STRUCTURE_COMPILE_INFO,
            next: &hlsl as *const HlslSourceInfo as *const c_void,
            source: ShaderCode { code: source.as_ptr() as *const c_void, size: source.len() },
            source_type: SOURCE_HLSL,
            target_type: TARGET_FX,
            options: std::ptr::null(),
            option_count: 0,
            log_level: LOG_INFO,
            source_name: source_name.as_ptr(),
        };
        let mut out = ShaderCode { code: std::ptr::null(), size: 0 };
        let mut messages: *mut c_char = std::ptr::null_mut();
        let ret = unsafe { (lib.compile)(&info, &mut out, &mut messages) };
        let text = if messages.is_null() {
            String::new()
        } else {
            let text = unsafe { CStr::from_ptr(messages) }.to_string_lossy().trim().to_string();
            unsafe { (lib.free_messages)(messages) };
            text
        };
        if ret != 0 || out.code.is_null() || out.size == 0 {
            if !out.code.is_null() {
                unsafe { (lib.free_code)(&mut out) };
            }
            bail!("vkd3d-shader: код {ret}{}{}", if text.is_empty() { "" } else { ": " }, text);
        }
        let bytes = unsafe { std::slice::from_raw_parts(out.code as *const u8, out.size) }.to_vec();
        unsafe { (lib.free_code)(&mut out) };
        Ok(bytes)
    }

    pub fn compile_effect(path: &Path) -> Result<mojoshader::Effect> {
        let bytecode = vkd3d_compile_effect(path)?;
        mojoshader::Effect::parse(&bytecode).context("некорректный FX")
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// `post_composite_ps20.asm` (ps_1_1) собирается в байткод, который понимает MojoShader.
        #[test]
        fn ps11_bloom_assembly_translates() {
            let asm = "ps_1_1\ntex t0\ntex t1\nmul_x2 r1, c2, t1.w\nmad r0, t0, c0, r0\nadd r0, r0, r1\n";
            let bytecode = assemble_ps11(asm).expect("сборка ps_1_1");
            assert_eq!(&bytecode[..4], &[0x01, 0x01, 0xFF, 0xFF]);
            let (module, _) = translate(&bytecode).expect("перевод ps_1_1");
            assert!(module.entry_points.iter().any(|e| e.stage == naga::ShaderStage::Fragment));
        }
    }
}

#[cfg(not(windows))]
pub use unix_dx9::{assemble, compile_effect};
