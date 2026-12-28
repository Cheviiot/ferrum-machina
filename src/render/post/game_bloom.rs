//! Сведение блума игровым пиксельным шейдером из `data/shaders`.

use anyhow::Context;
use wgpu::*;

pub(super) struct GameBloom {
    pipeline: RenderPipeline,
    layout: BindGroupLayout,
    bindings: Vec<u32>,
    registers: Vec<usize>,
    pub(super) input: TextureView,
    pub(super) output: TextureView,
    binds: Option<[BindGroup; 2]>,
}

impl GameBloom {
    pub(super) fn load(device: &Device, game: &crate::game::Game, format: TextureFormat, size: (u32, u32)) -> Option<Self> {
        let path = game.resolve("data/shaders/post_composite_ps20.asm");
        if !path.is_file() { return None; }
        match Self::compile(device, &path, format, size) {
            Ok(bloom) => Some(bloom),
            Err(error) => {
                eprintln!("{}: {error:#}", path.display());
                None
            }
        }
    }

    fn compile(device: &Device, path: &std::path::Path, format: TextureFormat, (width, height): (u32, u32)) -> anyhow::Result<Self> {
        // Сборка игрового `.asm` (MojoShader → SPIR-V → Naga → WGSL) на Android/эмуляторе занимает
        // сотни миллисекунд при каждом запуске. Результат (WGSL и номера регистров-коэффициентов)
        // кэшируем на диск рядом с кэшем Naga: в тёплом запуске остаётся только создать модуль и конвейер.
        let source = std::fs::read(path).with_context(|| format!("не открыть {}", path.display()))?;
        let hash = crate::render::fnv1a64(&source) ^ 0x626c_6f6f_6d31_0001;
        let cache_path = crate::render::shader_cache_dir().map(|d| d.join(format!("bloom_{hash:016x}.txt")));
        let parse_list = |line: &str, prefix: &str| -> Option<Vec<u32>> {
            let rest = line.strip_prefix(prefix)?;
            if rest.is_empty() { Some(Vec::new()) } else { rest.split(',').map(|v| v.parse::<u32>().ok()).collect() }
        };
        let cached = cache_path.as_ref().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|text| {
            let mut lines = text.splitn(3, '\n');
            let regs = parse_list(lines.next()?, "registers ")?;
            let binds = parse_list(lines.next()?, "bindings ")?;
            Some((regs.into_iter().map(|v| v as usize).collect::<Vec<_>>(), binds, lines.next()?.to_string()))
        });
        let (registers, bindings, fragment_wgsl) = match cached {
            Some(hit) => {
                hit
            }
            None => {
                let (mut shader, registers) = super::super::dx9::assemble(path)?;
                let mut bindings = Vec::new();
                for (_, global) in shader.global_variables.iter_mut() {
                    let Some(binding) = &mut global.binding else { continue };
                    binding.binding = match (binding.group, binding.binding) {
                        (2, binding @ 0..=1) => binding,
                        (2, binding @ 16..=17) => binding - 14,
                        (3, 0) => 4,
                        _ => anyhow::bail!("неизвестная привязка в шейдере сведения блума: {binding:?}"),
                    };
                    binding.group = 0;
                    bindings.push(binding.binding);
                }
                let info = naga::valid::Validator::new(Default::default(), Default::default()).validate(&shader)?;
                let wgsl = naga::back::wgsl::write_string(&shader, &info, naga::back::wgsl::WriterFlags::empty())?;
                if let Some(cache_path) = &cache_path {
                    if let Some(dir) = cache_path.parent() {
                        let _ = std::fs::create_dir_all(dir);
                    }
                    let list = |v: &[u32]| v.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
                    let body = format!("registers {}\nbindings {}\n{wgsl}", registers.iter().map(usize::to_string).collect::<Vec<_>>().join(","), list(&bindings));
                    let tmp = cache_path.with_extension(format!("tmp{}", std::process::id()));
                    if std::fs::write(&tmp, body).is_ok() {
                        let _ = std::fs::rename(&tmp, cache_path);
                    }
                }
                (registers, bindings, wgsl)
            }
        };
        // Явная разметка группы 0 (шейдер собирается один раз в SPIR-V и кэшируется на диске): при `layout: None`
        // wgpu выводит разметку через Naga-размышление при каждом запуске, на Android/эмуляторе это сотни мс.
        let layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("game bloom"),
            entries: &[
                BindGroupLayoutEntry { binding: 0, visibility: ShaderStages::FRAGMENT, ty: BindingType::Texture { sample_type: TextureSampleType::Float { filterable: true }, view_dimension: TextureViewDimension::D2, multisampled: false }, count: None },
                BindGroupLayoutEntry { binding: 1, visibility: ShaderStages::FRAGMENT, ty: BindingType::Texture { sample_type: TextureSampleType::Float { filterable: true }, view_dimension: TextureViewDimension::D2, multisampled: false }, count: None },
                BindGroupLayoutEntry { binding: 2, visibility: ShaderStages::FRAGMENT, ty: BindingType::Sampler(SamplerBindingType::Filtering), count: None },
                BindGroupLayoutEntry { binding: 3, visibility: ShaderStages::FRAGMENT, ty: BindingType::Sampler(SamplerBindingType::Filtering), count: None },
                BindGroupLayoutEntry { binding: 4, visibility: ShaderStages::FRAGMENT, ty: BindingType::Buffer { ty: BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("game bloom"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        device.push_error_scope(ErrorFilter::Validation);
        let fragment = crate::render::cached_shader_module(device, fragment_wgsl);
        let vertex = crate::render::cached_shader_module(device, (r#"
                struct Quad {
                    @builtin(position) clip: vec4f,
                    @location(0) uv0: vec4f,
                    @location(1) uv1: vec4f,
                }
                @vertex fn vs(@builtin(vertex_index) i: u32) -> Quad {
                    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
                    let uv = vec4f(p.x, 1.0 - p.y, 0.0, 1.0);
                    return Quad(vec4f(p * 2.0 - 1.0, 0.0, 1.0), uv, uv);
                }
            "#).to_string());
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("game bloom"), layout: Some(&pipeline_layout),
            vertex: VertexState { module: &vertex, entry_point: Some("vs"), buffers: &[], compilation_options: Default::default() },
            fragment: Some(FragmentState {
                module: &fragment, entry_point: Some("main"), compilation_options: Default::default(),
                targets: &[Some(ColorTargetState { format, blend: None, write_mask: ColorWrites::ALL })],
            }),
            primitive: Default::default(), depth_stencil: None, multisample: Default::default(), multiview: None, cache: crate::render::pipeline_cache_ref(),
        });
        if let Some(error) = pollster::block_on(device.pop_error_scope()) {
            anyhow::bail!("{error}");
        }
        println!("блум: {}", path.display());
        Ok(Self { pipeline, layout, bindings, registers,
            input: super::texture(device, "game bloom input", format, width, height),
            output: super::texture(device, "game bloom output", format, width, height),
            binds: None,
        })
    }

    pub(super) fn constants(&self, coefficients: [f32; 4], slot: &mut [[f32; 4]]) {
        for (&register, dst) in self.registers.iter().zip(slot) {
            *dst = [coefficients.get(register).copied().unwrap_or_default(); 4];
        }
    }

    pub(super) fn resize(&mut self, device: &Device, format: TextureFormat, (width, height): (u32, u32)) {
        self.input = super::texture(device, "game bloom input", format, width, height);
        self.output = super::texture(device, "game bloom output", format, width, height);
    }

    pub(super) fn rebind(&mut self, device: &Device, scene: &TextureView, blur: &TextureView, sampler: &Sampler, params: &Buffer) {
        self.binds = Some([scene, &self.input].map(|input| {
            let entries = self.bindings.iter().map(|&binding| BindGroupEntry { binding, resource: match binding {
                0 => BindingResource::TextureView(input),
                1 => BindingResource::TextureView(blur),
                2 | 3 => BindingResource::Sampler(sampler),
                _ => BindingResource::Buffer(BufferBinding { buffer: params, offset: super::SLOT * 9, size: BufferSize::new(super::SLOT) }),
            } }).collect::<Vec<_>>();
            device.create_bind_group(&BindGroupDescriptor { label: Some("game bloom"), layout: &self.layout, entries: &entries })
        }));
    }

    pub(super) fn draw(&self, encoder: &mut CommandEncoder, precompose: bool, target: &TextureView) {
        super::PostPass::quad(encoder, "game bloom", target, &self.pipeline, &self.binds.as_ref().unwrap()[precompose as usize]);
    }
}
