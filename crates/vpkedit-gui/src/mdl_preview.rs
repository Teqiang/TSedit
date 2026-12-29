use crate::asset_context::{read_pack_ci, LinkedAssetContext};
use crate::i18n::tr;
use crate::options::AppLanguage;
use crate::theme::{backdrop_selector, border_color, cool_color, segment_button, slite_bar, text_muted, text_primary, text_secondary, BackdropColor, HL_ACCENT, HL_WELL, LT_PANEL};
use bytemuck::{Pod, Zeroable};
use eframe::egui::{self, Color32, CornerRadius, Sense, Stroke, Vec2};
use eframe::egui_wgpu::{self, wgpu};
use glam::{Mat3, Mat4, Quat, Vec3};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};
use vpkedit_core::kv1::KV1;
use vpkedit_core::mdl::{parse_phy_collision, parse_studio_model, BakedModel, MdlPhyData, StudioAnimEvent, StudioAnimLib};
use vpkedit_core::vtf::{ImageFormat, Vtf};
use vpkedit_core::PackFile;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShadingMode {
    Wireframe = 0,
    ShadedUntextured = 1,
    UnshadedTextured = 2,
    ShadedTextured = 3,
    Normals = 4,
    SaturatedUnlit = 7,
    SaturatedLit = 10,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransparencyMode {
    None,
    AlphaTest,
    Translucent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum StudioFloorStyle {
    #[default]
    Smooth,
    Checkerboard,
    Concrete,
    None,
}

impl StudioFloorStyle {
    fn all() -> &'static [StudioFloorStyle] {
        &[
            StudioFloorStyle::Smooth,
            StudioFloorStyle::Checkerboard,
            StudioFloorStyle::Concrete,
            StudioFloorStyle::None,
        ]
    }

    fn label(self, es: bool) -> &'static str {
        match (self, es) {
            (StudioFloorStyle::Smooth, true) => "Piso: Estudio",
            (StudioFloorStyle::Smooth, false) => "Floor: Studio",
            (StudioFloorStyle::Checkerboard, true) => "Piso: Ajedrez",
            (StudioFloorStyle::Checkerboard, false) => "Floor: Checker",
            (StudioFloorStyle::Concrete, true) => "Piso: Mate",
            (StudioFloorStyle::Concrete, false) => "Floor: Matte",
            (StudioFloorStyle::None, true) => "Piso: Ninguno",
            (StudioFloorStyle::None, false) => "Floor: None",
        }
    }
}

fn floor_style_selector(ui: &mut egui::Ui, current: &mut StudioFloorStyle, id_salt: &str, es: bool) {
    egui::ComboBox::from_id_salt(id_salt)
        .selected_text(current.label(es))
        .width(118.0)
        .show_ui(ui, |ui| {
            for &opt in StudioFloorStyle::all() {
                ui.selectable_value(current, opt, opt.label(es));
            }
        });
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuVertex {
    pos: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MdlUniforms {
    mvp: [[f32; 4]; 4],
    mv: [[f32; 4]; 4],
    normal_mat: [[f32; 4]; 4],
    eye_pos: [f32; 4],
    params: [f32; 4],
    mat_props: [f32; 4],
    mat_fresnel: [f32; 4],
    ambient_top: [f32; 4],
    ambient_bot: [f32; 4],
    fog_params: [f32; 4],
    scene_params: [f32; 4],
    lights_pos: [[f32; 4]; 6],
    lights_dir: [[f32; 4]; 6],
    lights_col: [[f32; 4]; 6],
    mat_tint: [f32; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SfmLightKind {
    Point = 0,
    Spot = 1,
    Directional = 2,
}

impl SfmLightKind {
    #[allow(dead_code)]
    pub fn label(self, es: bool) -> &'static str {
        match (self, es) {
            (Self::Point, true) => "Puntual (light)",
            (Self::Point, false) => "Point (light)",
            (Self::Spot, true) => "Foco SFM (env_projected)",
            (Self::Spot, false) => "Spot (env_projected)",
            (Self::Directional, true) => "Sol / Ambiente",
            (Self::Directional, false) => "Sun / light_env",
        }
    }
}

#[derive(Debug, Clone)]
pub struct SfmSceneLight {
    pub name: String,
    pub enabled: bool,
    pub kind: SfmLightKind,
    pub pos_yup: Vec3,
    pub aim_offset_yup: Vec3,
    pub color: [u8; 3],
    pub intensity: f32,
    pub range: f32,
    pub cone_fov_deg: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InGameEnvPreset {
    #[default]
    StudioTcc,
    SfmFourLightKit,
    L4d2Daylight,
    L4d2NightFlashlight,
    Tf2Stage,
    Hl2City17,
    Portal2Chamber,
}

impl InGameEnvPreset {
    #[allow(dead_code)]
    pub fn all() -> &'static [Self] {
        &[
            Self::StudioTcc,
            Self::SfmFourLightKit,
            Self::L4d2Daylight,
            Self::L4d2NightFlashlight,
            Self::Tf2Stage,
            Self::Hl2City17,
            Self::Portal2Chamber,
        ]
    }

    #[allow(dead_code)]
    pub fn label(self, es: bool) -> &'static str {
        match (self, es) {
            (Self::StudioTcc, true) => "Estudio TCC",
            (Self::StudioTcc, false) => "TCC Studio",
            (Self::SfmFourLightKit, true) => "SFM: Kit 4 Luces",
            (Self::SfmFourLightKit, false) => "SFM: 4-Light Kit",
            (Self::L4d2Daylight, true) => "En Juego: L4D2 Día",
            (Self::L4d2Daylight, false) => "In-Game: L4D2 Day",
            (Self::L4d2NightFlashlight, true) => "En Juego: L4D2 Noche + Linterna",
            (Self::L4d2NightFlashlight, false) => "In-Game: L4D2 Night + Flash",
            (Self::Tf2Stage, true) => "En Juego: TF2 Escenario",
            (Self::Tf2Stage, false) => "In-Game: TF2 Stage",
            (Self::Hl2City17, true) => "En Juego: HL2 Ciudad 17",
            (Self::Hl2City17, false) => "In-Game: HL2 City 17",
            (Self::Portal2Chamber, true) => "En Juego: Portal 2 Cámara",
            (Self::Portal2Chamber, false) => "In-Game: Portal 2 Chamber",
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct MaterialShaderProps {
    pub halflambert: bool,
    pub phong: bool,
    pub phong_exponent: f32,
    pub phong_boost: f32,
    pub phong_fresnel: [f32; 3],
    pub rimlight: bool,
    pub rimlight_exponent: f32,
    pub rimlight_boost: f32,
    pub selfillum: bool,
    pub has_bumpmap: bool,
    pub pulse_npr: bool,
    pub pulse_pbr: bool,
    pub roughness: f32,
    pub metallic: f32,
}

/// Detects PulseShader / stylized anime NPR shader names or explicit `$npr`/`$toon`/`$celshading` VMT parameters.
pub(crate) fn is_pulse_npr_shader(shader_name: &str, flag_hint: bool) -> bool {
    let lower = shader_name.to_ascii_lowercase();
    flag_hint
        || lower == "pulse_npr"
        || lower == "pulse_umamusume"
        || lower == "pulse_girlsfrontline"
        || lower == "pulse_tooneye"
        || lower.contains("toon")
}

/// Detects PulseShader PBR shader names or explicit `$pbr`/`$roughness`/`$metallic` VMT parameters.
pub(crate) fn is_pulse_pbr_shader(shader_name: &str, flag_hint: bool) -> bool {
    if is_pulse_npr_shader(shader_name, false) {
        return false;
    }
    let lower = shader_name.to_ascii_lowercase();
    flag_hint || lower == "pulse_pbr" || lower == "pbr"
}

pub(crate) struct GpuSubMesh {
    tri_index_buf: wgpu::Buffer,
    tri_index_count: u32,
    wire_index_buf: wgpu::Buffer,
    wire_index_count: u32,
    material_index: i32,
    bodypart_idx: usize,
    submodel_idx: usize,
}

pub(crate) struct GpuMaterialTex {
    bind_group: wgpu::BindGroup,
    frame_bind_groups: Vec<wgpu::BindGroup>,
    transparency: TransparencyMode,
    alpha_test_ref: f32,
    shader_props: MaterialShaderProps,
    no_draw: bool,
}

impl GpuMaterialTex {
    fn bind_group(&self, frame: usize) -> &wgpu::BindGroup {
        self.frame_bind_groups.get(frame).unwrap_or(&self.bind_group)
    }
}

struct RenderTarget {
    width: u32,
    height: u32,
    _color_tex: wgpu::Texture,
    color_view: wgpu::TextureView,
    depth_view: wgpu::TextureView,
    egui_tex_id: egui::TextureId,
}

pub(crate) struct MdlGpuState {
    pipeline_cull: wgpu::RenderPipeline,
    pipeline_nocull: wgpu::RenderPipeline,
    pipeline_blend: wgpu::RenderPipeline,
    pipeline_shadow: wgpu::RenderPipeline,
    pipeline_wire: wgpu::RenderPipeline,
    _uniform_bgl: wgpu::BindGroupLayout,
    tex_bgl: wgpu::BindGroupLayout,
    uniform_buf: wgpu::Buffer,
    uniform_bg: wgpu::BindGroup,
    uniform_stride: u32,
    uniform_slots: u32,
    sampler: wgpu::Sampler,
    matcap_view: wgpu::TextureView,
    flat_normal_view: wgpu::TextureView,
    checker_bg: wgpu::BindGroup,
    vertex_buf: Option<wgpu::Buffer>,
    grid_buf: Option<wgpu::Buffer>,
    grid_vertex_count: u32,
    stage_buf: Option<wgpu::Buffer>,
    stage_vertex_count: u32,
    submeshes: Vec<GpuSubMesh>,
    textures: Vec<Option<GpuMaterialTex>>,
    render_target: Option<RenderTarget>,
}

impl MdlGpuState {
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("MdlShader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../../../assets/shaders/mdl.wgsl").into()),
        });

        let uniform_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("MdlUniformBgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: std::num::NonZeroU64::new(std::mem::size_of::<MdlUniforms>() as u64),
                },
                count: None,
            }],
        });

        let tex_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("MdlTexBgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });

        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("MdlPipeLayout"),
            bind_group_layouts: &[&uniform_bgl, &tex_bgl],
            push_constant_ranges: &[],
        });

        let vbuf_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<GpuVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x3,
                },
                wgpu::VertexAttribute {
                    offset: 12,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x3,
                },
                wgpu::VertexAttribute {
                    offset: 24,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Float32x2,
                },
            ],
        };

        let shadow_stencil_face = wgpu::StencilFaceState {
            compare: wgpu::CompareFunction::Greater,
            fail_op: wgpu::StencilOperation::Keep,
            depth_fail_op: wgpu::StencilOperation::Keep,
            pass_op: wgpu::StencilOperation::Replace,
        };
        let shadow_stencil = wgpu::StencilState {
            front: shadow_stencil_face,
            back: shadow_stencil_face,
            read_mask: 0xFF,
            write_mask: 0xFF,
        };

        let make_pipe = |label, cull, topology, blend: Option<wgpu::BlendState>, depth_write: bool, depth_cmp: wgpu::CompareFunction, stencil: wgpu::StencilState| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    buffers: std::slice::from_ref(&vbuf_layout),
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology,
                    cull_mode: cull,
                    front_face: wgpu::FrontFace::Ccw,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth24PlusStencil8,
                    depth_write_enabled: depth_write,
                    depth_compare: depth_cmp,
                    stencil,
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            })
        };

        let pipeline_cull = make_pipe(
            "MdlCull",
            Some(wgpu::Face::Back),
            wgpu::PrimitiveTopology::TriangleList,
            None,
            true,
            wgpu::CompareFunction::LessEqual,
            wgpu::StencilState::default(),
        );
        let pipeline_nocull = make_pipe(
            "MdlNoCull",
            None,
            wgpu::PrimitiveTopology::TriangleList,
            None,
            true,
            wgpu::CompareFunction::LessEqual,
            wgpu::StencilState::default(),
        );
        let pipeline_blend = make_pipe(
            "MdlBlend",
            None,
            wgpu::PrimitiveTopology::TriangleList,
            Some(wgpu::BlendState::ALPHA_BLENDING),
            false,
            wgpu::CompareFunction::LessEqual,
            wgpu::StencilState::default(),
        );
        let pipeline_shadow = make_pipe(
            "MdlShadow",
            None,
            wgpu::PrimitiveTopology::TriangleList,
            Some(wgpu::BlendState::ALPHA_BLENDING),
            false,
            wgpu::CompareFunction::LessEqual,
            shadow_stencil,
        );
        let pipeline_wire = make_pipe(
            "MdlWire",
            None,
            wgpu::PrimitiveTopology::LineList,
            None,
            true,
            wgpu::CompareFunction::LessEqual,
            wgpu::StencilState::default(),
        );

        let min_align = device.limits().min_uniform_buffer_offset_alignment.max(256);
        let u_bytes = std::mem::size_of::<MdlUniforms>() as u32;
        let uniform_stride = ((u_bytes + min_align - 1) / min_align) * min_align;
        let uniform_slots = 4096u32;
        let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("MdlUniformBuf"),
            size: (uniform_stride as u64) * (uniform_slots as u64),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let uniform_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("MdlUniformBg"),
            layout: &uniform_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &uniform_buf,
                    offset: 0,
                    size: std::num::NonZeroU64::new(std::mem::size_of::<MdlUniforms>() as u64),
                }),
            }],
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("MdlSampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let matcap_view = upload_png_bytes(
            device,
            queue,
            include_bytes!("../../../assets/textures/default_matcap.png"),
        );
        let flat_normal_view = upload_rgba_bytes(device, queue, 1, 1, &[128, 128, 255, 255]);
        let checker_view = upload_png_bytes(
            device,
            queue,
            include_bytes!("../../../assets/textures/checkerboard.png"),
        );
        let checker_bg = create_tex_bind_group(
            device,
            &tex_bgl,
            &checker_view,
            &matcap_view,
            &flat_normal_view,
            &sampler,
        );

        Self {
            pipeline_cull,
            pipeline_nocull,
            pipeline_blend,
            pipeline_shadow,
            pipeline_wire,
            _uniform_bgl: uniform_bgl,
            tex_bgl,
            uniform_buf,
            uniform_bg,
            uniform_stride,
            uniform_slots,
            sampler,
            matcap_view,
            flat_normal_view,
            checker_bg,
            vertex_buf: None,
            grid_buf: None,
            grid_vertex_count: 0,
            stage_buf: None,
            stage_vertex_count: 0,
            submeshes: Vec::new(),
            textures: Vec::new(),
            render_target: None,
        }
    }

    pub(crate) fn ensure_target(
        &mut self,
        device: &wgpu::Device,
        renderer: &mut egui_wgpu::Renderer,
        w: u32,
        h: u32,
    ) -> egui::TextureId {
        let w = w.max(1);
        let h = h.max(1);
        if let Some(ref rt) = self.render_target {
            if rt.width == w && rt.height == h {
                return rt.egui_tex_id;
            }
        }
        let color_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("MdlViewportColor"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let color_view = color_tex.create_view(&Default::default());
        let depth_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("MdlViewportDepth"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth24PlusStencil8,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let depth_view = depth_tex.create_view(&Default::default());

        let egui_tex_id = if let Some(ref rt) = self.render_target {
            renderer.update_egui_texture_from_wgpu_texture(
                device,
                &color_view,
                wgpu::FilterMode::Linear,
                rt.egui_tex_id,
            );
            rt.egui_tex_id
        } else {
            renderer.register_native_texture(device, &color_view, wgpu::FilterMode::Linear)
        };

        self.render_target = Some(RenderTarget {
            width: w,
            height: h,
            _color_tex: color_tex,
            color_view,
            depth_view,
            egui_tex_id,
        });
        egui_tex_id
    }
}

pub struct ResolvedTexture {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub extra_frames: Vec<(Vec<u8>, u32, u32)>,
    pub health_proxy_frames: Vec<usize>,
    pub health_proxy_colors: Vec<[f32; 3]>,
    pub bump_rgba: Option<(Vec<u8>, u32, u32)>,
    pub transparency: TransparencyMode,
    pub alpha_test_ref: f32,
    pub vmt_path: String,
    pub shader_props: MaterialShaderProps,
    pub no_draw: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct ModelVariant {
    pub label: String,
    pub active_submodels: Vec<usize>,
    pub tex_frames: Vec<usize>,
    pub tex_colors: Vec<[f32; 3]>,
}

const HEALTH_VARIANT_PROBES: [f32; 10] = [1.0, 0.90, 0.75, 0.65, 0.50, 0.35, 0.25, 0.15, 0.05, 0.0];

pub(crate) fn build_model_variants(
    model: &BakedModel,
    textures: &[Option<ResolvedTexture>],
) -> Vec<ModelVariant> {
    let bp_count = model.bodyparts.len();
    let default_subs = vec![0usize; bp_count];
    let has_health_proxy = textures
        .iter()
        .flatten()
        .any(|t| !t.health_proxy_frames.is_empty() || !t.health_proxy_colors.is_empty());

    let qcolor = |cs: &[[f32; 3]]| -> Vec<[i32; 3]> {
        cs.iter()
            .map(|c| {
                [
                    (c[0] * 100.0).round() as i32,
                    (c[1] * 100.0).round() as i32,
                    (c[2] * 100.0).round() as i32,
                ]
            })
            .collect()
    };

    let mut variants: Vec<ModelVariant> = Vec::new();
    if has_health_proxy {
        for (p_idx, &hp) in HEALTH_VARIANT_PROBES.iter().enumerate() {
            let frames: Vec<usize> = textures
                .iter()
                .map(|opt| {
                    opt.as_ref()
                        .and_then(|t| t.health_proxy_frames.get(p_idx).copied())
                        .unwrap_or(0)
                })
                .collect();
            let colors: Vec<[f32; 3]> = textures
                .iter()
                .map(|opt| {
                    opt.as_ref()
                        .and_then(|t| t.health_proxy_colors.get(p_idx).copied())
                        .unwrap_or([1.0, 1.0, 1.0])
                })
                .collect();
            let new_qc = qcolor(&colors);
            if variants
                .iter()
                .any(|v| v.tex_frames == frames && qcolor(&v.tex_colors) == new_qc)
            {
                continue;
            }
            let pct = (hp * 100.0).round() as i32;
            let idx = variants.len() + 1;
            variants.push(ModelVariant {
                label: format!("Variante {idx} ({pct}% HP)"),
                active_submodels: default_subs.clone(),
                tex_frames: frames,
                tex_colors: colors,
            });
        }
    }

    let multi_bps: Vec<usize> = model
        .bodyparts
        .iter()
        .enumerate()
        .filter(|(_, bp)| bp.model_names.len() > 1)
        .map(|(i, _)| i)
        .collect();
    if !multi_bps.is_empty() {
        let base_frames = variants
            .first()
            .map(|v| v.tex_frames.clone())
            .unwrap_or_else(|| vec![0; textures.len()]);
        let base_colors = variants
            .first()
            .map(|v| v.tex_colors.clone())
            .unwrap_or_else(|| vec![[1.0, 1.0, 1.0]; textures.len()]);
        if variants.is_empty() {
            let first_name = model.bodyparts[multi_bps[0]]
                .model_names
                .first()
                .cloned()
                .unwrap_or_else(|| "Base".to_string());
            variants.push(ModelVariant {
                label: format!("Variante 1 ({first_name})"),
                active_submodels: default_subs.clone(),
                tex_frames: base_frames.clone(),
                tex_colors: base_colors.clone(),
            });
        }
        for bp_idx in multi_bps {
            for (sm_idx, sm_name) in model.bodyparts[bp_idx].model_names.iter().enumerate() {
                if sm_idx == 0 {
                    continue;
                }
                let mut subs = default_subs.clone();
                subs[bp_idx] = sm_idx;
                let idx = variants.len() + 1;
                variants.push(ModelVariant {
                    label: format!("Variante {idx} ({sm_name})"),
                    active_submodels: subs,
                    tex_frames: base_frames.clone(),
                    tex_colors: base_colors.clone(),
                });
            }
        }
    }

    if variants.len() <= 1 {
        Vec::new()
    } else {
        variants
    }
}

#[derive(Clone, Copy)]
#[allow(dead_code)]
struct BoneRagdollMeta {
    stiffness: f32,
    damping: f32,
    gain: f32,
    max_deg: f32,
    gravity_droop: Vec3,
}

fn build_bone_ragdoll_meta(model: &BakedModel) -> Vec<BoneRagdollMeta> {
    let n = model.bones.len();
    let mut depths = vec![0usize; n];
    for i in 0..n {
        let mut d = 0usize;
        let mut cur = model.bones[i].parent;
        while cur >= 0 && (cur as usize) < n && d < 16 {
            d += 1;
            let next = model.bones[cur as usize].parent;
            if next == cur {
                break;
            }
            cur = next;
        }
        depths[i] = d;
    }

    (0..n)
        .map(|i| {
            let low = model.bones[i].name.to_ascii_lowercase();
            let d = depths[i];
            if low.contains("pelvis") || low.contains("hips") {
                BoneRagdollMeta {
                    stiffness: 68.0,
                    damping: 9.8,
                    gain: 0.015,
                    max_deg: 11.0,
                    gravity_droop: Vec3::ZERO,
                }
            } else if low.contains("spine") || low.contains("chest") || low.contains("torso") {
                BoneRagdollMeta {
                    stiffness: 58.0,
                    damping: 8.8,
                    gain: 0.024,
                    max_deg: 17.0,
                    gravity_droop: Vec3::new(0.18, 0.0, 0.0),
                }
            } else if low.contains("head") || low.contains("neck") {
                BoneRagdollMeta {
                    stiffness: 50.0,
                    damping: 7.8,
                    gain: 0.036,
                    max_deg: 24.0,
                    gravity_droop: Vec3::new(0.24, 0.0, 0.0),
                }
            } else if low.contains("forearm") || low.contains("hand") || low.contains("calf") || low.contains("foot") || low.contains("toe") {
                BoneRagdollMeta {
                    stiffness: 42.0,
                    damping: 7.0,
                    gain: 0.048,
                    max_deg: 30.0,
                    gravity_droop: Vec3::new(0.28, 0.0, 0.0),
                }
            } else if low.contains("upperarm") || low.contains("thigh") || low.contains("clavicle") {
                BoneRagdollMeta {
                    stiffness: 48.0,
                    damping: 7.6,
                    gain: 0.032,
                    max_deg: 24.0,
                    gravity_droop: Vec3::new(0.20, 0.0, 0.0),
                }
            } else {
                // Non-biped chains / hair / cloth / tails / capes respond visibly without flailing wildly
                let depth_f = (d as f32).clamp(0.0, 6.0);
                BoneRagdollMeta {
                    stiffness: (56.0 - depth_f * 4.5).max(28.0),
                    damping: (8.0 - depth_f * 0.40).max(5.2),
                    gain: 0.024 + depth_f * 0.010,
                    max_deg: (16.0 + depth_f * 3.5).min(36.0),
                    gravity_droop: Vec3::new(0.14, 0.0, 0.0),
                }
            }
        })
        .collect()
}

fn is_biped_skeleton(model: &BakedModel) -> bool {
    let has = |patterns: &[&str]| -> bool {
        patterns.iter().any(|pat| {
            model.bones.iter().any(|b| {
                let n = b.name.to_ascii_lowercase();
                n.contains(pat) && !n.contains("helper") && !n.contains("twist") && !n.contains("attach")
            })
        })
    };
    let pelvis = has(&["pelvis", "hips", "hip_center"]);
    let arm = has(&["l_upperarm", "upperarm_l", "leftarm", "l_arm", "r_upperarm", "upperarm_r", "rightarm", "r_arm"]);
    let leg = has(&["l_thigh", "thigh_l", "bip_hip_l", "leftupleg", "l_leg", "r_thigh", "thigh_r", "bip_hip_r", "rightupleg", "r_leg"]);
    pelvis && arm && leg
}

#[derive(Debug, Clone)]
pub(crate) struct L4d2Expression {
    pub(crate) name: String,
    pub(crate) weights: Vec<(String, f32)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EyesMode {
    Open,
    Closed,
}

#[derive(Debug, Clone, Copy, Default)]
struct VisemePose {
    jaw: f32,
    part: f32,
    stretch: f32,
    pucker: f32,
    funnel: f32,
    bite: f32,
    press: f32,
    lower_lip: f32,
    upper_raise: f32,
    smile: f32,
}

impl VisemePose {
    fn lerp(self, other: Self, t: f32) -> Self {
        let l = |a: f32, b: f32| a + (b - a) * t;
        Self {
            jaw: l(self.jaw, other.jaw),
            part: l(self.part, other.part),
            stretch: l(self.stretch, other.stretch),
            pucker: l(self.pucker, other.pucker),
            funnel: l(self.funnel, other.funnel),
            bite: l(self.bite, other.bite),
            press: l(self.press, other.press),
            lower_lip: l(self.lower_lip, other.lower_lip),
            upper_raise: l(self.upper_raise, other.upper_raise),
            smile: l(self.smile, other.smile),
        }
    }
}

fn compile_speech_visemes(text: &str) -> Vec<(f32, VisemePose)> {
    let lower: Vec<char> = text.to_lowercase().chars().collect();
    let mut frames = Vec::with_capacity(lower.len() + 2);
    let mut t = 0.0f32;
    frames.push((0.0, VisemePose::default()));
    let mut idx = 0usize;
    while idx < lower.len() {
        let c = lower[idx];
        let next = lower.get(idx + 1).copied();
        let (dur, pose) = match (c, next) {
            ('c', Some('h')) | ('s', Some('h')) => {
                idx += 1;
                (
                    0.095,
                    VisemePose {
                        jaw: 0.22,
                        part: 0.35,
                        funnel: 0.45,
                        ..Default::default()
                    },
                )
            }
            ('q', Some('u')) => {
                idx += 1;
                (
                    0.09,
                    VisemePose {
                        jaw: 0.24,
                        pucker: 0.65,
                        funnel: 0.4,
                        ..Default::default()
                    },
                )
            }
            ('a' | 'á' | 'à' | 'ä', _) => (
                0.115,
                VisemePose {
                    jaw: 0.78,
                    part: 0.68,
                    lower_lip: 0.42,
                    ..Default::default()
                },
            ),
            ('e' | 'é' | 'è' | 'ë', _) => (
                0.105,
                VisemePose {
                    jaw: 0.44,
                    part: 0.52,
                    stretch: 0.58,
                    ..Default::default()
                },
            ),
            ('i' | 'í' | 'ì' | 'ï' | 'y', _) => (
                0.10,
                VisemePose {
                    jaw: 0.26,
                    part: 0.45,
                    stretch: 0.76,
                    smile: 0.34,
                    ..Default::default()
                },
            ),
            ('o' | 'ó' | 'ò' | 'ö', _) => (
                0.115,
                VisemePose {
                    jaw: 0.56,
                    funnel: 0.78,
                    pucker: 0.46,
                    ..Default::default()
                },
            ),
            ('u' | 'ú' | 'ù' | 'ü' | 'w', _) => (
                0.11,
                VisemePose {
                    jaw: 0.22,
                    pucker: 0.92,
                    funnel: 0.62,
                    ..Default::default()
                },
            ),
            ('b' | 'm' | 'p', _) => (
                0.085,
                VisemePose {
                    press: 0.92,
                    ..Default::default()
                },
            ),
            ('f' | 'v', _) => (
                0.09,
                VisemePose {
                    jaw: 0.14,
                    bite: 0.85,
                    upper_raise: 0.32,
                    ..Default::default()
                },
            ),
            ('s' | 'z' | 'x', _) => (
                0.085,
                VisemePose {
                    jaw: 0.16,
                    stretch: 0.45,
                    part: 0.36,
                    ..Default::default()
                },
            ),
            (' ' | ',' | ';' | ':' | '.' | '!' | '?' | '¡' | '¿', _) => (0.075, VisemePose::default()),
            _ if c.is_alphabetic() => (
                0.08,
                VisemePose {
                    jaw: 0.35,
                    part: 0.42,
                    ..Default::default()
                },
            ),
            _ => (0.05, VisemePose::default()),
        };
        t += dur;
        frames.push((t, pose));
        idx += 1;
    }
    frames.push((t + 0.10, VisemePose::default()));
    frames
}

fn sample_speech_viseme(frames: &[(f32, VisemePose)], t: f32) -> Option<VisemePose> {
    if frames.len() < 2 {
        return None;
    }
    let end_t = frames.last()?.0;
    if t >= end_t {
        return None;
    }
    for w in frames.windows(2) {
        let (t0, p0) = w[0];
        let (t1, p1) = w[1];
        if t <= t1 {
            let span = (t1 - t0).max(1e-4);
            let u = ((t - t0) / span).clamp(0.0, 1.0);
            let smooth = u * u * (3.0 - 2.0 * u);
            return Some(p0.lerp(p1, smooth));
        }
    }
    None
}

const L4D2_VFE_FILES: [(&str, &str); 8] = [
    ("mechanic", include_str!("../../../assets/expressions/mechanic_expressions.txt")),
    ("gambler", include_str!("../../../assets/expressions/gambler_expressions.txt")),
    ("coach", include_str!("../../../assets/expressions/coach_expressions.txt")),
    ("producer", include_str!("../../../assets/expressions/producer_expressions.txt")),
    ("biker", include_str!("../../../assets/expressions/biker_expressions.txt")),
    ("manager", include_str!("../../../assets/expressions/manager_expressions.txt")),
    ("namvet", include_str!("../../../assets/expressions/namvet_expressions.txt")),
    ("teen", include_str!("../../../assets/expressions/teen_expressions.txt")),
];

fn tokenize_vfe_line(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut chars = line.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
            continue;
        }
        if c == '"' {
            chars.next();
            let mut tok = String::new();
            while let Some(ch) = chars.next() {
                if ch == '"' {
                    break;
                }
                tok.push(ch);
            }
            out.push(tok);
        } else {
            let mut tok = String::new();
            while let Some(&ch) = chars.peek() {
                if ch.is_whitespace() {
                    break;
                }
                tok.push(ch);
                chars.next();
            }
            out.push(tok);
        }
    }
    out
}

pub(crate) fn parse_vfe_expressions(vfe_text: &str) -> (Vec<String>, Vec<L4d2Expression>) {
    let mut keys: Vec<String> = Vec::new();
    let mut has_weighting = false;
    let mut exprs: Vec<L4d2Expression> = Vec::new();

    for raw in vfe_text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        if line.starts_with("$keys") {
            keys = line
                .split_whitespace()
                .skip(1)
                .map(|s| s.to_ascii_lowercase())
                .collect();
            continue;
        }
        if line.eq_ignore_ascii_case("$hasweighting") {
            has_weighting = true;
            continue;
        }
        if line.starts_with('$') || keys.is_empty() {
            continue;
        }
        let tokens = tokenize_vfe_line(line);
        if tokens.len() < 3 {
            continue;
        }
        let name = tokens[0].trim().to_string();
        if name.is_empty()
            || name.eq_ignore_ascii_case("neutral")
            || name.eq_ignore_ascii_case("zero")
        {
            continue;
        }
        // Skip optional placeholder token like "_"
        let mut num_start = 1usize;
        if tokens[1].parse::<f32>().is_err() {
            num_start = 2;
        }
        let nums: Vec<f32> = tokens[num_start..]
            .iter()
            .take(if has_weighting { keys.len() * 2 } else { keys.len() })
            .filter_map(|t| t.parse::<f32>().ok())
            .collect();

        let mut weights: Vec<(String, f32)> = Vec::new();
        if has_weighting {
            for (ki, pair) in nums.chunks(2).enumerate() {
                if let (Some(k), Some(&val)) = (keys.get(ki), pair.first()) {
                    let wt = pair.get(1).copied().unwrap_or(1.0);
                    let eff = val * wt;
                    if eff.abs() > 1e-4 {
                        if let Some(existing) = weights.iter_mut().find(|(ek, _)| ek == k) {
                            if eff.abs() > existing.1.abs() {
                                existing.1 = eff;
                            }
                        } else {
                            weights.push((k.clone(), eff));
                        }
                    }
                }
            }
        } else {
            for (ki, &val) in nums.iter().enumerate() {
                if let Some(k) = keys.get(ki) {
                    if val.abs() > 1e-4 {
                        if let Some(existing) = weights.iter_mut().find(|(ek, _)| ek == k) {
                            if val.abs() > existing.1.abs() {
                                existing.1 = val;
                            }
                        } else {
                            weights.push((k.clone(), val));
                        }
                    }
                }
            }
        }
        if !weights.is_empty() && !exprs.iter().any(|e| e.name.eq_ignore_ascii_case(&name)) {
            exprs.push(L4d2Expression { name, weights });
        }
    }
    (keys, exprs)
}

pub(crate) fn build_l4d2_expressions_for_model(base_path: &str, model: &BakedModel) -> Vec<L4d2Expression> {
    let mut out = vec![L4d2Expression {
        name: "Neutral".to_string(),
        weights: Vec::new(),
    }];
    if model.flex_controllers.is_empty() {
        return out;
    }

    let model_keys: std::collections::HashSet<String> = model
        .flex_controllers
        .iter()
        .map(|fc| fc.name.to_ascii_lowercase())
        .collect();

    let id_hint = format!("{base_path} {}", model.name).to_ascii_lowercase();
    let named_idx = if id_hint.contains("mechanic") || id_hint.contains("ellis") {
        Some(0)
    } else if id_hint.contains("gambler") || id_hint.contains("nick") {
        Some(1)
    } else if id_hint.contains("coach") {
        Some(2)
    } else if id_hint.contains("producer") || id_hint.contains("rochelle") {
        Some(3)
    } else if id_hint.contains("biker") || id_hint.contains("francis") {
        Some(4)
    } else if id_hint.contains("manager") || id_hint.contains("louis") {
        Some(5)
    } else if id_hint.contains("namvet") || id_hint.contains("bill") {
        Some(6)
    } else if id_hint.contains("teenangst") || id_hint.contains("teen") || id_hint.contains("zoey") {
        Some(7)
    } else {
        None
    };

    let chosen_raw = if let Some(idx) = named_idx {
        Some(L4D2_VFE_FILES[idx].1)
    } else {
        // Pick the L4D2 survivor expression file with maximum controller overlap (>= 6 keys)
        let mut best: Option<(usize, &str)> = None;
        for &(_, text) in &L4D2_VFE_FILES {
            let (keys, _) = parse_vfe_expressions(text);
            let unique_keys: std::collections::HashSet<&str> = keys.iter().map(|s| s.as_str()).collect();
            let matches = unique_keys.iter().filter(|k| model_keys.contains(**k)).count();
            if matches >= 6 && best.map(|(bm, _)| matches > bm).unwrap_or(true) {
                best = Some((matches, text));
            }
        }
        best.map(|(_, t)| t)
    };

    if let Some(vfe_text) = chosen_raw {
        let (_, parsed) = parse_vfe_expressions(vfe_text);
        for mut expr in parsed {
            expr.weights.retain(|(k, _)| model_keys.contains(k));
            if !expr.weights.is_empty() {
                out.push(expr);
            }
        }
    }
    out
}

fn source_phoneme_viseme(ph: &str) -> VisemePose {
    match ph.to_ascii_lowercase().as_str() {
        "aa" | "ae" | "ah" | "ao" | "ax" | "ay" => VisemePose {
            jaw: 0.76,
            part: 0.68,
            lower_lip: 0.42,
            ..Default::default()
        },
        "eh" | "ey" => VisemePose {
            jaw: 0.44,
            part: 0.54,
            stretch: 0.58,
            ..Default::default()
        },
        "ih" | "iy" | "y" => VisemePose {
            jaw: 0.25,
            part: 0.44,
            stretch: 0.78,
            smile: 0.34,
            ..Default::default()
        },
        "ow" | "oy" | "aw" => VisemePose {
            jaw: 0.55,
            funnel: 0.78,
            pucker: 0.46,
            ..Default::default()
        },
        "uh" | "uw" | "w" | "er" => VisemePose {
            jaw: 0.24,
            pucker: 0.88,
            funnel: 0.62,
            ..Default::default()
        },
        "b" | "m" | "p" => VisemePose {
            press: 0.92,
            ..Default::default()
        },
        "f" | "v" => VisemePose {
            jaw: 0.14,
            bite: 0.86,
            upper_raise: 0.32,
            ..Default::default()
        },
        "s" | "z" | "sh" | "zh" | "ch" | "jh" | "th" | "dh" => VisemePose {
            jaw: 0.20,
            stretch: 0.46,
            part: 0.38,
            funnel: 0.25,
            ..Default::default()
        },
        _ => VisemePose {
            jaw: 0.34,
            part: 0.42,
            ..Default::default()
        },
    }
}

/// Parses Valve Source `VDAT` phoneme timeline embedded inside `.wav` dialogue files,
/// or extracts a real-time PCM loudness/vowel-formant lip-sync timeline for any `.wav`.
fn parse_wav_lipsync(wav_bytes: &[u8]) -> (Option<String>, Vec<(f32, VisemePose)>) {
    if wav_bytes.len() < 12 || &wav_bytes[0..4] != b"RIFF" || &wav_bytes[8..12] != b"WAVE" {
        return (None, Vec::new());
    }
    let mut pos = 12usize;
    let mut sample_rate = 22050u32;
    let mut channels = 1u16;
    let mut bits_per_sample = 16u16;
    let mut audio_format = 1u16;
    let mut pcm_data: &[u8] = &[];
    let mut vdat_text: Option<String> = None;

    while pos + 8 <= wav_bytes.len() {
        let cid = &wav_bytes[pos..pos + 4];
        let csz = u32::from_le_bytes([
            wav_bytes[pos + 4],
            wav_bytes[pos + 5],
            wav_bytes[pos + 6],
            wav_bytes[pos + 7],
        ]) as usize;
        let data_start = pos + 8;
        let data_end = (data_start + csz).min(wav_bytes.len());
        let chunk = &wav_bytes[data_start..data_end];
        if cid == b"fmt " && chunk.len() >= 16 {
            audio_format = u16::from_le_bytes([chunk[0], chunk[1]]);
            channels = u16::from_le_bytes([chunk[2], chunk[3]]).max(1);
            sample_rate = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]).max(4000);
            bits_per_sample = u16::from_le_bytes([chunk[14], chunk[15]]);
        } else if cid == b"data" {
            pcm_data = chunk;
        } else if cid == b"VDAT" {
            vdat_text = Some(String::from_utf8_lossy(chunk).into_owned());
        }
        pos = data_start + csz + (csz & 1);
    }

    if let Some(ref vdat) = vdat_text {
        let mut plaintext = None;
        let mut in_plain = false;
        let mut plain_lines = Vec::new();
        let mut events: Vec<(f32, VisemePose)> = vec![(0.0, VisemePose::default())];
        let mut max_end = 0.0f32;
        for raw_line in vdat.lines() {
            let line = raw_line.trim();
            if line == "PLAINTEXT" {
                in_plain = true;
                continue;
            }
            if in_plain {
                if line == "{" {
                    continue;
                }
                if line == "}" {
                    in_plain = false;
                    let joined = plain_lines.join(" ").trim().to_string();
                    if !joined.is_empty() {
                        plaintext = Some(joined);
                    }
                    continue;
                }
                plain_lines.push(line.to_string());
                continue;
            }
            // Valve VDAT phoneme line: "<ipa_id> <phoneme> <start_sec> <end_sec> <weight>"
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 4 && parts[0].chars().all(|c| c.is_ascii_digit()) {
                if let (Ok(st), Ok(en)) = (parts[2].parse::<f32>(), parts[3].parse::<f32>()) {
                    let wt = parts.get(4).and_then(|s| s.parse::<f32>().ok()).unwrap_or(1.0).clamp(0.1, 1.0);
                    let mut pose = source_phoneme_viseme(parts[1]);
                    pose.jaw *= wt;
                    pose.part *= wt;
                    pose.pucker *= wt;
                    pose.funnel *= wt;
                    pose.stretch *= wt;
                    pose.bite *= wt;
                    pose.press *= wt;
                    let mid = (st + en) * 0.5;
                    if st > max_end + 0.06 {
                        events.push((st - 0.02, VisemePose::default()));
                    }
                    events.push((mid.max(0.01), pose));
                    max_end = max_end.max(en);
                }
            }
        }
        if events.len() >= 2 {
            events.push((max_end + 0.08, VisemePose::default()));
            return (plaintext, events);
        }
    }

    // Fallback: real PCM audio amplitude + zero-crossing envelope analysis per 35ms window
    let step_sec = 0.035f32;
    let step_samples = ((sample_rate as f32 * step_sec) as usize).max(128);
    let stride_bytes = ((bits_per_sample / 8).max(1) as usize) * channels as usize;
    let mut frames = vec![(0.0f32, VisemePose::default())];
    if !pcm_data.is_empty() && stride_bytes > 0 && (audio_format == 1 || audio_format == 3) {
        let total_frames = pcm_data.len() / stride_bytes;
        let mut s_idx = 0usize;
        let mut peak_rms = 0.05f32;
        let mut raw_bins: Vec<(f32, f32, f32)> = Vec::new();
        while s_idx < total_frames {
            let end_idx = (s_idx + step_samples).min(total_frames);
            let mut sum_sq = 0.0f32;
            let mut zc = 0usize;
            let mut prev = 0.0f32;
            let count = (end_idx - s_idx).max(1);
            for i in s_idx..end_idx {
                let off = i * stride_bytes;
                let sample = match (audio_format, bits_per_sample) {
                    (1, 16) if off + 2 <= pcm_data.len() => {
                        i16::from_le_bytes([pcm_data[off], pcm_data[off + 1]]) as f32 / 32768.0
                    }
                    (1, 8) if off < pcm_data.len() => (pcm_data[off] as f32 - 128.0) / 128.0,
                    (3, 32) if off + 4 <= pcm_data.len() => {
                        f32::from_le_bytes([pcm_data[off], pcm_data[off + 1], pcm_data[off + 2], pcm_data[off + 3]])
                    }
                    _ => 0.0,
                };
                sum_sq += sample * sample;
                if (sample >= 0.0 && prev < 0.0) || (sample < 0.0 && prev >= 0.0) {
                    zc += 1;
                }
                prev = sample;
            }
            let rms = (sum_sq / count as f32).sqrt();
            peak_rms = peak_rms.max(rms);
            let zcr = zc as f32 / count as f32;
            let t = (end_idx as f32) / (sample_rate as f32);
            raw_bins.push((t, rms, zcr));
            s_idx = end_idx;
        }
        let inv_peak = 1.0 / peak_rms.max(0.05);
        for (t, rms, zcr) in raw_bins {
            let amp = ((rms * inv_peak - 0.08) / 0.92).clamp(0.0, 1.0);
            let pose = if amp < 0.04 {
                VisemePose::default()
            } else if zcr > 0.24 {
                // High-frequency consonant/sibilant/ee
                VisemePose {
                    jaw: amp * 0.34,
                    stretch: amp * 0.65,
                    part: amp * 0.45,
                    ..Default::default()
                }
            } else {
                // Voiced open vowel
                VisemePose {
                    jaw: amp * 0.82,
                    part: amp * 0.62,
                    lower_lip: amp * 0.36,
                    ..Default::default()
                }
            };
            frames.push((t, pose));
        }
        let last_t = frames.last().map(|x| x.0).unwrap_or(0.0);
        frames.push((last_t + 0.06, VisemePose::default()));
    }
    (None, frames)
}

fn build_face_targets(
    model: &BakedModel,
    expr: Option<&L4d2Expression>,
    viseme: Option<VisemePose>,
    eyes_mode: EyesMode,
    blink: f32,
) -> Vec<f32> {
    let forced_closed = eyes_mode == EyesMode::Closed;
    model
        .flex_controllers
        .iter()
        .map(|fc| {
            let low = fc.name.to_ascii_lowercase();
            let mut val = expr
                .and_then(|e| e.weights.iter().find(|(k, _)| *k == low).map(|(_, w)| *w))
                .unwrap_or(0.0);
            if forced_closed {
                match low.as_str() {
                    "blink" | "right_lid_closer" | "left_lid_closer" => val = 1.0,
                    "right_lid_raiser" | "left_lid_raiser" => val = 0.0,
                    _ => {}
                }
            } else if low == "blink" || low == "right_lid_closer" || low == "left_lid_closer" {
                val = val.max(blink);
            }
            if let Some(vp) = viseme {
                let mouth_w = match low.as_str() {
                    "jaw_drop" => Some(vp.jaw),
                    "right_part" | "left_part" => Some(vp.part),
                    "right_stretcher" | "left_stretcher" => Some(vp.stretch),
                    "right_puckerer" | "left_puckerer" => Some(vp.pucker),
                    "right_funneler" | "left_funneler" => Some(vp.funnel),
                    "bite" => Some(vp.bite),
                    "presser" | "tightener" => Some(vp.press),
                    "lower_lip" => Some(vp.lower_lip),
                    "right_upper_raiser" | "left_upper_raiser" => Some(val.max(vp.upper_raise)),
                    "right_corner_puller" | "left_corner_puller" | "smile" => {
                        Some((val * 0.45).max(vp.smile))
                    }
                    "right_corner_depressor" | "left_corner_depressor" | "jaw_clencher" => {
                        Some(val * 0.35)
                    }
                    _ => None,
                };
                if let Some(mw) = mouth_w {
                    val = mw;
                }
            }
            val.clamp(fc.min, fc.max)
        })
        .collect()
}

pub struct MdlPreview {
    gpu: Option<Arc<std::sync::Mutex<MdlGpuState>>>,
    model: Option<BakedModel>,
    resolved_textures: Vec<Option<ResolvedTexture>>,
    draft_vtf_overrides: std::collections::HashMap<String, Vec<u8>>,
    found_vmt_paths: Vec<String>,
    error_message: Option<String>,
    source_base_path: String,
    current_lod: usize,
    skin: usize,
    shading_mode: ShadingMode,
    backface_culling: bool,
    show_grid: bool,
    backdrop: BackdropColor,
    studio_floor: StudioFloorStyle,
    auto_rotate: bool,
    clay_missing_tex: bool,
    show_info_panel: bool,
    show_properties: bool,
    source_mdl_bytes: usize,
    source_vvd_bytes: usize,
    source_vtx_bytes: usize,
    source_phy_bytes: usize,
    fov: f32,
    // Camera state
    target: Vec3,
    distance: f32,
    distance_scale: f32,
    rotation: Quat,
    angular_speed: f32,
    rotation_axis: Vec3,
    gpu_dirty: bool,
    jump_to_entry: Option<String>,
    fullscreen_hide_ui: bool,
    skeleton_mode: bool,
    bone_rot_deg: Vec<[f32; 3]>,
    bone_undo_stack: Vec<Vec<[f32; 3]>>,
    bone_drag_axis: Option<usize>,
    selected_bone: usize,
    bone_filter: String,
    posed_bones_yup: Vec<[f32; 3]>,
    posed_bone_axes_yup: Vec<[[f32; 3]; 3]>,
    skeleton_dirty: bool,
    // Ragdoll / jigglebone shake physics
    shake_model_mode: bool,
    model_offset: Vec3,
    model_vel: Vec3,
    pinch_bone: Option<usize>,
    pinch_pull_world: Vec3,
    pinch_pull_vel: Vec3,
    ragdoll_engaged: bool,
    ragdoll_sim: Option<FloorRagdollSim>,
    ragdoll_drag_bone: Option<usize>,
    ragdoll_drag_target: Option<Vec3>,
    ragdoll_grab_offset: Vec3,
    #[allow(dead_code)]
    ragdoll_grab_depth: f32,
    jiggle_angles: Vec<[f32; 2]>,
    jiggle_vels: Vec<[f32; 2]>,
    ragdoll_angles: Vec<[f32; 3]>,
    ragdoll_vels: Vec<[f32; 3]>,
    ragdoll_meta: Vec<BoneRagdollMeta>,
    // Single movable white light test mode
    light_test_mode: bool,
    light_pos_yup: Vec3,
    light_drag_axis: Option<usize>,
    // Source Filmmaker / In-Game Lighting & Environment System
    sfm_env: InGameEnvPreset,
    sfm_lights: Vec<SfmSceneLight>,
    selected_light: usize,
    show_lights_panel: bool,
    custom_lights_enabled: bool,
    // Eyeball camera gaze tracking
    eye_mat_mask: Vec<bool>,
    last_eye_cam_pos: Vec3,
    eye_track_camera: bool,
    // 12 Community Dance animations & Native Source Game animations
    is_biped: bool,
    anim_tab: AnimTabMode,
    /// `Some((dance_idx_0_to_11, variant_idx))`
    anim_mode: Option<(usize, usize)>,
    anim_yaw_offset: f32,
    anim_time: f32,
    music_muted: bool,
    music_player: DanceMusicPlayer,
    active_music_track: Option<usize>,
    own_anim_pack: Option<Arc<LoadedAnimPack>>,
    native_sources: Vec<NativeAnimEntry>,
    selected_native_lib: usize,
    selected_native_seq: Option<usize>,
    native_anim_playing: bool,
    native_anim_speed: f32,
    native_anim_filter: String,
    free_bone_physics: bool,
    free_bone_angles: Vec<[f32; 3]>,
    free_bone_vels: Vec<[f32; 3]>,
    prev_bone_world_pos: Vec<[f32; 3]>,
    prev_bone_world_vel: Vec<[f32; 3]>,
    prev_bone_world_valid: bool,
    // Source Faceposer (L4D2 survivor expressions, eyes control, phoneme lip-sync & .wav dialogue)
    face_expressions: Vec<L4d2Expression>,
    face_expression_idx: usize,
    eyes_mode: EyesMode,
    auto_blink: bool,
    face_controllers: Vec<f32>,
    face_speech_text: String,
    face_speech_frames: Vec<(f32, VisemePose)>,
    face_speech_time: f32,
    face_speech_playing: bool,
    face_wav_bytes: Option<Vec<u8>>,
    face_wav_name: String,
    face_wav_playing: bool,
    face_blink_timer: f32,
    face_dirty: bool,
    model_variants: Vec<ModelVariant>,
    active_variant: usize,
    // PulseModel / ValveSource MDL v49 + .phy diagnostics, granular bodygroups, jiggle v49 & pose params
    phy_data: Option<MdlPhyData>,
    custom_submodels: Option<Vec<usize>>,
    show_hitboxes: bool,
    show_phy_collision: bool,
    show_attachments: bool,
    show_jiggle_cones: bool,
    show_eye_illum: bool,
    hitbox_set_idx: usize,
    native_pose_vals: Vec<f32>,
    native_events: Vec<StudioAnimEvent>,
    native_anim_cycle: f32,
    jiggle_base_offsets: Vec<[f32; 3]>,
    jiggle_base_vels: Vec<[f32; 3]>,
    jiggle_boing_phase: f32,
    inspector_ui: crate::mdl_panels::MdlInspectorUiState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum AnimTabMode {
    #[default]
    Dances,
    NativeSource,
}

#[derive(Debug, Clone)]
enum NativeAnimOrigin {
    Disk(std::path::PathBuf),
    Vpk {
        vpk_path: std::path::PathBuf,
        mdl_entry: String,
        ani_entry: String,
    },
}

#[derive(Debug, Clone)]
struct NativeAnimEntry {
    label: String,
    tags: String,
    origin: NativeAnimOrigin,
}

fn friendly_l4d2_anim_label(stem: &str) -> Option<(&'static str, &'static str)> {
    match stem.to_ascii_lowercase().as_str() {
        "anim_hulk" => Some(("L4D2 Infected", "Tank (anim_hulk)")),
        "anim_jockey" => Some(("L4D2 Infected", "Jockey / Joker (anim_jockey)")),
        "anim_hunter" => Some(("L4D2 Infected", "Hunter (anim_hunter)")),
        "anim_witch" => Some(("L4D2 Infected", "Witch (anim_witch)")),
        "anim_smoker" => Some(("L4D2 Infected", "Smoker (anim_smoker)")),
        "anim_boomer" => Some(("L4D2 Infected", "Boomer (anim_boomer)")),
        "anim_spitter" => Some(("L4D2 Infected", "Spitter (anim_spitter)")),
        "anim_charger" => Some(("L4D2 Infected", "Charger (anim_charger)")),
        "anim_common" => Some(("L4D2 Infected", "Común (anim_common)")),
        "anim_common_female" => Some(("L4D2 Infected", "Común Mujer (anim_common_female)")),
        "anim_common_vomit" => Some(("L4D2 Infected", "Común Vómito (anim_common_vomit)")),
        "anim_common_male_exp" => Some(("L4D2 Infected", "Común Exp (anim_common_male_exp)")),
        "anim_common_female_exp" => Some(("L4D2 Infected", "Común Mujer Exp (anim_common_female_exp)")),
        "anim_namvet" => Some(("L4D2 Survivor", "Bill (anim_namvet)")),
        "anim_teenangst" => Some(("L4D2 Survivor", "Zoey (anim_teenangst)")),
        "anim_biker" => Some(("L4D2 Survivor", "Francis (anim_biker)")),
        "anim_manager" => Some(("L4D2 Survivor", "Louis (anim_manager)")),
        "anim_coach" => Some(("L4D2 Survivor", "Coach (anim_coach)")),
        "anim_gambler" => Some(("L4D2 Survivor", "Nick (anim_gambler)")),
        "anim_mechanic" => Some(("L4D2 Survivor", "Ellis (anim_mechanic)")),
        "anim_producer" => Some(("L4D2 Survivor", "Rochelle (anim_producer)")),
        "anim_gestures" => Some(("L4D2 Survivor", "Gestos (anim_gestures)")),
        _ => None,
    }
}

fn discover_native_source_anim_libs() -> &'static [NativeAnimEntry] {
    static NATIVE_LIBS: OnceLock<Vec<NativeAnimEntry>> = OnceLock::new();
    NATIVE_LIBS.get_or_init(|| {
        let mut out = Vec::new();
        let candidates: &[(&str, &str)] = &[
            ("L4D2 (SFM)", r"C:\Program Files (x86)\Steam\steamapps\common\SourceFilmmaker\game\left4dead2_movies\models\survivors"),
            ("L4D2", r"C:\Program Files (x86)\Steam\steamapps\common\Left 4 Dead 2\left4dead2\models\survivors"),
            ("HL2 (SFM)", r"C:\Program Files (x86)\Steam\steamapps\common\SourceFilmmaker\game\hl2\models"),
            ("TF2 (SFM)", r"C:\Program Files (x86)\Steam\steamapps\common\SourceFilmmaker\game\tf\models\player"),
        ];
        let mut seen_keys = std::collections::HashSet::new();

        // 1. Discover L4D2 Infected + L4D1/L4D2 Survivor animations from Steam L4D2 VPKs
        // (Tank, Jockey, Hunter, Witch, Smoker, Boomer, Spitter, Charger, Common, Bill, Zoey, Francis, Louis)
        let mut l4d2_vpks: Vec<std::path::PathBuf> = Vec::new();
        for g in vpkedit_core::steam::scan_source_games() {
            if g.app_id == Some(550) {
                for sub in ["update", "left4dead2_dlc3", "left4dead2_dlc2", "left4dead2_dlc1", "left4dead2"] {
                    let vp = g.install_dir.join(sub).join("pak01_dir.vpk");
                    if vp.is_file() && !l4d2_vpks.contains(&vp) {
                        l4d2_vpks.push(vp);
                    }
                }
            }
        }
        let default_l4d2 = std::path::Path::new(r"C:\Program Files (x86)\Steam\steamapps\common\Left 4 Dead 2");
        for sub in ["update", "left4dead2_dlc3", "left4dead2_dlc2", "left4dead2_dlc1", "left4dead2"] {
            let vp = default_l4d2.join(sub).join("pak01_dir.vpk");
            if vp.is_file() && !l4d2_vpks.contains(&vp) {
                l4d2_vpks.push(vp);
            }
        }

        const L4D2_VPK_ANIM_TARGETS: &[&str] = &[
            "models/infected/anim_hulk.mdl",
            "models/infected/anim_jockey.mdl",
            "models/infected/anim_hunter.mdl",
            "models/infected/anim_witch.mdl",
            "models/infected/anim_smoker.mdl",
            "models/infected/anim_boomer.mdl",
            "models/infected/anim_spitter.mdl",
            "models/infected/anim_charger.mdl",
            "models/infected/anim_common.mdl",
            "models/infected/anim_common_female.mdl",
            "models/infected/anim_common_vomit.mdl",
            "models/survivors/anim_namvet.mdl",
            "models/survivors/anim_teenangst.mdl",
            "models/survivors/anim_biker.mdl",
            "models/survivors/anim_manager.mdl",
            "models/survivors/anim_coach.mdl",
            "models/survivors/anim_gambler.mdl",
            "models/survivors/anim_mechanic.mdl",
            "models/survivors/anim_producer.mdl",
            "models/survivors/anim_gestures.mdl",
        ];

        for vp in &l4d2_vpks {
            let Ok(pk) = vpkedit_core::PackFile::open(vp, None) else { continue };
            for &target in L4D2_VPK_ANIM_TARGETS {
                let Some(mdl_key) = pk.entries().keys().find(|k| k.eq_ignore_ascii_case(target)).cloned() else {
                    continue;
                };
                let stem = std::path::Path::new(&mdl_key)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("anim");
                let dedup = stem.to_ascii_lowercase();
                if !seen_keys.insert(dedup) {
                    continue;
                }
                let ani_target = format!("{}.ani", &mdl_key[..mdl_key.len().saturating_sub(4)]);
                let ani_key = pk
                    .entries()
                    .keys()
                    .find(|k| k.eq_ignore_ascii_case(&ani_target))
                    .cloned()
                    .unwrap_or_default();
                let (tag, name) = friendly_l4d2_anim_label(stem).unwrap_or(("L4D2", stem));
                out.push(NativeAnimEntry {
                    label: format!("[{tag}] {name}"),
                    tags: stem.to_ascii_lowercase(),
                    origin: NativeAnimOrigin::Vpk {
                        vpk_path: vp.clone(),
                        mdl_entry: mdl_key,
                        ani_entry: ani_key,
                    },
                });
            }
        }

        // 2. Also include loose SFM / HL2 / TF2 / L4D2 animation MDLs on disk
        for &(game_tag, dir_str) in candidates {
            let dir = std::path::Path::new(dir_str);
            let Ok(rd) = std::fs::read_dir(dir) else { continue };
            let mut files: Vec<std::path::PathBuf> = rd
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    let Some(fname) = p.file_name().and_then(|s| s.to_str()) else { return false };
                    let low = fname.to_ascii_lowercase();
                    low.ends_with(".mdl")
                        && !low.contains("user_animations")
                        && (low.contains("anim_") || low.contains("_animations") || low.contains("_anims"))
                })
                .collect();
            files.sort();
            for f in files {
                let stem = f.file_stem().and_then(|s| s.to_str()).unwrap_or("anim").to_string();
                let key = format!("{game_tag}:{stem}").to_ascii_lowercase();
                if seen_keys.insert(key) {
                    let friendly = friendly_l4d2_anim_label(&stem)
                        .map(|(_, n)| n.to_string())
                        .unwrap_or_else(|| stem.clone());
                    out.push(NativeAnimEntry {
                        label: format!("[{game_tag}] {friendly}"),
                        tags: stem.to_ascii_lowercase(),
                        origin: NativeAnimOrigin::Disk(f),
                    });
                }
            }
        }
        out
    })
}

fn load_native_anim_pack(entry: &NativeAnimEntry) -> Option<Arc<LoadedAnimPack>> {
    static DISK_CACHE: OnceLock<std::sync::Mutex<HashMap<String, Option<Arc<LoadedAnimPack>>>>> = OnceLock::new();
    let cache = DISK_CACHE.get_or_init(|| std::sync::Mutex::new(HashMap::new()));
    let key = match &entry.origin {
        NativeAnimOrigin::Disk(p) => p.to_string_lossy().to_ascii_lowercase(),
        NativeAnimOrigin::Vpk { vpk_path, mdl_entry, .. } => {
            format!("{}::{}", vpk_path.to_string_lossy().to_ascii_lowercase(), mdl_entry.to_ascii_lowercase())
        }
    };
    if let Ok(guard) = cache.lock() {
        if let Some(cached) = guard.get(&key) {
            return cached.clone();
        }
    }

    let (mdl_bytes, ani_bytes) = match &entry.origin {
        NativeAnimOrigin::Disk(mdl_path) => {
            let mb = std::fs::read(mdl_path).ok()?;
            let lib_tmp = StudioAnimLib::parse(&mb).ok()?;
            let mut ab = Vec::new();
            if !lib_tmp.anim_block_name.is_empty() {
                if let Some(parent) = mdl_path.parent() {
                    let clean = lib_tmp.anim_block_name.replace('\\', "/");
                    if let Some(fname) = std::path::Path::new(&clean).file_name() {
                        if let Ok(b) = std::fs::read(parent.join(fname)) {
                            ab = b;
                        }
                    }
                }
            }
            if ab.is_empty() {
                let companion = mdl_path.with_extension("ani");
                if companion.is_file() {
                    ab = std::fs::read(companion).unwrap_or_default();
                }
            }
            (mb, ab)
        }
        NativeAnimOrigin::Vpk { vpk_path, mdl_entry, ani_entry } => {
            let pk = vpkedit_core::PackFile::open(vpk_path, None).ok()?;
            let mb = pk.read_entry(mdl_entry).ok()?;
            let lib_tmp = StudioAnimLib::parse(&mb).ok()?;
            let mut ab = if !ani_entry.is_empty() {
                pk.read_entry(ani_entry).unwrap_or_default()
            } else {
                Vec::new()
            };
            if ab.is_empty() && !lib_tmp.anim_block_name.is_empty() {
                let clean = lib_tmp.anim_block_name.replace('\\', "/").to_ascii_lowercase();
                if let Some(found_ani) = pk.entries().keys().find(|k| k.eq_ignore_ascii_case(&clean)) {
                    ab = pk.read_entry(found_ani).unwrap_or_default();
                }
            }
            (mb, ab)
        }
    };

    let lib = StudioAnimLib::parse(&mdl_bytes).ok()?;
    let loaded = Some(Arc::new(LoadedAnimPack {
        mdl_bytes,
        ani_bytes,
        lib,
    }));
    if let Ok(mut guard) = cache.lock() {
        guard.insert(key, loaded.clone());
    }
    loaded
}

fn auto_select_native_lib_for_model(
    baked: &BakedModel,
    sources: &[NativeAnimEntry],
    has_own_pack: bool,
) -> usize {
    let offset = if has_own_pack { 1usize } else { 0usize };
    let mut corpus = baked.name.to_ascii_lowercase();
    for inc in &baked.include_models {
        corpus.push(' ');
        corpus.push_str(&inc.to_ascii_lowercase());
    }
    let patterns: &[(&[&str], &str)] = &[
        (&["hulk", "tank", "the_worker"], "anim_hulk"),
        (&["jockey"], "anim_jockey"),
        (&["hunter"], "anim_hunter"),
        (&["witch"], "anim_witch"),
        (&["smoker"], "anim_smoker"),
        (&["boomer", "boomette"], "anim_boomer"),
        (&["spitter"], "anim_spitter"),
        (&["charger"], "anim_charger"),
        (&["common_female"], "anim_common_female"),
        (&["common_", "infected/common"], "anim_common"),
        (&["namvet", "bill"], "anim_namvet"),
        (&["teenangst", "zoey"], "anim_teenangst"),
        (&["biker", "francis"], "anim_biker"),
        (&["manager", "louis"], "anim_manager"),
        (&["coach"], "anim_coach"),
        (&["gambler", "nick"], "anim_gambler"),
        (&["mechanic", "ellis"], "anim_mechanic"),
        (&["producer", "rochelle"], "anim_producer"),
    ];
    for &(hints, target_tag) in patterns {
        if hints.iter().any(|h| corpus.contains(h)) {
            if let Some(pos) = sources.iter().position(|e| e.tags == target_tag) {
                return offset + pos;
            }
        }
    }
    0
}

impl MdlPreview {
    pub fn new() -> Self {
        Self {
            gpu: None,
            model: None,
            resolved_textures: Vec::new(),
            draft_vtf_overrides: std::collections::HashMap::new(),
            found_vmt_paths: Vec::new(),
            error_message: None,
            source_base_path: String::new(),
            current_lod: 0,
            skin: 0,
            shading_mode: ShadingMode::ShadedTextured,
            backface_culling: true,
            show_grid: true,
            backdrop: BackdropColor::Theme,
            studio_floor: StudioFloorStyle::Smooth,
            auto_rotate: false,
            clay_missing_tex: true,
            show_info_panel: false,
            show_properties: false,
            source_mdl_bytes: 0,
            source_vvd_bytes: 0,
            source_vtx_bytes: 0,
            source_phy_bytes: 0,
            fov: 65.0,
            target: Vec3::ZERO,
            distance: 64.0,
            distance_scale: 0.5,
            rotation: Quat::from_euler(glam::EulerRot::YXZ, 0.55, 0.25, 0.0),
            angular_speed: 0.0,
            rotation_axis: Vec3::Y,
            gpu_dirty: false,
            jump_to_entry: None,
            fullscreen_hide_ui: false,
            skeleton_mode: false,
            bone_rot_deg: Vec::new(),
            bone_undo_stack: Vec::new(),
            bone_drag_axis: None,
            selected_bone: 0,
            bone_filter: String::new(),
            posed_bones_yup: Vec::new(),
            posed_bone_axes_yup: Vec::new(),
            skeleton_dirty: false,
            shake_model_mode: false,
            model_offset: Vec3::ZERO,
            model_vel: Vec3::ZERO,
            pinch_bone: None,
            pinch_pull_world: Vec3::ZERO,
            pinch_pull_vel: Vec3::ZERO,
            ragdoll_engaged: false,
            ragdoll_sim: None,
            ragdoll_drag_bone: None,
            ragdoll_drag_target: None,
            ragdoll_grab_offset: Vec3::ZERO,
            ragdoll_grab_depth: 64.0,
            jiggle_angles: Vec::new(),
            jiggle_vels: Vec::new(),
            ragdoll_angles: Vec::new(),
            ragdoll_vels: Vec::new(),
            ragdoll_meta: Vec::new(),
            light_test_mode: false,
            light_pos_yup: Vec3::new(36.0, 56.0, 48.0),
            light_drag_axis: None,
            sfm_env: InGameEnvPreset::StudioTcc,
            sfm_lights: build_sfm_preset_lights(InGameEnvPreset::StudioTcc, Vec3::ZERO, 32.0),
            selected_light: 0,
            show_lights_panel: false,
            custom_lights_enabled: false,
            eye_mat_mask: Vec::new(),
            last_eye_cam_pos: Vec3::splat(f32::MAX),
            eye_track_camera: true,
            is_biped: false,
            anim_tab: AnimTabMode::Dances,
            anim_mode: None,
            anim_yaw_offset: 0.0,
            anim_time: 0.0,
            music_muted: false,
            music_player: DanceMusicPlayer::new(),
            active_music_track: None,
            own_anim_pack: None,
            native_sources: Vec::new(),
            selected_native_lib: 0,
            selected_native_seq: None,
            native_anim_playing: false,
            native_anim_speed: 1.0,
            native_anim_filter: String::new(),
            free_bone_physics: false,
            free_bone_angles: Vec::new(),
            free_bone_vels: Vec::new(),
            prev_bone_world_pos: Vec::new(),
            prev_bone_world_vel: Vec::new(),
            prev_bone_world_valid: false,
            face_expressions: Vec::new(),
            face_expression_idx: 0,
            eyes_mode: EyesMode::Open,
            auto_blink: true,
            face_controllers: Vec::new(),
            face_speech_text: String::new(),
            face_speech_frames: Vec::new(),
            face_speech_time: 0.0,
            face_speech_playing: false,
            face_wav_bytes: None,
            face_wav_name: String::new(),
            face_wav_playing: false,
            face_blink_timer: 0.0,
            face_dirty: false,
            model_variants: Vec::new(),
            active_variant: 0,
            phy_data: None,
            custom_submodels: None,
            show_hitboxes: false,
            show_phy_collision: false,
            show_attachments: false,
            show_jiggle_cones: false,
            show_eye_illum: false,
            hitbox_set_idx: 0,
            native_pose_vals: Vec::new(),
            native_events: Vec::new(),
            native_anim_cycle: 0.0,
            jiggle_base_offsets: Vec::new(),
            jiggle_base_vels: Vec::new(),
            jiggle_boing_phase: 0.0,
            inspector_ui: crate::mdl_panels::MdlInspectorUiState::default(),
        }
    }

    pub fn sync_tab_active(&mut self, active: bool) {
        if !active {
            if self.active_music_track.is_some() {
                self.music_player.stop();
                self.active_music_track = None;
            }
            if self.face_wav_playing {
                self.music_player.stop_voice();
                self.face_wav_playing = false;
                self.face_speech_playing = false;
            }
        }
    }

    pub fn undo_bone_if_active(&mut self) -> bool {
        if self.skeleton_mode {
            if let Some(prev) = self.bone_undo_stack.pop() {
                self.bone_rot_deg = prev;
                self.skeleton_dirty = true;
                return true;
            }
        }
        false
    }

    fn push_bone_undo(&mut self) {
        if self.bone_undo_stack.last() == Some(&self.bone_rot_deg) {
            return;
        }
        if self.bone_undo_stack.len() >= 64 {
            self.bone_undo_stack.remove(0);
        }
        self.bone_undo_stack.push(self.bone_rot_deg.clone());
    }

    pub fn reset_fullscreen_ui(&mut self) {
        self.fullscreen_hide_ui = false;
    }

    pub fn take_jump_to_entry(&mut self) -> Option<String> {
        self.jump_to_entry.take()
    }

    pub fn set_draft_vtf_overrides(&mut self, drafts: std::collections::HashMap<String, Vec<u8>>) {
        self.draft_vtf_overrides = drafts;
    }

    pub fn load(&mut self, path: &str, pack: &PackFile, linked: Option<&LinkedAssetContext>) {
        self.error_message = None;
        self.model = None;
        self.resolved_textures.clear();
        self.found_vmt_paths.clear();
        self.current_lod = 0;
        self.skin = 0;

        let norm = path.replace('\\', "/");
        let lower = norm.to_ascii_lowercase();
        let mut base = strip_ext(&norm);
        if lower.ends_with(".vtx") {
            let base_lower = base.to_ascii_lowercase();
            for sub in [".dx90", ".dx80", ".sw"] {
                if base_lower.ends_with(sub) {
                    base = base[..base.len() - sub.len()].to_string();
                    break;
                }
            }
        }
        self.source_base_path = base;
        self.reload_lod(pack, linked);
    }

    fn reload_lod(&mut self, pack: &PackFile, linked: Option<&LinkedAssetContext>) {
        let base = &self.source_base_path;
        let read_ci = |target: &str| -> Option<Vec<u8>> {
            let norm_t = target.replace('\\', "/").trim_matches('/').to_ascii_lowercase();
            if let Some(b) = self.draft_vtf_overrides.get(&norm_t) {
                return Some(b.clone());
            }
            if let Some(ctx) = linked {
                if let Some((b, _)) = ctx.read_asset(target, Some(pack), None) {
                    return Some(b);
                }
            } else if let Some(b) = read_pack_ci(pack, target) {
                return Some(b);
            }
            // Fallback for SingleFilePack: look beside the .mdl on disk
            if pack.kind() == vpkedit_core::PackFileKind::SingleFile {
                if let Some(parent) = pack.file_path().parent() {
                    let fname = std::path::Path::new(target).file_name()?;
                    let candidate = parent.join(fname);
                    if candidate.exists() {
                        return std::fs::read(candidate).ok();
                    }
                }
            }
            None
        };

        let Some(mdl_b) = read_ci(&format!("{base}.mdl")) else {
            self.error_message = Some(format!(
                "Missing required model file for \"{base}.mdl\""
            ));
            return;
        };
        let is_goldsrc_v10 = mdl_b.len() >= 244
            && &mdl_b[0..4] == b"IDST"
            && i32::from_le_bytes([mdl_b[4], mdl_b[5], mdl_b[6], mdl_b[7]]) <= 10;

        let parse_res = if is_goldsrc_v10 {
            self.source_mdl_bytes = mdl_b.len();
            self.source_vvd_bytes = 0;
            self.source_vtx_bytes = 0;
            self.source_phy_bytes = 0;
            self.phy_data = None;
            vpkedit_core::mdl::parse_goldsrc_model(&mdl_b)
        } else {
            let vvd_bytes = read_ci(&format!("{base}.vvd"));
            let mut vtx_bytes = None;
            for ext in [".dx90.vtx", ".vtx", ".dx80.vtx", ".sw.vtx"] {
                if let Some(b) = read_ci(&format!("{base}{ext}")) {
                    vtx_bytes = Some(b);
                    break;
                }
            }

            let (Some(vvd_b), Some(vtx_b)) = (vvd_bytes, vtx_bytes) else {
                self.error_message = Some(format!(
                    "Missing required model companion files for \"{base}\" (.mdl, .vvd, .vtx/.dx90.vtx)"
                ));
                return;
            };

            self.source_mdl_bytes = mdl_b.len();
            self.source_vvd_bytes = vvd_b.len();
            self.source_vtx_bytes = vtx_b.len();
            let phy_raw = read_ci(&format!("{base}.phy"));
            self.source_phy_bytes = phy_raw.as_ref().map(|b| b.len()).unwrap_or(0);
            self.phy_data = phy_raw.as_deref().and_then(parse_phy_collision);
            parse_studio_model(&mdl_b, &vtx_b, &vvd_b, self.current_lod)
        };

        match parse_res {
            Ok(baked) => {
                // hull_min/max from BakedModel are already in Y-up space
                let min_v = Vec3::from_array(baked.hull_min);
                let max_v = Vec3::from_array(baked.hull_max);
                let midpoint = (min_v + max_v) * 0.5;
                let mut radius = (max_v - midpoint).length();
                if !radius.is_finite() || radius < 0.5 {
                    radius = 24.0;
                }
                let fov_rad = self.fov.to_radians();
                self.target = midpoint;
                self.distance = (radius / (fov_rad * 0.5).tan()).max(2.0);
                self.distance_scale = (self.distance / 128.0).max(0.05);
                self.rotation = Quat::from_euler(glam::EulerRot::YXZ, 0.55, 0.28, 0.0);

                // Resolve VMT + VTF materials across current pack + linked folders/game VPKs
                let mut textures = Vec::with_capacity(baked.material_names.len());
                let mut eye_mat_mask = Vec::with_capacity(baked.material_names.len());
                let mut found_vmts = Vec::new();
                let mut found_any = false;
                for (mat_idx, mat_name) in baked.material_names.iter().enumerate() {
                    if let Some((ename, ew, eh, ergba)) = baked.embedded_textures.get(mat_idx) {
                        found_vmts.push(format!("embedded:{ename}"));
                        eye_mat_mask.push(false);
                        textures.push(Some(ResolvedTexture {
                            rgba: ergba.clone(),
                            width: *ew,
                            height: *eh,
                            extra_frames: Vec::new(),
                            health_proxy_frames: Vec::new(),
                            health_proxy_colors: Vec::new(),
                            bump_rgba: None,
                            transparency: TransparencyMode::AlphaTest,
                            alpha_test_ref: 0.5,
                            vmt_path: format!("embedded:{ename}"),
                            shader_props: MaterialShaderProps::default(),
                            no_draw: false,
                        }));
                        found_any = true;
                        continue;
                    }
                    let mut clean_mat = mat_name.replace('\\', "/").trim_matches('/').to_ascii_lowercase();
                    if let Some(stripped) = clean_mat.strip_prefix("materials/") {
                        clean_mat = stripped.to_string();
                    }
                    for ext in [".vmt", ".vtf"] {
                        if let Some(stripped) = clean_mat.strip_suffix(ext) {
                            clean_mat = stripped.to_string();
                        }
                    }
                    let name_is_eye = is_eye_material_name(&clean_mat);
                    let mut is_eye = name_is_eye;
                    let mut resolved = None;
                    let mut candidates: Vec<String> = Vec::new();
                    for dir in &baked.material_dirs {
                        let mut clean_dir = dir.replace('\\', "/").trim_matches('/').to_ascii_lowercase();
                        if let Some(stripped) = clean_dir.strip_prefix("materials/") {
                            clean_dir = stripped.to_string();
                        } else if clean_dir == "materials" {
                            clean_dir.clear();
                        }
                        let path = if clean_dir.is_empty() {
                            format!("materials/{clean_mat}.vmt")
                        } else {
                            format!("materials/{clean_dir}/{clean_mat}.vmt")
                        };
                        if !candidates.contains(&path) {
                            candidates.push(path);
                        }
                    }
                    if clean_mat.contains('/') {
                        let direct = format!("materials/{clean_mat}.vmt");
                        if !candidates.contains(&direct) {
                            candidates.push(direct);
                        }
                    }
                    for candidate in &candidates {
                        if let Some(tex) = resolve_vmt_texture_with(candidate, &read_ci) {
                            if tex.no_draw {
                                is_eye = false;
                            } else if !is_eye && is_eye_vmt(candidate, &read_ci) {
                                is_eye = true;
                            }
                            found_vmts.push(tex.vmt_path.clone());
                            resolved = Some(tex);
                            found_any = true;
                            break;
                        }
                    }
                    if resolved.is_none() {
                        if let Some(tex) = resolve_direct_vtf_fallback(&baked.material_dirs, &clean_mat, &read_ci) {
                            found_vmts.push(tex.vmt_path.clone());
                            resolved = Some(tex);
                            found_any = true;
                        }
                    }
                    if is_eye && resolved.is_none() {
                        resolved = Some(resolve_fallback_eye_texture(&read_ci));
                        found_any = true;
                    }
                    eye_mat_mask.push(is_eye);
                    textures.push(resolved);
                }

                self.shading_mode = if found_any {
                    ShadingMode::ShadedTextured
                } else {
                    ShadingMode::ShadedUntextured
                };
                self.resolved_textures = textures;
                self.model_variants = build_model_variants(&baked, &self.resolved_textures);
                self.active_variant = 0;
                self.eye_mat_mask = eye_mat_mask;
                self.last_eye_cam_pos = Vec3::splat(f32::MAX);
                self.found_vmt_paths = found_vmts;
                self.skeleton_mode = false;
                self.bone_drag_axis = None;
                self.bone_undo_stack.clear();
                self.selected_bone = 0;
                self.bone_filter.clear();
                self.bone_rot_deg = vec![[0.0; 3]; baked.bones.len()];
                self.posed_bones_yup = baked.bones.iter().map(|b| b.bind_pos_yup).collect();
                self.posed_bone_axes_yup = vec![[[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]; baked.bones.len()];
                self.skeleton_dirty = true;
                self.shake_model_mode = false;
                self.ragdoll_engaged = false;
                self.model_offset = Vec3::ZERO;
                self.model_vel = Vec3::ZERO;
                self.pinch_bone = None;
                self.pinch_pull_world = Vec3::ZERO;
                self.pinch_pull_vel = Vec3::ZERO;
                self.ragdoll_sim = None;
                self.ragdoll_drag_bone = None;
                self.ragdoll_drag_target = None;
                self.light_test_mode = false;
                self.light_pos_yup = midpoint + Vec3::new(radius * 0.65, radius * 0.45, radius * 0.85);
                self.light_drag_axis = None;
                self.sfm_lights = build_sfm_preset_lights(self.sfm_env, midpoint, radius);
                self.selected_light = 0;
                self.show_lights_panel = false;
                self.custom_lights_enabled = false;
                self.jiggle_angles = vec![[0.0; 2]; baked.bones.len()];
                self.jiggle_vels = vec![[0.0; 2]; baked.bones.len()];
                self.ragdoll_angles = vec![[0.0; 3]; baked.bones.len()];
                self.ragdoll_vels = vec![[0.0; 3]; baked.bones.len()];
                self.ragdoll_meta = build_bone_ragdoll_meta(&baked);
                self.is_biped = is_biped_skeleton(&baked);
                let own_lib = StudioAnimLib::parse(&mdl_b).ok().filter(|l| !l.playable_anims().is_empty());
                let own_ani = if own_lib.as_ref().map(|l| !l.anim_block_name.is_empty()).unwrap_or(false) {
                    let abn = own_lib.as_ref().unwrap().anim_block_name.replace('\\', "/");
                    read_ci(&abn).or_else(|| read_ci(&format!("{base}.ani"))).unwrap_or_default()
                } else {
                    read_ci(&format!("{base}.ani")).unwrap_or_default()
                };
                self.own_anim_pack = own_lib.map(|lib| {
                    Arc::new(LoadedAnimPack {
                        mdl_bytes: mdl_b.clone(),
                        ani_bytes: own_ani,
                        lib,
                    })
                });
                self.native_sources = discover_native_source_anim_libs().to_vec();
                self.selected_native_lib = auto_select_native_lib_for_model(
                    &baked,
                    &self.native_sources,
                    self.own_anim_pack.is_some(),
                );
                self.selected_native_seq = None;
                self.native_anim_playing = false;
                self.free_bone_angles = vec![[0.0; 3]; baked.bones.len()];
                self.free_bone_vels = vec![[0.0; 3]; baked.bones.len()];
                self.prev_bone_world_pos = baked.bones.iter().map(|b| b.bind_pos_yup).collect();
                self.prev_bone_world_vel = vec![[0.0; 3]; baked.bones.len()];
                self.prev_bone_world_valid = false;
                self.anim_tab = if self.is_biped {
                    AnimTabMode::Dances
                } else {
                    AnimTabMode::NativeSource
                };
                self.anim_mode = None;
                self.anim_yaw_offset = 0.0;
                self.anim_time = 0.0;
                self.active_music_track = None;
                self.music_player.stop();
                self.music_player.stop_voice();
                self.face_expressions = build_l4d2_expressions_for_model(&self.source_base_path, &baked);
                self.face_expression_idx = 0;
                self.eyes_mode = EyesMode::Open;
                self.auto_blink = true;
                self.face_controllers = vec![0.0; baked.flex_controllers.len()];
                self.face_speech_frames.clear();
                self.face_speech_time = 0.0;
                self.face_speech_playing = false;
                self.face_wav_bytes = None;
                self.face_wav_name.clear();
                self.face_wav_playing = false;
                self.face_blink_timer = 0.0;
                self.face_dirty = false;
                self.ragdoll_grab_offset = Vec3::ZERO;
                self.custom_submodels = None;
                self.hitbox_set_idx = 0;
                let max_pose_len = self
                    .own_anim_pack
                    .as_ref()
                    .map(|p| p.lib.pose_params.len())
                    .unwrap_or(0)
                    .max(baked.ext.pose_params.len());
                self.native_pose_vals = vec![0.0; max_pose_len];
                self.native_events.clear();
                self.native_anim_cycle = 0.0;
                self.jiggle_base_offsets = vec![[0.0; 3]; baked.bones.len()];
                self.jiggle_base_vels = vec![[0.0; 3]; baked.bones.len()];
                self.jiggle_boing_phase = 0.0;
                self.model = Some(baked);
                self.gpu_dirty = true;
            }
            Err(e) => {
                self.error_message = Some(format!("Failed to parse StudioModel: {e}"));
            }
        }
    }

    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        frame: &eframe::Frame,
        pack: Option<&PackFile>,
        linked: Option<&LinkedAssetContext>,
        lang: AppLanguage,
        camera_speed: &mut f32,
        fullscreen: &mut bool,
        icons: &crate::icons::IconAtlas,
        entry_path: &str,
    ) {
        let s = tr(lang);
        let dark = ui.visuals().dark_mode;
        if let Some(ref err) = self.error_message {
            ui.centered_and_justified(|ui| {
                ui.colored_label(Color32::from_rgb(241, 94, 108), err);
            });
            return;
        }

        let (max_skin, lod_count, hull_min, hull_max, mdl_ext, mdl_bodyparts, jiggle_bone_count) =
            match self.model {
                Some(ref m) => (
                    m.skins.len().saturating_sub(1),
                    m.lod_count,
                    m.hull_min,
                    m.hull_max,
                    m.ext.clone(),
                    m.bodyparts.clone(),
                    m.bones.iter().filter(|b| b.jiggle.is_some()).count(),
                ),
                None => return,
            };

        // Shading hotkeys 1..7
        if !ui.ctx().wants_keyboard_input()
            && !ui.input(|i| i.modifiers.ctrl || i.modifiers.command || i.modifiers.alt)
        {
            ui.input(|i| {
                if i.key_pressed(egui::Key::Num1) {
                    self.shading_mode = ShadingMode::ShadedTextured;
                } else if i.key_pressed(egui::Key::Num2) {
                    self.shading_mode = ShadingMode::SaturatedLit;
                } else if i.key_pressed(egui::Key::Num3) {
                    self.shading_mode = ShadingMode::SaturatedUnlit;
                } else if i.key_pressed(egui::Key::Num4) {
                    self.shading_mode = ShadingMode::Wireframe;
                } else if i.key_pressed(egui::Key::Num5) {
                    self.shading_mode = ShadingMode::ShadedUntextured;
                } else if i.key_pressed(egui::Key::Num6) {
                    self.shading_mode = ShadingMode::UnshadedTextured;
                } else if i.key_pressed(egui::Key::Num7) {
                    self.shading_mode = ShadingMode::Normals;
                }
            });
        }

        let mut reload_lod = false;
        if !*fullscreen {
            let badge_path = if entry_path.is_empty() {
                self.source_base_path.clone()
            } else {
                entry_path.to_string()
            };
            let badge_name = badge_path.rsplit('/').next().unwrap_or(&badge_path).to_string();
            slite_bar(ui, "mdl_slite_toolbar", dark, Some((icons, &badge_path, false, &badge_name)), |ui| {
                ui.spacing_mut().slider_width = 96.0;
                let es = lang.resolve() == AppLanguage::Spanish;
                backdrop_selector(ui, &mut self.backdrop, "mdl_backdrop_combo", es);
                if self.backdrop == BackdropColor::Studio {
                    floor_style_selector(ui, &mut self.studio_floor, "mdl_floor_style_combo", es);
                }
                ui.separator();
                for (mode, label) in [
                    (ShadingMode::ShadedTextured, format!("{} [1]", s.mdl_shaded)),
                    (ShadingMode::SaturatedLit, format!("{} [2]", s.mdl_saturated)),
                    (ShadingMode::SaturatedUnlit, format!("{} [3]", s.mdl_saturated_unlit)),
                    (ShadingMode::Wireframe, format!("{} [4]", s.mdl_wireframe)),
                    (ShadingMode::ShadedUntextured, format!("{} [5]", s.mdl_matcap)),
                    (ShadingMode::UnshadedTextured, format!("{} [6]", s.mdl_unlit)),
                    (ShadingMode::Normals, format!("{} [7]", s.mdl_normals)),
                ] {
                    if ui.add(segment_button(&label, self.shading_mode == mode, dark)).clicked() {
                        self.shading_mode = mode;
                    }
                }

                ui.separator();
                if self.backdrop != BackdropColor::Studio {
                    ui.checkbox(&mut self.show_grid, s.mdl_grid);
                }
                ui.checkbox(&mut self.clay_missing_tex, s.mdl_clay_missing);
                ui.add_enabled(
                    self.shading_mode != ShadingMode::Wireframe,
                    egui::Checkbox::new(&mut self.backface_culling, s.mdl_backface_cull),
                );

                ui.separator();
                ui.label(format!("{}:", s.mdl_skin));
                ui.add_enabled(
                    max_skin > 0,
                    egui::DragValue::new(&mut self.skin).range(0..=max_skin),
                );

                if lod_count > 1 {
                    ui.label(format!("{}:", s.mdl_lod));
                    let max_lod = lod_count.saturating_sub(1);
                    if ui
                        .add(egui::DragValue::new(&mut self.current_lod).range(0..=max_lod))
                        .changed()
                    {
                        reload_lod = true;
                    }
                }

                ui.separator();
                ui.add(egui::Slider::new(&mut self.fov, 25.0..=100.0).prefix("FOV ").suffix("°"));
                camera_speed_control(ui, lang, camera_speed);
                ui.separator();
                let active_overlay_cnt = [
                    self.show_hitboxes,
                    self.show_phy_collision,
                    self.show_attachments,
                    self.show_jiggle_cones,
                    self.show_eye_illum,
                ]
                .into_iter()
                .filter(|&b| b)
                .count();
                let overlays_lbl = if es {
                    if active_overlay_cnt > 0 {
                        format!("Capas 3D ({active_overlay_cnt})")
                    } else {
                        "Capas 3D".to_string()
                    }
                } else if active_overlay_cnt > 0 {
                    format!("3D Overlays ({active_overlay_cnt})")
                } else {
                    "3D Overlays".to_string()
                };
                ui.menu_button(egui::RichText::new(overlays_lbl).size(11.5), |ui| {
                    ui.set_min_width(220.0);
                    ui.checkbox(
                        &mut self.show_hitboxes,
                        format!("Hitboxes ({})", mdl_ext.hitbox_sets.len()),
                    );
                    if self.show_hitboxes && mdl_ext.hitbox_sets.len() > 1 {
                        ui.horizontal(|ui| {
                            ui.label(if es { "Set:" } else { "Set:" });
                            for (si, hset) in mdl_ext.hitbox_sets.iter().enumerate() {
                                let lbl = if hset.name.is_empty() {
                                    format!("#{si}")
                                } else {
                                    hset.name.clone()
                                };
                                if ui.selectable_label(self.hitbox_set_idx == si, lbl).clicked() {
                                    self.hitbox_set_idx = si;
                                }
                            }
                        });
                    }
                    let phy_label = if let Some(ref phy) = self.phy_data {
                        format!(
                            "{} ({} / {})",
                            if es { "Colisiones .phy" } else { ".phy Collision" },
                            phy.hulls.len(),
                            phy.constraints.len()
                        )
                    } else {
                        if es { "Colisiones .phy (n/a)" } else { ".phy Collision (n/a)" }.to_string()
                    };
                    ui.add_enabled(
                        self.phy_data.is_some(),
                        egui::Checkbox::new(&mut self.show_phy_collision, phy_label),
                    );
                    ui.checkbox(
                        &mut self.show_attachments,
                        format!("Attachments ({})", mdl_ext.attachments.len()),
                    );
                    ui.checkbox(
                        &mut self.show_jiggle_cones,
                        format!(
                            "{} ({jiggle_bone_count})",
                            if es { "Conos Jigglebone" } else { "Jigglebone Cones" }
                        ),
                    );
                    ui.checkbox(
                        &mut self.show_eye_illum,
                        if es { "Ojos / IllumPosition" } else { "Eye / IllumPosition" },
                    );
                    if active_overlay_cnt > 0 {
                        ui.separator();
                        if ui
                            .button(if es { "Ocultar todas" } else { "Hide all" })
                            .clicked()
                        {
                            self.show_hitboxes = false;
                            self.show_phy_collision = false;
                            self.show_attachments = false;
                            self.show_jiggle_cones = false;
                            self.show_eye_illum = false;
                        }
                    }
                });

                let has_bodygroups = mdl_bodyparts.iter().any(|b| b.model_names.len() > 1)
                    || !mdl_ext.bodygroup_presets.is_empty();
                if has_bodygroups {
                    let bg_lbl = if self.custom_submodels.is_some() {
                        "Bodygroups *"
                    } else {
                        "Bodygroups"
                    };
                    ui.menu_button(egui::RichText::new(bg_lbl).size(11.5), |ui| {
                        ui.set_min_width(250.0);
                        let mut cur_subs = self
                            .custom_submodels
                            .clone()
                            .or_else(|| {
                                self.model_variants
                                    .get(self.active_variant)
                                    .map(|v| v.active_submodels.clone())
                            })
                            .unwrap_or_else(|| vec![0; mdl_bodyparts.len()]);
                        if cur_subs.len() < mdl_bodyparts.len() {
                            cur_subs.resize(mdl_bodyparts.len(), 0);
                        }
                        if !mdl_ext.bodygroup_presets.is_empty() {
                            ui.label(
                                egui::RichText::new("$modelgrouppreset")
                                    .strong()
                                    .size(11.0),
                            );
                            let bp_meta: Vec<vpkedit_core::mdl::MdlBodyPartMeta> = mdl_bodyparts
                                .iter()
                                .map(|b| vpkedit_core::mdl::MdlBodyPartMeta {
                                    name: b.name.clone(),
                                    model_names: b.model_names.clone(),
                                })
                                .collect();
                            ui.horizontal_wrapped(|ui| {
                                for preset in &mdl_ext.bodygroup_presets {
                                    if ui.small_button(&preset.name).clicked() {
                                        let decoded = preset.decode_submodels(&bp_meta, &cur_subs);
                                        self.custom_submodels = Some(decoded);
                                    }
                                }
                            });
                            ui.separator();
                        }
                        egui::ScrollArea::vertical()
                            .id_salt("mdl_bodygroups_scroll")
                            .max_height(240.0)
                            .show(ui, |ui| {
                                let mut edited = false;
                                for (bpi, bp) in mdl_bodyparts.iter().enumerate() {
                                    let count = bp.model_names.len();
                                    if count <= 1 {
                                        continue;
                                    }
                                    ui.horizontal(|ui| {
                                        ui.label(egui::RichText::new(&bp.name).size(11.0));
                                        let cur = cur_subs.get(bpi).copied().unwrap_or(0);
                                        for (si, mname) in bp.model_names.iter().enumerate() {
                                            let lbl = if mname.is_empty() {
                                                format!("{si}")
                                            } else if mname.eq_ignore_ascii_case("blank") {
                                                "blank".to_string()
                                            } else {
                                                mname.clone()
                                            };
                                            if ui.selectable_label(cur == si, lbl).clicked() {
                                                if bpi < cur_subs.len() {
                                                    cur_subs[bpi] = si;
                                                    edited = true;
                                                }
                                            }
                                        }
                                    });
                                }
                                if edited {
                                    self.custom_submodels = Some(cur_subs);
                                }
                            });
                        if self.custom_submodels.is_some() {
                            ui.separator();
                            if ui
                                .button(if es { "Sincronizar con Variante" } else { "Reset to Variant" })
                                .clicked()
                            {
                                self.custom_submodels = None;
                            }
                        }
                    });
                }

                ui.separator();
                if ui.add(segment_button(s.mdl_title, self.show_info_panel, dark)).clicked() {
                    self.show_info_panel = !self.show_info_panel;
                }
                if ui.add(segment_button(s.prop_btn, self.show_properties, dark)).clicked() {
                    self.show_properties = !self.show_properties;
                }
            });

            if reload_lod {
                if let Some(p) = pack {
                    self.reload_lod(p, linked);
                    return;
                }
            }

            ui.add_space(4.0);

            // Render right Properties panel FIRST so it spans full clean height cleanly alongside bottom Materials drawer
            let es = lang.resolve() == AppLanguage::Spanish;
            let mut center_requested = false;
            if self.show_properties {
                if let Some(ref model) = self.model {
                    crate::mdl_panels::show_properties_panel(
                        ui,
                        crate::mdl_panels::MdlPropertiesContext {
                            model,
                            phy_data: self.phy_data.as_ref(),
                            resolved_textures: &self.resolved_textures,
                            found_vmt_count: self.found_vmt_paths.len(),
                            source_base_path: &self.source_base_path,
                            source_mdl_bytes: self.source_mdl_bytes,
                            source_vvd_bytes: self.source_vvd_bytes,
                            source_vtx_bytes: self.source_vtx_bytes,
                            source_phy_bytes: self.source_phy_bytes,
                            is_biped: self.is_biped,
                            skin: self.skin,
                            current_lod: self.current_lod,
                            show_hitboxes: &mut self.show_hitboxes,
                            show_phy_collision: &mut self.show_phy_collision,
                            show_attachments: &mut self.show_attachments,
                            show_jiggle_cones: &mut self.show_jiggle_cones,
                            show_eye_illum: &mut self.show_eye_illum,
                            show_info_panel: &mut self.show_info_panel,
                            show_properties: &mut self.show_properties,
                            center_camera_requested: &mut center_requested,
                            ui_state: &mut self.inspector_ui,
                            es,
                            dark,
                        },
                    );
                }
            }
            if center_requested {
                let min_v = Vec3::from_array(hull_min);
                let max_v = Vec3::from_array(hull_max);
                let midpoint = (min_v + max_v) * 0.5;
                let mut radius = (max_v - midpoint).length();
                if !radius.is_finite() || radius < 0.5 {
                    radius = 24.0;
                }
                let fov_rad = self.fov.to_radians();
                self.target = midpoint;
                self.distance = (radius / (fov_rad * 0.5).tan()).max(2.0);
                self.distance_scale = (self.distance / 128.0).max(0.05);
                self.angular_speed = 0.0;
            }

            // Bottom tabbed Materials / .QC / Skeleton / Sequences inspector
            let mut play_embedded_seq: Option<usize> = None;
            if self.show_info_panel {
                if let Some(ref model) = self.model {
                    let embedded_anims: Vec<(&vpkedit_core::mdl::StudioAnimDesc, usize)> = self
                        .own_anim_pack
                        .as_ref()
                        .map(|pack| {
                            pack.lib
                                .playable_anims()
                                .into_iter()
                                .filter_map(|(i, _)| pack.lib.anims.get(i).map(|a| (a, i)))
                                .collect()
                        })
                        .unwrap_or_default();
                    crate::mdl_panels::show_materials_panel(
                        ui,
                        crate::mdl_panels::MdlMaterialsContext {
                            model,
                            resolved_textures: &self.resolved_textures,
                            eye_mat_mask: &self.eye_mat_mask,
                            embedded_anims: &embedded_anims,
                            skin: &mut self.skin,
                            selected_bone: &mut self.selected_bone,
                            skeleton_mode: &mut self.skeleton_mode,
                            show_info_panel: &mut self.show_info_panel,
                            jump_to_entry: &mut self.jump_to_entry,
                            play_embedded_seq: &mut play_embedded_seq,
                            ui_state: &mut self.inspector_ui,
                            es,
                            dark,
                        },
                    );
                }
            }
            if let Some(seq_i) = play_embedded_seq {
                self.anim_tab = AnimTabMode::NativeSource;
                self.selected_native_lib = 0;
                self.selected_native_seq = Some(seq_i);
                self.native_anim_playing = true;
                self.anim_mode = None;
                self.shake_model_mode = false;
                self.music_player.stop();
                self.active_music_track = None;
                self.anim_time = 0.0;
                if let Some(ref pack_n) = self.own_anim_pack {
                    self.anim_yaw_offset =
                        pack_n.lib.compute_plus_z_yaw_offset(seq_i, &pack_n.mdl_bytes, &pack_n.ani_bytes);
                }
                self.skeleton_dirty = true;
            }
        }

        let _ = lang;
        let has_bones = self.model.as_ref().map(|m| !m.bones.is_empty()).unwrap_or(false);
        let has_biped = self.is_biped;
        let has_faceposer = self.model.as_ref().map(|m| m.has_faceposer()).unwrap_or(false);

        // Viewport area
        let avail = ui.available_size();
        let vp_w = (avail.x.clamp(64.0, 4096.0) * ui.ctx().pixels_per_point()) as u32;
        let vp_h = (avail.y.clamp(64.0, 4096.0) * ui.ctx().pixels_per_point()) as u32;
        let (rect, response) = ui.allocate_exact_size(Vec2::new(avail.x.max(64.0), avail.y.max(64.0)), Sense::click_and_drag());

        let speed_mult = camera_speed.clamp(0.1, 10.0);

        let modal_open = ui
            .ctx()
            .data(|d| d.get_temp::<bool>(egui::Id::new("tsedit_modal_open")).unwrap_or(false));
        let show_overlay = !modal_open
            && !self.show_info_panel
            && !self.show_properties
            && !(*fullscreen && self.fullscreen_hide_ui);

        // Top-right Blender-style 3D navigation gizmo box + "Centrar" + "Sacudir modelo 3D" + "Mover esqueleto"
        let has_gizmo = show_overlay && rect.width() > 210.0 && rect.height() > 280.0;
        let gizmo_rect = egui::Rect::from_center_size(
            egui::pos2(rect.right() - 62.0, rect.top() + 62.0),
            Vec2::splat(100.0),
        );
        let center_btn_rect = egui::Rect::from_center_size(
            egui::pos2(gizmo_rect.center().x, gizmo_rect.bottom() + 14.0),
            Vec2::new(118.0, 22.0),
        );
        let shake_model_btn_rect = egui::Rect::from_center_size(
            egui::pos2(gizmo_rect.center().x, center_btn_rect.bottom() + 15.0),
            Vec2::new(118.0, 22.0),
        );
        let skel_btn_rect = egui::Rect::from_center_size(
            egui::pos2(gizmo_rect.center().x, shake_model_btn_rect.bottom() + 14.0),
            Vec2::new(118.0, 22.0),
        );
        // Bottom-right vertical square stack: Música -> Foco/Luz -> Rotar -> Ampliar/Ojo
        let corner_btn_rect = egui::Rect::from_min_size(
            egui::pos2(rect.right() - 40.0, rect.bottom() - 40.0),
            Vec2::splat(30.0),
        );
        let rot_btn_rect = egui::Rect::from_min_size(
            egui::pos2(rect.right() - 40.0, corner_btn_rect.top() - 36.0),
            Vec2::splat(30.0),
        );
        let light_btn_rect = egui::Rect::from_min_size(
            egui::pos2(rect.right() - 40.0, rot_btn_rect.top() - 36.0),
            Vec2::splat(30.0),
        );
        let music_btn_rect = egui::Rect::from_min_size(
            egui::pos2(rect.right() - 40.0, light_btn_rect.top() - 36.0),
            Vec2::splat(30.0),
        );

        let gizmo_resp = if has_gizmo {
            Some(ui.interact(gizmo_rect, ui.id().with("mdl_nav_gizmo"), Sense::click_and_drag()))
        } else {
            None
        };
        let center_btn_resp = if has_gizmo {
            Some(ui.interact(center_btn_rect, ui.id().with("mdl_center_btn"), Sense::click()))
        } else {
            None
        };
        let shake_model_btn_resp = if has_gizmo {
            Some(
                ui.interact(shake_model_btn_rect, ui.id().with("mdl_shake_model_btn"), Sense::click())
                    .on_hover_text(s.shake_model_tip),
            )
        } else {
            None
        };
        let skel_btn_resp = if has_gizmo {
            let tip = if has_bones {
                s.move_skeleton
            } else {
                s.skeleton_no_bones
            };
            Some(
                ui.interact(skel_btn_rect, ui.id().with("mdl_skel_btn"), Sense::click())
                    .on_hover_text(tip),
            )
        } else {
            None
        };
        let show_right_stack = show_overlay && rect.width() > 90.0 && rect.height() > 195.0;
        let music_btn_resp = if show_right_stack && has_biped {
            Some(
                ui.interact(music_btn_rect, ui.id().with("mdl_music_btn"), Sense::click())
                    .on_hover_text(s.anim_music_toggle_tip),
            )
        } else {
            None
        };
        let light_btn_resp = if show_right_stack {
            Some(
                ui.interact(light_btn_rect, ui.id().with("mdl_light_test_btn"), Sense::click())
                    .on_hover_text(s.light_test_tip),
            )
        } else {
            None
        };
        let rot_btn_resp = if show_right_stack {
            Some(
                ui.interact(rot_btn_rect, ui.id().with("mdl_rot_btn"), Sense::click())
                    .on_hover_text(s.mdl_auto_spin),
            )
        } else {
            None
        };
        let corner_btn_resp = if rect.width() > 90.0 && rect.height() > 90.0 {
            let tip = if *fullscreen { s.eye_hide_tip } else { s.fullscreen_tip };
            Some(
                ui.interact(corner_btn_rect, ui.id().with("mdl_corner_fs"), Sense::click())
                    .on_hover_text(tip),
            )
        } else {
            None
        };

        let has_native_anims = has_bones && (self.own_anim_pack.is_some() || !self.native_sources.is_empty());
        let has_eyeballs_ui = self
            .model
            .as_ref()
            .map(|m| !m.eyeballs.is_empty() || self.eye_mat_mask.iter().any(|&b| b))
            .unwrap_or(false);

        // Bottom-left stacked panels (top-to-bottom):
        // 1) Eyes controls & Emotion presets column, 2) Speak text bar, 3) Lights Config (when lightbulb toggled) or Animations (Dances 1..12 | Native Source)
        if show_overlay
            && (has_biped || has_faceposer || has_eyeballs_ui || has_native_anims || self.show_lights_panel)
            && rect.height() > 140.0
        {
            let max_bar_w = (rect.width() - 62.0).max(160.0);
            let panel_fill = if dark {
                Color32::from_rgba_unmultiplied(18, 21, 26, 224)
            } else {
                Color32::from_rgba_unmultiplied(238, 241, 246, 230)
            };
            let mut clicked_dance: Option<usize> = None;

            egui::Area::new(ui.id().with("mdl_dance_bar_area"))
                .pivot(egui::Align2::LEFT_BOTTOM)
                .fixed_pos(egui::pos2(rect.left() + 10.0, rect.bottom() - 38.0))
                .constrain_to(rect)
                .order(egui::Order::Middle)
                .show(ui.ctx(), |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 5.0;

                        if has_faceposer || has_eyeballs_ui {
                            // Top: Eye Open/Closed, Auto-Blink & Gaze Lock square buttons strictly ABOVE expressions box
                            egui::Frame::NONE
                                .fill(panel_fill)
                                .stroke(Stroke::new(1.0_f32, border_color(dark)))
                                .corner_radius(CornerRadius::same(5))
                                .inner_margin(egui::Margin::symmetric(8, 4))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 5.0;
                                        ui.label(
                                            egui::RichText::new(s.face_eyes_title)
                                                .strong()
                                                .size(10.5)
                                                .color(HL_ACCENT),
                                        );
                                        if has_faceposer {
                                            let (eye_r, eye_resp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                                            let eye_tip = if self.eyes_mode == EyesMode::Closed {
                                                s.face_eyes_closed_tip
                                            } else {
                                                s.face_eyes_open_tip
                                            };
                                            let eye_resp = eye_resp.on_hover_text(eye_tip);
                                            if paint_eyes_mode_button(ui.painter(), eye_r, &eye_resp, self.eyes_mode == EyesMode::Closed, dark) {
                                                self.eyes_mode = if self.eyes_mode == EyesMode::Open {
                                                    self.auto_blink = false;
                                                    EyesMode::Closed
                                                } else {
                                                    EyesMode::Open
                                                };
                                                self.face_dirty = true;
                                                ui.ctx().request_repaint();
                                            }
                                            let (blk_r, blk_resp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                                            let blk_resp = blk_resp.on_hover_text(s.face_auto_blink_tip);
                                            if paint_auto_blink_button(ui.painter(), blk_r, &blk_resp, self.auto_blink, dark) {
                                                self.auto_blink = !self.auto_blink;
                                                if self.auto_blink {
                                                    self.eyes_mode = EyesMode::Open;
                                                }
                                                self.face_dirty = true;
                                                ui.ctx().request_repaint();
                                            }
                                        }
                                        if has_eyeballs_ui {
                                            let (gz_r, gz_resp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                                            let gz_tip = if self.eye_track_camera {
                                                s.face_eye_gaze_on_tip
                                            } else {
                                                s.face_eye_gaze_off_tip
                                            };
                                            let gz_resp = gz_resp.on_hover_text(gz_tip);
                                            if paint_eye_gaze_lock_button(ui.painter(), gz_r, &gz_resp, !self.eye_track_camera, dark) {
                                                self.eye_track_camera = !self.eye_track_camera;
                                                self.last_eye_cam_pos = Vec3::splat(f32::MAX);
                                                self.face_dirty = true;
                                                self.gpu_dirty = true;
                                                ui.ctx().request_repaint();
                                            }
                                        }
                                    });
                                });
                        }

                        if has_faceposer {

                            // Below eye controls: L4D2 survivor expressions (Neutral first, max 3 visible rows + scroll)
                            egui::Frame::NONE
                                .fill(panel_fill)
                                .stroke(Stroke::new(1.0_f32, border_color(dark)))
                                .corner_radius(CornerRadius::same(5))
                                .inner_margin(egui::Margin::symmetric(8, 5))
                                .show(ui, |ui| {
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 3.0;
                                        ui.label(
                                            egui::RichText::new(s.faceposer_title)
                                                .strong()
                                                .size(10.5)
                                                .color(HL_ACCENT),
                                        );
                                        // Strictly 3 visible expression rows; scroll vertically for the rest
                                        egui::ScrollArea::vertical()
                                            .id_salt("mdl_face_emotions_col")
                                            .max_height(66.0)
                                            .show(ui, |ui| {
                                                ui.vertical(|ui| {
                                                    ui.spacing_mut().item_spacing.y = 2.0;
                                                    for (idx, expr) in self.face_expressions.iter().enumerate() {
                                                        let active = self.face_expression_idx == idx;
                                                        let label = if idx == 0 {
                                                            s.face_neutral
                                                        } else {
                                                            expr.name.as_str()
                                                        };
                                                        let btn = egui::Button::new(
                                                            egui::RichText::new(label)
                                                                .size(11.0)
                                                                .color(if active {
                                                                    Color32::from_rgb(20, 16, 12)
                                                                } else {
                                                                    text_primary(dark)
                                                                }),
                                                        )
                                                        .fill(if active {
                                                            HL_ACCENT
                                                        } else if dark {
                                                            Color32::from_rgb(36, 40, 48)
                                                        } else {
                                                            Color32::from_rgb(220, 224, 232)
                                                        })
                                                        .min_size(Vec2::new(146.0, 20.0));
                                                        if ui.add(btn).clicked() {
                                                            self.face_expression_idx = idx;
                                                            self.face_dirty = true;
                                                            ui.ctx().request_repaint();
                                                        }
                                                    }
                                                });
                                            });
                                    });
                                });

                            // Middle: [Speaking person icon] [Text input] [Speak] [+] [Play ▶ (when WAV added)]
                            egui::Frame::NONE
                                .fill(panel_fill)
                                .stroke(Stroke::new(1.0_f32, border_color(dark)))
                                .corner_radius(CornerRadius::same(5))
                                .inner_margin(egui::Margin::symmetric(8, 5))
                                .show(ui, |ui| {
                                    ui.set_max_width(max_bar_w.min(410.0));
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 4.0;
                                        let (spk_r, spk_resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
                                        paint_speaking_person_icon(ui.painter(), spk_r, self.face_speech_playing, dark);
                                        spk_resp.on_hover_text(s.face_speaker_tip);

                                        let te = egui::TextEdit::singleline(&mut self.face_speech_text)
                                            .hint_text(s.face_say_hint)
                                            .desired_width((max_bar_w - 165.0).clamp(115.0, 220.0));
                                        let resp = ui.add(te);
                                        let enter = resp.lost_focus()
                                            && ui.input(|i| i.key_pressed(egui::Key::Enter));
                                        if resp.changed() {
                                            self.face_wav_playing = false;
                                            self.music_player.stop_voice();
                                            let tail: String = self
                                                .face_speech_text
                                                .chars()
                                                .rev()
                                                .take(16)
                                                .collect::<String>()
                                                .chars()
                                                .rev()
                                                .collect();
                                            let frames = compile_speech_visemes(&tail);
                                            if frames.len() >= 2 {
                                                self.face_speech_frames = frames;
                                                self.face_speech_time = 0.0;
                                                self.face_speech_playing = true;
                                                self.face_dirty = true;
                                                ui.ctx().request_repaint();
                                            }
                                        }
                                        if ui.button(s.face_speak_btn).clicked() || enter {
                                            self.face_wav_playing = false;
                                            self.music_player.stop_voice();
                                            let frames = compile_speech_visemes(&self.face_speech_text);
                                            if frames.len() >= 2 {
                                                self.face_speech_frames = frames;
                                                self.face_speech_time = 0.0;
                                                self.face_speech_playing = true;
                                                self.face_dirty = true;
                                                ui.ctx().request_repaint();
                                            }
                                        }

                                        // "+" button to add a game dialogue .wav for Faceposer detection & playback
                                        let (plus_r, plus_resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                                        let plus_tip = if self.face_wav_name.is_empty() {
                                            s.face_add_wav_tip.to_string()
                                        } else {
                                            format!("{}\n({})", s.face_add_wav_tip, self.face_wav_name)
                                        };
                                        let plus_resp = plus_resp.on_hover_text(plus_tip);
                                        if paint_plus_icon_button(ui.painter(), plus_r, &plus_resp, self.face_wav_bytes.is_some(), dark) {
                                            if let Some(wav_path) = rfd::FileDialog::new()
                                                .add_filter("Source Dialogue WAV", &["wav"])
                                                .pick_file()
                                            {
                                                if let Ok(bytes) = std::fs::read(&wav_path) {
                                                    let (vdat_txt, frames) = parse_wav_lipsync(&bytes);
                                                    let fname = wav_path
                                                        .file_name()
                                                        .and_then(|n| n.to_str())
                                                        .unwrap_or("dialogue.wav")
                                                        .to_string();
                                                    if let Some(txt) = vdat_txt {
                                                        self.face_speech_text = txt;
                                                    } else if self.face_speech_text.is_empty() {
                                                        self.face_speech_text = fname.clone();
                                                    }
                                                    self.face_wav_name = fname;
                                                    self.face_wav_bytes = Some(bytes);
                                                    self.face_speech_frames = frames;
                                                    self.face_speech_time = 0.0;
                                                    self.face_wav_playing = false;
                                                    self.face_speech_playing = false;
                                                    self.music_player.stop_voice();
                                                }
                                            }
                                        }

                                        // Play ▶ button right next to "+" once a .wav dialogue is loaded
                                        if self.face_wav_bytes.is_some() {
                                            let (play_r, play_resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                                            let play_resp = play_resp.on_hover_text(format!("{} — {}", s.face_play_wav_tip, self.face_wav_name));
                                            if paint_play_wav_button(ui.painter(), play_r, &play_resp, self.face_wav_playing, dark) {
                                                if self.face_wav_playing {
                                                    self.face_wav_playing = false;
                                                    self.face_speech_playing = false;
                                                    self.music_player.stop_voice();
                                                } else if let Some(ref bytes) = self.face_wav_bytes {
                                                    if self.face_speech_frames.len() < 2 {
                                                        let (_, frames) = parse_wav_lipsync(bytes);
                                                        self.face_speech_frames = frames;
                                                    }
                                                    self.face_speech_time = 0.0;
                                                    self.face_speech_playing = !self.face_speech_frames.is_empty();
                                                    self.face_wav_playing = true;
                                                    self.face_dirty = true;
                                                    self.music_player.play_voice_once(bytes.clone());
                                                    ui.ctx().request_repaint();
                                                }
                                            }
                                        }
                                    });
                                });
                        }

                        if self.show_lights_panel {
                            let es_l = lang.resolve() == AppLanguage::Spanish;
                            let mid = (Vec3::from_array(hull_min) + Vec3::from_array(hull_max)) * 0.5;
                            let rad = (Vec3::from_array(hull_max) - mid).length().max(18.0);
                            let lbox_w = max_bar_w.clamp(320.0, 560.0);
                            egui::Frame::NONE
                                .fill(panel_fill)
                                .stroke(Stroke::new(1.0_f32, HL_ACCENT))
                                .corner_radius(CornerRadius::same(5))
                                .inner_margin(egui::Margin::symmetric(9, 6))
                                .show(ui, |ui| {
                                    ui.set_max_width(lbox_w);
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 5.0;
                                        ui.horizontal(|ui| {
                                            ui.label(egui::RichText::new(s.sfm_lights_panel_title).strong().size(11.5).color(HL_ACCENT));
                                            ui.checkbox(
                                                &mut self.custom_lights_enabled,
                                                if es_l { "Activar luces" } else { "Enable lights" },
                                            );
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                if ui.small_button("×").clicked() {
                                                    self.show_lights_panel = false;
                                                }
                                            });
                                        });

                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                                            if ui.add(segment_button(s.sfm_apply_4kit, false, dark)).clicked() {
                                                self.custom_lights_enabled = true;
                                                self.sfm_lights = build_sfm_preset_lights(InGameEnvPreset::SfmFourLightKit, mid, rad);
                                                self.selected_light = 0;
                                            }
                                            let can_add = self.sfm_lights.len() < 6;
                                            if ui.add_enabled(can_add, egui::Button::new(s.sfm_add_point).small()).clicked() {
                                                self.custom_lights_enabled = true;
                                                let n = self.sfm_lights.len() + 1;
                                                self.sfm_lights.push(SfmSceneLight {
                                                    name: format!("Luz {n}"),
                                                    enabled: true,
                                                    kind: SfmLightKind::Point,
                                                    pos_yup: mid + Vec3::new(rad * 1.1, rad * 0.7, rad * 1.2),
                                                    aim_offset_yup: Vec3::ZERO,
                                                    color: [255, 238, 210],
                                                    intensity: 1.4,
                                                    range: rad * 5.0,
                                                    cone_fov_deg: 55.0,
                                                });
                                                self.selected_light = self.sfm_lights.len() - 1;
                                            }
                                            if ui.add_enabled(can_add, egui::Button::new(s.sfm_add_spot).small()).clicked() {
                                                self.custom_lights_enabled = true;
                                                let n = self.sfm_lights.len() + 1;
                                                self.sfm_lights.push(SfmSceneLight {
                                                    name: format!("Foco {n}"),
                                                    enabled: true,
                                                    kind: SfmLightKind::Spot,
                                                    pos_yup: mid + Vec3::new(-rad * 1.0, rad * 1.0, rad * 1.5),
                                                    aim_offset_yup: Vec3::ZERO,
                                                    color: [200, 225, 255],
                                                    intensity: 1.8,
                                                    range: rad * 5.5,
                                                    cone_fov_deg: 45.0,
                                                });
                                                self.selected_light = self.sfm_lights.len() - 1;
                                            }
                                            if ui.add_enabled(can_add, egui::Button::new(s.sfm_add_sun).small()).clicked() {
                                                self.custom_lights_enabled = true;
                                                let n = self.sfm_lights.len() + 1;
                                                self.sfm_lights.push(SfmSceneLight {
                                                    name: format!("Sol {n}"),
                                                    enabled: true,
                                                    kind: SfmLightKind::Directional,
                                                    pos_yup: mid + Vec3::new(rad * 1.4, rad * 2.1, rad * 1.0),
                                                    aim_offset_yup: Vec3::ZERO,
                                                    color: [255, 245, 215],
                                                    intensity: 1.25,
                                                    range: rad * 8.0,
                                                    cone_fov_deg: 60.0,
                                                });
                                                self.selected_light = self.sfm_lights.len() - 1;
                                            }
                                        });

                                        // Horizontal light slots strip
                                        let mut remove_idx: Option<usize> = None;
                                        let total_lights = self.sfm_lights.len();
                                        egui::ScrollArea::horizontal()
                                            .id_salt("mdl_lights_dock_hscroll")
                                            .max_width((lbox_w - 16.0).max(160.0))
                                            .show(ui, |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 5.0;
                                                    for (li, l) in self.sfm_lights.iter_mut().enumerate() {
                                                        let sel = self.selected_light == li;
                                                        let bg = if sel {
                                                            Color32::from_rgba_unmultiplied(235, 160, 62, 42)
                                                        } else if dark {
                                                            Color32::from_rgb(30, 34, 42)
                                                        } else {
                                                            Color32::from_rgb(224, 229, 238)
                                                        };
                                                        egui::Frame::NONE
                                                            .fill(bg)
                                                            .stroke(Stroke::new(1.0_f32, if sel { HL_ACCENT } else { border_color(dark) }))
                                                            .corner_radius(CornerRadius::same(4))
                                                            .inner_margin(egui::Margin::symmetric(5, 3))
                                                            .show(ui, |ui| {
                                                                ui.horizontal(|ui| {
                                                                    ui.checkbox(&mut l.enabled, "");
                                                                    let c_box = Color32::from_rgb(l.color[0], l.color[1], l.color[2]);
                                                                    let (cr, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                                                                    ui.painter().rect_filled(cr, CornerRadius::same(2), c_box);
                                                                    if ui.selectable_label(sel, egui::RichText::new(&l.name).size(10.5)).clicked() {
                                                                        self.selected_light = li;
                                                                    }
                                                                    if total_lights > 1 && ui.small_button("×").clicked() {
                                                                        remove_idx = Some(li);
                                                                    }
                                                                });
                                                            });
                                                    }
                                                });
                                            });
                                        if let Some(ri) = remove_idx {
                                            if self.sfm_lights.len() > 1 {
                                                self.sfm_lights.remove(ri);
                                                self.selected_light = self.selected_light.min(self.sfm_lights.len() - 1);
                                            }
                                        }

                                        if self.selected_light < self.sfm_lights.len() {
                                            let sel = self.selected_light;
                                            let l = &mut self.sfm_lights[sel];
                                            ui.horizontal_wrapped(|ui| {
                                                ui.spacing_mut().slider_width = 115.0;
                                                egui::ComboBox::from_id_salt(("mdl_dock_lkind", sel))
                                                    .selected_text(l.kind.label(es_l))
                                                    .width(120.0)
                                                    .show_ui(ui, |ui| {
                                                        for k in [SfmLightKind::Point, SfmLightKind::Spot, SfmLightKind::Directional] {
                                                            ui.selectable_value(&mut l.kind, k, k.label(es_l));
                                                        }
                                                    });
                                                ui.color_edit_button_srgb(&mut l.color);
                                                ui.add(egui::Slider::new(&mut l.intensity, 0.0..=5.0).prefix(if es_l { "Int: " } else { "Int: " }));
                                            });
                                            ui.horizontal_wrapped(|ui| {
                                                ui.spacing_mut().slider_width = 105.0;
                                                if l.kind != SfmLightKind::Directional {
                                                    ui.add(egui::Slider::new(&mut l.range, 20.0..=900.0).prefix(if es_l { "Rango: " } else { "Range: " }));
                                                }
                                                if l.kind == SfmLightKind::Spot {
                                                    ui.add(egui::Slider::new(&mut l.cone_fov_deg, 15.0..=110.0).prefix("FOV: ").suffix("°"));
                                                }
                                                ui.label(egui::RichText::new("XYZ:").size(10.5).color(text_muted(dark)));
                                                ui.add(egui::DragValue::new(&mut l.pos_yup.x).speed(0.8).prefix("X:"));
                                                ui.add(egui::DragValue::new(&mut l.pos_yup.y).speed(0.8).prefix("Y:"));
                                                ui.add(egui::DragValue::new(&mut l.pos_yup.z).speed(0.8).prefix("Z:"));
                                            });
                                        }
                                    });
                                });
                        } else if has_biped || has_native_anims {
                            if !has_biped && self.anim_tab == AnimTabMode::Dances {
                                self.anim_tab = AnimTabMode::NativeSource;
                            }
                            // Bottom (right above controls hint): [Dance animations 1..12] | [Native Source Game Animations]
                            egui::Frame::NONE
                                .fill(panel_fill)
                                .stroke(Stroke::new(1.0_f32, border_color(dark)))
                                .corner_radius(CornerRadius::same(5))
                                .inner_margin(egui::Margin::symmetric(8, 5))
                                .show(ui, |ui| {
                                    let anim_box_w = match self.anim_tab {
                                        AnimTabMode::NativeSource => (max_bar_w * 0.84).clamp(340.0, 680.0),
                                        AnimTabMode::Dances => max_bar_w,
                                    };
                                    ui.set_max_width(anim_box_w);
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 4.0;
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 5.0;
                                            if has_biped {
                                                if ui.add(segment_button(s.anim_dance_title, self.anim_tab == AnimTabMode::Dances, dark)).clicked() {
                                                    self.anim_tab = AnimTabMode::Dances;
                                                }
                                            }
                                            if has_native_anims {
                                                if ui.add(segment_button(s.anim_native_tab, self.anim_tab == AnimTabMode::NativeSource, dark)).clicked() {
                                                    self.anim_tab = AnimTabMode::NativeSource;
                                                }
                                            }
                                        });

                                        match self.anim_tab {
                                            AnimTabMode::Dances => {
                                                let btn_sz = if max_bar_w < 380.0 { 22.0 } else { 26.0 };
                                                egui::ScrollArea::horizontal()
                                                    .id_salt("mdl_dance_buttons_hscroll")
                                                    .max_width((max_bar_w - 16.0).max(120.0))
                                                    .show(ui, |ui| {
                                                        ui.horizontal(|ui| {
                                                            ui.spacing_mut().item_spacing.x = 3.0;
                                                            for k in 0..12usize {
                                                                let (r, resp) = ui.allocate_exact_size(Vec2::splat(btn_sz), Sense::click());
                                                                let active = matches!(self.anim_mode, Some((ak, _)) if ak == k);
                                                                let tip = dance_anim_meta(k).0;
                                                                let resp = resp.on_hover_text(tip);
                                                                if paint_numbered_anim_button(ui.painter(), r, &resp, k + 1, true, active, dark) {
                                                                    clicked_dance = Some(k);
                                                                }
                                                            }
                                                        });
                                                    });
                                            }
                                            AnimTabMode::NativeSource => {
                                                let es = lang.resolve() == AppLanguage::Spanish;
                                                let mut lib_options: Vec<(usize, String)> = Vec::new();
                                                let offset = if self.own_anim_pack.is_some() {
                                                    lib_options.push((0, if es { "Modelo Actual (Embebidas)".into() } else { "Current Model (Embedded)".into() }));
                                                    1usize
                                                } else {
                                                    0usize
                                                };
                                                for (idx, entry) in self.native_sources.iter().enumerate() {
                                                    lib_options.push((idx + offset, entry.label.clone()));
                                                }
                                                if self.selected_native_lib >= lib_options.len() {
                                                    self.selected_native_lib = 0;
                                                }
                                                let cur_lib_label = lib_options
                                                    .get(self.selected_native_lib)
                                                    .map(|(_, l)| l.clone())
                                                    .unwrap_or_default();

                                                let combo_w = (max_bar_w * 0.34).clamp(115.0, 185.0);
                                                let filter_w = (max_bar_w * 0.24).clamp(80.0, 140.0);
                                                ui.horizontal_wrapped(|ui| {
                                                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                                                    let prev_lib = self.selected_native_lib;
                                                    egui::ComboBox::from_id_salt("mdl_native_lib_combo")
                                                        .selected_text(cur_lib_label)
                                                        .width(combo_w)
                                                        .show_ui(ui, |ui| {
                                                            for &(li, ref lbl) in &lib_options {
                                                                ui.selectable_value(&mut self.selected_native_lib, li, lbl.as_str());
                                                            }
                                                        });
                                                    if self.selected_native_lib != prev_lib {
                                                        self.selected_native_seq = None;
                                                        self.native_anim_playing = false;
                                                        self.anim_time = 0.0;
                                                    }
                                                    ui.add(
                                                        egui::TextEdit::singleline(&mut self.native_anim_filter)
                                                            .hint_text(s.anim_native_filter)
                                                            .desired_width(filter_w),
                                                    );
                                                    let has_seq = self.selected_native_seq.is_some();
                                                    let play_tip = if self.native_anim_playing {
                                                        if es { "Pausar animación" } else { "Pause animation" }
                                                    } else if es {
                                                        "Reproducir animación"
                                                    } else {
                                                        "Play animation"
                                                    };
                                                    let (pp_rect, pp_resp) = ui.allocate_exact_size(Vec2::new(28.0, 24.0), Sense::click());
                                                    let pp_resp = pp_resp.on_hover_text(play_tip);
                                                    if paint_native_play_pause_button(
                                                        ui.ctx(),
                                                        ui.painter(),
                                                        pp_rect,
                                                        &pp_resp,
                                                        self.native_anim_playing,
                                                        has_seq,
                                                        dark,
                                                    ) && has_seq
                                                    {
                                                        self.native_anim_playing = !self.native_anim_playing;
                                                        if self.native_anim_playing {
                                                            self.anim_mode = None;
                                                            self.music_player.stop();
                                                            self.active_music_track = None;
                                                        }
                                                    }
                                                    if ui.add(segment_button("Reset", false, dark)).clicked() {
                                                        self.selected_native_seq = None;
                                                        self.native_anim_playing = false;
                                                        self.anim_time = 0.0;
                                                        self.prev_bone_world_valid = false;
                                                        self.free_bone_angles.fill([0.0; 3]);
                                                        self.free_bone_vels.fill([0.0; 3]);
                                                        self.skeleton_dirty = true;
                                                    }
                                                    ui.add(egui::DragValue::new(&mut self.native_anim_speed).range(0.1..=3.0).speed(0.05).fixed_decimals(2).suffix("x"));
                                                });

                                                let active_pack = if self.own_anim_pack.is_some() && self.selected_native_lib == 0 {
                                                    self.own_anim_pack.clone()
                                                } else {
                                                    let disk_idx = self.selected_native_lib.saturating_sub(offset);
                                                    self.native_sources
                                                        .get(disk_idx)
                                                        .and_then(|e| load_native_anim_pack(e))
                                                };

                                                if let Some(pack_n) = active_pack {
                                                    let mut playable = pack_n.lib.playable_anims();
                                                    let q = self.native_anim_filter.trim().to_ascii_lowercase();
                                                    if !q.is_empty() {
                                                        playable.retain(|(_, n)| n.to_ascii_lowercase().contains(&q));
                                                    }
                                                    if playable.is_empty() {
                                                        ui.label(egui::RichText::new(s.anim_native_empty).size(10.5).color(text_muted(dark)));
                                                    } else {
                                                        egui::ScrollArea::horizontal()
                                                            .id_salt("mdl_native_seq_hscroll")
                                                            .max_width((anim_box_w - 16.0).max(160.0))
                                                            .show(ui, |ui| {
                                                                ui.horizontal(|ui| {
                                                                    ui.spacing_mut().item_spacing.x = 3.0;
                                                                    for (seq_i, seq_name) in playable.into_iter().take(256) {
                                                                        let clean_n = seq_name.trim_start_matches('@');
                                                                        let is_sel = self.selected_native_seq == Some(seq_i);
                                                                        if ui.add(segment_button(clean_n, is_sel, dark)).clicked() {
                                                                            self.selected_native_seq = Some(seq_i);
                                                                            self.native_anim_playing = true;
                                                                            self.anim_mode = None;
                                                                            self.shake_model_mode = false;
                                                                            self.music_player.stop();
                                                                            self.active_music_track = None;
                                                                            self.anim_time = 0.0;
                                                                            self.anim_yaw_offset = pack_n.lib.compute_plus_z_yaw_offset(
                                                                                seq_i,
                                                                                &pack_n.mdl_bytes,
                                                                                &pack_n.ani_bytes,
                                                                            );
                                                                            self.skeleton_dirty = true;
                                                                            ui.ctx().request_repaint();
                                                                        }
                                                                    }
                                                                });
                                                                ui.add_space(7.0);
                                                            });

                                                        if let Some(seq_i) = self.selected_native_seq {
                                                            if let Some(desc) = pack_n.lib.anims.get(seq_i) {
                                                                let fps = if desc.fps.is_finite() && desc.fps > 1.0 { desc.fps } else { 30.0 };
                                                                let max_f = (desc.num_frames - 1).max(1) as f32;
                                                                let dur = (max_f / fps).max(0.05);
                                                                let mut loop_t = self.anim_time.rem_euclid(dur);
                                                                ui.horizontal(|ui| {
                                                                    ui.spacing_mut().slider_width = (anim_box_w - 150.0).clamp(90.0, 220.0);
                                                                    if ui.add(egui::Slider::new(&mut loop_t, 0.0..=dur).show_value(false)).changed() {
                                                                        self.anim_time = loop_t;
                                                                        self.skeleton_dirty = true;
                                                                        ui.ctx().request_repaint();
                                                                    }
                                                                    let cur_frame = (loop_t * fps).round() as i32;
                                                                    ui.label(
                                                                        egui::RichText::new(format!("F {cur_frame}/{} | {:.1}fps", desc.num_frames, fps))
                                                                            .font(egui::FontId::monospace(10.0))
                                                                            .color(text_muted(dark)),
                                                                    );
                                                                });
                                                            }
                                                            let pparams = if !pack_n.lib.pose_params.is_empty() {
                                                                &pack_n.lib.pose_params
                                                            } else {
                                                                &mdl_ext.pose_params
                                                            };
                                                            if !pparams.is_empty() {
                                                                if self.native_pose_vals.len() < pparams.len() {
                                                                    self.native_pose_vals.resize(pparams.len(), 0.0);
                                                                }
                                                                ui.horizontal_wrapped(|ui| {
                                                                    ui.spacing_mut().slider_width = 76.0;
                                                                    for (pi, pp) in pparams.iter().take(6).enumerate() {
                                                                        let lo = pp.start.min(pp.end);
                                                                        let hi = pp.start.max(pp.end);
                                                                        if (hi - lo).abs() < 1e-4 {
                                                                            continue;
                                                                        }
                                                                        ui.label(egui::RichText::new(&pp.name).size(10.0).color(text_muted(dark)));
                                                                        if ui
                                                                            .add(egui::Slider::new(&mut self.native_pose_vals[pi], lo..=hi).show_value(true))
                                                                            .changed()
                                                                        {
                                                                            self.skeleton_dirty = true;
                                                                            ui.ctx().request_repaint();
                                                                        }
                                                                    }
                                                                });
                                                            }
                                                            if !self.native_events.is_empty() {
                                                                ui.horizontal_wrapped(|ui| {
                                                                    ui.spacing_mut().item_spacing.x = 4.0;
                                                                    ui.label(
                                                                        egui::RichText::new(if es { "Eventos:" } else { "Events:" })
                                                                            .size(10.0)
                                                                            .color(text_muted(dark)),
                                                                    );
                                                                    for ev in self.native_events.iter().take(8) {
                                                                        let near = (self.native_anim_cycle - ev.cycle).abs() < 0.06;
                                                                        let col = if near { HL_ACCENT } else { text_secondary(dark) };
                                                                        let ev_lbl = if ev.options.is_empty() {
                                                                            format!("{}@{:.2}", ev.event_id, ev.cycle)
                                                                        } else {
                                                                            format!("{}:{}@{:.2}", ev.event_id, ev.options, ev.cycle)
                                                                        };
                                                                        ui.label(egui::RichText::new(ev_lbl).font(egui::FontId::monospace(9.5)).color(col));
                                                                    }
                                                                });
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    });
                                });
                        }
                    });
                });

            if let Some(k) = clicked_dance {
                self.native_anim_playing = false;
                self.selected_native_seq = None;
                self.shake_model_mode = false;
                self.ragdoll_engaged = false;
                self.ragdoll_sim = None;
                if let Some(pack_d) = load_embedded_dance_pack(k) {
                    let (_, cands, _) = dance_anim_meta(k);
                    let mut vars = pack_d.lib.find_anim_variants(cands);
                    if vars.is_empty() {
                        vars = pack_d.lib.playable_anims().into_iter().map(|(i, _)| i).collect();
                    }
                    let var_count = vars.len().max(1);
                    match self.anim_mode {
                        Some((ak, v)) if ak == k => {
                            if v + 1 < var_count {
                                self.anim_mode = Some((k, v + 1));
                            } else {
                                self.anim_mode = None;
                            }
                        }
                        _ => {
                            self.anim_mode = Some((k, 0));
                        }
                    }
                    self.anim_time = 0.0;
                    self.anim_yaw_offset = 0.0;
                    if let Some((_, v)) = self.anim_mode {
                        if let Some(&seq_i) = vars.get(v).or_else(|| vars.first()) {
                            self.anim_yaw_offset = pack_d.lib.compute_plus_z_yaw_offset(
                                seq_i,
                                &pack_d.mdl_bytes,
                                &pack_d.ani_bytes,
                            );
                        }
                    }
                    self.skeleton_dirty = true;
                    ui.ctx().request_repaint();
                }
            }
        }

        // Surrender text-input focus (e.g. sequence filter or Faceposer speech box) whenever clicking/dragging the 3D viewport
        // so AWSD/Q/E camera flight stays 100% free during native animations and dances.
        if response.clicked()
            || response.drag_started()
            || response.secondary_clicked()
            || response.middle_clicked()
        {
            if let Some(fid) = ui.ctx().memory(|m| m.focused()) {
                ui.ctx().memory_mut(|m| m.surrender_focus(fid));
            }
        }

        let pointer_over_overlay = ui.ctx().is_pointer_over_area() && !response.dragged();
        let gizmo_active = pointer_over_overlay
            || gizmo_resp
                .as_ref()
                .map(|g| g.hovered() || g.dragged())
                .unwrap_or(false)
            || center_btn_resp
                .as_ref()
                .map(|c| c.hovered() || c.is_pointer_button_down_on())
                .unwrap_or(false)
            || rot_btn_resp
                .as_ref()
                .map(|r| r.hovered() || r.is_pointer_button_down_on())
                .unwrap_or(false)
            || light_btn_resp
                .as_ref()
                .map(|l| l.hovered() || l.is_pointer_button_down_on())
                .unwrap_or(false)
            || music_btn_resp
                .as_ref()
                .map(|mb| mb.hovered() || mb.is_pointer_button_down_on())
                .unwrap_or(false)
            || shake_model_btn_resp
                .as_ref()
                .map(|mb| mb.hovered() || mb.is_pointer_button_down_on())
                .unwrap_or(false)
            || skel_btn_resp
                .as_ref()
                .map(|sb| sb.hovered() || sb.is_pointer_button_down_on())
                .unwrap_or(false)
            || corner_btn_resp
                .as_ref()
                .map(|e| e.hovered() || e.is_pointer_button_down_on())
                .unwrap_or(false);

        // Check/handle 3D X/Y/Z axis handle drag on selected bone when Mover Esqueleto is active
        if show_overlay
            && self.skeleton_mode
            && has_bones
            && self.selected_bone < self.posed_bones_yup.len().min(self.posed_bone_axes_yup.len())
        {
            let bi = self.selected_bone;
            let bone_origin = Vec3::from_array(self.posed_bones_yup[bi]);
            let axes = self.posed_bone_axes_yup[bi];
            let axis_len = (self.distance * 0.13).clamp(3.5, 42.0);
            let p0 = project_world_to_rect(bone_origin, rect, self.fov, self.target, self.distance, self.rotation);
            let mut pa = [None; 3];
            for k in 0..3 {
                pa[k] = project_world_to_rect(
                    bone_origin + Vec3::from_array(axes[k]) * axis_len,
                    rect,
                    self.fov,
                    self.target,
                    self.distance,
                    self.rotation,
                );
            }

            if !gizmo_active
                && self.bone_drag_axis.is_none()
                && ui.input(|i| i.pointer.button_pressed(egui::PointerButton::Primary))
            {
                if let Some(press_pos) = ui.input(|i| i.pointer.interact_pos()) {
                    if rect.contains(press_pos) {
                        if let Some(s0) = p0 {
                            let mut best: Option<(usize, f32)> = None;
                            for k in 0..3 {
                                if let Some(sk) = pa[k] {
                                    let d = point_to_seg_dist(press_pos, s0, sk).min(press_pos.distance(sk));
                                    if d <= 12.0 && best.map(|(_, bd)| d < bd).unwrap_or(true) {
                                        best = Some((k, d));
                                    }
                                }
                            }
                            if let Some((ax, _)) = best {
                                self.push_bone_undo();
                                self.bone_drag_axis = Some(ax);
                                self.anim_mode = None;
                            }
                        }
                    }
                }
            }

            if let Some(ax) = self.bone_drag_axis {
                if ui.input(|i| i.pointer.primary_down()) {
                    let delta = ui.input(|i| i.pointer.delta());
                    if delta.length_sq() > 0.001 && bi < self.bone_rot_deg.len() {
                        let screen_dir = match (p0, pa[ax]) {
                            (Some(s0), Some(sk)) if (sk - s0).length() > 4.0 => (sk - s0).normalized(),
                            _ => egui::vec2(1.0, 0.0),
                        };
                        let perp = egui::vec2(-screen_dir.y, screen_dir.x);
                        let deg_delta = (perp.dot(delta) * 0.85 + delta.x * 0.45) * speed_mult;
                        self.bone_rot_deg[bi][ax] = (self.bone_rot_deg[bi][ax] + deg_delta).clamp(-180.0, 180.0);
                        self.skeleton_dirty = true;
                        ui.ctx().request_repaint();
                    }
                } else {
                    self.bone_drag_axis = None;
                }
            }
        } else {
            self.bone_drag_axis = None;
        }

        let sphere_dragging = gizmo_resp.as_ref().map(|g| g.dragged()).unwrap_or(false);
        if let Some(ref g) = gizmo_resp {
            if g.dragged() {
                let delta = g.drag_delta();
                let len = delta.length();
                if len > 0.01 {
                    let axis = Vec3::new(delta.y, delta.x, 0.0).normalize();
                    self.angular_speed = 0.0;
                    self.rotation = Quat::from_axis_angle(axis, len * 0.01 * speed_mult) * self.rotation;
                }
            }
        }

        let dt = ui.input(|i| i.stable_dt).clamp(0.001, 0.05);
        let prev_model_vel = self.model_vel;
        let prev_pinch_vel = self.pinch_pull_vel;

        let sfm_multi_lights_on = !self.light_test_mode
            && (self.custom_lights_enabled || self.sfm_env != InGameEnvPreset::StudioTcc);

        // White light or active SFM engine light X/Y/Z axis handle & center orb dragging
        if show_overlay
            && (self.light_test_mode || sfm_multi_lights_on)
            && !gizmo_active
            && self.bone_drag_axis.is_none()
            && self.light_drag_axis.is_none()
            && ui.input(|i| i.pointer.button_pressed(egui::PointerButton::Primary))
        {
            if let Some(ppos) = ui.input(|i| i.pointer.interact_pos()) {
                if rect.contains(ppos) {
                    let active_pos = if self.light_test_mode {
                        Some(self.light_pos_yup)
                    } else {
                        self.sfm_lights.get(self.selected_light).filter(|l| l.enabled).map(|l| l.pos_yup)
                    };
                    if let Some(lp_base) = active_pos {
                        if let Some(l_sp) = project_world_to_rect(
                            lp_base,
                            rect,
                            self.fov,
                            self.target,
                            self.distance,
                            self.rotation,
                        ) {
                            let axis_len = (self.distance * 0.14).clamp(6.0, 48.0);
                            let dirs = [Vec3::X, Vec3::Y, Vec3::Z];
                            let mut best: Option<(usize, f32)> = None;
                            for (ax, dir) in dirs.into_iter().enumerate() {
                                if let Some(p_tip) = project_world_to_rect(
                                    lp_base + dir * axis_len,
                                    rect,
                                    self.fov,
                                    self.target,
                                    self.distance,
                                    self.rotation,
                                ) {
                                    let d = point_to_seg_dist(ppos, l_sp, p_tip).min(ppos.distance(p_tip));
                                    if d <= 13.0 && best.map(|(_, bd)| d < bd).unwrap_or(true) {
                                        best = Some((ax, d));
                                    }
                                }
                            }
                            if let Some((ax, _)) = best {
                                self.light_drag_axis = Some(ax);
                            } else if l_sp.distance(ppos) <= 18.0 {
                                self.light_drag_axis = Some(3);
                            }
                        }
                    }
                    // Also allow clicking any other SFM light orb to select & start dragging it
                    if self.light_drag_axis.is_none() && sfm_multi_lights_on {
                        for (li, l) in self.sfm_lights.iter().enumerate() {
                            if !l.enabled {
                                continue;
                            }
                            if let Some(sp) = project_world_to_rect(l.pos_yup, rect, self.fov, self.target, self.distance, self.rotation) {
                                if sp.distance(ppos) <= 15.0 {
                                    self.selected_light = li;
                                    self.light_drag_axis = Some(3);
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        }
        if let Some(mode) = self.light_drag_axis {
            if ui.input(|i| i.pointer.primary_down()) {
                let delta = ui.input(|i| i.pointer.delta());
                if delta.length_sq() > 0.001 {
                    let target_pos_opt = if self.light_test_mode {
                        Some(&mut self.light_pos_yup)
                    } else {
                        self.sfm_lights.get_mut(self.selected_light).map(|l| &mut l.pos_yup)
                    };
                    if let Some(lp) = target_pos_opt {
                        if mode < 3 {
                            let axis_len = (self.distance * 0.14).clamp(6.0, 48.0);
                            let dir = [Vec3::X, Vec3::Y, Vec3::Z][mode];
                            let p0 = project_world_to_rect(*lp, rect, self.fov, self.target, self.distance, self.rotation);
                            let p_tip = project_world_to_rect(*lp + dir * axis_len, rect, self.fov, self.target, self.distance, self.rotation);
                            if let (Some(s0), Some(sk)) = (p0, p_tip) {
                                let sv = sk - s0;
                                let slen = sv.length();
                                if slen > 2.0 {
                                    let delta_world = delta.dot(sv / slen) * (axis_len / slen);
                                    lp[mode] += delta_world;
                                }
                            }
                        } else {
                            let right = self.rotation.conjugate() * Vec3::X;
                            let up = self.rotation.conjugate() * Vec3::Y;
                            *lp += (right * delta.x - up * delta.y) * (self.distance_scale * 0.65 * speed_mult);
                        }
                        ui.ctx().request_repaint();
                    }
                }
            } else {
                self.light_drag_axis = None;
            }
        }

        // Unified "Sacudir modelo 3D" system: both 3D characters and 3D objects use the same
        // spring-bounce shake + skeletal / jigglebone inertia without collapsing into a floor corpse.
        self.ragdoll_engaged = false;
        self.ragdoll_drag_bone = None;
        self.ragdoll_drag_target = None;
        if self.ragdoll_sim.take().is_some() {
            self.skeleton_dirty = true;
        }

        let dragging_model = self.shake_model_mode
            && self.bone_drag_axis.is_none()
            && self.light_drag_axis.is_none()
            && !gizmo_active
            && response.dragged_by(egui::PointerButton::Primary);
        let view_dragging = response.dragged()
            && !gizmo_active
            && self.bone_drag_axis.is_none()
            && self.light_drag_axis.is_none()
            && !dragging_model;

        // Gentle physics-test shake applied uniformly without exaggerated flailing
        if dragging_model {
            self.anim_mode = None;
            let delta = response.drag_delta();
            let right = self.rotation.conjugate() * Vec3::X;
            let up = self.rotation.conjugate() * Vec3::Y;
            let dworld = (right * (delta.x * self.distance_scale * 0.45) - up * (delta.y * self.distance_scale * 0.45))
                * speed_mult;
            let max_off = (self.distance * 0.30).clamp(12.0, 96.0);
            self.model_offset = (self.model_offset + dworld).clamp_length_max(max_off);
            self.model_vel = self.model_vel.lerp((dworld / dt).clamp_length_max(600.0), 0.55);
            self.skeleton_dirty = true;
            ui.ctx().request_repaint();
        } else {
            self.pinch_bone = None;
            if self.model_offset.length_squared() > 1e-4 || self.model_vel.length_squared() > 1e-3 {
                let spring_acc = -self.model_offset * 68.0 - self.model_vel * 11.5;
                self.model_vel += spring_acc * dt;
                self.model_offset += self.model_vel * dt;
                if self.model_offset.length() < 0.01 && self.model_vel.length() < 0.05 {
                    self.model_offset = Vec3::ZERO;
                    self.model_vel = Vec3::ZERO;
                } else {
                    ui.ctx().request_repaint();
                }
                self.skeleton_dirty = true;
            }
        }

        // Orbit (Left) / Move Camera (Right, Middle, Shift) / Scroll Zoom — active in BOTH normal and fullscreen
        if view_dragging {
            let delta = response.drag_delta();
            let shift = ui.input(|i| i.modifiers.shift);
            let mmb = response.dragged_by(egui::PointerButton::Middle);
            let rmb = response.dragged_by(egui::PointerButton::Secondary);
            if shift || mmb || rmb {
                let right = self.rotation.conjugate() * Vec3::X;
                let up = self.rotation.conjugate() * Vec3::Y;
                self.target -= right * (delta.x * self.distance_scale * 0.55 * speed_mult);
                self.target += up * (delta.y * self.distance_scale * 0.55 * speed_mult);
            } else {
                let len = delta.length();
                if len > 0.01 {
                    let axis = Vec3::new(delta.y, delta.x, 0.0).normalize();
                    self.rotation_axis = axis;
                    self.angular_speed = len * 0.006 * speed_mult;
                    self.rotation = Quat::from_axis_angle(axis, self.angular_speed) * self.rotation;
                }
            }
        } else if self.angular_speed > 0.0005 && !gizmo_active && !dragging_model {
            self.angular_speed *= 0.78;
            self.rotation = Quat::from_axis_angle(self.rotation_axis, self.angular_speed) * self.rotation;
            ui.ctx().request_repaint();
        }

        // "Rotar" stays continuously active even when hovering text, HUD or buttons (only pauses during live drag of viewport/sphere)
        if self.auto_rotate && !view_dragging && !sphere_dragging {
            self.rotation = self.rotation * Quat::from_rotation_y(0.012);
            ui.ctx().request_repaint();
        }

        if response.hovered() && self.ragdoll_drag_bone.is_none() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll.abs() > 0.01 {
                let factor = (1.0 - scroll * 0.0015).clamp(0.7, 1.4);
                self.distance = (self.distance * factor).clamp(0.25, 16384.0);
                self.distance_scale = (self.distance / 128.0).max(0.02);
            }
        }

        if !ui.ctx().wants_keyboard_input()
            && !ui.input(|i| i.modifiers.ctrl || i.modifiers.command || i.modifiers.alt)
        {
            let dt = ui.input(|i| i.stable_dt).clamp(0.001, 0.05);
            let mult = if ui.input(|i| i.modifiers.shift) { 2.5 } else { 1.0 };
            let speed = (self.distance * 1.4).clamp(16.0, 2400.0) * dt * mult * speed_mult;
            let fwd = -(self.rotation.conjugate() * Vec3::Z);
            let right = self.rotation.conjugate() * Vec3::X;
            let up = self.rotation.conjugate() * Vec3::Y;
            let mut moved = Vec3::ZERO;
            ui.input(|i| {
                if i.key_down(egui::Key::W) {
                    moved += fwd * speed;
                }
                if i.key_down(egui::Key::S) {
                    moved -= fwd * speed;
                }
                if i.key_down(egui::Key::D) {
                    moved += right * speed;
                }
                if i.key_down(egui::Key::A) {
                    moved -= right * speed;
                }
                if i.key_down(egui::Key::E) {
                    moved += up * speed;
                }
                if i.key_down(egui::Key::Q) {
                    moved -= up * speed;
                }
            });
            if moved.length_squared() > 0.0 {
                self.target += moved;
                ui.ctx().request_repaint();
            }
        }

        let Some(render_state) = frame.wgpu_render_state() else {
            return;
        };

        let gpu_arc = self
            .gpu
            .get_or_insert_with(|| {
                Arc::new(std::sync::Mutex::new(MdlGpuState::new(
                    &render_state.device,
                    &render_state.queue,
                )))
            })
            .clone();

        let upload_dirty = std::mem::take(&mut self.gpu_dirty);
        let mut skel_dirty = std::mem::take(&mut self.skeleton_dirty);
        let Some(ref model) = self.model else {
            return;
        };

        // Music playback synchronization for active dance animation
        let desired_music = if !self.music_muted {
            self.anim_mode.map(|(k, _)| k)
        } else {
            None
        };
        if desired_music != self.active_music_track {
            match desired_music {
                Some(k) => self.music_player.play_dance(k),
                None => self.music_player.stop(),
            }
            self.active_music_track = desired_music;
        }

        // Evaluate active animation: Community Dance (1..12) or Native Source Game Sequence
        let mut active_custom_pack: Option<Arc<LoadedAnimPack>> = None;
        let source_anim_sample = if let Some((a_idx, var_idx)) = self.anim_mode {
            if has_biped {
                if let Some(pack_d) = load_embedded_dance_pack(a_idx) {
                    let (_, cands, _) = dance_anim_meta(a_idx);
                    let mut vars = pack_d.lib.find_anim_variants(cands);
                    if vars.is_empty() {
                        vars = pack_d.lib.playable_anims().into_iter().map(|(i, _)| i).collect();
                    }
                    if let Some(&seq_idx) = vars.get(var_idx).or_else(|| vars.first()) {
                        self.anim_time += dt;
                        skel_dirty = true;
                        ui.ctx().request_repaint();
                        active_custom_pack = Some(pack_d.clone());
                        pack_d
                            .lib
                            .sample(seq_idx, &pack_d.mdl_bytes, &pack_d.ani_bytes, self.anim_time)
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else {
                None
            }
        } else if let Some(seq_idx) = self.selected_native_seq {
            let offset = if self.own_anim_pack.is_some() { 1usize } else { 0usize };
            let pack_n = if self.own_anim_pack.is_some() && self.selected_native_lib == 0 {
                self.own_anim_pack.clone()
            } else {
                let disk_idx = self.selected_native_lib.saturating_sub(offset);
                self.native_sources
                    .get(disk_idx)
                    .and_then(|e| load_native_anim_pack(e))
            };
            if let Some(pack_n) = pack_n {
                if self.native_anim_playing {
                    self.anim_time += dt * self.native_anim_speed.clamp(0.1, 3.0);
                    skel_dirty = true;
                    ui.ctx().request_repaint();
                }
                active_custom_pack = Some(pack_n.clone());
                let (sampled, events, cycle) = pack_n.lib.sample_with_pose(
                    seq_idx,
                    &pack_n.mdl_bytes,
                    &pack_n.ani_bytes,
                    self.anim_time,
                    &self.native_pose_vals,
                );
                self.native_events = events;
                self.native_anim_cycle = cycle;
                sampled
            } else {
                self.native_events.clear();
                None
            }
        } else {
            self.native_events.clear();
            None
        };
        let anim_pose: Option<(Vec<[[f32; 3]; 3]>, Vec3)> = None;

        // Step character floor ragdoll ("trapo de muñeco") when engaged by click (classic TCCEdit-Windows-x64)
        let ragdoll_floor_active = if has_biped && self.shake_model_mode && self.ragdoll_engaged {
            if let Some(ref mut sim) = self.ragdoll_sim {
                let grabbed = self.ragdoll_drag_bone.zip(self.ragdoll_drag_target);
                sim.step(dt, grabbed, &model.bones);
                skel_dirty = true;
                if grabbed.is_some() || sim.is_moving() {
                    ui.ctx().request_repaint();
                }
                true
            } else {
                false
            }
        } else {
            false
        };

        // Full MDL v49 140-byte Jigglebone solver (depth-sorted hierarchy, yaw/pitch bounce & friction, BASE_SPRING & BOING)
        let lin_acc = ((self.model_vel - prev_model_vel) / dt).clamp_length_max(1400.0);
        let _ = (prev_pinch_vel, hull_min);
        let jiggle_active = step_jiggle_bones_v49(
            &model.bones,
            lin_acc,
            dt,
            &self.posed_bone_axes_yup,
            &mut self.jiggle_angles,
            &mut self.jiggle_vels,
            &mut self.jiggle_base_offsets,
            &mut self.jiggle_base_vels,
            &mut self.jiggle_boing_phase,
        );

        let mut ragdoll_active = false;
        let ragdoll_drive_on = !ragdoll_floor_active
            && (self.shake_model_mode
                || lin_acc.length_squared() > 1.0
                || self.model_vel.length_squared() > 0.1
                || self.model_offset.length_squared() > 0.01);
        if !ragdoll_floor_active
            && self.ragdoll_angles.len() == model.bones.len()
            && self.ragdoll_vels.len() == model.bones.len()
            && self.ragdoll_meta.len() == model.bones.len()
        {
            for bi in 0..model.bones.len() {
                let meta = self.ragdoll_meta[bi];
                let ang = Vec3::from_array(self.ragdoll_angles[bi]);
                let vel = Vec3::from_array(self.ragdoll_vels[bi]);
                if !ragdoll_drive_on && ang.length_squared() < 0.005 && vel.length_squared() < 0.02 {
                    self.ragdoll_angles[bi] = [0.0; 3];
                    self.ragdoll_vels[bi] = [0.0; 3];
                    continue;
                }
                let droop = if dragging_model {
                    meta.gravity_droop * 5.5
                } else {
                    Vec3::ZERO
                };
                let vert_whip = lin_acc.y * meta.gain * 0.35;
                let twist_whip = (lin_acc.x - lin_acc.z) * meta.gain * 0.25;
                let drive = Vec3::new(
                    lin_acc.z * meta.gain - vert_whip,
                    twist_whip,
                    -lin_acc.x * meta.gain,
                ) + droop;

                let acc = drive * 16.5 - ang * meta.stiffness - vel * meta.damping;
                let new_vel = vel + acc * dt;
                let new_ang = (ang + new_vel * dt).clamp(Vec3::splat(-meta.max_deg), Vec3::splat(meta.max_deg));
                self.ragdoll_vels[bi] = new_vel.to_array();
                self.ragdoll_angles[bi] = new_ang.to_array();
                if new_ang.length_squared() > 0.005 || new_vel.length_squared() > 0.04 {
                    ragdoll_active = true;
                }
            }
        }
        // Compute dynamic free-physics motion for non-official / unmapped bones (pigtails, hair, skirts, capes)
        let mut free_phys_active = false;
        let anim_advancing = self.anim_mode.is_some()
            || (self.selected_native_seq.is_some() && self.native_anim_playing);
        if self.free_bone_physics
            && self.free_bone_angles.len() == model.bones.len()
            && self.free_bone_vels.len() == model.bones.len()
        {
            if let (Some(_), Some(ref anim_pack)) = (&source_anim_sample, &active_custom_pack) {
                let unmapped = model.unmapped_anim_bones(&anim_pack.lib);
                let bone_cnt = model.bones.len();
                if self.prev_bone_world_pos.len() != bone_cnt {
                    self.prev_bone_world_pos = self.posed_bones_yup.clone();
                    self.prev_bone_world_vel = vec![[0.0; 3]; bone_cnt];
                    self.prev_bone_world_valid = false;
                }

                let mut next_vels = self.prev_bone_world_vel.clone();
                if self.prev_bone_world_valid && self.posed_bones_yup.len() == bone_cnt && anim_advancing {
                    // Build child lookup to determine actual visual direction of each free bone
                    let mut first_child: Vec<Option<usize>> = vec![None; bone_cnt];
                    for (ci, b) in model.bones.iter().enumerate() {
                        if b.parent >= 0 && (b.parent as usize) < bone_cnt {
                            let pi = b.parent as usize;
                            if first_child[pi].is_none() {
                                first_child[pi] = Some(ci);
                            }
                        }
                    }

                    // Reference center (pelvis/head) for radial lift during jumps/drops on hanging hair
                    let center_pos = self
                        .posed_bones_yup
                        .first()
                        .copied()
                        .map(Vec3::from_array)
                        .unwrap_or(Vec3::ZERO);

                    for bi in 0..bone_cnt {
                        if !unmapped.get(bi).copied().unwrap_or(false) {
                            continue;
                        }
                        let anchor = {
                            let p = model.bones[bi].parent;
                            if p >= 0 && (p as usize) < bone_cnt {
                                p as usize
                            } else {
                                bi
                            }
                        };
                        let cur_p = Vec3::from_array(self.posed_bones_yup[anchor]);
                        let prev_p = Vec3::from_array(self.prev_bone_world_pos[anchor]);
                        let delta_p = cur_p - prev_p;
                        // Guard against loop wrap teleport jumps
                        let (vel, acc) = if delta_p.length() > 14.0 {
                            (Vec3::ZERO, Vec3::ZERO)
                        } else {
                            let raw_v = (delta_p / dt).clamp_length_max(280.0);
                            let pv = Vec3::from_array(self.prev_bone_world_vel[anchor]);
                            let smoothed_v = pv.lerp(raw_v, (dt * 18.0).clamp(0.15, 0.85));
                            let raw_a = ((smoothed_v - pv) / dt).clamp_length_max(1200.0);
                            next_vels[anchor] = smoothed_v.to_array();
                            (smoothed_v, raw_a)
                        };

                        // Drag + inertia + jump/drop radial flare for hair/pigtails
                        let my_p = Vec3::from_array(self.posed_bones_yup[bi]);
                        let radial_out = Vec3::new(my_p.x - center_pos.x, 0.0, my_p.z - center_pos.z)
                            .normalize_or(Vec3::Z);
                        let vert_push = (-vel.y * 0.65 - acc.y * 0.09).clamp(-110.0, 110.0);
                        let force_world = (-vel * 1.45 - acc * 0.14) + radial_out * vert_push;

                        let bone_dir = if let Some(ci) = first_child[bi] {
                            (Vec3::from_array(self.posed_bones_yup[ci]) - my_p).normalize_or(Vec3::NEG_Y)
                        } else {
                            (my_p - cur_p).normalize_or(Vec3::NEG_Y)
                        };
                        let torque_world = bone_dir.cross(force_world);
                        let axes = self
                            .posed_bone_axes_yup
                            .get(bi)
                            .copied()
                            .unwrap_or([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
                        let ax_x = Vec3::from_array(axes[0]);
                        let ax_y = Vec3::from_array(axes[1]);
                        let ax_z = Vec3::from_array(axes[2]);
                        let target_deg = Vec3::new(
                            torque_world.dot(ax_x),
                            torque_world.dot(ax_y),
                            torque_world.dot(ax_z),
                        ) * 0.34;

                        let cur_ang = Vec3::from_array(self.free_bone_angles[bi]);
                        let cur_vel = Vec3::from_array(self.free_bone_vels[bi]);
                        let stiffness = 36.0;
                        let damping = 5.8;
                        let spring_a = (target_deg - cur_ang) * stiffness - cur_vel * damping;
                        let new_vel = cur_vel + spring_a * dt;
                        let new_ang = (cur_ang + new_vel * dt).clamp(Vec3::splat(-42.0), Vec3::splat(42.0));
                        self.free_bone_vels[bi] = new_vel.to_array();
                        self.free_bone_angles[bi] = new_ang.to_array();
                        if new_ang.length_squared() > 0.01 || new_vel.length_squared() > 0.04 {
                            free_phys_active = true;
                        }
                    }
                    self.prev_bone_world_vel = next_vels;
                } else {
                    // Decay smoothly to rest pose when animation is paused
                    for bi in 0..bone_cnt {
                        if !unmapped.get(bi).copied().unwrap_or(false) {
                            continue;
                        }
                        let cur_ang = Vec3::from_array(self.free_bone_angles[bi]);
                        let cur_vel = Vec3::from_array(self.free_bone_vels[bi]);
                        if cur_ang.length_squared() > 0.01 || cur_vel.length_squared() > 0.02 {
                            let spring_a = -cur_ang * 40.0 - cur_vel * 7.5;
                            let new_vel = cur_vel + spring_a * dt;
                            let new_ang = (cur_ang + new_vel * dt).clamp(Vec3::splat(-42.0), Vec3::splat(42.0));
                            self.free_bone_vels[bi] = new_vel.to_array();
                            self.free_bone_angles[bi] = new_ang.to_array();
                            free_phys_active = true;
                        }
                    }
                }
            } else {
                self.prev_bone_world_valid = false;
                for bi in 0..model.bones.len() {
                    let cur_ang = Vec3::from_array(self.free_bone_angles[bi]);
                    if cur_ang.length_squared() > 0.01 {
                        self.free_bone_angles[bi] = (cur_ang * 0.85).to_array();
                        self.free_bone_vels[bi] = [0.0; 3];
                        free_phys_active = true;
                    }
                }
            }
        } else {
            self.prev_bone_world_valid = false;
        }

        if jiggle_active || ragdoll_active || free_phys_active {
            skel_dirty = true;
            ui.ctx().request_repaint();
        }

        // Advance Faceposer speech timeline, eye state / auto-blink & smooth controller weights
        let mut face_active_dirty = std::mem::take(&mut self.face_dirty);
        if model.has_faceposer() {
            if self.face_controllers.len() != model.flex_controllers.len() {
                self.face_controllers = vec![0.0; model.flex_controllers.len()];
                face_active_dirty = true;
            }
            let blink_phase = if self.auto_blink && self.eyes_mode == EyesMode::Open {
                self.face_blink_timer += dt;
                self.face_blink_timer % 3.6
            } else {
                99.0
            };
            let blink_val = if blink_phase < 0.14 {
                (blink_phase / 0.14 * std::f32::consts::PI).sin().max(0.0) * 0.95
            } else {
                0.0
            };
            let active_viseme = if self.face_speech_playing {
                self.face_speech_time += dt;
                match sample_speech_viseme(&self.face_speech_frames, self.face_speech_time) {
                    Some(v) => {
                        ui.ctx().request_repaint();
                        Some(v)
                    }
                    None => {
                        self.face_speech_playing = false;
                        self.face_wav_playing = false;
                        face_active_dirty = true;
                        None
                    }
                }
            } else {
                None
            };
            let active_expr = self.face_expressions.get(self.face_expression_idx);
            let mut target_fc = build_face_targets(model, active_expr, active_viseme, self.eyes_mode, blink_val);
            apply_bone_flex_drivers(model, &self.bone_rot_deg, &mut target_fc);
            let alpha = 1.0 - (-16.0 * dt).exp();
            for (cur, &tgt) in self.face_controllers.iter_mut().zip(target_fc.iter()) {
                let d = tgt - *cur;
                if d.abs() > 0.002 {
                    *cur += d * alpha;
                    face_active_dirty = true;
                } else if *cur != tgt {
                    *cur = tgt;
                    face_active_dirty = true;
                }
            }
            if blink_phase < 0.18 || self.face_speech_playing || self.face_wav_playing || face_active_dirty {
                skel_dirty = true;
                ui.ctx().request_repaint();
            }
        }

        let cam_pos_yup = self.target + self.rotation.conjugate() * Vec3::new(0.0, 0.0, self.distance);
        let has_eyeballs = !model.eyeballs.is_empty() || self.eye_mat_mask.iter().any(|&b| b);
        let eye_dirty = has_eyeballs
            && (upload_dirty
                || self.last_eye_cam_pos == Vec3::splat(f32::MAX)
                || (self.eye_track_camera && (cam_pos_yup - self.last_eye_cam_pos).length_squared() > 1e-4));

        let use_stage_backdrop = !self.light_test_mode
            && self.backdrop == BackdropColor::Theme
            && self.sfm_env != InGameEnvPreset::StudioTcc;
        let is_studio_backdrop = !self.light_test_mode && self.backdrop == BackdropColor::Studio;

        let clear_bg = if self.light_test_mode {
            Color32::BLACK
        } else if let Some(pure) = self.backdrop.pure_color() {
            pure
        } else if use_stage_backdrop {
            let c = env_atmosphere(self.sfm_env).5;
            Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 0)
        } else if is_studio_backdrop {
            Color32::from_rgba_unmultiplied(24, 26, 32, 0)
        } else {
            crate::theme::STUDIO_GRAY_BG
        };

        let tex_id = {
            let mut gpu = gpu_arc.lock().unwrap();
            if upload_dirty {
                upload_model_to_gpu(&render_state.device, &render_state.queue, &mut gpu, model, &self.resolved_textures);
            }
            if skel_dirty || upload_dirty || eye_dirty {
                let mut combined_rot = self.bone_rot_deg.clone();
                if jiggle_active && combined_rot.len() == self.jiggle_angles.len() {
                    for (bi, j) in self.jiggle_angles.iter().enumerate() {
                        combined_rot[bi][0] += j[1];
                        combined_rot[bi][1] += j[0] * 0.25;
                        combined_rot[bi][2] += j[0];
                    }
                }
                if self.free_bone_physics && combined_rot.len() == self.free_bone_angles.len() {
                    for (bi, f) in self.free_bone_angles.iter().enumerate() {
                        combined_rot[bi][0] += f[0];
                        combined_rot[bi][1] += f[1];
                        combined_rot[bi][2] += f[2];
                    }
                }
                let mut composed_world_mats: Option<Vec<[[f32; 3]; 3]>> = None;
                let mut bob_offset = Vec3::ZERO;
                if let Some((mats, bob)) = anim_pose {
                    bob_offset = bob;
                    if ragdoll_active {
                        let mut blended = mats;
                        for (bi, m) in blended.iter_mut().enumerate() {
                            if let Some(ra) = self.ragdoll_angles.get(bi) {
                                let rq = Quat::from_euler(
                                    glam::EulerRot::XYZ,
                                    ra[0].to_radians(),
                                    ra[1].to_radians(),
                                    ra[2].to_radians(),
                                );
                                let aq = Quat::from_mat3(&Mat3::from_cols_array_2d(m).transpose());
                                *m = Mat3::from_quat(rq * aq).transpose().to_cols_array_2d();
                            }
                        }
                        composed_world_mats = Some(blended);
                    } else {
                        composed_world_mats = Some(mats);
                    }
                } else if ragdoll_active {
                    let mats: Vec<[[f32; 3]; 3]> = self
                        .ragdoll_angles
                        .iter()
                        .map(|ra| {
                            let rq = Quat::from_euler(
                                glam::EulerRot::XYZ,
                                ra[0].to_radians(),
                                ra[1].to_radians(),
                                ra[2].to_radians(),
                            );
                            Mat3::from_quat(rq).transpose().to_cols_array_2d()
                        })
                        .collect();
                    composed_world_mats = Some(mats);
                }

                let total_offset = self.model_offset + bob_offset;
                let eff_yaw_offset = self.anim_yaw_offset;
                let flex_deltas_src = if model.has_faceposer()
                    && self.face_controllers.iter().any(|&v| v.abs() > 1e-4)
                {
                    Some(model.compute_flex_deltas_src(&self.face_controllers))
                } else {
                    None
                };
                if !model.bones.is_empty() {
                    let (mut posed_verts, posed_bones, posed_axes) = if ragdoll_floor_active {
                        if let Some(ref sim) = self.ragdoll_sim {
                            model.pose_from_bone_world_mats_flex(
                                &sim.world_mats_yup(&model.bones),
                                flex_deltas_src.as_deref(),
                            )
                        } else {
                            model.pose_vertices_full_flex(
                                &combined_rot,
                                composed_world_mats.as_deref(),
                                total_offset.to_array(),
                                flex_deltas_src.as_deref(),
                            )
                        }
                    } else if let (Some(ref sample_bones), Some(ref anim_pack)) =
                        (&source_anim_sample, active_custom_pack)
                    {
                        model.pose_with_source_anim_yaw_flex(
                            &anim_pack.lib,
                            sample_bones,
                            &combined_rot,
                            composed_world_mats.as_deref(),
                            total_offset.to_array(),
                            eff_yaw_offset,
                            flex_deltas_src.as_deref(),
                        )
                    } else {
                        model.pose_vertices_full_flex(
                            &combined_rot,
                            composed_world_mats.as_deref(),
                            total_offset.to_array(),
                            flex_deltas_src.as_deref(),
                        )
                    };
                    if has_eyeballs {
                        model.apply_eyeball_gaze_mode(
                            &mut posed_verts,
                            &posed_bones,
                            &posed_axes,
                            cam_pos_yup.to_array(),
                            &self.eye_mat_mask,
                            self.eye_track_camera,
                        );
                        self.last_eye_cam_pos = cam_pos_yup;
                    }
                    self.posed_bones_yup = posed_bones;
                    self.posed_bone_axes_yup = posed_axes;
                    if source_anim_sample.is_some() {
                        self.prev_bone_world_pos = self.posed_bones_yup.clone();
                        self.prev_bone_world_valid = true;
                    }
                    update_posed_vertices_on_gpu(&render_state.queue, &mut gpu, &posed_verts);
                } else if has_eyeballs
                    || flex_deltas_src.is_some()
                    || total_offset.length_squared() > 1e-6
                    || upload_dirty
                {
                    let mut shifted: Vec<vpkedit_core::mdl::MdlVertex> = model
                        .vertices
                        .iter()
                        .enumerate()
                        .map(|(vi, v)| {
                            let (dp, _) = flex_deltas_src
                                .as_ref()
                                .and_then(|s| s.get(vi).copied())
                                .unwrap_or(([0.0; 3], [0.0; 3]));
                            let mut nv = *v;
                            nv.pos[0] += dp[0] + total_offset.x;
                            nv.pos[1] += dp[2] + total_offset.y;
                            nv.pos[2] += -dp[1] + total_offset.z;
                            nv
                        })
                        .collect();
                    if has_eyeballs {
                        model.apply_eyeball_gaze_mode(
                            &mut shifted,
                            &[],
                            &[],
                            cam_pos_yup.to_array(),
                            &self.eye_mat_mask,
                            self.eye_track_camera,
                        );
                        self.last_eye_cam_pos = cam_pos_yup;
                    }
                    update_posed_vertices_on_gpu(&render_state.queue, &mut gpu, &shifted);
                }
            }
            let cur_variant = self.model_variants.get(self.active_variant);
            let var_subs: Vec<usize> = if let Some(ref custom) = self.custom_submodels {
                custom.clone()
            } else {
                cur_variant
                    .map(|v| v.active_submodels.clone())
                    .unwrap_or_default()
            };
            let var_frames: Vec<usize> = cur_variant
                .map(|v| v.tex_frames.clone())
                .unwrap_or_default();
            let var_colors: Vec<[f32; 3]> = cur_variant
                .map(|v| v.tex_colors.clone())
                .unwrap_or_default();
            let mut renderer = render_state.renderer.write();
            let id = gpu.ensure_target(&render_state.device, &mut renderer, vp_w, vp_h);
            let sfm_render_env = SfmSceneRenderEnv {
                preset: self.sfm_env,
                lights: &self.sfm_lights,
                active: sfm_multi_lights_on,
                draw_stage_floor: self.sfm_env != InGameEnvPreset::StudioTcc && self.backdrop == BackdropColor::Theme,
                draw_studio_shadow: is_studio_backdrop,
                studio_floor: self.studio_floor,
                white_light_yup: if self.light_test_mode { Some(self.light_pos_yup) } else { None },
                fog_enabled: false,
                variant_submodels: &var_subs,
                variant_tex_frames: &var_frames,
                variant_tex_colors: &var_colors,
            };
            render_model_pass_sfm(
                &render_state.device,
                &render_state.queue,
                &mut gpu,
                model,
                self.skin,
                self.shading_mode,
                self.backface_culling,
                self.show_grid,
                self.clay_missing_tex,
                self.fov,
                self.target,
                self.distance,
                self.rotation,
                dark,
                clear_bg,
                &sfm_render_env,
            );
            id
        };

        let vp_painter = ui.painter_at(rect);
        vp_painter.rect_filled(rect, CornerRadius::ZERO, clear_bg);
        if is_studio_backdrop {
            draw_studio_vignette_backdrop(&vp_painter, rect);
        } else if use_stage_backdrop {
            draw_stage_backdrop(&vp_painter, rect, self.sfm_env);
        }
        vp_painter.image(
            tex_id,
            rect,
            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
        if !*fullscreen {
            vp_painter.rect_stroke(
                rect,
                CornerRadius::same(4),
                Stroke::new(1.0_f32, border_color(dark)),
                egui::StrokeKind::Inside,
            );
        }

        let hud_bg = if dark {
            Color32::from_rgba_unmultiplied(20, 22, 26, 210)
        } else {
            Color32::from_rgba_unmultiplied(244, 246, 248, 220)
        };
        if show_overlay {
            // Telemetry HUD & Controls hint
            let tri_count: usize = model.meshes.iter().map(|m| m.indices.len() / 3).sum();
            let hud_text = format!(
                "MDL v{}  |  {} {}  |  {} {}  |  {} {}  |  VMT {}/{}",
                model.mdl_version,
                model.vertices.len(),
                s.mdl_vertices,
                tri_count,
                s.mdl_triangles,
                model.meshes.len(),
                s.mdl_meshes,
                self.found_vmt_paths.len(),
                model.material_names.len()
            );
            let hud_rect = egui::Rect::from_min_size(
                egui::pos2(rect.left() + 10.0, rect.top() + 10.0),
                Vec2::new((hud_text.len() as f32 * 7.2 + 20.0).min(rect.width() - 20.0), 26.0),
            );
            vp_painter.rect_filled(hud_rect, CornerRadius::same(4), hud_bg);
            vp_painter.rect_stroke(
                hud_rect,
                CornerRadius::same(4),
                Stroke::new(1.0_f32, border_color(dark)),
                egui::StrokeKind::Inside,
            );
            vp_painter.text(
                egui::pos2(hud_rect.left() + 10.0, hud_rect.center().y),
                egui::Align2::LEFT_CENTER,
                hud_text,
                egui::FontId::monospace(11.5),
                cool_color(dark),
            );

            if self.model_variants.len() > 1 {
                let var_x = (hud_rect.right() + 8.0).min(rect.right() - 180.0);
                let var_max_w = (rect.right() - 108.0 - var_x).max(96.0);
                egui::Area::new(ui.id().with("mdl_variant_selector_area"))
                    .fixed_pos(egui::pos2(var_x, hud_rect.top()))
                    .order(egui::Order::Middle)
                    .show(ui.ctx(), |ui| {
                        egui::Frame::NONE
                            .fill(hud_bg)
                            .stroke(Stroke::new(1.0_f32, border_color(dark)))
                            .corner_radius(CornerRadius::same(4))
                            .inner_margin(egui::Margin::symmetric(8, 3))
                            .show(ui, |ui| {
                                ui.set_max_width(var_max_w);
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    ui.label(
                                        egui::RichText::new(s.mdl_variants)
                                            .size(11.5)
                                            .strong()
                                            .color(text_primary(dark)),
                                    );
                                    for (vi, variant) in self.model_variants.iter().enumerate() {
                                        let active = self.active_variant == vi;
                                        let btn_fill = if active {
                                            HL_ACCENT
                                        } else if dark {
                                            Color32::from_rgb(36, 40, 48)
                                        } else {
                                            Color32::from_rgb(225, 229, 236)
                                        };
                                        let btn_fg = if active {
                                            Color32::from_rgb(16, 18, 22)
                                        } else {
                                            text_primary(dark)
                                        };
                                        let btn = egui::Button::new(
                                            egui::RichText::new(format!("{}", vi + 1))
                                                .size(11.5)
                                                .strong()
                                                .color(btn_fg),
                                        )
                                        .fill(btn_fill)
                                        .corner_radius(CornerRadius::same(3))
                                        .min_size(Vec2::new(22.0, 18.0));
                                        if ui.add(btn).on_hover_text(&variant.label).clicked() {
                                            self.active_variant = vi;
                                            self.custom_submodels = None;
                                        }
                                    }
                                });
                            });
                    });
            }

            let hint_str = if *fullscreen { s.fullscreen_hud } else { s.mdl_controls_hint };
            let hint_rect = egui::Rect::from_min_size(
                egui::pos2(rect.left() + 10.0, rect.bottom() - 32.0),
                Vec2::new((hint_str.len() as f32 * 6.4 + 18.0).min(rect.width() - 62.0), 22.0),
            );
            vp_painter.rect_filled(hint_rect, CornerRadius::same(4), hud_bg);
            vp_painter.text(
                egui::pos2(hint_rect.left() + 9.0, hint_rect.center().y),
                egui::Align2::LEFT_CENTER,
                hint_str,
                egui::FontId::proportional(11.0),
                text_muted(dark),
            );

            if model.vertices.is_empty() || model.meshes.is_empty() {
                let notice_rect = egui::Rect::from_center_size(rect.center(), Vec2::new(420.0_f32.min(rect.width() - 40.0), 54.0));
                vp_painter.rect_filled(notice_rect, CornerRadius::same(4), hud_bg);
                vp_painter.rect_stroke(
                    notice_rect,
                    CornerRadius::same(4),
                    Stroke::new(1.0_f32, HL_ACCENT),
                    egui::StrokeKind::Inside,
                );
                vp_painter.text(
                    notice_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    s.mdl_empty_mesh_notice,
                    egui::FontId::proportional(13.0),
                    text_primary(dark),
                );
            }
        }

        // Draw & handle Blender-style 3D axis gizmo + "Centrar" + "Sacudir modelo 3D" + "Mover esqueleto"
        if let (Some(ref g), Some(ref cbtn), Some(ref mbtn), Some(ref sbtn)) = (
            gizmo_resp,
            center_btn_resp,
            shake_model_btn_resp,
            skel_btn_resp,
        ) {
            if let Some(new_rot) = draw_nav_gizmo(
                &vp_painter,
                ui,
                gizmo_rect,
                g,
                self.rotation,
                dark,
                hud_bg,
            ) {
                self.rotation = new_rot;
                self.angular_speed = 0.0;
            }
            if draw_gizmo_center_button(&vp_painter, center_btn_rect, cbtn, s.mdl_reset_cam, dark) {
                let min_v = Vec3::from_array(hull_min);
                let max_v = Vec3::from_array(hull_max);
                let midpoint = (min_v + max_v) * 0.5;
                let mut radius = (max_v - midpoint).length();
                if !radius.is_finite() || radius < 0.5 {
                    radius = 24.0;
                }
                let fov_rad = self.fov.to_radians();
                self.target = midpoint;
                self.distance = (radius / (fov_rad * 0.5).tan()).max(2.0);
                self.distance_scale = (self.distance / 128.0).max(0.05);
                self.angular_speed = 0.0;
                let z_proj = (self.rotation * Vec3::Z).z;
                if z_proj > 0.75 {
                    self.rotation = Quat::IDENTITY;
                } else if z_proj < -0.75 {
                    self.rotation = Quat::from_rotation_y(std::f32::consts::PI);
                }
            }
            if paint_skeleton_toggle_button(
                &vp_painter,
                shake_model_btn_rect,
                mbtn,
                s.shake_model_btn,
                self.shake_model_mode,
                true,
                dark,
            ) {
                self.shake_model_mode = !self.shake_model_mode;
                self.ragdoll_engaged = false;
                self.bone_drag_axis = None;
                self.ragdoll_drag_bone = None;
                self.ragdoll_drag_target = None;
                if !self.shake_model_mode {
                    self.ragdoll_sim = None;
                    self.skeleton_dirty = true;
                } else {
                    self.anim_mode = None;
                    self.music_player.stop();
                    self.active_music_track = None;
                }
            }
            if paint_skeleton_toggle_button(
                &vp_painter,
                skel_btn_rect,
                sbtn,
                s.move_skeleton,
                self.skeleton_mode,
                has_bones,
                dark,
            ) && has_bones
            {
                self.skeleton_mode = !self.skeleton_mode;
                if !self.skeleton_mode {
                    self.bone_drag_axis = None;
                }
            }
        }

        // Right-side vertical square stack: Música -> Luz/Foco -> Rotar -> Ampliar/Ojo (bottom)
        if let Some(ref musbtn) = music_btn_resp {
            if paint_music_icon_button(&vp_painter, music_btn_rect, musbtn, self.music_muted, dark) {
                self.music_muted = !self.music_muted;
                if self.music_muted {
                    self.music_player.stop();
                    self.active_music_track = None;
                }
                ui.ctx().request_repaint();
            }
        }
        if let Some(ref lbtn) = light_btn_resp {
            let lights_on = self.show_lights_panel || self.custom_lights_enabled;
            if paint_light_icon_button(&vp_painter, light_btn_rect, lbtn, lights_on, dark) {
                if lights_on {
                    self.show_lights_panel = false;
                    self.custom_lights_enabled = false;
                } else {
                    self.show_lights_panel = true;
                    self.custom_lights_enabled = true;
                }
                self.light_test_mode = false;
                self.light_drag_axis = None;
                ui.ctx().request_repaint();
            }
        }
        if let Some(ref rbtn) = rot_btn_resp {
            if paint_rotate_icon_button(ui.ctx(), &vp_painter, rot_btn_rect, rbtn, self.auto_rotate, dark) {
                self.auto_rotate = !self.auto_rotate;
            }
        }

        // Draggable light orbs + Red/Green/Blue X/Y/Z axis lines (supports BOTH dark white-light test and SFM Engine lights)
        if show_overlay && (self.light_test_mode || sfm_multi_lights_on) {
            if self.light_test_mode {
                if let Some(l_sp) = project_world_to_rect(self.light_pos_yup, rect, self.fov, self.target, self.distance, self.rotation) {
                    if let Some(t_sp) = project_world_to_rect(self.target, rect, self.fov, self.target, self.distance, self.rotation) {
                        vp_painter.line_segment([l_sp, t_sp], Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 235, 55)));
                    }
                    let axis_len = (self.distance * 0.14).clamp(6.0, 48.0);
                    let axis_defs = [
                        (0usize, "X", Vec3::X, Color32::from_rgb(245, 76, 76)),
                        (1usize, "Y", Vec3::Y, Color32::from_rgb(76, 224, 118)),
                        (2usize, "Z", Vec3::Z, Color32::from_rgb(80, 158, 255)),
                    ];
                    for (ax, lbl, dir, col) in axis_defs {
                        if let Some(p_tip) = project_world_to_rect(self.light_pos_yup + dir * axis_len, rect, self.fov, self.target, self.distance, self.rotation) {
                            let active_ax = self.light_drag_axis == Some(ax);
                            vp_painter.line_segment([l_sp, p_tip], Stroke::new(if active_ax { 3.2_f32 } else { 2.2_f32 }, col));
                            vp_painter.circle_filled(p_tip, if active_ax { 5.2 } else { 4.0 }, col);
                            vp_painter.text(p_tip + egui::vec2(6.0, -5.0), egui::Align2::LEFT_CENTER, lbl, egui::FontId::monospace(10.5), col);
                        }
                    }
                    let center_active = self.light_drag_axis == Some(3);
                    vp_painter.circle_filled(l_sp, 14.0, Color32::from_rgba_unmultiplied(255, 255, 240, if center_active { 75 } else { 40 }));
                    vp_painter.circle_filled(l_sp, 6.2, Color32::from_rgb(255, 255, 245));
                    vp_painter.circle_stroke(l_sp, 8.5, Stroke::new(1.8_f32, if center_active { HL_ACCENT } else { Color32::WHITE }));
                }
            } else {
                let model_mid = (Vec3::from_array(hull_min) + Vec3::from_array(hull_max)) * 0.5;
                let axis_len = (self.distance * 0.13).clamp(6.0, 44.0);
                for (li, l) in self.sfm_lights.iter().enumerate() {
                    if !l.enabled {
                        continue;
                    }
                    let Some(l_sp) = project_world_to_rect(l.pos_yup, rect, self.fov, self.target, self.distance, self.rotation) else { continue };
                    let lcol = Color32::from_rgb(l.color[0], l.color[1], l.color[2]);
                    let is_sel = li == self.selected_light;
                    if l.kind != SfmLightKind::Point {
                        let aim_world = model_mid + l.aim_offset_yup;
                        if let Some(a_sp) = project_world_to_rect(aim_world, rect, self.fov, self.target, self.distance, self.rotation) {
                            vp_painter.line_segment(
                                [l_sp, a_sp],
                                Stroke::new(if is_sel { 1.4_f32 } else { 0.9_f32 }, Color32::from_rgba_unmultiplied(lcol.r(), lcol.g(), lcol.b(), if is_sel { 145 } else { 65 })),
                            );
                        }
                    }
                    if is_sel {
                        for (ax, lbl, dir, col) in [
                            (0usize, "X", Vec3::X, Color32::from_rgb(245, 76, 76)),
                            (1usize, "Y", Vec3::Y, Color32::from_rgb(76, 224, 118)),
                            (2usize, "Z", Vec3::Z, Color32::from_rgb(80, 158, 255)),
                        ] {
                            if let Some(p_tip) = project_world_to_rect(l.pos_yup + dir * axis_len, rect, self.fov, self.target, self.distance, self.rotation) {
                                let active_ax = self.light_drag_axis == Some(ax);
                                vp_painter.line_segment([l_sp, p_tip], Stroke::new(if active_ax { 3.2_f32 } else { 2.2_f32 }, col));
                                vp_painter.circle_filled(p_tip, if active_ax { 5.0 } else { 3.8 }, col);
                                vp_painter.text(p_tip + egui::vec2(6.0, -5.0), egui::Align2::LEFT_CENTER, lbl, egui::FontId::monospace(10.0), col);
                            }
                        }
                    }
                    vp_painter.circle_filled(l_sp, if is_sel { 13.0 } else { 9.0 }, Color32::from_rgba_unmultiplied(lcol.r(), lcol.g(), lcol.b(), 45));
                    vp_painter.circle_filled(l_sp, if is_sel { 6.2 } else { 4.8 }, lcol);
                    vp_painter.circle_stroke(l_sp, if is_sel { 8.5 } else { 6.5 }, Stroke::new(1.5_f32, if is_sel { HL_ACCENT } else { Color32::WHITE }));
                }
            }
        }

        // Visible skeleton & draggable bone joints during character floor ragdoll ("Sacudir modelo 3D")
        if show_overlay && has_biped && self.shake_model_mode {
            if let Some(ref sim) = self.ragdoll_sim {
                let mut proj: Vec<Option<egui::Pos2>> = Vec::with_capacity(sim.pos.len());
                for &bp in &sim.pos {
                    proj.push(project_world_to_rect(
                        bp,
                        rect,
                        self.fov,
                        self.target,
                        self.distance,
                        self.rotation,
                    ));
                }
                for (bi, b) in model.bones.iter().enumerate() {
                    if b.parent >= 0 && (b.parent as usize) < proj.len() {
                        if let (Some(p_pos), Some(c_pos)) = (proj[b.parent as usize], proj[bi]) {
                            vp_painter.line_segment(
                                [p_pos, c_pos],
                                Stroke::new(1.6_f32, Color32::from_rgba_unmultiplied(111, 179, 235, 195)),
                            );
                        }
                    }
                }
                for (bi, pos_opt) in proj.iter().enumerate() {
                    if !sim.is_sim[bi] {
                        continue;
                    }
                    let Some(sp) = *pos_opt else { continue };
                    let grabbed = self.ragdoll_drag_bone == Some(bi);
                    let frozen = sim.frozen.get(bi).copied().unwrap_or(false);
                    let dot_col = if grabbed {
                        Color32::from_rgb(185, 252, 255)
                    } else if frozen {
                        Color32::from_rgb(90, 215, 255)
                    } else {
                        Color32::from_rgb(132, 206, 255)
                    };
                    vp_painter.circle_filled(sp, if grabbed { 6.5 } else { 4.2 }, dot_col);
                    if frozen {
                        vp_painter.circle_stroke(
                            sp,
                            8.0,
                            Stroke::new(1.8_f32, Color32::from_rgb(110, 235, 255)),
                        );
                    }
                    if grabbed {
                        // Subtle pinch anchor marker right at clicked point (no emitter beam)
                        if let Some(pinch_sp) = project_world_to_rect(
                            sim.pos[bi] + self.ragdoll_grab_offset,
                            rect,
                            self.fov,
                            self.target,
                            self.distance,
                            self.rotation,
                        ) {
                            vp_painter.circle_filled(pinch_sp, 5.5, HL_ACCENT);
                            vp_painter.circle_stroke(pinch_sp, 8.5, Stroke::new(1.5_f32, Color32::WHITE));
                        }
                    }
                }
            }
        }

        // 3D Skeleton bone lines, clickable joint dots & X/Y/Z axis rotation gizmo on selected bone
        if show_overlay && self.skeleton_mode && has_bones {
            let mut proj_bones: Vec<Option<egui::Pos2>> = Vec::with_capacity(model.bones.len());
            for bp in &self.posed_bones_yup {
                proj_bones.push(project_world_to_rect(
                    Vec3::from_array(*bp),
                    rect,
                    self.fov,
                    self.target,
                    self.distance,
                    self.rotation,
                ));
            }
            for (bi, b) in model.bones.iter().enumerate() {
                if b.parent >= 0 && (b.parent as usize) < proj_bones.len() {
                    if let (Some(p_pos), Some(c_pos)) = (proj_bones[b.parent as usize], proj_bones[bi]) {
                        vp_painter.line_segment(
                            [p_pos, c_pos],
                            Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(111, 179, 235, 190)),
                        );
                    }
                }
            }
            let click_pos = if response.clicked() && !gizmo_active && self.bone_drag_axis.is_none() {
                response.interact_pointer_pos()
            } else {
                None
            };
            let mut best_click: Option<(usize, f32)> = None;
            for (bi, pos_opt) in proj_bones.iter().enumerate() {
                let Some(pos) = *pos_opt else { continue };
                let is_sel = bi == self.selected_bone;
                let r = if is_sel { 5.8 } else { 3.6 };
                let fill = if is_sel {
                    HL_ACCENT
                } else {
                    Color32::from_rgb(111, 179, 235)
                };
                vp_painter.circle_filled(pos, r, fill);
                if is_sel {
                    vp_painter.circle_stroke(pos, r + 1.5, Stroke::new(1.4_f32, Color32::WHITE));
                }
                if let Some(cp) = click_pos {
                    let d = cp.distance(pos);
                    if d <= 13.0 && best_click.map(|(_, bd)| d < bd).unwrap_or(true) {
                        best_click = Some((bi, d));
                    }
                }
            }
            if let Some((bi, _)) = best_click {
                self.selected_bone = bi;
            }

            // Draw X (Red) / Y (Green) / Z (Blue) bone rotation lines on the selected joint
            if self.selected_bone < self.posed_bones_yup.len().min(self.posed_bone_axes_yup.len()) {
                let bi = self.selected_bone;
                let bone_origin = Vec3::from_array(self.posed_bones_yup[bi]);
                let axes = self.posed_bone_axes_yup[bi];
                let axis_len = (self.distance * 0.13).clamp(3.5, 42.0);
                if let Some(p0) = project_world_to_rect(
                    bone_origin,
                    rect,
                    self.fov,
                    self.target,
                    self.distance,
                    self.rotation,
                ) {
                    let axis_defs = [
                        (0usize, "X", Color32::from_rgb(240, 76, 76)),
                        (1usize, "Y", Color32::from_rgb(76, 214, 114)),
                        (2usize, "Z", Color32::from_rgb(80, 156, 248)),
                    ];
                    for (ax, lbl, col) in axis_defs {
                        let tip_w = bone_origin + Vec3::from_array(axes[ax]) * axis_len;
                        if let Some(ptip) = project_world_to_rect(
                            tip_w,
                            rect,
                            self.fov,
                            self.target,
                            self.distance,
                            self.rotation,
                        ) {
                            let is_active = self.bone_drag_axis == Some(ax);
                            let width = if is_active { 3.6_f32 } else { 2.4_f32 };
                            let tip_r = if is_active { 8.0 } else { 6.5 };
                            vp_painter.line_segment([p0, ptip], Stroke::new(width, col));
                            vp_painter.circle_filled(ptip, tip_r, col);
                            if is_active {
                                vp_painter.circle_stroke(ptip, tip_r + 1.5, Stroke::new(1.5_f32, Color32::WHITE));
                            }
                            vp_painter.text(
                                ptip,
                                egui::Align2::CENTER_CENTER,
                                lbl,
                                egui::FontId::proportional(9.5),
                                Color32::from_rgb(16, 18, 22),
                            );
                        }
                    }
                }
            }
        }

        if show_overlay
            && (self.show_hitboxes
                || self.show_phy_collision
                || self.show_attachments
                || self.show_jiggle_cones
                || self.show_eye_illum)
        {
            draw_viewport_3d_overlays(
                &vp_painter,
                rect,
                model,
                self.phy_data.as_ref(),
                &self.posed_bones_yup,
                &self.posed_bone_axes_yup,
                self.fov,
                self.target,
                self.distance,
                self.rotation,
                self.hitbox_set_idx,
                self.show_hitboxes,
                self.show_phy_collision,
                self.show_attachments,
                self.show_jiggle_cones,
                self.show_eye_illum,
            );
        }

        // Panel-less floating left controls under the MDL HUD box in fullscreen mode (scrollable & capped so it NEVER overlaps bottom Faceposer/Ojos dock)
        let mut fs_reload_lod = false;
        if show_overlay && *fullscreen {
            let bottom_dock_reserve = if has_faceposer {
                380.0
            } else if has_biped || has_native_anims || self.show_lights_panel {
                195.0
            } else {
                44.0
            };
            let max_left_h = (rect.height() - 56.0 - bottom_dock_reserve).max(96.0);
            egui::Area::new(ui.id().with("mdl_fs_left_ui"))
                .fixed_pos(egui::pos2(rect.left() + 10.0, rect.top() + 42.0))
                .order(egui::Order::Middle)
                .show(ui.ctx(), |ui| {
                    egui::Frame::NONE.show(ui, |ui| {
                        ui.set_max_width(218.0);
                        ui.spacing_mut().slider_width = 110.0;
                        egui::ScrollArea::vertical()
                            .id_salt("mdl_fs_left_scroll")
                            .max_height(max_left_h)
                            .auto_shrink([true, true])
                            .show(ui, |ui| {
                                ui.vertical(|ui| {
                                    for (mode, label) in [
                                        (ShadingMode::ShadedTextured, format!("{} [1]", s.mdl_shaded)),
                                        (ShadingMode::SaturatedLit, format!("{} [2]", s.mdl_saturated)),
                                        (ShadingMode::SaturatedUnlit, format!("{} [3]", s.mdl_saturated_unlit)),
                                        (ShadingMode::Wireframe, format!("{} [4]", s.mdl_wireframe)),
                                        (ShadingMode::ShadedUntextured, format!("{} [5]", s.mdl_matcap)),
                                        (ShadingMode::UnshadedTextured, format!("{} [6]", s.mdl_unlit)),
                                        (ShadingMode::Normals, format!("{} [7]", s.mdl_normals)),
                                    ] {
                                        if ui.add(segment_button(&label, self.shading_mode == mode, dark)).clicked() {
                                            self.shading_mode = mode;
                                        }
                                    }
                                });
                                ui.add_space(4.0);
                                let es_fs = lang.resolve() == AppLanguage::Spanish;
                                backdrop_selector(ui, &mut self.backdrop, "mdl_fs_backdrop_combo", es_fs);
                                if self.backdrop == BackdropColor::Studio {
                                    ui.add_space(3.0);
                                    floor_style_selector(ui, &mut self.studio_floor, "mdl_fs_floor_style_combo", es_fs);
                                }
                                ui.add_space(4.0);
                                if self.backdrop != BackdropColor::Studio {
                                    ui.checkbox(&mut self.show_grid, s.mdl_grid);
                                }
                                ui.checkbox(&mut self.clay_missing_tex, s.mdl_clay_missing);
                                ui.add_enabled(
                                    self.shading_mode != ShadingMode::Wireframe,
                                    egui::Checkbox::new(&mut self.backface_culling, s.mdl_backface_cull),
                                );
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    ui.label(format!("{}:", s.mdl_skin));
                                    ui.add_enabled(max_skin > 0, egui::DragValue::new(&mut self.skin).range(0..=max_skin));
                                    if lod_count > 1 {
                                        ui.label(format!("{}:", s.mdl_lod));
                                        let max_lod = lod_count.saturating_sub(1);
                                        if ui
                                            .add(egui::DragValue::new(&mut self.current_lod).range(0..=max_lod))
                                            .changed()
                                        {
                                            fs_reload_lod = true;
                                        }
                                    }
                                });
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    ui.label("FOV:");
                                    ui.add(egui::Slider::new(&mut self.fov, 25.0..=100.0).suffix("°"));
                                });
                                camera_speed_control_col(ui, lang, camera_speed);
                            });
                    });
                });
        }

        // Floating Skeleton Bone Rotator card when Mover Esqueleto is active
        if show_overlay && self.skeleton_mode && has_bones {
            let bone_names: Vec<String> = self
                .model
                .as_ref()
                .map(|m| m.bones.iter().map(|b| b.name.clone()).collect())
                .unwrap_or_default();
            let bone_count = bone_names.len();
            let panel_pos = egui::pos2(
                (rect.right() - 252.0).max(rect.left() + 10.0),
                (rect.top() + 240.0).min(rect.bottom() - 245.0),
            );
            egui::Area::new(ui.id().with("mdl_skeleton_pose_area"))
                .fixed_pos(panel_pos)
                .order(egui::Order::Middle)
                .show(ui.ctx(), |ui| {
                    egui::Frame::NONE
                        .fill(if dark {
                            Color32::from_rgba_unmultiplied(24, 27, 33, 228)
                        } else {
                            Color32::from_rgba_unmultiplied(240, 243, 247, 232)
                        })
                        .stroke(Stroke::new(1.0_f32, HL_ACCENT))
                        .corner_radius(CornerRadius::same(4))
                        .inner_margin(egui::Margin::same(8))
                        .show(ui, |ui| {
                            ui.set_width(226.0);
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(format!("{} ({bone_count})", s.move_skeleton)).strong().size(12.0));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.small_button(s.skeleton_reset).clicked() {
                                        self.push_bone_undo();
                                        for rot in &mut self.bone_rot_deg {
                                            *rot = [0.0; 3];
                                        }
                                        self.anim_mode = None;
                                        self.skeleton_dirty = true;
                                    }
                                });
                            });
                            ui.add(
                                egui::TextEdit::singleline(&mut self.bone_filter)
                                    .hint_text("Filter bone...")
                                    .desired_width(f32::INFINITY),
                            );
                            let q = self.bone_filter.trim().to_ascii_lowercase();
                            egui::ScrollArea::vertical()
                                .id_salt("mdl_bone_list_scroll")
                                .max_height(105.0)
                                .show(ui, |ui| {
                                    for (bi, bname) in bone_names.iter().enumerate() {
                                        if !q.is_empty() && !bname.to_ascii_lowercase().contains(&q) {
                                            continue;
                                        }
                                        let sel = self.selected_bone == bi;
                                        let txt = format!("{bi}: {bname}");
                                        if ui.selectable_label(sel, egui::RichText::new(txt).size(11.0)).clicked() {
                                            self.selected_bone = bi;
                                        }
                                    }
                                });
                            if self.selected_bone < self.bone_rot_deg.len() {
                                ui.separator();
                                let bname = bone_names.get(self.selected_bone).map(|s| s.as_str()).unwrap_or("");
                                ui.label(egui::RichText::new(bname).size(11.5).strong().color(HL_ACCENT));
                                ui.spacing_mut().slider_width = 135.0;
                                let mut need_undo = false;
                                let mut changed = false;
                                let rot = &mut self.bone_rot_deg[self.selected_bone];
                                for (idx, prefix) in ["X: ", "Y: ", "Z: "].iter().enumerate() {
                                    let r = ui.add(egui::Slider::new(&mut rot[idx], -180.0..=180.0).prefix(*prefix).suffix("°"));
                                    if r.drag_started() {
                                        need_undo = true;
                                    }
                                    if r.changed() {
                                        changed = true;
                                    }
                                }
                                if need_undo {
                                    self.push_bone_undo();
                                }
                                if changed {
                                    self.anim_mode = None;
                                    self.skeleton_dirty = true;
                                }
                            }
                        });
                });
        }

        if let Some(ref cbtn) = corner_btn_resp {
            if *fullscreen {
                if paint_eye_toggle_button(&vp_painter, corner_btn_rect, cbtn, self.fullscreen_hide_ui, dark) {
                    self.fullscreen_hide_ui = !self.fullscreen_hide_ui;
                }
            } else if paint_expand_fullscreen_button(&vp_painter, corner_btn_rect, cbtn, dark) {
                self.fullscreen_hide_ui = false;
                *fullscreen = true;
            }
        }
        if fs_reload_lod {
            if let Some(p) = pack {
                self.reload_lod(p, linked);
            }
        }
    }
}

fn project_world_to_rect(
    pos: Vec3,
    rect: egui::Rect,
    fov: f32,
    target: Vec3,
    distance: f32,
    rotation: Quat,
) -> Option<egui::Pos2> {
    let aspect = (rect.width() / rect.height().max(1.0)).max(0.01);
    let near = (distance * 0.002).clamp(0.05, 4.0);
    let far = (distance * 24.0).max(32768.0);
    let proj = Mat4::perspective_rh(fov.to_radians(), aspect, near, far);
    let view = Mat4::from_translation(Vec3::new(0.0, 0.0, -distance))
        * Mat4::from_quat(rotation)
        * Mat4::from_translation(-target);
    let clip = (proj * view) * pos.extend(1.0);
    if clip.w <= 0.001 {
        return None;
    }
    let ndc_x = clip.x / clip.w;
    let ndc_y = clip.y / clip.w;
    if !(-1.2..=1.2).contains(&ndc_x) || !(-1.2..=1.2).contains(&ndc_y) {
        return None;
    }
    Some(egui::pos2(
        rect.left() + (ndc_x * 0.5 + 0.5) * rect.width(),
        rect.top() + (0.5 - ndc_y * 0.5) * rect.height(),
    ))
}

#[allow(dead_code)]
fn unproject_screen_ray(
    screen_pos: egui::Pos2,
    rect: egui::Rect,
    fov_deg: f32,
    target: Vec3,
    distance: f32,
    rotation: Quat,
) -> (Vec3, Vec3) {
    let aspect = (rect.width() / rect.height().max(1.0)).max(0.1);
    let proj = Mat4::perspective_rh(fov_deg.to_radians(), aspect, 0.25, 32768.0);
    let view = Mat4::from_translation(Vec3::new(0.0, 0.0, -distance))
        * Mat4::from_quat(rotation)
        * Mat4::from_translation(-target);
    let inv_vp = (proj * view).inverse();
    let nx = ((screen_pos.x - rect.left()) / rect.width().max(1.0)) * 2.0 - 1.0;
    let ny = 1.0 - ((screen_pos.y - rect.top()) / rect.height().max(1.0)) * 2.0;
    let p_near = inv_vp.project_point3(Vec3::new(nx, ny, -1.0));
    let p_far = inv_vp.project_point3(Vec3::new(nx, ny, 1.0));
    let dir = (p_far - p_near).normalize_or(Vec3::NEG_Z);
    let cam_pos = target + rotation.conjugate() * Vec3::new(0.0, 0.0, distance);
    (cam_pos, dir)
}

fn paint_speaking_person_icon(painter: &egui::Painter, rect: egui::Rect, talking: bool, dark: bool) {
    let fg = if talking { HL_ACCENT } else { text_primary(dark) };
    let c = rect.center();
    // Person head + shoulders on left
    painter.circle_filled(egui::pos2(c.x - 3.2, c.y - 3.5), 2.8, fg);
    let shoulders = [
        egui::pos2(c.x - 7.5, c.y + 6.5),
        egui::pos2(c.x - 6.8, c.y + 2.0),
        egui::pos2(c.x - 3.2, c.y + 0.5),
        egui::pos2(c.x + 0.4, c.y + 2.0),
        egui::pos2(c.x + 1.1, c.y + 6.5),
    ];
    painter.add(egui::Shape::line(shoulders.to_vec(), Stroke::new(1.8_f32, fg)));
    // Sound waves from mouth on right
    let wave_col = if talking { Color32::from_rgb(111, 179, 235) } else { fg };
    painter.line_segment(
        [egui::pos2(c.x + 2.5, c.y - 3.5), egui::pos2(c.x + 4.8, c.y - 5.0)],
        Stroke::new(1.4_f32, wave_col),
    );
    painter.line_segment(
        [egui::pos2(c.x + 2.8, c.y - 1.2), egui::pos2(c.x + 6.2, c.y - 1.2)],
        Stroke::new(1.4_f32, wave_col),
    );
    painter.line_segment(
        [egui::pos2(c.x + 2.5, c.y + 1.1), egui::pos2(c.x + 4.8, c.y + 2.6)],
        Stroke::new(1.4_f32, wave_col),
    );
}

fn paint_face_square_btn_bg(
    painter: &egui::Painter,
    rect: egui::Rect,
    resp: &egui::Response,
    active: bool,
    dark: bool,
) -> Color32 {
    let hot = resp.hovered() || resp.is_pointer_button_down_on();
    let bg = if active {
        Color32::from_rgba_unmultiplied(68, 52, 24, 235)
    } else if hot {
        if dark {
            Color32::from_rgb(56, 63, 76)
        } else {
            Color32::from_rgb(212, 218, 228)
        }
    } else if dark {
        Color32::from_rgb(36, 40, 48)
    } else {
        Color32::from_rgb(222, 226, 234)
    };
    let stroke_col = if active || hot { HL_ACCENT } else { border_color(dark) };
    painter.rect_filled(rect, CornerRadius::same(4), bg);
    painter.rect_stroke(rect, CornerRadius::same(4), Stroke::new(1.0_f32, stroke_col), egui::StrokeKind::Inside);
    if active { HL_ACCENT } else { text_primary(dark) }
}

fn paint_eyes_mode_button(
    painter: &egui::Painter,
    rect: egui::Rect,
    resp: &egui::Response,
    closed: bool,
    dark: bool,
) -> bool {
    let col = paint_face_square_btn_bg(painter, rect, resp, closed, dark);
    let c = rect.center();
    if closed {
        // Closed eyelid downward arc + lashes
        let pts: Vec<egui::Pos2> = (0..=8)
            .map(|i| {
                let u = i as f32 / 8.0 * 2.0 - 1.0;
                egui::pos2(c.x + u * 5.8, c.y - 0.5 + (1.0 - u * u) * 3.0)
            })
            .collect();
        painter.add(egui::Shape::line(pts, Stroke::new(1.6_f32, col)));
        for dx in [-3.5f32, 0.0, 3.5] {
            painter.line_segment(
                [egui::pos2(c.x + dx, c.y + 2.2), egui::pos2(c.x + dx, c.y + 4.4)],
                Stroke::new(1.3_f32, col),
            );
        }
    } else {
        // Open eye almond + iris dot
        let top: Vec<egui::Pos2> = (0..=8)
            .map(|i| {
                let u = i as f32 / 8.0 * 2.0 - 1.0;
                egui::pos2(c.x + u * 5.8, c.y - (1.0 - u * u) * 3.2)
            })
            .collect();
        let bot: Vec<egui::Pos2> = (0..=8)
            .map(|i| {
                let u = i as f32 / 8.0 * 2.0 - 1.0;
                egui::pos2(c.x + u * 5.8, c.y + (1.0 - u * u) * 3.2)
            })
            .collect();
        painter.add(egui::Shape::line(top, Stroke::new(1.5_f32, col)));
        painter.add(egui::Shape::line(bot, Stroke::new(1.5_f32, col)));
        painter.circle_filled(c, 2.0, col);
    }
    resp.clicked()
}

fn paint_auto_blink_button(
    painter: &egui::Painter,
    rect: egui::Rect,
    resp: &egui::Response,
    active: bool,
    dark: bool,
) -> bool {
    let col = paint_face_square_btn_bg(painter, rect, resp, active, dark);
    let c = rect.center();
    let pts: Vec<egui::Pos2> = (0..=8)
        .map(|i| {
            let u = i as f32 / 8.0 * 2.0 - 1.0;
            egui::pos2(c.x + u * 5.0, c.y + 0.5 - (1.0 - u * u) * 2.6)
        })
        .collect();
    painter.add(egui::Shape::line(pts, Stroke::new(1.5_f32, col)));
    painter.circle_filled(egui::pos2(c.x, c.y + 1.0), 1.6, col);
    // Small top blink rays
    painter.line_segment(
        [egui::pos2(c.x - 3.5, c.y - 3.5), egui::pos2(c.x - 4.8, c.y - 5.5)],
        Stroke::new(1.2_f32, col),
    );
    painter.line_segment(
        [egui::pos2(c.x, c.y - 4.0), egui::pos2(c.x, c.y - 6.2)],
        Stroke::new(1.2_f32, col),
    );
    painter.line_segment(
        [egui::pos2(c.x + 3.5, c.y - 3.5), egui::pos2(c.x + 4.8, c.y - 5.5)],
        Stroke::new(1.2_f32, col),
    );
    resp.clicked()
}

/// Square button to freeze eyeball UV camera-tracking so characters look straight ahead without following.
fn paint_eye_gaze_lock_button(
    painter: &egui::Painter,
    rect: egui::Rect,
    resp: &egui::Response,
    locked: bool,
    dark: bool,
) -> bool {
    let col = paint_face_square_btn_bg(painter, rect, resp, locked, dark);
    let c = rect.center();
    // Eye outline + centered static pupil
    let top: Vec<egui::Pos2> = (0..=8)
        .map(|i| {
            let u = i as f32 / 8.0 * 2.0 - 1.0;
            egui::pos2(c.x + u * 5.8, c.y - (1.0 - u * u) * 3.1)
        })
        .collect();
    let bot: Vec<egui::Pos2> = (0..=8)
        .map(|i| {
            let u = i as f32 / 8.0 * 2.0 - 1.0;
            egui::pos2(c.x + u * 5.8, c.y + (1.0 - u * u) * 3.1)
        })
        .collect();
    painter.add(egui::Shape::line(top, Stroke::new(1.4_f32, col)));
    painter.add(egui::Shape::line(bot, Stroke::new(1.4_f32, col)));
    painter.circle_filled(c, 1.9, col);
    // Lock slash / pin mark when frozen vs subtle crosshair ticks when tracking camera
    if locked {
        painter.line_segment(
            [egui::pos2(c.x - 5.0, c.y + 4.8), egui::pos2(c.x + 5.0, c.y - 4.8)],
            Stroke::new(1.5_f32, Color32::from_rgb(232, 104, 88)),
        );
    } else {
        painter.line_segment(
            [egui::pos2(c.x, c.y - 5.6), egui::pos2(c.x, c.y - 3.6)],
            Stroke::new(1.2_f32, col),
        );
        painter.line_segment(
            [egui::pos2(c.x, c.y + 3.6), egui::pos2(c.x, c.y + 5.6)],
            Stroke::new(1.2_f32, col),
        );
    }
    resp.clicked()
}

fn paint_plus_icon_button(
    painter: &egui::Painter,
    rect: egui::Rect,
    resp: &egui::Response,
    has_loaded: bool,
    dark: bool,
) -> bool {
    let col = paint_face_square_btn_bg(painter, rect, resp, has_loaded, dark);
    let c = rect.center();
    painter.line_segment(
        [egui::pos2(c.x - 4.5, c.y), egui::pos2(c.x + 4.5, c.y)],
        Stroke::new(1.8_f32, col),
    );
    painter.line_segment(
        [egui::pos2(c.x, c.y - 4.5), egui::pos2(c.x, c.y + 4.5)],
        Stroke::new(1.8_f32, col),
    );
    resp.clicked()
}

fn rasterize_white_mask_svg(ctx: &egui::Context, key: &str, svg: &str, size: u32) -> egui::TextureHandle {
    let opt = resvg::usvg::Options::default();
    if let Ok(tree) = resvg::usvg::Tree::from_data(svg.as_bytes(), &opt) {
        if let Some(mut pixmap) = resvg::tiny_skia::Pixmap::new(size, size) {
            let sx = size as f32 / tree.size().width().max(1.0);
            let sy = size as f32 / tree.size().height().max(1.0);
            resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(sx, sy), &mut pixmap.as_mut());
            let ci = egui::ColorImage::from_rgba_unmultiplied([size as usize, size as usize], &pixmap.take());
            return ctx.load_texture(key, ci, egui::TextureOptions::LINEAR);
        }
    }
    ctx.load_texture(
        key,
        egui::ColorImage::from_rgba_unmultiplied([1, 1], &[255, 255, 255, 255]),
        egui::TextureOptions::LINEAR,
    )
}

fn paint_native_play_pause_button(
    ctx: &egui::Context,
    painter: &egui::Painter,
    rect: egui::Rect,
    resp: &egui::Response,
    playing: bool,
    enabled: bool,
    dark: bool,
) -> bool {
    static PLAY_OUTLINE_TEX: OnceLock<egui::TextureHandle> = OnceLock::new();
    static PAUSE_OUTLINE_TEX: OnceLock<egui::TextureHandle> = OnceLock::new();

    let hot = enabled && (resp.hovered() || resp.is_pointer_button_down_on());
    let bg = if !enabled {
        if dark { Color32::from_rgba_unmultiplied(32, 35, 42, 140) } else { Color32::from_rgba_unmultiplied(226, 230, 236, 170) }
    } else if playing {
        HL_ACCENT
    } else if hot {
        if dark { Color32::from_rgba_unmultiplied(54, 62, 74, 235) } else { Color32::from_rgba_unmultiplied(222, 228, 238, 240) }
    } else if dark {
        HL_WELL
    } else {
        LT_PANEL
    };
    let border = if !enabled {
        border_color(dark)
    } else if playing || hot {
        HL_ACCENT
    } else {
        border_color(dark)
    };
    let fg = if !enabled {
        text_muted(dark)
    } else if playing {
        Color32::from_rgb(18, 20, 24)
    } else {
        text_primary(dark)
    };
    painter.rect_filled(rect, CornerRadius::same(10), bg);
    painter.rect_stroke(rect, CornerRadius::same(10), Stroke::new(1.0_f32, border), egui::StrokeKind::Inside);

    let tex = if playing {
        PAUSE_OUTLINE_TEX.get_or_init(|| {
            rasterize_white_mask_svg(
                ctx,
                "mdl_native_pause_outline",
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect x="6" y="4.5" width="4.4" height="15" rx="1.6" fill="none" stroke="#FFFFFF" stroke-width="2.1"/><rect x="13.6" y="4.5" width="4.4" height="15" rx="1.6" fill="none" stroke="#FFFFFF" stroke-width="2.1"/></svg>"##,
                48,
            )
        })
    } else {
        PLAY_OUTLINE_TEX.get_or_init(|| {
            rasterize_white_mask_svg(
                ctx,
                "mdl_native_play_outline",
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M7.5 5.2v13.6a1.1 1.1 0 0 0 1.65.95l10.6-6.8a1.1 1.1 0 0 0 0-1.9L9.15 4.25A1.1 1.1 0 0 0 7.5 5.2Z" fill="none" stroke="#FFFFFF" stroke-width="2.2" stroke-linejoin="round"/></svg>"##,
                48,
            )
        })
    };
    painter.image(
        tex.id(),
        rect.shrink2(egui::vec2(5.5, 4.0)),
        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
        fg,
    );
    enabled && resp.clicked()
}

fn paint_play_wav_button(
    painter: &egui::Painter,
    rect: egui::Rect,
    resp: &egui::Response,
    playing: bool,
    dark: bool,
) -> bool {
    let col = paint_face_square_btn_bg(painter, rect, resp, playing, dark);
    let c = rect.center();
    if playing {
        painter.rect_filled(egui::Rect::from_center_size(c, Vec2::splat(7.5)), CornerRadius::same(1), col);
    } else {
        let tri = vec![
            egui::pos2(c.x - 3.2, c.y - 4.6),
            egui::pos2(c.x + 4.8, c.y),
            egui::pos2(c.x - 3.2, c.y + 4.6),
        ];
        painter.add(egui::Shape::convex_polygon(tri, col, Stroke::NONE));
    }
    resp.clicked()
}

fn paint_rotate_icon_button(
    ctx: &egui::Context,
    painter: &egui::Painter,
    rect: egui::Rect,
    resp: &egui::Response,
    active: bool,
    dark: bool,
) -> bool {
    static ROTATE_ICON_TEX: OnceLock<egui::TextureHandle> = OnceLock::new();

    let hot = resp.hovered() || resp.is_pointer_button_down_on();
    let bg = if active {
        Color32::from_rgba_unmultiplied(68, 52, 24, 230)
    } else if hot {
        if dark {
            Color32::from_rgba_unmultiplied(54, 62, 74, 235)
        } else {
            Color32::from_rgba_unmultiplied(222, 228, 238, 240)
        }
    } else if dark {
        Color32::from_rgba_unmultiplied(26, 29, 35, 200)
    } else {
        Color32::from_rgba_unmultiplied(238, 241, 246, 215)
    };
    let stroke_col = if active || hot { HL_ACCENT } else { border_color(dark) };
    let icon_col = if active { HL_ACCENT } else { text_primary(dark) };
    painter.rect_filled(rect, CornerRadius::same(4), bg);
    painter.rect_stroke(rect, CornerRadius::same(4), Stroke::new(1.0_f32, stroke_col), egui::StrokeKind::Inside);

    let tex = ROTATE_ICON_TEX.get_or_init(|| {
        let bytes = include_bytes!("../../../assets/icons/rotate_3d.png");
        let rgba = image::load_from_memory(bytes)
            .map(|i| i.to_rgba8())
            .unwrap_or_else(|_| image::RgbaImage::new(2, 2));
        let (w, h) = (rgba.width() as usize, rgba.height() as usize);
        let has_alpha = rgba.pixels().any(|p| p[3] < 240);
        let mut out = Vec::with_capacity(w * h * 4);
        for p in rgba.pixels() {
            let lum = ((p[0] as u16 + p[1] as u16 + p[2] as u16) / 3) as u8;
            let alpha = if has_alpha {
                if p[3] > 20 && lum > 225 { 0 } else { p[3] }
            } else {
                255u8.saturating_sub(lum)
            };
            out.extend_from_slice(&[255, 255, 255, alpha]);
        }
        let ci = egui::ColorImage::from_rgba_unmultiplied([w, h], &out);
        ctx.load_texture("mdl_rotate_3d_icon", ci, egui::TextureOptions::LINEAR)
    });
    painter.image(
        tex.id(),
        rect.shrink(3.5),
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        icon_col,
    );
    resp.clicked()
}

fn point_to_seg_dist(p: egui::Pos2, a: egui::Pos2, b: egui::Pos2) -> f32 {
    let ab = b - a;
    let len2 = ab.length_sq();
    if len2 <= 1e-4 {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / len2).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

pub(crate) struct LoadedAnimPack {
    pub mdl_bytes: Vec<u8>,
    pub ani_bytes: Vec<u8>,
    pub lib: StudioAnimLib,
}

static EMBEDDED_DANCE_CACHE: OnceLock<[OnceLock<Option<Arc<LoadedAnimPack>>>; 12]> = OnceLock::new();

fn dance_anim_meta(idx: usize) -> (&'static str, &'static [&'static str], u32) {
    match idx {
        0 => ("Baile #1: California Girls (2844077664)", &["@_party_hips", "party_hips"], 125),
        1 => ("Baile #2: Survivor Gangnam Style (2672413533)", &["@Heal_Self_Standing", "Heal_Self_Standing"], 132),
        2 => ("Baile #3: Shigure UI Healing (3277974579)", &["Heal_Self_Standing_06", "@Heal_Self_Standing_06", "Heal_Self_Crouching"], 132),
        3 => ("Baile #4: Macarena Dance (3671852659)", &["@Heal_Self_Standing", "Heal_Self_Standing"], 103),
        4 => ("Baile #5: Doodle Dance (3366558804)", &["@Heal_Self_Standing_06", "Heal_Self_Standing"], 128),
        5 => ("Baile #6: Party Hips (2267954152)", &["@_party_hips", "party_hips"], 122),
        6 => ("Baile #7: I Can't Wait feat. GUMI (3645723435)", &["Heal_Self_Standing_06", "@Heal_Self_Standing_06", "Heal_Self_Standing"], 130),
        7 => ("Baile #8: Spiderman Kulikitaka (3781923935)", &["@Heal_Self_Standing_06", "Heal_Self_Standing"], 140),
        8 => ("Baile #9: Break Dancing (2865045172)", &["Heal_Self_Standing_06", "@Heal_Self_Standing_06", "Heal_Self_Crouching"], 124),
        9 => ("Baile #10: Code-Red Dance (2997286324)", &["Heal_Standing", "@Heal_Standing"], 126),
        10 => ("Baile #11: Deltarune Tenna Dance (3723887424)", &["Heal_Standing", "@Heal_Standing"], 134),
        _ => ("Baile #12: Troleo Kronk (3815598170)", &["@Heal_Self_Standing_06", "Heal_Self_Standing"], 130),
    }
}

fn load_embedded_dance_pack(idx: usize) -> Option<Arc<LoadedAnimPack>> {
    if idx >= 12 {
        return None;
    }
    let slots = EMBEDDED_DANCE_CACHE.get_or_init(|| std::array::from_fn(|_| OnceLock::new()));
    slots[idx]
        .get_or_init(|| {
            let (mdl_bytes, ani_bytes): (&[u8], &[u8]) = match idx {
                0 => (
                    include_bytes!("../../../assets/dances/01/anim.mdl"),
                    include_bytes!("../../../assets/dances/01/anim.ani"),
                ),
                1 => (
                    include_bytes!("../../../assets/dances/02/anim.mdl"),
                    include_bytes!("../../../assets/dances/02/anim.ani"),
                ),
                2 => (
                    include_bytes!("../../../assets/dances/03/anim.mdl"),
                    include_bytes!("../../../assets/dances/03/anim.ani"),
                ),
                3 => (
                    include_bytes!("../../../assets/dances/04/anim.mdl"),
                    include_bytes!("../../../assets/dances/04/anim.ani"),
                ),
                4 => (
                    include_bytes!("../../../assets/dances/05/anim.mdl"),
                    include_bytes!("../../../assets/dances/05/anim.ani"),
                ),
                5 => (include_bytes!("../../../assets/dances/06/anim.mdl"), &[]),
                6 => (
                    include_bytes!("../../../assets/dances/07/anim.mdl"),
                    include_bytes!("../../../assets/dances/07/anim.ani"),
                ),
                7 => (
                    include_bytes!("../../../assets/dances/08/anim.mdl"),
                    include_bytes!("../../../assets/dances/08/anim.ani"),
                ),
                8 => (
                    include_bytes!("../../../assets/dances/09/anim.mdl"),
                    include_bytes!("../../../assets/dances/09/anim.ani"),
                ),
                9 => (
                    include_bytes!("../../../assets/dances/10/anim.mdl"),
                    include_bytes!("../../../assets/dances/10/anim.ani"),
                ),
                10 => (
                    include_bytes!("../../../assets/dances/11/anim.mdl"),
                    include_bytes!("../../../assets/dances/11/anim.ani"),
                ),
                _ => (
                    include_bytes!("../../../assets/dances/12/anim.mdl"),
                    include_bytes!("../../../assets/dances/12/anim.ani"),
                ),
            };
            let lib = StudioAnimLib::parse(mdl_bytes).ok()?;
            Some(Arc::new(LoadedAnimPack {
                mdl_bytes: mdl_bytes.to_vec(),
                ani_bytes: ani_bytes.to_vec(),
                lib,
            }))
        })
        .clone()
}

fn embedded_dance_wav(idx: usize) -> Option<&'static [u8]> {
    match idx {
        2 => Some(include_bytes!("../../../assets/dances/03/music.wav")),
        4 => Some(include_bytes!("../../../assets/dances/05/music.wav")),
        6 => Some(include_bytes!("../../../assets/dances/07/music.wav")),
        7 => Some(include_bytes!("../../../assets/dances/08/music.wav")),
        8 => Some(include_bytes!("../../../assets/dances/09/music.wav")),
        9 => Some(include_bytes!("../../../assets/dances/10/music.wav")),
        10 => Some(include_bytes!("../../../assets/dances/11/music.wav")),
        11 => Some(include_bytes!("../../../assets/dances/12/music.wav")),
        _ => None,
    }
}

/// Synthesizes a clean multi-voice musical WAV loop for dances without an embedded VPK track.
fn synth_dance_music_wav(idx: usize) -> Vec<u8> {
    let sr = 22050u32;
    let bpm: u32 = dance_anim_meta(idx).2;
    let beat_sec = 60.0 / (bpm as f32);
    let bars = 4.0f32;
    let total_secs = (beat_sec * 4.0 * bars).clamp(4.0, 12.0);
    let total_samples = (sr as f32 * total_secs) as usize;

    let scales_dance: &[[f32; 4]] = &[
        [261.63, 329.63, 392.00, 523.25], // C major pop
        [293.66, 349.23, 440.00, 587.33], // D minor driving
        [220.00, 261.63, 329.63, 440.00], // A minor electro
        [246.94, 311.13, 369.99, 493.88], // B groove
        [349.23, 440.00, 523.25, 698.46], // F bright
        [196.00, 246.94, 293.66, 392.00], // G funk
    ];
    let notes = scales_dance[idx % scales_dance.len()];
    let prog = [0usize, 2, 1, 3];

    let mut pcm = Vec::<i16>::with_capacity(total_samples);
    for s in 0..total_samples {
        let t = s as f32 / sr as f32;
        let beat_f = t / beat_sec;
        let step = (beat_f * 2.0) as usize;
        let step_frac = (beat_f * 2.0).fract();
        let beat_frac = beat_f.fract();

        let kick_env = (-beat_frac * 22.0).exp();
        let kick_freq = 48.0 + 95.0 * (-beat_frac * 38.0).exp();
        let kick = (2.0 * std::f32::consts::PI * kick_freq * t).sin() * kick_env * 0.42;

        let chord_root = notes[prog[(step / 4) % prog.len()]] * 0.5;
        let bass_env = (-step_frac * 4.5).exp();
        let bass = (2.0 * std::f32::consts::PI * chord_root * t).sin() * bass_env * 0.24;

        let mel_freq = notes[(step + idx) % notes.len()];
        let mel_env = (step_frac * 18.0).min(1.0) * (-step_frac * 5.2).exp();
        let mel_raw = (2.0 * std::f32::consts::PI * mel_freq * t).sin()
            + 0.35 * (2.0 * std::f32::consts::PI * mel_freq * 2.0 * t).sin();
        let lead = mel_raw * mel_env * 0.19;

        let mut v = kick + bass + lead;
        let fade_n = 400usize;
        if s < fade_n {
            v *= s as f32 / fade_n as f32;
        } else if s + fade_n > total_samples {
            v *= (total_samples - s) as f32 / fade_n as f32;
        }
        pcm.push((v.clamp(-0.95, 0.95) * i16::MAX as f32 * 0.65) as i16);
    }

    let data_bytes = (pcm.len() * 2) as u32;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&sr.to_le_bytes());
    wav.extend_from_slice(&(sr * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());
    for sample in pcm {
        wav.extend_from_slice(&sample.to_le_bytes());
    }
    wav
}

enum MusicCmd {
    PlayLoop(Vec<u8>),
    PlayVoiceOnce(Vec<u8>),
    StopVoice,
    Stop,
    Quit,
}

struct DanceMusicPlayer {
    tx: std::sync::mpsc::Sender<MusicCmd>,
}

impl DanceMusicPlayer {
    fn new() -> Self {
        let (tx, rx) = std::sync::mpsc::channel::<MusicCmd>();
        std::thread::spawn(move || {
            use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink, Source};
            let mut output: Option<(OutputStream, OutputStreamHandle)> = None;
            let mut sink: Option<Sink> = None;
            let mut voice_sink: Option<Sink> = None;
            loop {
                match rx.recv() {
                    Ok(MusicCmd::PlayLoop(bytes)) => {
                        if let Some(s) = sink.take() {
                            s.stop();
                        }
                        if output.is_none() {
                            output = OutputStream::try_default().ok();
                        }
                        if let Some((_, ref handle)) = output {
                            if let Ok(new_sink) = Sink::try_new(handle) {
                                new_sink.set_volume(0.55);
                                if let Ok(dec) = Decoder::new(std::io::Cursor::new(bytes)) {
                                    new_sink.append(dec.repeat_infinite());
                                    sink = Some(new_sink);
                                }
                            }
                        }
                    }
                    Ok(MusicCmd::PlayVoiceOnce(bytes)) => {
                        if let Some(vs) = voice_sink.take() {
                            vs.stop();
                        }
                        if output.is_none() {
                            output = OutputStream::try_default().ok();
                        }
                        if let Some((_, ref handle)) = output {
                            if let Ok(new_sink) = Sink::try_new(handle) {
                                new_sink.set_volume(0.90);
                                if let Ok(dec) = Decoder::new(std::io::Cursor::new(bytes)) {
                                    new_sink.append(dec);
                                    voice_sink = Some(new_sink);
                                }
                            }
                        }
                    }
                    Ok(MusicCmd::StopVoice) => {
                        if let Some(vs) = voice_sink.take() {
                            vs.stop();
                        }
                    }
                    Ok(MusicCmd::Stop) => {
                        if let Some(s) = sink.take() {
                            s.stop();
                        }
                    }
                    Ok(MusicCmd::Quit) | Err(_) => {
                        if let Some(s) = sink.take() {
                            s.stop();
                        }
                        if let Some(vs) = voice_sink.take() {
                            vs.stop();
                        }
                        break;
                    }
                }
            }
        });
        Self { tx }
    }

    fn play_dance(&self, idx: usize) {
        let bytes = embedded_dance_wav(idx)
            .map(|b| b.to_vec())
            .unwrap_or_else(|| synth_dance_music_wav(idx));
        let _ = self.tx.send(MusicCmd::PlayLoop(bytes));
    }

    fn play_voice_once(&self, bytes: Vec<u8>) {
        let _ = self.tx.send(MusicCmd::PlayVoiceOnce(bytes));
    }

    fn stop_voice(&self) {
        let _ = self.tx.send(MusicCmd::StopVoice);
    }

    fn stop(&self) {
        let _ = self.tx.send(MusicCmd::Stop);
    }
}

impl Drop for DanceMusicPlayer {
    fn drop(&mut self) {
        let _ = self.tx.send(MusicCmd::Quit);
    }
}

#[allow(dead_code)]
fn mat3_yup_from_pose_to_bone(ptb: [[f32; 4]; 3]) -> Mat3 {
    // pose_to_bone upper 3x3 is R^T in Source, so bind_world rotation in Source is R = ptb_3x3^T.
    // Basis change Source -> Y-up: p_yup = B * p_src, R_yup = B * R_src * B^T where B: [x, z, -y].
    let r = [
        [ptb[0][0], ptb[1][0], ptb[2][0]],
        [ptb[0][1], ptb[1][1], ptb[2][1]],
        [ptb[0][2], ptb[1][2], ptb[2][2]],
    ];
    let map_v = |v: [f32; 3]| -> Vec3 { Vec3::new(v[0], v[2], -v[1]) };
    let c0 = map_v([r[0][0], r[1][0], r[2][0]]);
    let c1 = map_v([r[0][2], r[1][2], r[2][2]]);
    let c2 = map_v([-r[0][1], -r[1][1], -r[2][1]]);
    Mat3::from_cols(c0, c1, c2)
}

/// Closest points between two 3D line segments `p0..p1` and `q0..q1` (Ericson Real-Time Collision Detection).
#[allow(dead_code)]
fn closest_pts_seg_seg(p0: Vec3, p1: Vec3, q0: Vec3, q1: Vec3) -> (f32, f32, Vec3, Vec3) {
    let d1 = p1 - p0;
    let d2 = q1 - q0;
    let r = p0 - q0;
    let a = d1.dot(d1);
    let e = d2.dot(d2);
    let f = d2.dot(r);

    let (s, t) = if a <= 1e-6 && e <= 1e-6 {
        (0.0, 0.0)
    } else if a <= 1e-6 {
        (0.0, (f / e).clamp(0.0, 1.0))
    } else {
        let c = d1.dot(r);
        if e <= 1e-6 {
            ((-c / a).clamp(0.0, 1.0), 0.0)
        } else {
            let b = d1.dot(d2);
            let denom = a * e - b * b;
            let mut s_val = if denom != 0.0 {
                ((b * f - c * e) / denom).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let mut t_val = (b * s_val + f) / e;
            if t_val < 0.0 {
                t_val = 0.0;
                s_val = (-c / a).clamp(0.0, 1.0);
            } else if t_val > 1.0 {
                t_val = 1.0;
                s_val = ((b - c) / a).clamp(0.0, 1.0);
            }
            (s_val, t_val)
        }
    };
    (s, t, p0 + d1 * s, q0 + d2 * t)
}

/// Real-time GMod-style damped substepped PBD floor ragdoll simulator: drops cleanly onto
/// `floor_y` without oscillation/explosion, supports solid capsule self-collision
/// and exact bone-pinch grabbing from any limb.
#[allow(dead_code)]
struct FloorRagdollSim {
    pos: Vec<Vec3>,
    vel: Vec<Vec3>,
    bind_pos: Vec<Vec3>,
    bind_rot_yup: Vec<Mat3>,
    bind_dir: Vec<Vec3>,
    primary_child: Vec<Option<usize>>,
    is_sim: Vec<bool>,
    frozen: Vec<bool>,
    bone_radius: Vec<f32>,
    /// Solid body capsules `(a, b, radius, group_id)` and colliding pairs `(ci, cj, min_dist)`.
    colliders: Vec<(usize, usize, f32, u8)>,
    collider_pairs: Vec<(usize, usize, f32)>,
    /// Distance constraints `(a, b, rest_len, stiffness)`.
    constraints: Vec<(usize, usize, f32, f32)>,
    /// Minimum separation constraints `(a, b, min_len, stiffness)` so head/chest never collapse into torso.
    min_constraints: Vec<(usize, usize, f32, f32)>,
    /// Soft anatomical joint angle limits `(grandparent, parent, child, cos_max_angle)`.
    cone_limits: Vec<(usize, usize, usize, f32)>,
    topo_order: Vec<usize>,
    floor_y: f32,
}

#[allow(dead_code)]
impl FloorRagdollSim {
    fn from_model(model: &BakedModel, start_pos: &[[f32; 3]], floor_y: f32) -> Self {
        let nb = model.bones.len();
        let mut pos = Vec::with_capacity(nb);
        let vel = vec![Vec3::ZERO; nb];
        let mut bind_pos = Vec::with_capacity(nb);
        let mut bind_rot_yup = Vec::with_capacity(nb);
        let mut is_sim = vec![false; nb];

        for i in 0..nb {
            let bp = Vec3::from_array(model.bones[i].bind_pos_yup);
            let sp = start_pos.get(i).copied().map(Vec3::from_array).unwrap_or(bp);
            pos.push(sp);
            bind_pos.push(bp);
            bind_rot_yup.push(mat3_yup_from_pose_to_bone(model.bones[i].pose_to_bone));

            let low = model.bones[i].name.to_ascii_lowercase();
            let excluded = low.contains("finger")
                || low.contains("helper")
                || low.contains("hlp_")
                || low.contains("twist")
                || low.contains("attach")
                || low.contains("weapon")
                || low.contains("jiggle");
            let primary_match = low.contains("pelvis")
                || low.contains("hips")
                || low.contains("spine")
                || low.contains("neck")
                || low.contains("head")
                || low.contains("clavicle")
                || low.contains("upperarm")
                || low.contains("forearm")
                || low.contains("hand")
                || low.contains("thigh")
                || low.contains("calf")
                || low.contains("foot")
                || low.contains("toe");
            if !excluded && (primary_match || i < 20) {
                is_sim[i] = true;
            }
        }
        if !is_sim.iter().any(|&v| v) {
            for v in is_sim.iter_mut().take(nb.min(20)) {
                *v = true;
            }
        }

        let find_sim = |pat: &str| -> Option<usize> {
            model
                .bones
                .iter()
                .enumerate()
                .position(|(i, b)| is_sim[i] && b.name.to_ascii_lowercase().contains(pat))
        };

        let pelvis_idx = find_sim("pelvis").or_else(|| find_sim("hips"));
        let head_idx = find_sim("head");
        let torso_span = match (pelvis_idx, head_idx) {
            (Some(p), Some(h)) => (bind_pos[h] - bind_pos[p]).length().clamp(10.0, 80.0),
            _ => 25.0,
        };
        let skel_scale = (torso_span / 25.0).clamp(0.45, 2.5);

        let bone_radius: Vec<f32> = model
            .bones
            .iter()
            .map(|b| {
                let low = b.name.to_ascii_lowercase();
                let r = if low.contains("pelvis") || low.contains("hips") {
                    5.2
                } else if low.contains("spine") || low.contains("chest") || low.contains("torso") {
                    5.8
                } else if low.contains("head") {
                    4.4
                } else if low.contains("neck") || low.contains("clavicle") {
                    3.0
                } else if low.contains("thigh") {
                    3.6
                } else if low.contains("calf") {
                    2.8
                } else if low.contains("upperarm") {
                    2.5
                } else if low.contains("forearm") || low.contains("hand") {
                    2.1
                } else if low.contains("foot") || low.contains("toe") {
                    2.2
                } else {
                    2.1
                };
                r * skel_scale
            })
            .collect();

        let mut primary_child = vec![None; nb];
        let mut bind_dir = vec![Vec3::Y; nb];
        for i in 0..nb {
            let mut best: Option<(i32, usize)> = None;
            for (ci, cb) in model.bones.iter().enumerate() {
                if cb.parent == i as i32 && is_sim[ci] {
                    let len2 = (bind_pos[ci] - bind_pos[i]).length_squared();
                    if len2 > 0.25 {
                        let clow = cb.name.to_ascii_lowercase();
                        let prio = if clow.contains("spine")
                            || clow.contains("head")
                            || clow.contains("calf")
                            || clow.contains("foot")
                            || clow.contains("forearm")
                            || clow.contains("hand")
                            || clow.contains("upperarm")
                            || clow.contains("thigh")
                        {
                            0
                        } else {
                            1
                        };
                        if best.map(|(bp, _)| prio < bp).unwrap_or(true) {
                            best = Some((prio, ci));
                        }
                    }
                }
            }
            if let Some((_, ci)) = best {
                primary_child[i] = Some(ci);
                bind_dir[i] = (bind_pos[ci] - bind_pos[i]).normalize_or(Vec3::Y);
            } else {
                let p = model.bones[i].parent;
                if p >= 0 && (p as usize) < nb {
                    bind_dir[i] = (bind_pos[i] - bind_pos[p as usize]).normalize_or(Vec3::Y);
                }
            }
        }

        let mut constraints = Vec::new();
        for i in 0..nb {
            if !is_sim[i] {
                continue;
            }
            let p = model.bones[i].parent;
            if p >= 0 && (p as usize) < nb {
                let pi = p as usize;
                let rest = (bind_pos[i] - bind_pos[pi]).length().max(0.5);
                if is_sim[pi] {
                    constraints.push((pi, i, rest, 0.96));
                }
            }
        }
        // Anatomical hip/shoulder/torso girdle braces
        let spine = find_sim("spine1").or_else(|| find_sim("spine"));
        let spine2 = find_sim("spine4").or_else(|| find_sim("spine2")).or_else(|| find_sim("chest")).or(spine);
        let l_thigh = find_sim("l_thigh");
        let r_thigh = find_sim("r_thigh");
        let l_calf = find_sim("l_calf");
        let r_calf = find_sim("r_calf");
        let l_foot = find_sim("l_foot");
        let r_foot = find_sim("r_foot");
        let l_toe = find_sim("l_toe");
        let r_toe = find_sim("r_toe");
        let l_upper = find_sim("l_upperarm");
        let r_upper = find_sim("r_upperarm");
        let l_fore = find_sim("l_forearm");
        let r_fore = find_sim("r_forearm");
        let l_hand = find_sim("l_hand");
        let r_hand = find_sim("r_hand");

        let add_brace = |a: Option<usize>, b: Option<usize>, stiff: f32, out: &mut Vec<(usize, usize, f32, f32)>| {
            if let (Some(i), Some(j)) = (a, b) {
                if i != j {
                    let d = (bind_pos[i] - bind_pos[j]).length();
                    if d > 1.0 {
                        out.push((i, j, d, stiff));
                    }
                }
            }
        };
        add_brace(l_thigh, r_thigh, 0.72, &mut constraints);
        add_brace(l_upper, r_upper, 0.72, &mut constraints);
        add_brace(pelvis_idx, spine2, 0.65, &mut constraints);
        add_brace(l_thigh, spine2, 0.48, &mut constraints);
        add_brace(r_thigh, spine2, 0.48, &mut constraints);

        let mut min_constraints = Vec::new();
        if let (Some(p), Some(h)) = (pelvis_idx, head_idx) {
            let d = (bind_pos[h] - bind_pos[p]).length();
            if d > 2.0 {
                min_constraints.push((p, h, d * 0.66, 0.55));
            }
        }
        if let (Some(s), Some(h)) = (spine2, head_idx) {
            let d = (bind_pos[h] - bind_pos[s]).length();
            if d > 1.0 {
                min_constraints.push((s, h, d * 0.72, 0.45));
            }
        }

        // Solid body capsules across torso (0), left arm (1), right arm (2), left leg (3), right leg (4), head (5)
        let mut colliders = Vec::new();
        let mut push_cap = |a: Option<usize>, b: Option<usize>, r: f32, group: u8| {
            if let (Some(i), Some(j)) = (a, b) {
                colliders.push((i, j, r * skel_scale, group));
            }
        };
        push_cap(pelvis_idx, spine.or(spine2), 5.6, 0);
        push_cap(spine.or(pelvis_idx), spine2, 6.0, 0);
        push_cap(head_idx, head_idx, 4.4, 5);
        push_cap(l_upper, l_fore, 2.5, 1);
        push_cap(l_fore, l_hand, 2.1, 1);
        push_cap(r_upper, r_fore, 2.5, 2);
        push_cap(r_fore, r_hand, 2.1, 2);
        push_cap(l_thigh, l_calf, 3.6, 3);
        push_cap(l_calf, l_foot, 2.8, 3);
        push_cap(l_foot, l_toe, 2.2, 3);
        push_cap(r_thigh, r_calf, 3.6, 4);
        push_cap(r_calf, r_foot, 2.8, 4);
        push_cap(r_foot, r_toe, 2.2, 4);

        let mut collider_pairs = Vec::new();
        for ci in 0..colliders.len() {
            let (a1, a2, r1, g1) = colliders[ci];
            for cj in (ci + 1)..colliders.len() {
                let (b1, b2, r2, g2) = colliders[cj];
                if g1 == g2 || a1 == b1 || a1 == b2 || a2 == b1 || a2 == b2 {
                    continue;
                }
                let (_, _, pa, pb) = closest_pts_seg_seg(bind_pos[a1], bind_pos[a2], bind_pos[b1], bind_pos[b2]);
                let bind_dist = pa.distance(pb);
                // Keep bind pose non-explosive while ensuring arms, legs, torso & head never pass through each other
                if bind_dist >= (r1 + r2) * 0.45 {
                    let min_dist = (r1 + r2).min(bind_dist * 0.96);
                    collider_pairs.push((ci, cj, min_dist));
                }
            }
        }

        let mut topo_order = Vec::with_capacity(nb);
        let mut visited = vec![false; nb];
        for _ in 0..nb {
            let mut added = false;
            for i in 0..nb {
                if visited[i] {
                    continue;
                }
                let p = model.bones[i].parent;
                if p < 0 || (p as usize) >= nb || (p as usize) == i || visited[p as usize] {
                    visited[i] = true;
                    topo_order.push(i);
                    added = true;
                }
            }
            if !added {
                break;
            }
        }
        for i in 0..nb {
            if !visited[i] {
                topo_order.push(i);
            }
        }

        // Rest-angle-aware joint hyperextension limits (prevents hips/shoulders fighting their bind pose)
        let mut cone_limits = Vec::new();
        for i in 0..nb {
            if !is_sim[i] {
                continue;
            }
            let p = model.bones[i].parent;
            if p < 0 || (p as usize) >= nb || !is_sim[p as usize] {
                continue;
            }
            let pi = p as usize;
            let gp = model.bones[pi].parent;
            if gp < 0 || (gp as usize) >= nb || !is_sim[gp as usize] {
                continue;
            }
            let gpi = gp as usize;
            let bind_p = (bind_pos[pi] - bind_pos[gpi]).normalize_or_zero();
            let bind_c = (bind_pos[i] - bind_pos[pi]).normalize_or_zero();
            if bind_p.length_squared() > 0.5 && bind_c.length_squared() > 0.5 {
                let rest_cos = bind_p.dot(bind_c);
                let cos_limit = (-0.72_f32).min(rest_cos - 0.14);
                cone_limits.push((gpi, pi, i, cos_limit));
            }
        }

        Self {
            pos,
            vel,
            bind_pos,
            bind_rot_yup,
            bind_dir,
            primary_child,
            is_sim,
            frozen: vec![false; nb],
            bone_radius,
            colliders,
            collider_pairs,
            constraints,
            min_constraints,
            cone_limits,
            topo_order,
            floor_y,
        }
    }

    fn find_nearest_sim_bone(&self, point: Vec3) -> Option<usize> {
        self.pos
            .iter()
            .enumerate()
            .filter(|(i, _)| self.is_sim[*i])
            .min_by(|(_, a), (_, b)| {
                (**a - point)
                    .length_squared()
                    .total_cmp(&(**b - point).length_squared())
            })
            .map(|(i, _)| i)
    }

    fn is_moving(&self) -> bool {
        self.vel
            .iter()
            .enumerate()
            .any(|(i, velocity)| self.is_sim[i] && velocity.length_squared() > 1.0)
    }

    fn step(&mut self, dt: f32, grabbed: Option<(usize, Vec3)>, bones: &[vpkedit_core::mdl::MdlBone]) {
        let dt = dt.clamp(0.002, 0.030);
        const SUBSTEPS: usize = 8;
        let sub_dt = dt / (SUBSTEPS as f32);
        let grav = Vec3::new(0.0, -600.0, 0.0);
        let nb = self.pos.len();
        let mut pre_pos = vec![Vec3::ZERO; nb];

        for sub in 0..SUBSTEPS {
            for i in 0..nb {
                pre_pos[i] = self.pos[i];
                if !self.is_sim[i] || self.frozen[i] {
                    self.vel[i] = Vec3::ZERO;
                    continue;
                }
                let is_grabbed = grabbed.map(|(g, _)| g == i).unwrap_or(false);
                if is_grabbed {
                    continue;
                }
                let floor_surface = self.floor_y + self.bone_radius[i];
                let on_floor = self.pos[i].y <= floor_surface + 0.30;
                if on_floor && grabbed.is_none() && self.vel[i].length_squared() < 9.0 {
                    // Dead-still lifeless sleep on the floor
                    self.vel[i] = Vec3::ZERO;
                    continue;
                }
                let air_drag = (1.0 - 0.65 * sub_dt).clamp(0.5, 1.0);
                self.vel[i] = (self.vel[i] + grav * sub_dt) * air_drag;
                if on_floor {
                    self.vel[i].x *= 0.68;
                    self.vel[i].z *= 0.68;
                    if self.vel[i].y < 0.0 {
                        self.vel[i].y = 0.0;
                    }
                }
                self.vel[i] = self.vel[i].clamp_length_max(650.0);
                self.pos[i] += self.vel[i] * sub_dt;
                if self.pos[i].y < floor_surface {
                    self.pos[i].y = floor_surface;
                }
            }

            if let Some((g_bi, mut target_p)) = grabbed {
                if g_bi < nb {
                    target_p.y = target_p.y.max(self.floor_y + self.bone_radius[g_bi]);
                    let alpha = (0.35 + 0.15 * (sub as f32 / SUBSTEPS as f32)).min(0.65);
                    self.pos[g_bi] = self.pos[g_bi].lerp(target_p, alpha);
                }
            }

            for iter in 0..4 {
                for &(a, b, rest, stiff) in &self.constraints {
                    let delta = self.pos[b] - self.pos[a];
                    let d = delta.length();
                    if d > 1e-4 {
                        let diff = ((d - rest) / d) * stiff;
                        let a_pin = self.frozen[a] || grabbed.map(|(g, _)| g == a).unwrap_or(false);
                        let b_pin = self.frozen[b] || grabbed.map(|(g, _)| g == b).unwrap_or(false);
                        match (a_pin, b_pin) {
                            (true, true) => {}
                            (true, false) => self.pos[b] -= delta * (diff * 0.90),
                            (false, true) => self.pos[a] += delta * (diff * 0.90),
                            (false, false) => {
                                let corr = delta * (diff * 0.48);
                                self.pos[a] += corr;
                                self.pos[b] -= corr;
                            }
                        }
                    }
                }

                for &(a, b, min_len, stiff) in &self.min_constraints {
                    let delta = self.pos[b] - self.pos[a];
                    let d = delta.length();
                    if d > 1e-4 && d < min_len {
                        let diff = ((min_len - d) / d) * stiff;
                        let a_pin = self.frozen[a] || grabbed.map(|(g, _)| g == a).unwrap_or(false);
                        let b_pin = self.frozen[b] || grabbed.map(|(g, _)| g == b).unwrap_or(false);
                        match (a_pin, b_pin) {
                            (true, true) => {}
                            (true, false) => self.pos[b] += delta * (diff * 0.90),
                            (false, true) => self.pos[a] -= delta * (diff * 0.90),
                            (false, false) => {
                                let corr = delta * (diff * 0.50);
                                self.pos[a] -= corr;
                                self.pos[b] += corr;
                            }
                        }
                    }
                }

                // Soft anti-foldback angle constraint (skipped for joints resting settled on floor)
                if iter == 2 {
                    for &(gp, p, c, cos_max) in &self.cone_limits {
                        let p_floor = self.pos[p].y <= self.floor_y + self.bone_radius[p] + 0.30;
                        let c_floor = self.pos[c].y <= self.floor_y + self.bone_radius[c] + 0.30;
                        if p_floor && c_floor && grabbed.is_none() {
                            continue;
                        }
                        let parent_dir = (self.pos[p] - self.pos[gp]).normalize_or_zero();
                        let seg = self.pos[c] - self.pos[p];
                        let seg_len = seg.length();
                        if parent_dir.length_squared() > 0.5 && seg_len > 0.25 {
                            let cur_dir = seg / seg_len;
                            let dot = cur_dir.dot(parent_dir);
                            if dot < cos_max {
                                let ortho = (cur_dir - parent_dir * dot).normalize_or(Vec3::X);
                                let sin_max = (1.0 - cos_max * cos_max).max(0.0).sqrt();
                                let clamped_dir = (parent_dir * cos_max + ortho * sin_max).normalize();
                                let desired = self.pos[p] + clamped_dir * seg_len;
                                let c_pin = self.frozen[c] || grabbed.map(|(g, _)| g == c).unwrap_or(false);
                                if !c_pin {
                                    self.pos[c] = self.pos[c].lerp(desired, 0.08);
                                }
                            }
                        }
                    }
                }

                // Solid capsule self-collision so arms, torso, legs & head never pass through each other
                if iter == 1 || iter == 3 {
                    for &(ci, cj, min_d) in &self.collider_pairs {
                        let (a1, a2, _, _) = self.colliders[ci];
                        let (b1, b2, _, _) = self.colliders[cj];
                        let (s, t, pa, pb) = closest_pts_seg_seg(
                            self.pos[a1],
                            self.pos[a2],
                            self.pos[b1],
                            self.pos[b2],
                        );
                        let sep = pa - pb;
                        let dist2 = sep.length_squared();
                        if dist2 < min_d * min_d {
                            let dist = dist2.sqrt();
                            let nrm = if dist > 1e-4 {
                                sep / dist
                            } else {
                                Vec3::Y
                            };
                            let pen = (min_d - dist) * 0.60;
                            let a_pin = self.frozen[a1]
                                || self.frozen[a2]
                                || grabbed.map(|(g, _)| g == a1 || g == a2).unwrap_or(false);
                            let b_pin = self.frozen[b1]
                                || self.frozen[b2]
                                || grabbed.map(|(g, _)| g == b1 || g == b2).unwrap_or(false);
                            let (wa, wb) = match (a_pin, b_pin) {
                                (true, true) => (0.0, 0.0),
                                (true, false) => (0.0, 1.0),
                                (false, true) => (1.0, 0.0),
                                (false, false) => (0.5, 0.5),
                            };
                            if wa > 0.0 {
                                let push_a = nrm * (pen * wa);
                                if a1 == a2 {
                                    self.pos[a1] += push_a;
                                } else {
                                    self.pos[a1] += push_a * (1.0 - s);
                                    self.pos[a2] += push_a * s;
                                }
                            }
                            if wb > 0.0 {
                                let push_b = -nrm * (pen * wb);
                                if b1 == b2 {
                                    self.pos[b1] += push_b;
                                } else {
                                    self.pos[b1] += push_b * (1.0 - t);
                                    self.pos[b2] += push_b * t;
                                }
                            }
                        }
                    }
                }

                for i in 0..nb {
                    if self.is_sim[i] && !self.frozen[i] {
                        let floor_surface = self.floor_y + self.bone_radius[i];
                        if self.pos[i].y < floor_surface {
                            self.pos[i].y = floor_surface;
                        }
                    }
                }
            }

            // Clean XPBD damped velocity with floor sleep threshold (zero micro-jitter / trembling)
            for i in 0..nb {
                if !self.is_sim[i] || self.frozen[i] {
                    self.vel[i] = Vec3::ZERO;
                    continue;
                }
                let raw_v = (self.pos[i] - pre_pos[i]) / sub_dt;
                let floor_surface = self.floor_y + self.bone_radius[i];
                let mut v = raw_v.clamp_length_max(420.0) * 0.96;
                if self.pos[i].y <= floor_surface + 0.30 {
                    v.x *= 0.68;
                    v.z *= 0.68;
                    if v.y > 0.0 && v.y < 20.0 {
                        v.y = 0.0;
                    }
                    if grabbed.is_none() && v.length() < 6.0 {
                        v = Vec3::ZERO;
                    }
                } else if grabbed.is_none() && v.length() < 1.5 {
                    v = Vec3::ZERO;
                }
                self.vel[i] = v;
            }
        }

        // Propagate positions cleanly to non-simulated detail/finger/jiggle bones
        let mut q_swings = vec![Quat::IDENTITY; nb];
        for &i in &self.topo_order {
            let p = bones[i].parent;
            let q_par = if p >= 0 && (p as usize) < nb {
                q_swings[p as usize]
            } else {
                Quat::IDENTITY
            };
            if !self.is_sim[i] {
                if p >= 0 && (p as usize) < nb {
                    let pi = p as usize;
                    self.pos[i] = self.pos[pi] + q_par * (self.bind_pos[i] - self.bind_pos[pi]);
                }
                q_swings[i] = q_par;
            } else if let Some(ci) = self.primary_child[i] {
                let cur_dir = (self.pos[ci] - self.pos[i]).normalize_or(q_par * self.bind_dir[i]);
                let expected = (q_par * self.bind_dir[i]).normalize_or(self.bind_dir[i]);
                q_swings[i] = (Quat::from_rotation_arc(expected, cur_dir) * q_par).normalize();
            } else {
                let pi_dir = if p >= 0 && (p as usize) < nb {
                    let cur = (self.pos[i] - self.pos[p as usize]).normalize_or(q_par * self.bind_dir[i]);
                    let exp = (q_par * self.bind_dir[i]).normalize_or(self.bind_dir[i]);
                    Quat::from_rotation_arc(exp, cur) * q_par
                } else {
                    q_par
                };
                q_swings[i] = pi_dir.normalize();
            }
        }
    }

    fn world_mats_yup(&self, bones: &[vpkedit_core::mdl::MdlBone]) -> Vec<([f32; 3], [[f32; 3]; 3])> {
        let nb = self.pos.len();
        let mut q_swings = vec![Quat::IDENTITY; nb];
        let mut out = vec![([0.0; 3], [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]); nb];
        for &i in &self.topo_order {
            let p = bones[i].parent;
            let q_par = if p >= 0 && (p as usize) < nb {
                q_swings[p as usize]
            } else {
                Quat::IDENTITY
            };
            let q = if !self.is_sim[i] {
                q_par
            } else if let Some(ci) = self.primary_child[i] {
                let cur_dir = (self.pos[ci] - self.pos[i]).normalize_or(q_par * self.bind_dir[i]);
                let expected = (q_par * self.bind_dir[i]).normalize_or(self.bind_dir[i]);
                (Quat::from_rotation_arc(expected, cur_dir) * q_par).normalize()
            } else if p >= 0 && (p as usize) < nb {
                let cur = (self.pos[i] - self.pos[p as usize]).normalize_or(q_par * self.bind_dir[i]);
                let exp = (q_par * self.bind_dir[i]).normalize_or(self.bind_dir[i]);
                (Quat::from_rotation_arc(exp, cur) * q_par).normalize()
            } else {
                q_par
            };
            q_swings[i] = q;
            let rot_m = (Mat3::from_quat(q) * self.bind_rot_yup[i]).transpose().to_cols_array_2d();
            out[i] = (self.pos[i].to_array(), rot_m);
        }
        out
    }
}

fn paint_numbered_anim_button(
    painter: &egui::Painter,
    rect: egui::Rect,
    resp: &egui::Response,
    num: usize,
    is_dance: bool,
    active: bool,
    dark: bool,
) -> bool {
    let hot = resp.hovered() || resp.is_pointer_button_down_on();
    let accent = if is_dance {
        Color32::from_rgb(111, 179, 235)
    } else {
        HL_ACCENT
    };
    let bg = if active {
        if is_dance {
            Color32::from_rgba_unmultiplied(28, 52, 76, 238)
        } else {
            Color32::from_rgba_unmultiplied(68, 52, 24, 238)
        }
    } else if hot {
        if dark {
            Color32::from_rgba_unmultiplied(54, 62, 74, 235)
        } else {
            Color32::from_rgba_unmultiplied(222, 228, 238, 240)
        }
    } else if dark {
        Color32::from_rgba_unmultiplied(26, 29, 35, 215)
    } else {
        Color32::from_rgba_unmultiplied(238, 241, 246, 225)
    };
    let stroke_col = if active || hot { accent } else { border_color(dark) };
    let fg = if active { accent } else { text_primary(dark) };
    painter.rect_filled(rect, CornerRadius::same(4), bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(if active { 1.4_f32 } else { 1.0_f32 }, stroke_col),
        egui::StrokeKind::Inside,
    );
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        format!("{num}"),
        egui::FontId::proportional(13.0),
        fg,
    );
    resp.clicked()
}

fn paint_music_icon_button(
    painter: &egui::Painter,
    rect: egui::Rect,
    resp: &egui::Response,
    muted: bool,
    dark: bool,
) -> bool {
    let hot = resp.hovered() || resp.is_pointer_button_down_on();
    let active = !muted;
    let bg = if active {
        Color32::from_rgba_unmultiplied(68, 52, 24, 232)
    } else if hot {
        if dark {
            Color32::from_rgba_unmultiplied(54, 62, 74, 235)
        } else {
            Color32::from_rgba_unmultiplied(222, 228, 238, 240)
        }
    } else if dark {
        Color32::from_rgba_unmultiplied(26, 29, 35, 215)
    } else {
        Color32::from_rgba_unmultiplied(238, 241, 246, 225)
    };
    let stroke_col = if active || hot { HL_ACCENT } else { border_color(dark) };
    let fg = if muted { text_muted(dark) } else { HL_ACCENT };
    painter.rect_filled(rect, CornerRadius::same(4), bg);
    painter.rect_stroke(rect, CornerRadius::same(4), Stroke::new(1.0_f32, stroke_col), egui::StrokeKind::Inside);

    // Musical beamed note icon inside the square
    let c = rect.center();
    let st = Stroke::new(1.8_f32, fg);
    painter.circle_filled(egui::pos2(c.x - 4.0, c.y + 4.5), 2.6, fg);
    painter.circle_filled(egui::pos2(c.x + 4.0, c.y + 3.0), 2.6, fg);
    painter.line_segment([egui::pos2(c.x - 2.0, c.y + 4.0), egui::pos2(c.x - 2.0, c.y - 5.0)], st);
    painter.line_segment([egui::pos2(c.x + 6.0, c.y + 2.5), egui::pos2(c.x + 6.0, c.y - 6.5)], st);
    painter.line_segment([egui::pos2(c.x - 2.5, c.y - 5.0), egui::pos2(c.x + 6.5, c.y - 6.5)], Stroke::new(2.6_f32, fg));
    if muted {
        painter.line_segment(
            [egui::pos2(rect.left() + 5.0, rect.bottom() - 5.0), egui::pos2(rect.right() - 5.0, rect.top() + 5.0)],
            Stroke::new(1.8_f32, Color32::from_rgb(232, 86, 86)),
        );
    }
    resp.clicked()
}

fn paint_light_icon_button(
    painter: &egui::Painter,
    rect: egui::Rect,
    resp: &egui::Response,
    active: bool,
    dark: bool,
) -> bool {
    let hot = resp.hovered() || resp.is_pointer_button_down_on();
    let bg = if active {
        Color32::from_rgba_unmultiplied(68, 52, 24, 232)
    } else if hot {
        if dark {
            Color32::from_rgba_unmultiplied(54, 62, 74, 235)
        } else {
            Color32::from_rgba_unmultiplied(222, 228, 238, 240)
        }
    } else if dark {
        Color32::from_rgba_unmultiplied(26, 29, 35, 200)
    } else {
        Color32::from_rgba_unmultiplied(238, 241, 246, 215)
    };
    let stroke_col = if active || hot { HL_ACCENT } else { border_color(dark) };
    let fg = if active { Color32::WHITE } else { text_primary(dark) };
    painter.rect_filled(rect, CornerRadius::same(4), bg);
    painter.rect_stroke(rect, CornerRadius::same(4), Stroke::new(1.0_f32, stroke_col), egui::StrokeKind::Inside);

    // Crisp lightbulb + rays icon inside the square
    let c = rect.center();
    let st = Stroke::new(1.5_f32, fg);
    let bulb_c = egui::pos2(c.x, c.y - 1.5);
    if active {
        painter.circle_filled(bulb_c, 4.4, Color32::from_rgba_unmultiplied(255, 255, 220, 220));
    } else {
        painter.circle_stroke(bulb_c, 4.4, st);
    }
    painter.line_segment([egui::pos2(c.x - 2.3, c.y + 4.5), egui::pos2(c.x + 2.3, c.y + 4.5)], st);
    painter.line_segment([egui::pos2(c.x - 1.8, c.y + 7.0), egui::pos2(c.x + 1.8, c.y + 7.0)], st);
    for ang in [-2.4f32, -1.57, -0.74, 0.0, 3.14] {
        let (s, cs) = ang.sin_cos();
        let p0 = egui::pos2(bulb_c.x + cs * 6.4, bulb_c.y + s * 6.4);
        let p1 = egui::pos2(bulb_c.x + cs * 8.8, bulb_c.y + s * 8.8);
        painter.line_segment([p0, p1], Stroke::new(1.3_f32, fg));
    }
    resp.clicked()
}

fn paint_skeleton_toggle_button(
    painter: &egui::Painter,
    rect: egui::Rect,
    resp: &egui::Response,
    label: &str,
    active: bool,
    enabled: bool,
    dark: bool,
) -> bool {
    let hot = enabled && (resp.hovered() || resp.is_pointer_button_down_on());
    let bg = if active {
        Color32::from_rgba_unmultiplied(68, 52, 24, 230)
    } else if hot {
        if dark {
            Color32::from_rgba_unmultiplied(54, 62, 74, 235)
        } else {
            Color32::from_rgba_unmultiplied(222, 228, 238, 240)
        }
    } else if dark {
        Color32::from_rgba_unmultiplied(26, 29, 35, 200)
    } else {
        Color32::from_rgba_unmultiplied(238, 241, 246, 215)
    };
    let stroke_col = if active || hot { HL_ACCENT } else { border_color(dark) };
    let txt_col = if !enabled {
        text_muted(dark)
    } else if active {
        HL_ACCENT
    } else {
        text_primary(dark)
    };
    painter.rect_filled(rect, CornerRadius::same(4), bg);
    painter.rect_stroke(rect, CornerRadius::same(4), Stroke::new(1.0_f32, stroke_col), egui::StrokeKind::Inside);
    painter.text(rect.center(), egui::Align2::CENTER_CENTER, label, egui::FontId::proportional(11.0), txt_col);
    enabled && resp.clicked()
}

pub(crate) fn camera_speed_control(ui: &mut egui::Ui, lang: AppLanguage, camera_speed: &mut f32) {
    let s = tr(lang);
    ui.label(format!("{}:", s.cam_speed));
    ui.spacing_mut().slider_width = 88.0;
    ui.add(
        egui::Slider::new(camera_speed, 0.1..=5.0)
            .show_value(false),
    );
    ui.add(
        egui::DragValue::new(camera_speed)
            .range(0.1..=10.0)
            .speed(0.05)
            .fixed_decimals(2)
            .suffix("x"),
    );
}

pub(crate) fn camera_speed_control_col(ui: &mut egui::Ui, lang: AppLanguage, camera_speed: &mut f32) {
    let s = tr(lang);
    ui.label(format!("{}:", s.cam_speed));
    ui.horizontal(|ui| {
        ui.spacing_mut().slider_width = 110.0;
        ui.add(
            egui::Slider::new(camera_speed, 0.1..=5.0)
                .show_value(false),
        );
        ui.add(
            egui::DragValue::new(camera_speed)
                .range(0.1..=10.0)
                .speed(0.05)
                .fixed_decimals(2)
                .suffix("x"),
        );
    });
}

pub(crate) fn paint_eye_toggle_button(
    painter: &egui::Painter,
    rect: egui::Rect,
    resp: &egui::Response,
    hidden: bool,
    dark: bool,
) -> bool {
    let hot = resp.hovered() || resp.is_pointer_button_down_on();
    let alpha_bg = if hidden && !hot { 110 } else if hot { 240 } else { 210 };
    let bg = if hot {
        if dark {
            Color32::from_rgba_unmultiplied(54, 62, 74, alpha_bg)
        } else {
            Color32::from_rgba_unmultiplied(222, 228, 238, alpha_bg)
        }
    } else if dark {
        Color32::from_rgba_unmultiplied(24, 27, 33, alpha_bg)
    } else {
        Color32::from_rgba_unmultiplied(238, 241, 246, alpha_bg)
    };
    let stroke_col = if hot {
        HL_ACCENT
    } else if hidden {
        Color32::from_rgba_unmultiplied(150, 158, 170, 95)
    } else {
        border_color(dark)
    };
    let icon_col = if hot {
        HL_ACCENT
    } else if hidden {
        Color32::from_rgba_unmultiplied(220, 225, 232, 145)
    } else {
        text_primary(dark)
    };

    painter.rect_filled(rect, CornerRadius::same(4), bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0_f32, stroke_col),
        egui::StrokeKind::Inside,
    );

    // Draw clean eye silhouette (and slash when UI is hidden)
    let c = rect.center();
    let st = Stroke::new(1.6_f32, icon_col);
    let mut top_pts = Vec::with_capacity(9);
    let mut bot_pts = Vec::with_capacity(9);
    for step in 0..=8 {
        let t = (step as f32 / 8.0) * 2.0 - 1.0; // -1..1
        let x = c.x + t * 9.0;
        let arch = (1.0 - t * t).max(0.0) * 5.2;
        top_pts.push(egui::pos2(x, c.y - arch));
        bot_pts.push(egui::pos2(x, c.y + arch));
    }
    painter.add(egui::Shape::line(top_pts, st));
    painter.add(egui::Shape::line(bot_pts, st));
    painter.circle_filled(c, 2.7, icon_col);
    if hidden {
        painter.line_segment(
            [egui::pos2(c.x - 8.5, c.y + 6.5), egui::pos2(c.x + 8.5, c.y - 6.5)],
            Stroke::new(1.8_f32, icon_col),
        );
    }
    resp.clicked()
}

pub(crate) fn paint_expand_fullscreen_button(
    painter: &egui::Painter,
    rect: egui::Rect,
    resp: &egui::Response,
    dark: bool,
) -> bool {
    let hot = resp.hovered() || resp.is_pointer_button_down_on();
    let bg = if hot {
        if dark {
            Color32::from_rgba_unmultiplied(54, 62, 74, 240)
        } else {
            Color32::from_rgba_unmultiplied(222, 228, 238, 245)
        }
    } else if dark {
        Color32::from_rgba_unmultiplied(24, 27, 33, 210)
    } else {
        Color32::from_rgba_unmultiplied(238, 241, 246, 220)
    };
    let stroke_col = if hot { HL_ACCENT } else { border_color(dark) };
    let icon_col = if hot { HL_ACCENT } else { text_primary(dark) };
    painter.rect_filled(rect, CornerRadius::same(4), bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0_f32, stroke_col),
        egui::StrokeKind::Inside,
    );

    let r = rect.shrink(7.0);
    let arm = 5.0_f32;
    let st = Stroke::new(1.8_f32, icon_col);
    painter.line_segment([r.left_top(), egui::pos2(r.left() + arm, r.top())], st);
    painter.line_segment([r.left_top(), egui::pos2(r.left(), r.top() + arm)], st);
    painter.line_segment([r.right_top(), egui::pos2(r.right() - arm, r.top())], st);
    painter.line_segment([r.right_top(), egui::pos2(r.right(), r.top() + arm)], st);
    painter.line_segment([r.left_bottom(), egui::pos2(r.left() + arm, r.bottom())], st);
    painter.line_segment([r.left_bottom(), egui::pos2(r.left(), r.bottom() - arm)], st);
    painter.line_segment([r.right_bottom(), egui::pos2(r.right() - arm, r.bottom())], st);
    painter.line_segment([r.right_bottom(), egui::pos2(r.right(), r.bottom() - arm)], st);

    resp.clicked()
}

pub(crate) fn draw_gizmo_center_button(
    painter: &egui::Painter,
    rect: egui::Rect,
    resp: &egui::Response,
    label: &str,
    dark: bool,
) -> bool {
    let hot = resp.hovered() || resp.is_pointer_button_down_on();
    let bg = if hot {
        if dark {
            Color32::from_rgba_unmultiplied(54, 62, 74, 235)
        } else {
            Color32::from_rgba_unmultiplied(222, 228, 238, 240)
        }
    } else if dark {
        Color32::from_rgba_unmultiplied(26, 29, 35, 200)
    } else {
        Color32::from_rgba_unmultiplied(238, 241, 246, 215)
    };
    painter.rect_filled(rect, CornerRadius::same(4), bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0_f32, if hot { HL_ACCENT } else { border_color(dark) }),
        egui::StrokeKind::Inside,
    );
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(11.5),
        text_primary(dark),
    );
    resp.clicked()
}

pub(crate) fn draw_nav_gizmo(
    painter: &egui::Painter,
    ui: &egui::Ui,
    gizmo_rect: egui::Rect,
    resp: &egui::Response,
    rotation: Quat,
    dark: bool,
    _box_bg: Color32,
) -> Option<Quat> {
    let hovered = resp.hovered() || resp.dragged();
    let center = gizmo_rect.center();
    let bg_circle = if hovered {
        if dark {
            Color32::from_rgba_unmultiplied(46, 51, 60, 175)
        } else {
            Color32::from_rgba_unmultiplied(212, 218, 228, 185)
        }
    } else if dark {
        Color32::from_rgba_unmultiplied(26, 29, 35, 130)
    } else {
        Color32::from_rgba_unmultiplied(230, 234, 240, 140)
    };
    painter.circle_filled(center, 43.0, bg_circle);
    painter.circle_stroke(
        center,
        43.0,
        Stroke::new(
            1.0_f32,
            if hovered { HL_ACCENT } else { border_color(dark) },
        ),
    );

    struct AxisHandle {
        dir: Vec3,
        label: &'static str,
        positive: bool,
        color: Color32,
        snap_rot: Quat,
    }

    let handles = [
        AxisHandle {
            dir: Vec3::X,
            label: "X",
            positive: true,
            color: Color32::from_rgb(235, 78, 78),
            snap_rot: Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2),
        },
        AxisHandle {
            dir: Vec3::NEG_X,
            label: "-X",
            positive: false,
            color: Color32::from_rgb(235, 78, 78),
            snap_rot: Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        },
        AxisHandle {
            dir: Vec3::Y,
            label: "Y",
            positive: true,
            color: Color32::from_rgb(82, 204, 96),
            snap_rot: Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
        },
        AxisHandle {
            dir: Vec3::NEG_Y,
            label: "-Y",
            positive: false,
            color: Color32::from_rgb(82, 204, 96),
            snap_rot: Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2),
        },
        AxisHandle {
            dir: Vec3::Z,
            label: "Z",
            positive: true,
            color: Color32::from_rgb(76, 152, 248),
            snap_rot: Quat::IDENTITY,
        },
        AxisHandle {
            dir: Vec3::NEG_Z,
            label: "-Z",
            positive: false,
            color: Color32::from_rgb(76, 152, 248),
            snap_rot: Quat::from_rotation_y(std::f32::consts::PI),
        },
    ];

    let arm_len = 30.0_f32;
    let mut projected: Vec<(usize, Vec3, egui::Pos2)> = handles
        .iter()
        .enumerate()
        .map(|(i, h)| {
            let v = rotation * h.dir;
            let pos = center + egui::vec2(v.x, -v.y) * arm_len;
            (i, v, pos)
        })
        .collect();
    // Back-to-front depth sort (+Z points out of the screen toward viewer)
    projected.sort_by(|a, b| a.1.z.total_cmp(&b.1.z));

    let pointer_pos = ui.input(|i| i.pointer.hover_pos().or(i.pointer.interact_pos()));
    let mut hovered_idx: Option<usize> = None;
    if let Some(pp) = pointer_pos {
        if gizmo_rect.contains(pp) {
            // Check front-most first
            for &(idx, _, pos) in projected.iter().rev() {
                if pp.distance(pos) <= 12.0 {
                    hovered_idx = Some(idx);
                    break;
                }
            }
        }
    }

    for &(idx, v, pos) in &projected {
        let h = &handles[idx];
        let is_hot = hovered_idx == Some(idx);
        let depth_alpha = if v.z >= -0.05 { 245 } else { 155 };
        let line_color = Color32::from_rgba_unmultiplied(
            h.color.r(),
            h.color.g(),
            h.color.b(),
            if h.positive || is_hot { depth_alpha } else { 125 },
        );

        if h.positive || is_hot || v.z > -0.25 {
            painter.line_segment(
                [center, pos],
                Stroke::new(if h.positive { 2.2_f32 } else { 1.3_f32 }, line_color),
            );
        }

        if h.positive {
            let radius = if is_hot { 10.0 } else { 8.5 };
            let fill = if is_hot {
                h.color
            } else {
                Color32::from_rgba_unmultiplied(h.color.r(), h.color.g(), h.color.b(), depth_alpha)
            };
            painter.circle_filled(pos, radius, fill);
            if is_hot {
                painter.circle_stroke(pos, radius + 1.0, Stroke::new(1.5_f32, Color32::WHITE));
            }
            painter.text(
                pos,
                egui::Align2::CENTER_CENTER,
                h.label,
                egui::FontId::proportional(10.5),
                Color32::from_rgb(16, 18, 22),
            );
        } else {
            let radius = if is_hot { 8.5 } else { 6.2 };
            let neg_fill = if is_hot {
                h.color
            } else if dark {
                Color32::from_rgba_unmultiplied(28, 32, 38, depth_alpha)
            } else {
                Color32::from_rgba_unmultiplied(238, 241, 246, depth_alpha)
            };
            painter.circle_filled(pos, radius, neg_fill);
            painter.circle_stroke(pos, radius, Stroke::new(1.6_f32, line_color));
            if is_hot {
                painter.text(
                    pos,
                    egui::Align2::CENTER_CENTER,
                    h.label,
                    egui::FontId::proportional(9.0),
                    Color32::from_rgb(16, 18, 22),
                );
            }
        }
    }

    if resp.clicked() {
        if let Some(idx) = hovered_idx {
            return Some(handles[idx].snap_rot);
        }
    }
    None
}

pub(crate) struct SfmSceneRenderEnv<'a> {
    pub preset: InGameEnvPreset,
    pub lights: &'a [SfmSceneLight],
    pub active: bool,
    pub draw_stage_floor: bool,
    pub draw_studio_shadow: bool,
    pub studio_floor: StudioFloorStyle,
    pub white_light_yup: Option<Vec3>,
    pub fog_enabled: bool,
    pub variant_submodels: &'a [usize],
    pub variant_tex_frames: &'a [usize],
    pub variant_tex_colors: &'a [[f32; 3]],
}

impl Default for SfmSceneRenderEnv<'static> {
    fn default() -> Self {
        Self {
            preset: InGameEnvPreset::StudioTcc,
            lights: &[],
            active: false,
            draw_stage_floor: false,
            draw_studio_shadow: false,
            studio_floor: StudioFloorStyle::Smooth,
            white_light_yup: None,
            fog_enabled: true,
            variant_submodels: &[],
            variant_tex_frames: &[],
            variant_tex_colors: &[],
        }
    }
}

pub(crate) fn env_atmosphere(preset: InGameEnvPreset) -> ([f32; 3], [f32; 3], [f32; 3], f32, f32, Color32) {
    // Returns: (ambient_top, ambient_bot, fog_rgb, fog_density, exposure, sky_clear_color)
    match preset {
        InGameEnvPreset::StudioTcc => (
            [0.24, 0.26, 0.30],
            [0.10, 0.11, 0.13],
            [0.08, 0.09, 0.11],
            0.0,
            0.0,
            HL_WELL,
        ),
        InGameEnvPreset::SfmFourLightKit => (
            [0.038, 0.044, 0.062],
            [0.012, 0.016, 0.024],
            [0.025, 0.028, 0.038],
            0.14,
            1.18,
            Color32::from_rgb(16, 18, 24),
        ),
        InGameEnvPreset::L4d2Daylight => (
            [0.42, 0.48, 0.58],
            [0.24, 0.22, 0.20],
            [0.54, 0.62, 0.72],
            0.22,
            1.08,
            Color32::from_rgb(122, 146, 174),
        ),
        InGameEnvPreset::L4d2NightFlashlight => (
            [0.04, 0.05, 0.09],
            [0.02, 0.02, 0.04],
            [0.09, 0.08, 0.11],
            0.55,
            1.22,
            Color32::from_rgb(18, 17, 24),
        ),
        InGameEnvPreset::Tf2Stage => (
            [0.34, 0.33, 0.36],
            [0.16, 0.19, 0.24],
            [0.14, 0.16, 0.20],
            0.12,
            1.12,
            Color32::from_rgb(32, 37, 46),
        ),
        InGameEnvPreset::Hl2City17 => (
            [0.30, 0.36, 0.42],
            [0.16, 0.18, 0.20],
            [0.38, 0.44, 0.50],
            0.42,
            1.06,
            Color32::from_rgb(92, 108, 122),
        ),
        InGameEnvPreset::Portal2Chamber => (
            [0.54, 0.62, 0.70],
            [0.24, 0.26, 0.30],
            [0.64, 0.72, 0.80],
            0.14,
            1.05,
            Color32::from_rgb(208, 218, 228),
        ),
    }
}

/// Smooth atmospheric studio horizon backdrop matching Model Assembler / SFM (zero circular banding).
fn draw_studio_vignette_backdrop(painter: &egui::Painter, rect: egui::Rect) {
    let top_col = Color32::from_rgb(31, 33, 37);
    let mist_col = Color32::from_rgb(47, 49, 55);
    let bot_col = Color32::from_rgb(34, 36, 40);
    let y_mist = rect.top() + rect.height() * 0.60;

    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top_col);
    mesh.colored_vertex(rect.right_top(), top_col);
    mesh.colored_vertex(egui::pos2(rect.left(), y_mist), mist_col);
    mesh.colored_vertex(egui::pos2(rect.right(), y_mist), mist_col);
    mesh.colored_vertex(rect.left_bottom(), bot_col);
    mesh.colored_vertex(rect.right_bottom(), bot_col);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    mesh.add_triangle(2, 3, 4);
    mesh.add_triangle(3, 5, 4);
    painter.add(egui::Shape::mesh(mesh));
}

fn draw_stage_backdrop(
    painter: &egui::Painter,
    rect: egui::Rect,
    preset: InGameEnvPreset,
) {
    let (sky_top, horizon, ground_bot) = match preset {
        InGameEnvPreset::L4d2Daylight => (
            Color32::from_rgb(88, 126, 174),
            Color32::from_rgb(174, 194, 212),
            Color32::from_rgb(56, 54, 52),
        ),
        InGameEnvPreset::L4d2NightFlashlight => (
            Color32::from_rgb(10, 11, 18),
            Color32::from_rgb(28, 22, 42),
            Color32::from_rgb(16, 14, 22),
        ),
        InGameEnvPreset::Tf2Stage => (
            Color32::from_rgb(84, 134, 182),
            Color32::from_rgb(228, 176, 120),
            Color32::from_rgb(92, 58, 40),
        ),
        InGameEnvPreset::Hl2City17 => (
            Color32::from_rgb(54, 68, 82),
            Color32::from_rgb(122, 138, 148),
            Color32::from_rgb(42, 46, 50),
        ),
        InGameEnvPreset::Portal2Chamber => (
            Color32::from_rgb(222, 228, 236),
            Color32::from_rgb(190, 204, 218),
            Color32::from_rgb(96, 108, 122),
        ),
        InGameEnvPreset::SfmFourLightKit | InGameEnvPreset::StudioTcc => (
            Color32::from_rgb(16, 18, 26),
            Color32::from_rgb(28, 32, 44),
            Color32::from_rgb(14, 15, 20),
        ),
    };

    let mid_y = rect.top() + rect.height() * 0.62;
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), sky_top);
    mesh.colored_vertex(rect.right_top(), sky_top);
    mesh.colored_vertex(egui::pos2(rect.left(), mid_y), horizon);
    mesh.colored_vertex(egui::pos2(rect.right(), mid_y), horizon);
    mesh.colored_vertex(rect.left_bottom(), ground_bot);
    mesh.colored_vertex(rect.right_bottom(), ground_bot);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    mesh.add_triangle(2, 3, 4);
    mesh.add_triangle(3, 5, 4);
    painter.add(egui::Shape::mesh(mesh));

    // Subtle atmospheric game landmarks (Citadel / Fairground lights / Aperture strip)
    if preset == InGameEnvPreset::Hl2City17 {
        let cx = rect.left() + rect.width() * 0.78;
        let tower = egui::Rect::from_min_max(
            egui::pos2(cx - 18.0, rect.top() + rect.height() * 0.10),
            egui::pos2(cx + 18.0, mid_y + 12.0),
        );
        painter.rect_filled(tower, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(24, 30, 38, 120));
    } else if preset == InGameEnvPreset::L4d2NightFlashlight {
        let wx = rect.left() + rect.width() * 0.22;
        let wy = mid_y - rect.height() * 0.18;
        painter.circle_stroke(
            egui::pos2(wx, wy),
            rect.height() * 0.16,
            Stroke::new(2.0_f32, Color32::from_rgba_unmultiplied(255, 168, 76, 75)),
        );
    } else if preset == InGameEnvPreset::Portal2Chamber {
        painter.line_segment(
            [egui::pos2(rect.left(), mid_y), egui::pos2(rect.right(), mid_y)],
            Stroke::new(2.5_f32, Color32::from_rgba_unmultiplied(72, 198, 255, 160)),
        );
    }
}

pub(crate) fn build_sfm_preset_lights(
    preset: InGameEnvPreset,
    midpoint: Vec3,
    radius: f32,
) -> Vec<SfmSceneLight> {
    let r = radius.max(18.0);
    match preset {
        InGameEnvPreset::StudioTcc => vec![SfmSceneLight {
            name: "Key Light (SFM)".into(),
            enabled: true,
            kind: SfmLightKind::Point,
            pos_yup: midpoint + Vec3::new(r * 1.4, r * 1.2, r * 1.6),
            aim_offset_yup: Vec3::ZERO,
            color: [255, 246, 234],
            intensity: 1.35,
            range: r * 4.5,
            cone_fov_deg: 55.0,
        }],
        // Exact Valve SFM `create_lights.py` 4-light studio setup (Key, Bounce, Fill, Rim)
        InGameEnvPreset::SfmFourLightKit => vec![
            SfmSceneLight {
                name: "Key Light (Calida)".into(),
                enabled: true,
                kind: SfmLightKind::Spot,
                pos_yup: midpoint + Vec3::new(r * 1.45, r * 0.85, r * 1.45),
                aim_offset_yup: Vec3::ZERO,
                color: [255, 214, 198],
                intensity: 1.65,
                range: r * 5.0,
                cone_fov_deg: 52.0,
            },
            SfmSceneLight {
                name: "Fill Light".into(),
                enabled: true,
                kind: SfmLightKind::Point,
                pos_yup: midpoint + Vec3::new(-r * 1.65, r * 0.35, r * 1.35),
                aim_offset_yup: Vec3::ZERO,
                color: [232, 240, 255],
                intensity: 0.72,
                range: r * 5.0,
                cone_fov_deg: 65.0,
            },
            SfmSceneLight {
                name: "Bounce Light (Cian)".into(),
                enabled: true,
                kind: SfmLightKind::Point,
                pos_yup: midpoint + Vec3::new(r * 0.35, -r * 0.95, r * 1.15),
                aim_offset_yup: Vec3::ZERO,
                color: [150, 227, 227],
                intensity: 0.45,
                range: r * 4.0,
                cone_fov_deg: 75.0,
            },
            SfmSceneLight {
                name: "Rim Light (Contraluz)".into(),
                enabled: true,
                kind: SfmLightKind::Spot,
                pos_yup: midpoint + Vec3::new(-r * 1.10, r * 0.95, -r * 1.75),
                aim_offset_yup: Vec3::ZERO,
                color: [195, 224, 255],
                intensity: 2.10,
                range: r * 5.5,
                cone_fov_deg: 58.0,
            },
        ],
        InGameEnvPreset::L4d2Daylight => vec![
            SfmSceneLight {
                name: "Sol (light_environment)".into(),
                enabled: true,
                kind: SfmLightKind::Directional,
                pos_yup: midpoint + Vec3::new(r * 1.5, r * 2.2, r * 1.4),
                aim_offset_yup: Vec3::ZERO,
                color: [255, 246, 222],
                intensity: 1.35,
                range: r * 8.0,
                cone_fov_deg: 60.0,
            },
            SfmSceneLight {
                name: "Rebote Asfalto".into(),
                enabled: true,
                kind: SfmLightKind::Point,
                pos_yup: midpoint + Vec3::new(-r * 1.1, -r * 0.6, r * 1.2),
                aim_offset_yup: Vec3::ZERO,
                color: [186, 206, 232],
                intensity: 0.55,
                range: r * 5.0,
                cone_fov_deg: 70.0,
            },
        ],
        InGameEnvPreset::L4d2NightFlashlight => vec![
            SfmSceneLight {
                name: "Linterna (env_projected)".into(),
                enabled: true,
                kind: SfmLightKind::Spot,
                pos_yup: midpoint + Vec3::new(r * 0.55, r * 0.35, r * 2.1),
                aim_offset_yup: Vec3::ZERO,
                color: [255, 248, 230],
                intensity: 2.25,
                range: r * 5.5,
                cone_fov_deg: 45.0,
            },
            SfmSceneLight {
                name: "Luna Nocturna".into(),
                enabled: true,
                kind: SfmLightKind::Directional,
                pos_yup: midpoint + Vec3::new(-r * 1.2, r * 1.6, -r * 1.5),
                aim_offset_yup: Vec3::ZERO,
                color: [108, 146, 224],
                intensity: 0.78,
                range: r * 6.0,
                cone_fov_deg: 60.0,
            },
        ],
        InGameEnvPreset::Tf2Stage => vec![
            SfmSceneLight {
                name: "Luz Calida Escenario".into(),
                enabled: true,
                kind: SfmLightKind::Spot,
                pos_yup: midpoint + Vec3::new(r * 1.35, r * 1.05, r * 1.5),
                aim_offset_yup: Vec3::ZERO,
                color: [255, 224, 186],
                intensity: 1.55,
                range: r * 5.5,
                cone_fov_deg: 62.0,
            },
            SfmSceneLight {
                name: "Relleno Frio".into(),
                enabled: true,
                kind: SfmLightKind::Point,
                pos_yup: midpoint + Vec3::new(-r * 1.6, r * 0.35, r * 1.1),
                aim_offset_yup: Vec3::ZERO,
                color: [122, 168, 228],
                intensity: 0.95,
                range: r * 5.0,
                cone_fov_deg: 70.0,
            },
            SfmSceneLight {
                name: "Rim TF2".into(),
                enabled: true,
                kind: SfmLightKind::Spot,
                pos_yup: midpoint + Vec3::new(0.0, r * 1.1, -r * 1.85),
                aim_offset_yup: Vec3::ZERO,
                color: [255, 240, 215],
                intensity: 1.65,
                range: r * 5.0,
                cone_fov_deg: 60.0,
            },
        ],
        InGameEnvPreset::Hl2City17 => vec![
            SfmSceneLight {
                name: "Cielo Nublado C17".into(),
                enabled: true,
                kind: SfmLightKind::Directional,
                pos_yup: midpoint + Vec3::new(-r * 1.1, r * 2.0, r * 1.3),
                aim_offset_yup: Vec3::ZERO,
                color: [204, 220, 234],
                intensity: 1.20,
                range: r * 7.0,
                cone_fov_deg: 65.0,
            },
            SfmSceneLight {
                name: "Reflejo Urbano".into(),
                enabled: true,
                kind: SfmLightKind::Point,
                pos_yup: midpoint + Vec3::new(r * 1.3, r * 0.4, -r * 1.2),
                aim_offset_yup: Vec3::ZERO,
                color: [164, 186, 206],
                intensity: 0.78,
                range: r * 5.0,
                cone_fov_deg: 70.0,
            },
        ],
        InGameEnvPreset::Portal2Chamber => vec![
            SfmSceneLight {
                name: "Panel Aperture".into(),
                enabled: true,
                kind: SfmLightKind::Spot,
                pos_yup: midpoint + Vec3::new(r * 1.0, r * 2.2, r * 1.4),
                aim_offset_yup: Vec3::ZERO,
                color: [232, 244, 255],
                intensity: 1.65,
                range: r * 6.5,
                cone_fov_deg: 58.0,
            },
            SfmSceneLight {
                name: "Acento Portal Azul".into(),
                enabled: true,
                kind: SfmLightKind::Point,
                pos_yup: midpoint + Vec3::new(-r * 1.4, r * 0.5, r * 0.6),
                aim_offset_yup: Vec3::ZERO,
                color: [86, 188, 255],
                intensity: 0.95,
                range: r * 4.5,
                cone_fov_deg: 70.0,
            },
        ],
    }
}

pub(crate) fn upload_model_to_gpu(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    gpu: &mut MdlGpuState,
    model: &BakedModel,
    textures: &[Option<ResolvedTexture>],
) {
    // Build expansive studio ground grid + X/Y/Z axis lines
    let min_v = Vec3::from_array(model.hull_min);
    let max_v = Vec3::from_array(model.hull_max);
    let extent = (max_v - min_v).max_element().max(16.0);
    let half = (extent * 12.0).clamp(640.0, 6144.0);
    let floor_y = min_v.y;
    let cx = (min_v.x + max_v.x) * 0.5;
    let cz = (min_v.z + max_v.z) * 0.5;
    let mut grid_verts = Vec::new();
    let divisions = 64i32;
    let step = (half * 2.0) / divisions as f32;
    for i in -divisions..=divisions {
        let offset = (i as f32) * (step * 0.5);
        let is_major = i == 0 || i % 8 == 0;
        let col = if is_major { [0.27, 0.30, 0.36] } else { [0.16, 0.18, 0.22] };
        grid_verts.push(GpuVertex { pos: [cx - half, floor_y, cz + offset], normal: col, uv: [0.0, 0.0] });
        grid_verts.push(GpuVertex { pos: [cx + half, floor_y, cz + offset], normal: col, uv: [0.0, 0.0] });
        grid_verts.push(GpuVertex { pos: [cx + offset, floor_y, cz - half], normal: col, uv: [0.0, 0.0] });
        grid_verts.push(GpuVertex { pos: [cx + offset, floor_y, cz + half], normal: col, uv: [0.0, 0.0] });
    }
    let axis_len = (extent * 1.4).clamp(24.0, 256.0);
    grid_verts.push(GpuVertex { pos: [cx, floor_y + 0.01, cz], normal: [0.90, 0.32, 0.32], uv: [0.0, 0.0] });
    grid_verts.push(GpuVertex { pos: [cx + axis_len, floor_y + 0.01, cz], normal: [0.90, 0.32, 0.32], uv: [0.0, 0.0] });
    grid_verts.push(GpuVertex { pos: [cx, floor_y + 0.01, cz], normal: [0.30, 0.80, 0.45], uv: [0.0, 0.0] });
    grid_verts.push(GpuVertex { pos: [cx, floor_y + axis_len, cz], normal: [0.30, 0.80, 0.45], uv: [0.0, 0.0] });
    grid_verts.push(GpuVertex { pos: [cx, floor_y + 0.01, cz], normal: [0.35, 0.65, 0.95], uv: [0.0, 0.0] });
    grid_verts.push(GpuVertex { pos: [cx, floor_y + 0.01, cz + axis_len], normal: [0.35, 0.65, 0.95], uv: [0.0, 0.0] });
    gpu.grid_vertex_count = grid_verts.len() as u32;
    gpu.grid_buf = Some(wgpu::util::DeviceExt::create_buffer_init(
        device,
        &wgpu::util::BufferInitDescriptor {
            label: Some("MdlGridBuf"),
            contents: bytemuck::cast_slice(&grid_verts),
            usage: wgpu::BufferUsages::VERTEX,
        },
    ));

    // In-game lit floor stage quad around model base (world-space tiles + contact shadow + spotlights)
    let sh = (extent * 9.0).clamp(320.0, 2048.0);
    let fy = floor_y - 0.04;
    let stage_verts = [
        GpuVertex { pos: [cx - sh, fy, cz - sh], normal: [0.0, 1.0, 0.0], uv: [0.0, 0.0] },
        GpuVertex { pos: [cx - sh, fy, cz + sh], normal: [0.0, 1.0, 0.0], uv: [0.0, 16.0] },
        GpuVertex { pos: [cx + sh, fy, cz + sh], normal: [0.0, 1.0, 0.0], uv: [16.0, 16.0] },
        GpuVertex { pos: [cx - sh, fy, cz - sh], normal: [0.0, 1.0, 0.0], uv: [0.0, 0.0] },
        GpuVertex { pos: [cx + sh, fy, cz + sh], normal: [0.0, 1.0, 0.0], uv: [16.0, 16.0] },
        GpuVertex { pos: [cx + sh, fy, cz - sh], normal: [0.0, 1.0, 0.0], uv: [16.0, 0.0] },
    ];
    gpu.stage_vertex_count = stage_verts.len() as u32;
    gpu.stage_buf = Some(wgpu::util::DeviceExt::create_buffer_init(
        device,
        &wgpu::util::BufferInitDescriptor {
            label: Some("MdlStageFloorBuf"),
            contents: bytemuck::cast_slice(&stage_verts),
            usage: wgpu::BufferUsages::VERTEX,
        },
    ));

    let verts: Vec<GpuVertex> = model
        .vertices
        .iter()
        .map(|v| GpuVertex {
            pos: v.pos,
            normal: v.normal,
            uv: v.uv,
        })
        .collect();
    if verts.is_empty() {
        gpu.vertex_buf = None;
        gpu.submeshes.clear();
        return;
    }

    gpu.vertex_buf = Some(wgpu::util::DeviceExt::create_buffer_init(
        device,
        &wgpu::util::BufferInitDescriptor {
            label: Some("MdlVertexBuf"),
            contents: bytemuck::cast_slice(&verts),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        },
    ));

    gpu.submeshes = build_gpu_submeshes(device, model);
    gpu.textures = build_gpu_textures(device, queue, gpu, textures);
}

fn build_gpu_submeshes(
    device: &wgpu::Device,
    model: &BakedModel,
) -> Vec<GpuSubMesh> {
    let mut submeshes = Vec::new();
    for mesh in &model.meshes {
        if mesh.indices.is_empty() {
            continue;
        }
        let tri_buf = wgpu::util::DeviceExt::create_buffer_init(
            device,
            &wgpu::util::BufferInitDescriptor {
                label: Some("MdlTriIndices"),
                contents: bytemuck::cast_slice(&mesh.indices),
                usage: wgpu::BufferUsages::INDEX,
            },
        );
        let mut wire_indices = Vec::with_capacity(mesh.indices.len() * 2);
        for tri in mesh.indices.chunks_exact(3) {
            wire_indices.extend_from_slice(&[tri[0], tri[1], tri[1], tri[2], tri[2], tri[0]]);
        }
        let wire_buf = wgpu::util::DeviceExt::create_buffer_init(
            device,
            &wgpu::util::BufferInitDescriptor {
                label: Some("MdlWireIndices"),
                contents: bytemuck::cast_slice(&wire_indices),
                usage: wgpu::BufferUsages::INDEX,
            },
        );
        submeshes.push(GpuSubMesh {
            tri_index_buf: tri_buf,
            tri_index_count: mesh.indices.len() as u32,
            wire_index_buf: wire_buf,
            wire_index_count: wire_indices.len() as u32,
            material_index: mesh.material_index,
            bodypart_idx: mesh.bodypart_idx,
            submodel_idx: mesh.submodel_idx,
        });
    }
    submeshes
}

fn build_gpu_textures(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    gpu: &MdlGpuState,
    textures: &[Option<ResolvedTexture>],
) -> Vec<Option<GpuMaterialTex>> {
    let mut out = Vec::with_capacity(textures.len());
    for tex_opt in textures {
        if let Some(tex) = tex_opt {
            let view = upload_rgba_bytes(device, queue, tex.width, tex.height, &tex.rgba);
            let bump_view = tex
                .bump_rgba
                .as_ref()
                .map(|(bd, bw, bh)| upload_rgba_bytes(device, queue, *bw, *bh, bd));
            let bump_ref = bump_view.as_ref().unwrap_or(&gpu.flat_normal_view);
            let bg = create_tex_bind_group(
                device,
                &gpu.tex_bgl,
                &view,
                &gpu.matcap_view,
                bump_ref,
                &gpu.sampler,
            );
            let mut frame_bind_groups = Vec::with_capacity(1 + tex.extra_frames.len());
            frame_bind_groups.push(create_tex_bind_group(
                device,
                &gpu.tex_bgl,
                &view,
                &gpu.matcap_view,
                bump_ref,
                &gpu.sampler,
            ));
            for (fd, fw, fh) in &tex.extra_frames {
                let fv = upload_rgba_bytes(device, queue, *fw, *fh, fd);
                frame_bind_groups.push(create_tex_bind_group(
                    device,
                    &gpu.tex_bgl,
                    &fv,
                    &gpu.matcap_view,
                    bump_ref,
                    &gpu.sampler,
                ));
            }
            out.push(Some(GpuMaterialTex {
                bind_group: bg,
                frame_bind_groups,
                transparency: tex.transparency,
                alpha_test_ref: tex.alpha_test_ref,
                shader_props: tex.shader_props,
                no_draw: tex.no_draw,
            }));
        } else {
            out.push(None);
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn update_posed_vertices_on_gpu(
    queue: &wgpu::Queue,
    gpu: &mut MdlGpuState,
    vertices: &[vpkedit_core::mdl::MdlVertex],
) {
    let Some(ref vbuf) = gpu.vertex_buf else { return };
    let verts: Vec<GpuVertex> = vertices
        .iter()
        .map(|v| GpuVertex {
            pos: v.pos,
            normal: v.normal,
            uv: v.uv,
        })
        .collect();
    let byte_len = std::mem::size_of_val(verts.as_slice()) as u64;
    if byte_len == vbuf.size() {
        queue.write_buffer(vbuf, 0, bytemuck::cast_slice(&verts));
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_model_pass(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    gpu: &mut MdlGpuState,
    model: &BakedModel,
    skin: usize,
    shading_mode: ShadingMode,
    backface_culling: bool,
    show_grid: bool,
    clay_missing_tex: bool,
    fov: f32,
    target: Vec3,
    distance: f32,
    rotation: Quat,
    is_dark: bool,
    bg_color: Color32,
) {
    render_model_pass_sfm(
        device,
        queue,
        gpu,
        model,
        skin,
        shading_mode,
        backface_culling,
        show_grid,
        clay_missing_tex,
        fov,
        target,
        distance,
        rotation,
        is_dark,
        bg_color,
        &SfmSceneRenderEnv::default(),
    );
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_model_pass_sfm(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    gpu: &mut MdlGpuState,
    model: &BakedModel,
    skin: usize,
    shading_mode: ShadingMode,
    backface_culling: bool,
    show_grid: bool,
    clay_missing_tex: bool,
    fov: f32,
    target: Vec3,
    distance: f32,
    rotation: Quat,
    is_dark: bool,
    bg_color: Color32,
    sfm_env: &SfmSceneRenderEnv<'_>,
) {
    let Some(ref rt) = gpu.render_target else {
        return;
    };

    let aspect = (rt.width as f32) / (rt.height.max(1) as f32);
    let near = (distance * 0.002).clamp(0.05, 4.0);
    let far = (distance * 24.0).max(32768.0);
    let proj = Mat4::perspective_rh(fov.to_radians(), aspect, near, far);
    // Correct orbit around target: translate(0, 0, -distance) * rotate * translate(-target)
    let view = Mat4::from_translation(Vec3::new(0.0, 0.0, -distance))
        * Mat4::from_quat(rotation)
        * Mat4::from_translation(-target);
    let mvp = proj * view;
    let normal_mat = view.inverse().transpose();
    let eye_pos_light = match sfm_env.white_light_yup {
        Some(lp) => {
            let lv = view.transform_point3(lp);
            [lv.x, lv.y, lv.z, 1.0]
        }
        None => [0.0, 0.0, distance, 0.0],
    };

    let (amb_top, amb_bot, fog_rgb, fog_dens, exposure, _) = env_atmosphere(sfm_env.preset);
    let mut lights_pos = [[0.0f32; 4]; 6];
    let mut lights_dir = [[0.0f32; 4]; 6];
    let mut lights_col = [[0.0f32; 4]; 6];
    let mut light_count = 0usize;
    let min_v = Vec3::from_array(model.hull_min);
    let max_v = Vec3::from_array(model.hull_max);
    let model_mid = (min_v + max_v) * 0.5;
    let model_radius = ((max_v - model_mid).length() * 0.55).clamp(10.0, 128.0);

    if sfm_env.active {
        for l in sfm_env.lights.iter().filter(|l| l.enabled).take(6) {
            let l_view = view.transform_point3(l.pos_yup);
            let aim_world = model_mid + l.aim_offset_yup;
            let dir_world = (aim_world - l.pos_yup).normalize_or(Vec3::NEG_Z);
            let dir_view = view.transform_vector3(dir_world).normalize_or(Vec3::NEG_Z);
            let cos_outer = (l.cone_fov_deg * 0.5).clamp(5.0, 85.0).to_radians().cos();
            lights_pos[light_count] = [l_view.x, l_view.y, l_view.z, (l.kind as i32) as f32];
            lights_dir[light_count] = [dir_view.x, dir_view.y, dir_view.z, cos_outer];
            lights_col[light_count] = [
                (l.color[0] as f32 / 255.0) * l.intensity,
                (l.color[1] as f32 / 255.0) * l.intensity,
                (l.color[2] as f32 / 255.0) * l.intensity,
                l.range.max(12.0),
            ];
            light_count += 1;
        }
    }

    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("MdlRenderEncoder"),
    });

    {
        let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("MdlRenderPass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &rt.color_view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: bg_color.r() as f64 / 255.0,
                        g: bg_color.g() as f64 / 255.0,
                        b: bg_color.b() as f64 / 255.0,
                        a: bg_color.a() as f64 / 255.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &rt.depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0),
                    store: wgpu::StoreOp::Discard,
                }),
            }),
            ..Default::default()
        });

        let mut slot_idx = 0u32;

        // Optional Studio configurable floor (Smooth / Checkerboard / Concrete / None) OR SFM floor stage
        if sfm_env.draw_studio_shadow && sfm_env.white_light_yup.is_none() && gpu.stage_vertex_count > 0 {
            if let Some(ref sbuf) = gpu.stage_buf {
                let floor_flags = if sfm_env.active && light_count > 0 { 8.0 } else { 0.0 };
                let studio_floor_uniforms = MdlUniforms {
                    mvp: mvp.to_cols_array_2d(),
                    mv: view.to_cols_array_2d(),
                    normal_mat: normal_mat.to_cols_array_2d(),
                    eye_pos: [model_mid.x, min_v.y, model_mid.z, 0.0],
                    params: [9.0, 0.0, if is_dark { 1.0 } else { 0.0 }, 0.0],
                    mat_props: [0.0, 0.0, 18.0, floor_flags],
                    mat_fresnel: [0.0; 4],
                    ambient_top: [amb_top[0], amb_top[1], amb_top[2], 4.0],
                    ambient_bot: [amb_bot[0], amb_bot[1], amb_bot[2], min_v.y],
                    fog_params: [0.0; 4],
                    scene_params: [
                        light_count as f32,
                        if sfm_env.active { 1.0 } else { 0.0 },
                        (sfm_env.studio_floor as u8) as f32,
                        model_radius,
                    ],
                    lights_pos,
                    lights_dir,
                    lights_col,
                    mat_tint: [1.0, 1.0, 1.0, 1.0],
                };
                let dyn_offset = slot_idx * gpu.uniform_stride;
                queue.write_buffer(&gpu.uniform_buf, dyn_offset as u64, bytemuck::bytes_of(&studio_floor_uniforms));
                slot_idx += 1;

                rpass.set_pipeline(&gpu.pipeline_blend);
                rpass.set_bind_group(0, &gpu.uniform_bg, &[dyn_offset]);
                rpass.set_bind_group(1, &gpu.checker_bg, &[]);
                rpass.set_vertex_buffer(0, sbuf.slice(..));
                rpass.draw(0..gpu.stage_vertex_count, 0..1);
            }
        } else if sfm_env.draw_stage_floor && sfm_env.active && sfm_env.white_light_yup.is_none() && gpu.stage_vertex_count > 0 {
            if let Some(ref sbuf) = gpu.stage_buf {
                let stage_uniforms = MdlUniforms {
                    mvp: mvp.to_cols_array_2d(),
                    mv: view.to_cols_array_2d(),
                    normal_mat: normal_mat.to_cols_array_2d(),
                    eye_pos: [model_mid.x, min_v.y, model_mid.z, 0.0],
                    params: [6.0, 0.0, if is_dark { 1.0 } else { 0.0 }, 0.0],
                    mat_props: [0.0, 0.12, 24.0, 8.0],
                    mat_fresnel: [0.02, 0.15, 0.4, 0.0],
                    ambient_top: [amb_top[0], amb_top[1], amb_top[2], 4.0],
                    ambient_bot: [amb_bot[0], amb_bot[1], amb_bot[2], min_v.y],
                    fog_params: [fog_rgb[0], fog_rgb[1], fog_rgb[2], fog_dens],
                    scene_params: [light_count as f32, exposure, 0.62, model_radius],
                    lights_pos,
                    lights_dir,
                    lights_col,
                    mat_tint: [1.0, 1.0, 1.0, 1.0],
                };
                let dyn_offset = slot_idx * gpu.uniform_stride;
                queue.write_buffer(&gpu.uniform_buf, dyn_offset as u64, bytemuck::bytes_of(&stage_uniforms));
                slot_idx += 1;

                rpass.set_pipeline(&gpu.pipeline_blend);
                rpass.set_bind_group(0, &gpu.uniform_bg, &[dyn_offset]);
                rpass.set_bind_group(1, &gpu.checker_bg, &[]);
                rpass.set_vertex_buffer(0, sbuf.slice(..));
                rpass.draw(0..gpu.stage_vertex_count, 0..1);
            }
        }

        // Draw studio floor reference grid + XYZ axes (hidden in Studio mode, dark light-test, or in-game stage floor)
        if show_grid
            && !sfm_env.draw_studio_shadow
            && sfm_env.white_light_yup.is_none()
            && !sfm_env.draw_stage_floor
            && gpu.grid_vertex_count > 0
        {
            if let Some(ref gbuf) = gpu.grid_buf {
                let grid_uniforms = MdlUniforms {
                    mvp: mvp.to_cols_array_2d(),
                    mv: view.to_cols_array_2d(),
                    normal_mat: normal_mat.to_cols_array_2d(),
                    eye_pos: eye_pos_light,
                    params: [5.0, 0.0, if is_dark { 1.0 } else { 0.0 }, 0.0],
                    mat_props: [0.0; 4],
                    mat_fresnel: [0.0; 4],
                    ambient_top: [0.0; 4],
                    ambient_bot: [0.0; 4],
                    fog_params: [0.0; 4],
                    scene_params: [0.0; 4],
                    lights_pos: [[0.0; 4]; 6],
                    lights_dir: [[0.0; 4]; 6],
                    lights_col: [[0.0; 4]; 6],
                    mat_tint: [1.0, 1.0, 1.0, 1.0],
                };
                let dyn_offset = slot_idx * gpu.uniform_stride;
                queue.write_buffer(&gpu.uniform_buf, dyn_offset as u64, bytemuck::bytes_of(&grid_uniforms));
                slot_idx += 1;

                rpass.set_pipeline(&gpu.pipeline_wire);
                rpass.set_bind_group(0, &gpu.uniform_bg, &[dyn_offset]);
                rpass.set_bind_group(1, &gpu.checker_bg, &[]);
                rpass.set_vertex_buffer(0, gbuf.slice(..));
                rpass.draw(0..gpu.grid_vertex_count, 0..1);
            }
        }

        if let Some(ref vbuf) = gpu.vertex_buf {
            rpass.set_vertex_buffer(0, vbuf.slice(..));

            // Sort into opaque / alpha-test / translucent, skipping inactive bodygroup submodels
            let mut pass_list: [Vec<(usize, Option<usize>)>; 3] = [Vec::new(), Vec::new(), Vec::new()];
            for (mi, mesh) in gpu.submeshes.iter().enumerate() {
                if let Some(&active_sm) = sfm_env.variant_submodels.get(mesh.bodypart_idx) {
                    if mesh.submodel_idx != active_sm {
                        continue;
                    }
                }
                let tex_idx = resolve_skin_texture_index(model, skin, mesh.material_index);
                if tex_idx
                    .and_then(|ti| gpu.textures.get(ti))
                    .and_then(|o| o.as_ref())
                    .is_some_and(|t| t.no_draw)
                {
                    continue;
                }
                let mode = tex_idx
                    .and_then(|ti| gpu.textures.get(ti))
                    .and_then(|o| o.as_ref())
                    .map(|t| t.transparency)
                    .unwrap_or(TransparencyMode::None);
                let bucket = match mode {
                    TransparencyMode::None => 0,
                    TransparencyMode::AlphaTest => 1,
                    TransparencyMode::Translucent => 2,
                };
                pass_list[bucket].push((mi, tex_idx));
            }

            // Multi-light stencil-clean projected ground shadow pass in Studio backdrop (zero hormiguero, softens under multiple lights)
            if sfm_env.draw_studio_shadow {
                let shadow_casters: Vec<(Vec3, f32)> = if sfm_env.active {
                    let enabled: Vec<(Vec3, f32)> = sfm_env
                        .lights
                        .iter()
                        .filter(|l| l.enabled)
                        .take(6)
                        .filter_map(|l| {
                            let lum = l.intensity
                                * (0.2126 * (l.color[0] as f32 / 255.0)
                                    + 0.7152 * (l.color[1] as f32 / 255.0)
                                    + 0.0722 * (l.color[2] as f32 / 255.0));
                            if lum > 0.02 {
                                let dir = (l.pos_yup - model_mid).normalize_or(Vec3::new(0.42, 0.78, 0.56));
                                Some((dir, lum))
                            } else {
                                None
                            }
                        })
                        .collect();
                    if enabled.is_empty() {
                        Vec::new()
                    } else {
                        let total_lum: f32 = enabled.iter().map(|&(_, l)| l).sum();
                        let max_lum: f32 = enabled.iter().map(|&(_, l)| l).fold(0.0, f32::max);
                        let fill_wash = 1.0 / (1.0 + 0.42 * (total_lum - max_lum).max(0.0));
                        enabled
                            .into_iter()
                            .map(|(d, lum)| {
                                let w = lum / total_lum.max(0.01);
                                let alpha = (0.44 * w * fill_wash).clamp(0.015, 0.46);
                                (d, alpha)
                            })
                            .collect()
                    }
                } else {
                    vec![(Vec3::new(0.42, 0.78, 0.56).normalize(), 0.42)]
                };

                let py = min_v.y - 0.015;
                for (si, (key_dir_w, shadow_alpha)) in shadow_casters.into_iter().enumerate() {
                    if shadow_alpha < 0.02 {
                        continue;
                    }
                    let ly = key_dir_w.y.max(0.32);
                    let rx = (key_dir_w.x / ly).clamp(-2.0, 2.0);
                    let rz = (key_dir_w.z / ly).clamp(-2.0, 2.0);
                    let shadow_proj = Mat4::from_cols_array(&[
                        1.0, 0.0, 0.0, 0.0,
                        -rx, 0.0, -rz, 0.0,
                        0.0, 0.0, 1.0, 0.0,
                        rx * py, py, rz * py, 1.0,
                    ]);
                    let shadow_mvp = mvp * shadow_proj;
                    let shadow_uniforms = MdlUniforms {
                        mvp: shadow_mvp.to_cols_array_2d(),
                        mv: view.to_cols_array_2d(),
                        normal_mat: normal_mat.to_cols_array_2d(),
                        eye_pos: [model_mid.x, py, model_mid.z, 0.0],
                        params: [8.0, 0.0, if is_dark { 1.0 } else { 0.0 }, 0.0],
                        mat_props: [0.0; 4],
                        mat_fresnel: [0.0; 4],
                        ambient_top: [0.0; 4],
                        ambient_bot: [0.0; 4],
                        fog_params: [0.0; 4],
                        scene_params: [0.0, 0.0, shadow_alpha, model_radius],
                        lights_pos: [[0.0; 4]; 6],
                        lights_dir: [[0.0; 4]; 6],
                        lights_col: [[0.0; 4]; 6],
                        mat_tint: [1.0, 1.0, 1.0, 1.0],
                    };
                    let dyn_offset = slot_idx * gpu.uniform_stride;
                    queue.write_buffer(&gpu.uniform_buf, dyn_offset as u64, bytemuck::bytes_of(&shadow_uniforms));
                    slot_idx += 1;

                    rpass.set_pipeline(&gpu.pipeline_shadow);
                    rpass.set_stencil_reference((si as u32) + 1);
                    rpass.set_bind_group(0, &gpu.uniform_bg, &[dyn_offset]);
                    rpass.set_bind_group(1, &gpu.checker_bg, &[]);
                    rpass.set_vertex_buffer(0, vbuf.slice(..));
                    for list in &pass_list {
                        for &(mi, _) in list {
                            let sub = &gpu.submeshes[mi];
                            rpass.set_index_buffer(sub.tri_index_buf.slice(..), wgpu::IndexFormat::Uint32);
                            rpass.draw_indexed(0..sub.tri_index_count, 0, 0..1);
                        }
                    }
                    rpass.set_vertex_buffer(0, vbuf.slice(..));
                }
            }

            for (bucket, list) in pass_list.iter().enumerate() {
                for &(mi, tex_idx) in list {
                    let sub = &gpu.submeshes[mi];
                    let tex_entry = tex_idx.and_then(|ti| gpu.textures.get(ti)).and_then(|o| o.as_ref());
                    let use_clay = if tex_entry.is_none() && clay_missing_tex { 1.0 } else { 0.0 };
                    let alpha_ref = match (shading_mode, tex_entry) {
                        (
                            ShadingMode::UnshadedTextured
                            | ShadingMode::ShadedTextured
                            | ShadingMode::SaturatedLit
                            | ShadingMode::SaturatedUnlit,
                            Some(t),
                        )
                            if t.transparency == TransparencyMode::AlphaTest =>
                        {
                            t.alpha_test_ref
                        }
                        _ => 0.0,
                    };
                    let sp = tex_entry.map(|t| t.shader_props).unwrap_or_default();
                    let force_hl = sfm_env.preset == InGameEnvPreset::Tf2Stage || sp.halflambert;
                    let force_rim = sfm_env.active && (sp.rimlight || matches!(sfm_env.preset, InGameEnvPreset::SfmFourLightKit | InGameEnvPreset::Tf2Stage));
                    let mut flags_bits = 0;
                    if force_hl {
                        flags_bits |= 1;
                    }
                    if force_rim {
                        flags_bits |= 2;
                    }
                    if sp.selfillum {
                        flags_bits |= 4;
                    }
                    if sfm_env.active && light_count > 0 {
                        flags_bits |= 8;
                    }
                    if bucket == 2 {
                        flags_bits |= 16;
                    }
                    if sp.pulse_npr {
                        flags_bits |= 32;
                    }
                    if sp.pulse_pbr {
                        flags_bits |= 64;
                    }
                    let bump_strength = if sp.has_bumpmap { 1.0 } else { 0.0 };
                    let phong_boost = if sp.phong {
                        sp.phong_boost.max(0.18)
                    } else if sfm_env.active {
                        0.16
                    } else {
                        0.0
                    };
                    let phong_exp = if sp.phong_exponent > 1.0 { sp.phong_exponent } else { 18.0 };
                    let rim_boost = if sp.rimlight {
                        sp.rimlight_boost.max(0.35)
                    } else if force_rim {
                        0.55
                    } else {
                        0.0
                    };
                    let rim_exp = if sp.rimlight_exponent > 0.5 { sp.rimlight_exponent } else { 4.0 };
                    let fresnel = if sp.phong_fresnel.iter().any(|&v| v > 0.001) {
                        sp.phong_fresnel
                    } else {
                        [0.08, 0.35, 1.0]
                    };

                    let tint_rgb = tex_idx
                        .and_then(|ti| sfm_env.variant_tex_colors.get(ti).copied())
                        .unwrap_or([1.0, 1.0, 1.0]);
                    let uniforms = MdlUniforms {
                        mvp: mvp.to_cols_array_2d(),
                        mv: view.to_cols_array_2d(),
                        normal_mat: normal_mat.to_cols_array_2d(),
                        eye_pos: eye_pos_light,
                        params: [
                            shading_mode as i32 as f32,
                            alpha_ref,
                            if is_dark { 1.0 } else { 0.0 },
                            use_clay,
                        ],
                        mat_props: [bump_strength, phong_boost, phong_exp, flags_bits as f32],
                        mat_fresnel: [fresnel[0], fresnel[1], fresnel[2], rim_boost],
                        ambient_top: [amb_top[0], amb_top[1], amb_top[2], rim_exp],
                        ambient_bot: [
                            amb_bot[0],
                            amb_bot[1],
                            amb_bot[2],
                            if sp.pulse_pbr { sp.metallic } else { min_v.y },
                        ],
                        fog_params: [
                            fog_rgb[0],
                            fog_rgb[1],
                            fog_rgb[2],
                            if sfm_env.active && sfm_env.fog_enabled { fog_dens } else { 0.0 },
                        ],
                        scene_params: [
                            light_count as f32,
                            if sfm_env.active { if exposure > 0.01 { exposure } else { 1.08 } } else { 0.0 },
                            0.62,
                            model_radius,
                        ],
                        lights_pos,
                        lights_dir,
                        lights_col,
                        mat_tint: [
                            tint_rgb[0],
                            tint_rgb[1],
                            tint_rgb[2],
                            if sp.pulse_pbr { sp.roughness } else { 1.0 },
                        ],
                    };
                    let slot = slot_idx.min(gpu.uniform_slots.saturating_sub(1));
                    let dyn_offset = slot * gpu.uniform_stride;
                    queue.write_buffer(&gpu.uniform_buf, dyn_offset as u64, bytemuck::bytes_of(&uniforms));
                    slot_idx += 1;

                    let pipe = if shading_mode == ShadingMode::Wireframe {
                        &gpu.pipeline_wire
                    } else if bucket == 2 {
                        &gpu.pipeline_blend
                    } else if backface_culling {
                        &gpu.pipeline_cull
                    } else {
                        &gpu.pipeline_nocull
                    };

                    rpass.set_pipeline(pipe);
                    rpass.set_bind_group(0, &gpu.uniform_bg, &[dyn_offset]);
                    let frame_idx = tex_idx
                        .and_then(|ti| sfm_env.variant_tex_frames.get(ti).copied())
                        .unwrap_or(0);
                    let tbg = tex_entry.map(|t| t.bind_group(frame_idx)).unwrap_or(&gpu.checker_bg);
                    rpass.set_bind_group(1, tbg, &[]);

                    if shading_mode == ShadingMode::Wireframe {
                        rpass.set_index_buffer(sub.wire_index_buf.slice(..), wgpu::IndexFormat::Uint32);
                        rpass.draw_indexed(0..sub.wire_index_count, 0, 0..1);
                    } else {
                        rpass.set_index_buffer(sub.tri_index_buf.slice(..), wgpu::IndexFormat::Uint32);
                        rpass.draw_indexed(0..sub.tri_index_count, 0, 0..1);
                    }
                }
            }
        }
    }

    queue.submit(Some(encoder.finish()));
}

fn resolve_skin_texture_index(model: &BakedModel, skin: usize, mat_idx: i32) -> Option<usize> {
    if mat_idx < 0 {
        return None;
    }
    let m = mat_idx as usize;
    if let Some(row) = model.skins.get(skin) {
        if let Some(&mapped) = row.get(m) {
            if mapped >= 0 {
                return Some(mapped as usize);
            }
        }
    }
    Some(m)
}

pub(crate) fn resolve_vmt_texture_with(
    vmt_path: &str,
    read_fn: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> Option<ResolvedTexture> {
    let mut visited = Vec::new();
    resolve_vmt_recursive(vmt_path, read_fn, &mut visited, HashMap::new())
}

fn resolve_vmt_recursive(
    vmt_path: &str,
    read_fn: &dyn Fn(&str) -> Option<Vec<u8>>,
    visited: &mut Vec<String>,
    mut overrides: HashMap<String, String>,
) -> Option<ResolvedTexture> {
    if visited.len() > 8 || visited.iter().any(|p| p == vmt_path) {
        return None;
    }
    visited.push(vmt_path.to_string());

    let raw = read_fn(vmt_path)?;
    let text = String::from_utf8_lossy(&raw);
    let kv = KV1::parse(&text);
    let root = kv.children.first()?;

    if root.key.eq_ignore_ascii_case("patch") {
        for sub_key in ["insert", "replace"] {
            if let Some(block) = root.get(sub_key) {
                for c in &block.children {
                    overrides.insert(c.key.to_ascii_lowercase(), c.value.clone());
                }
            }
        }
        if let Some(inc) = root.get("include") {
            let mut inc_clean = inc.value.replace('\\', "/").trim_matches('/').to_ascii_lowercase();
            if !inc_clean.ends_with(".vmt") {
                inc_clean.push_str(".vmt");
            }
            if let Some(res) = resolve_vmt_recursive(&inc_clean, read_fn, visited, overrides.clone()) {
                return Some(res);
            }
            if !inc_clean.starts_with("materials/") {
                let with_mat = format!("materials/{inc_clean}");
                if let Some(res) = resolve_vmt_recursive(&with_mat, read_fn, visited, overrides.clone()) {
                    return Some(res);
                }
            }
            // If the patched parent VMT (e.g. from base game pak01_dir.vpk) is unavailable,
            // do NOT discard `insert` / `replace` keys — continue resolving from `overrides`!
        }
    }

    let is_eye_shader = root.key.eq_ignore_ascii_case("eyerefract")
        || root.key.eq_ignore_ascii_case("eyes")
        || overrides.contains_key("$iris")
        || root.get("$iris").is_some();

    let vmt_param = |key: &str| -> Option<String> {
        overrides
            .get(key)
            .cloned()
            .or_else(|| root.get(key).map(|n| n.value.clone()))
    };

    // Honor Source `$no_draw 1` / `$nodraw 1` (e.g. RE/Ethan `eye_blackout.vmt` or invisible occlusion hulls):
    // count as intentionally resolved and skip drawing its submesh so no clay/fog overlay covers the face/eyes.
    let no_draw = vmt_param("$no_draw")
        .or_else(|| vmt_param("$nodraw"))
        .map(|v| v.trim() == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    if no_draw {
        return Some(ResolvedTexture {
            rgba: vec![0, 0, 0, 0],
            width: 1,
            height: 1,
            extra_frames: Vec::new(),
            health_proxy_frames: Vec::new(),
            health_proxy_colors: Vec::new(),
            bump_rgba: None,
            transparency: TransparencyMode::None,
            alpha_test_ref: 0.0,
            vmt_path: vmt_path.to_string(),
            shader_props: MaterialShaderProps::default(),
            no_draw: true,
        });
    }

    let load_tex_param_frames = |param: &str| -> Option<(Vec<u8>, usize, usize, ImageFormat, Vec<(Vec<u8>, u32, u32)>)> {
        let mut clean = param.replace('\\', "/").trim_matches('/').to_ascii_lowercase();
        if clean.ends_with(".vtf") {
            clean.truncate(clean.len() - 4);
        }
        let path = if clean.starts_with("materials/") {
            format!("{clean}.vtf")
        } else {
            format!("materials/{clean}.vtf")
        };
        let bytes = match read_fn(&path) {
            Some(b) => b,
            None => {
                if matches!(clean.as_str(), "vgui/white" | "white" | "tools/toolswhite") {
                    return Some((vec![255u8; 4 * 4 * 4], 4, 4, ImageFormat::Rgba8888, Vec::new()));
                }
                return None;
            }
        };
        let vtf = Vtf::parse(&bytes).ok()?;
        let rgba = vtf.get_image_rgba8888(0, 0, 0, 0).ok()?;
        let mut extra = Vec::new();
        let total_frames = (vtf.frames as usize).clamp(1, 16);
        for fi in 1..total_frames {
            if let Ok(frgba) = vtf.get_image_rgba8888(0, fi as u16, 0, 0) {
                extra.push((frgba, vtf.width as u32, vtf.height as u32));
            }
        }
        Some((rgba, vtf.width as usize, vtf.height as usize, vtf.format, extra))
    };
    let load_tex_param = |param: &str| -> Option<(Vec<u8>, usize, usize, ImageFormat)> {
        load_tex_param_frames(param).map(|(r, w, h, f, _)| (r, w, h, f))
    };

    let base_param = vmt_param("$basetexture")
        .or_else(|| vmt_param("$hdrbasetexture"))
        .or_else(|| vmt_param("$albedo"))
        .or_else(|| vmt_param("$basetexture2"));
    let emissive_enabled = vmt_param("$emissiveblendenabled")
        .map(|v| v.trim() == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    let emissive_base_param = vmt_param("$emissiveblendbasetexture");
    let iris_param = vmt_param("$iris");
    let ao_param = vmt_param("$ambientoccltexture");

    let mut extra_frames = Vec::new();
    let mut emissive_replaced_black = false;
    let (mut rgba, mut out_w, mut out_h, main_format) = if is_eye_shader {
        let apply_refract = |img: &mut Vec<u8>, w: usize, h: usize| {
            let ao = ao_param.as_deref().and_then(load_tex_param);
            let ao_slice = ao.as_ref().map(|(d, aw, ah, _)| (d.as_slice(), *aw, *ah));
            composite_eyerefract(img, w, h, ao_slice);
        };
        match (base_param.as_deref(), iris_param.as_deref()) {
            (Some(bp), Some(ip)) => {
                // HL2 "eyes" shader: $basetexture (sclera) + $iris (pupil & iris)
                if let Some((mut base_rgba, bw, bh, bfmt)) = load_tex_param(bp) {
                    if let Some((iris_rgba, iw, ih, _)) = load_tex_param(ip) {
                        let (comp, cw, ch) = composite_eyes_shader(&base_rgba, bw, bh, &iris_rgba, iw, ih);
                        (comp, cw, ch, bfmt)
                    } else {
                        apply_refract(&mut base_rgba, bw, bh);
                        (base_rgba, bw, bh, bfmt)
                    }
                } else {
                    let (mut ir, w, h, fmt) = load_tex_param(ip)?;
                    apply_refract(&mut ir, w, h);
                    (ir, w, h, fmt)
                }
            }
            (None, Some(ip)) => {
                let (mut ir, w, h, fmt) = load_tex_param(ip)?;
                apply_refract(&mut ir, w, h);
                (ir, w, h, fmt)
            }
            (Some(bp), None) => {
                let (mut br, w, h, fmt) = load_tex_param(bp)?;
                apply_refract(&mut br, w, h);
                (br, w, h, fmt)
            }
            (None, None) => return None,
        }
    } else if let Some(bp) = base_param.as_deref().or(iris_param.as_deref()) {
        let bp_low = bp.replace('\\', "/").to_ascii_lowercase();
        let bp_is_black = bp_low == "black" || bp_low.ends_with("/black") || bp_low.ends_with("/black.vtf");
        if emissive_enabled && bp_is_black {
            if let Some(ep) = emissive_base_param.as_deref() {
                if let Some((er, ew, eh, efmt, ef)) = load_tex_param_frames(ep) {
                    emissive_replaced_black = true;
                    extra_frames = ef;
                    (er, ew, eh, efmt)
                } else {
                    let (r, w, h, fmt, ef) = load_tex_param_frames(bp)?;
                    extra_frames = ef;
                    (r, w, h, fmt)
                }
            } else {
                let (r, w, h, fmt, ef) = load_tex_param_frames(bp)?;
                extra_frames = ef;
                (r, w, h, fmt)
            }
        } else if let Some((r, w, h, fmt, ef)) = load_tex_param_frames(bp) {
            extra_frames = ef;
            (r, w, h, fmt)
        } else if emissive_enabled {
            let ep = emissive_base_param.as_deref()?;
            let (er, ew, eh, efmt, ef) = load_tex_param_frames(ep)?;
            emissive_replaced_black = true;
            extra_frames = ef;
            (er, ew, eh, efmt)
        } else {
            return None;
        }
    } else if emissive_enabled {
        let ep = emissive_base_param.as_deref()?;
        let (er, ew, eh, efmt, ef) = load_tex_param_frames(ep)?;
        emissive_replaced_black = true;
        extra_frames = ef;
        (er, ew, eh, efmt)
    } else {
        return None;
    };
    if out_w == 0 || out_h == 0 {
        out_w = 1;
        out_h = 1;
    }

    // Also handle $EmissiveBlendBaseTexture over near-black base textures or as additive emissive layer
    if !is_eye_shader && emissive_enabled && !emissive_replaced_black {
        if let Some(ep) = emissive_base_param.as_deref() {
            let px_count = (rgba.len() / 4).max(1);
            let avg_rgb: f32 = rgba
                .chunks_exact(4)
                .map(|p| (p[0] as f32 + p[1] as f32 + p[2] as f32) / (3.0 * 255.0))
                .sum::<f32>()
                / px_count as f32;
            if let Some((er, ew, eh, _efmt, ef)) = load_tex_param_frames(ep) {
                if avg_rgb < 0.035 {
                    rgba = er;
                    out_w = ew.max(1);
                    out_h = eh.max(1);
                    extra_frames = ef;
                    emissive_replaced_black = true;
                } else {
                    let strength = overrides
                        .get("$emissiveblendstrength")
                        .and_then(|v| v.trim().parse::<f32>().ok())
                        .or_else(|| root.get_f32("$emissiveblendstrength"))
                        .unwrap_or(1.0)
                        .clamp(0.1, 2.0);
                    for y in 0..out_h {
                        let v = (y as f32 + 0.5) / out_h as f32;
                        for x in 0..out_w {
                            let u = (x as f32 + 0.5) / out_w as f32;
                            let es = sample_rgba_bilinear(&er, ew, eh, u, v);
                            let idx = (y * out_w + x) * 4;
                            for c in 0..3 {
                                let sum = rgba[idx + c] as f32 + es[c] * strength;
                                rgba[idx + c] = sum.clamp(0.0, 255.0) as u8;
                            }
                        }
                    }
                }
            }
        }
    }

    let translucent = !is_eye_shader
        && overrides
            .get("$translucent")
            .map(|v| v == "1")
            .unwrap_or_else(|| root.get_bool("$translucent"));
    let additive = !is_eye_shader
        && overrides
            .get("$additive")
            .map(|v| v == "1")
            .unwrap_or_else(|| root.get_bool("$additive"));
    let alpha_test = !is_eye_shader
        && !translucent
        && !additive
        && overrides
            .get("$alphatest")
            .map(|v| v == "1")
            .unwrap_or_else(|| root.get_bool("$alphatest"));
    let alpha_ref = overrides
        .get("$alphatestreference")
        .and_then(|v| v.parse::<f32>().ok())
        .or_else(|| root.get_f32("$alphatestreference"))
        .unwrap_or(0.5);

    let (health_proxy_frames, health_proxy_colors) = eval_vmt_health_proxy(root, &overrides, 1 + extra_frames.len());

    // VPKEdit-derived Source $color / $color2 diffuse tinting ([0..1] floats or {0..255} ints).
    // When dynamic $color Health proxies are present (e.g. CoachBot eyes), defer tinting to GPU `mat_tint`.
    if health_proxy_colors.is_empty() {
        if let Some(tint_raw) = vmt_param("$color").or_else(|| vmt_param("$color2")) {
            if let Some([tr, tg, tb]) = parse_vmt_color_tint(&tint_raw) {
                if (tr - 1.0).abs() > 0.002 || (tg - 1.0).abs() > 0.002 || (tb - 1.0).abs() > 0.002 {
                    apply_rgb_tint(&mut rgba, tr, tg, tb);
                    for (fd, _, _) in &mut extra_frames {
                        apply_rgb_tint(fd, tr, tg, tb);
                    }
                }
            }
        }
    }

    if additive {
        // Additive Source shaders blend black-background textures smoothly over geometry
        for px in rgba.chunks_exact_mut(4) {
            if px[3] == 255 {
                px[3] = px[0].max(px[1]).max(px[2]);
            }
        }
        for (fd, _, _) in &mut extra_frames {
            for px in fd.chunks_exact_mut(4) {
                if px[3] == 255 {
                    px[3] = px[0].max(px[1]).max(px[2]);
                }
            }
        }
    }

    let transparency = if additive {
        TransparencyMode::Translucent
    } else if is_eye_shader || !main_format.is_transparent() || main_format == ImageFormat::None {
        TransparencyMode::None
    } else if translucent {
        TransparencyMode::Translucent
    } else if alpha_test {
        TransparencyMode::AlphaTest
    } else {
        TransparencyMode::None
    };

    let vmt_bool = |key: &str| -> bool {
        vmt_param(key)
            .map(|v| v.trim() == "1" || v.eq_ignore_ascii_case("true"))
            .unwrap_or(false)
    };
    let vmt_f32 = |key: &str| -> Option<f32> {
        vmt_param(key).and_then(|v| v.trim().parse::<f32>().ok())
    };
    let parse_vec3 = |s: &str| -> Option<[f32; 3]> {
        let nums: Vec<f32> = s
            .trim_matches(|c: char| c == '[' || c == ']' || c == '{' || c == '}' || c == '"' || c.is_whitespace())
            .split_whitespace()
            .filter_map(|p| p.parse::<f32>().ok())
            .collect();
        if nums.len() >= 3 {
            Some([nums[0], nums[1], nums[2]])
        } else {
            None
        }
    };

    let bump_rgba = vmt_param("$bumpmap")
        .or_else(|| vmt_param("$bumpmap2"))
        .or_else(|| vmt_param("$normalmap"))
        .or_else(|| vmt_param("$normalmap2"))
        .and_then(|bp| load_tex_param(&bp))
        .map(|(d, bw, bh, _)| (d, bw as u32, bh as u32));

    let has_selfillum_tex = vmt_param("$selfillummap").is_some()
        || vmt_param("$selfillumtexture").is_some()
        || vmt_param("$selfillummask").is_some();

    let shader_props = MaterialShaderProps {
        halflambert: vmt_bool("$halflambert"),
        phong: vmt_bool("$phong"),
        phong_exponent: vmt_f32("$phongexponent").unwrap_or(18.0).clamp(1.0, 128.0),
        phong_boost: vmt_f32("$phongboost").unwrap_or(0.35).clamp(0.0, 8.0),
        phong_fresnel: vmt_param("$phongfresnelranges")
            .and_then(|s| parse_vec3(&s))
            .unwrap_or([0.08, 0.35, 1.0]),
        rimlight: vmt_bool("$rimlight"),
        rimlight_exponent: vmt_f32("$rimlightexponent").unwrap_or(4.0).clamp(1.0, 24.0),
        rimlight_boost: vmt_f32("$rimlightboost").unwrap_or(1.2).clamp(0.0, 8.0),
        selfillum: vmt_bool("$selfillum")
            || emissive_replaced_black
            || has_selfillum_tex
            || root.key.eq_ignore_ascii_case("unlitgeneric"),
        has_bumpmap: bump_rgba.is_some(),
        pulse_npr: is_pulse_npr_shader(&root.key, vmt_bool("$npr") || vmt_bool("$toon") || vmt_bool("$celshading")),
        pulse_pbr: is_pulse_pbr_shader(&root.key, vmt_bool("$pbr") || vmt_f32("$roughness").is_some() || vmt_f32("$metallic").is_some()),
        roughness: vmt_f32("$roughness")
            .or_else(|| vmt_f32("$pbrroughness"))
            .unwrap_or(0.52)
            .clamp(0.04, 1.0),
        metallic: vmt_f32("$metallic")
            .or_else(|| vmt_f32("$metalness"))
            .unwrap_or(0.0)
            .clamp(0.0, 1.0),
    };

    Some(ResolvedTexture {
        rgba,
        width: out_w as u32,
        height: out_h as u32,
        extra_frames,
        health_proxy_frames,
        health_proxy_colors,
        bump_rgba,
        transparency,
        alpha_test_ref: alpha_ref,
        vmt_path: vmt_path.to_string(),
        shader_props,
        no_draw: false,
    })
}

fn eval_vmt_health_proxy(
    root: &vpkedit_core::kv1::KV1,
    overrides: &HashMap<String, String>,
    num_frames: usize,
) -> (Vec<usize>, Vec<[f32; 3]>) {
    let Some(proxies) = root.get("proxies") else {
        return (Vec::new(), Vec::new());
    };
    let has_health = proxies
        .children
        .iter()
        .any(|p| p.key.eq_ignore_ascii_case("health"));
    if !has_health {
        return (Vec::new(), Vec::new());
    }

    let base_color = overrides
        .get("$color")
        .or_else(|| overrides.get("$color2"))
        .cloned()
        .or_else(|| root.get("$color").or_else(|| root.get("$color2")).map(|n| n.value.clone()))
        .and_then(|s| parse_vmt_color_tint(&s))
        .unwrap_or([1.0, 1.0, 1.0]);

    let mut base_vars: HashMap<String, f32> = HashMap::new();
    base_vars.insert("$zero".into(), 0.0);
    base_vars.insert("$one".into(), 1.0);
    base_vars.insert("$frame".into(), 0.0);
    base_vars.insert("$color[0]".into(), base_color[0]);
    base_vars.insert("$color[1]".into(), base_color[1]);
    base_vars.insert("$color[2]".into(), base_color[2]);
    for c in &root.children {
        if let Ok(v) = c.value.trim().parse::<f32>() {
            base_vars.insert(c.key.to_ascii_lowercase(), v);
        }
    }
    for (k, val) in overrides {
        if let Ok(v) = val.trim().parse::<f32>() {
            base_vars.insert(k.to_ascii_lowercase(), v);
        }
    }

    let resolve_var = |vars: &HashMap<String, f32>, token: &str| -> f32 {
        let t = token.trim().trim_matches('"');
        if let Ok(num) = t.parse::<f32>() {
            return num;
        }
        let low = t.to_ascii_lowercase();
        vars.get(&low)
            .copied()
            .or_else(|| {
                if low.starts_with('$') {
                    vars.get(low.trim_start_matches('$')).copied()
                } else {
                    vars.get(&format!("${low}")).copied()
                }
            })
            .unwrap_or(0.0)
    };

    let param_str = |node: &vpkedit_core::kv1::KV1, key: &str| -> Option<String> {
        node.children
            .iter()
            .find(|c| c.key.eq_ignore_ascii_case(key))
            .map(|c| c.value.trim().trim_matches('"').to_string())
    };

    let mut frames_out = Vec::with_capacity(HEALTH_VARIANT_PROBES.len());
    let mut colors_out = Vec::with_capacity(HEALTH_VARIANT_PROBES.len());
    let mut any_frame_delta = false;
    let mut any_color_delta = false;

    for &hp in &HEALTH_VARIANT_PROBES {
        let mut vars = base_vars.clone();
        for p in &proxies.children {
            let ptype = p.key.to_ascii_lowercase();
            let res_var = param_str(p, "resultVar").map(|s| s.to_ascii_lowercase());
            if let Some(ref rv) = res_var {
                if rv.starts_with("$color[") {
                    any_color_delta = true;
                }
            }
            match ptype.as_str() {
                "health" => {
                    let scale = param_str(p, "scale")
                        .as_deref()
                        .map(|s| resolve_var(&vars, s))
                        .unwrap_or(1.0);
                    let dst = res_var.unwrap_or_else(|| "$currenthp".to_string());
                    vars.insert(dst, (hp * scale).clamp(0.0, 1.0));
                }
                "lessorequal" | "less" | "greaterorequal" | "greater" => {
                    let v1 = param_str(p, "srcVar1").as_deref().map(|s| resolve_var(&vars, s)).unwrap_or(0.0);
                    let v2 = param_str(p, "srcVar2").as_deref().map(|s| resolve_var(&vars, s)).unwrap_or(0.0);
                    let le_v = param_str(p, "lessEqualVar")
                        .or_else(|| param_str(p, "lessVar"))
                        .as_deref()
                        .map(|s| resolve_var(&vars, s))
                        .unwrap_or(0.0);
                    let gt_v = param_str(p, "greaterVar")
                        .or_else(|| param_str(p, "greaterEqualVar"))
                        .as_deref()
                        .map(|s| resolve_var(&vars, s))
                        .unwrap_or(0.0);
                    let cond = match ptype.as_str() {
                        "lessorequal" => v1 <= v2,
                        "less" => v1 < v2,
                        "greaterorequal" => v1 >= v2,
                        _ => v1 > v2,
                    };
                    if let Some(dst) = res_var {
                        vars.insert(dst, if cond { le_v } else { gt_v });
                    }
                }
                "equals" => {
                    if let (Some(src), Some(dst)) = (param_str(p, "srcVar1"), res_var) {
                        let v = resolve_var(&vars, &src);
                        vars.insert(dst, v);
                    }
                }
                "selectfirstifnonzero" => {
                    let v1 = param_str(p, "srcVar1").as_deref().map(|s| resolve_var(&vars, s)).unwrap_or(0.0);
                    let v2 = param_str(p, "srcVar2").as_deref().map(|s| resolve_var(&vars, s)).unwrap_or(0.0);
                    if let Some(dst) = res_var {
                        vars.insert(dst, if v1.abs() > 1e-6 { v1 } else { v2 });
                    }
                }
                "add" | "subtract" | "multiply" | "divide" => {
                    let v1 = param_str(p, "srcVar1").as_deref().map(|s| resolve_var(&vars, s)).unwrap_or(0.0);
                    let v2 = param_str(p, "srcVar2").as_deref().map(|s| resolve_var(&vars, s)).unwrap_or(0.0);
                    if let Some(dst) = res_var {
                        let r = match ptype.as_str() {
                            "add" => v1 + v2,
                            "subtract" => v1 - v2,
                            "multiply" => v1 * v2,
                            _ => if v2.abs() > 1e-6 { v1 / v2 } else { 0.0 },
                        };
                        vars.insert(dst, r);
                    }
                }
                _ => {}
            }
        }
        let frame_val = vars.get("$frame").copied().unwrap_or(0.0).round();
        let clamped_f = (frame_val.max(0.0) as usize).min(num_frames.saturating_sub(1));
        if clamped_f > 0 {
            any_frame_delta = true;
        }
        frames_out.push(clamped_f);

        let cr = vars.get("$color[0]").copied().unwrap_or(base_color[0]).clamp(0.0, 2.0);
        let cg = vars.get("$color[1]").copied().unwrap_or(base_color[1]).clamp(0.0, 2.0);
        let cb = vars.get("$color[2]").copied().unwrap_or(base_color[2]).clamp(0.0, 2.0);
        colors_out.push([cr, cg, cb]);
    }

    (
        if num_frames > 1 && any_frame_delta { frames_out } else { Vec::new() },
        if any_color_delta { colors_out } else { Vec::new() },
    )
}

fn is_eye_vmt(vmt_path: &str, read_fn: &dyn Fn(&str) -> Option<Vec<u8>>) -> bool {
    let Some(raw) = read_fn(vmt_path) else {
        return false;
    };
    let text = String::from_utf8_lossy(&raw).to_ascii_lowercase();
    text.contains("eyerefract") || text.contains("\"$iris\"") || text.contains("$iris ") || text.starts_with("eyes")
}

fn sample_rgba_bilinear(src: &[u8], w: usize, h: usize, u: f32, v: f32) -> [f32; 4] {
    if w == 0 || h == 0 || src.len() < w * h * 4 {
        return [232.0, 228.0, 224.0, 255.0];
    }
    let fx = (u.clamp(0.0, 1.0) * (w.saturating_sub(1) as f32)).clamp(0.0, (w - 1) as f32);
    let fy = (v.clamp(0.0, 1.0) * (h.saturating_sub(1) as f32)).clamp(0.0, (h - 1) as f32);
    let x0 = fx.floor() as usize;
    let y0 = fy.floor() as usize;
    let x1 = (x0 + 1).min(w - 1);
    let y1 = (y0 + 1).min(h - 1);
    let tx = fx - x0 as f32;
    let ty = fy - y0 as f32;
    let px = |x: usize, y: usize| -> [f32; 4] {
        let i = (y * w + x) * 4;
        [src[i] as f32, src[i + 1] as f32, src[i + 2] as f32, src[i + 3] as f32]
    };
    let c00 = px(x0, y0);
    let c10 = px(x1, y0);
    let c01 = px(x0, y1);
    let c11 = px(x1, y1);
    let mut out = [0.0f32; 4];
    for k in 0..4 {
        let a = c00[k] + (c10[k] - c00[k]) * tx;
        let b = c01[k] + (c11[k] - c01[k]) * tx;
        out[k] = a + (b - a) * ty;
    }
    out
}

fn measure_eye_alpha_profile(rgba: &[u8], w: usize, h: usize) -> (f32, f32, f32) {
    let mut center_a_sum = 0.0f32;
    let mut center_n = 0usize;
    let mut border_a_sum = 0.0f32;
    let mut border_luma_sum = 0.0f32;
    let mut border_n = 0usize;
    if w >= 4 && h >= 4 && rgba.len() >= w * h * 4 {
        for y in 0..h {
            let v = (y as f32 + 0.5) / h as f32;
            for x in 0..w {
                let u = (x as f32 + 0.5) / w as f32;
                let i = (y * w + x) * 4;
                let r = ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt();
                if r <= 0.16 {
                    center_a_sum += rgba[i + 3] as f32 / 255.0;
                    center_n += 1;
                }
                if x < 2 || x + 2 >= w || y < 2 || y + 2 >= h {
                    border_a_sum += rgba[i + 3] as f32 / 255.0;
                    border_luma_sum += rgba[i] as f32 * 0.299 + rgba[i + 1] as f32 * 0.587 + rgba[i + 2] as f32 * 0.114;
                    border_n += 1;
                }
            }
        }
    }
    let ca = if center_n > 0 { center_a_sum / center_n as f32 } else { 1.0 };
    let ba = if border_n > 0 { border_a_sum / border_n as f32 } else { 1.0 };
    let bl = if border_n > 0 { border_luma_sum / border_n as f32 } else { 230.0 };
    (ca, ba, bl)
}

/// Composites Source HL2 `Eyes` shader (`$basetexture` sclera + `$iris` iris disk) cleanly.
fn composite_eyes_shader(
    base_rgba: &[u8],
    bw: usize,
    bh: usize,
    iris_rgba: &[u8],
    iw: usize,
    ih: usize,
) -> (Vec<u8>, usize, usize) {
    let w = bw.max(iw).max(1);
    let h = bh.max(ih).max(1);
    let (iris_center_a, iris_border_a, _) = measure_eye_alpha_profile(iris_rgba, iw, ih);
    let normal_cutout = iris_center_a > 0.55 && iris_border_a < 0.35;
    let mut out = vec![255u8; w * h * 4];
    for y in 0..h {
        let v = (y as f32 + 0.5) / h as f32;
        for x in 0..w {
            let u = (x as f32 + 0.5) / w as f32;
            let b = sample_rgba_bilinear(base_rgba, bw, bh, u, v);
            let ir = sample_rgba_bilinear(iris_rgba, iw, ih, u, v);
            let r = ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt();
            let mask = if normal_cutout {
                (ir[3] / 255.0).clamp(0.0, 1.0)
            } else {
                // Opaque or L4D2-style height alpha: preserve iris & pupil inside disk
                1.0 - ((r - 0.42) / 0.06).clamp(0.0, 1.0)
            };
            let i = (y * w + x) * 4;
            out[i] = (b[0] * (1.0 - mask) + ir[0] * mask).round().clamp(0.0, 255.0) as u8;
            out[i + 1] = (b[1] * (1.0 - mask) + ir[1] * mask).round().clamp(0.0, 255.0) as u8;
            out[i + 2] = (b[2] * (1.0 - mask) + ir[2] * mask).round().clamp(0.0, 255.0) as u8;
            out[i + 3] = 255;
        }
    }
    (out, w, h)
}

/// Detects where an `EyeRefract` `$Iris` texture transitions radially from its parallax-masked
/// pupil/iris (`alpha <= 0.16`) into the outer sclera (`alpha >= 0.22`), returning normalized UV radius.
fn detect_eyerefract_iris_radius(rgba: &[u8], w: usize, h: usize) -> f32 {
    if w < 8 || h < 8 || rgba.len() < w * h * 4 {
        return 0.22;
    }
    let steps = 28usize;
    for s in 6..=steps {
        let r = (s as f32 / 64.0).clamp(0.10, 0.44);
        let mut a_sum = 0.0f32;
        for dir in [(1.0f32, 0.0f32), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            let smp = sample_rgba_bilinear(rgba, w, h, 0.5 + dir.0 * r, 0.5 + dir.1 * r);
            a_sum += smp[3] / 255.0;
        }
        if a_sum * 0.25 >= 0.20 {
            return r.clamp(0.18, 0.43);
        }
    }
    0.22
}

/// Fixes L4D2 `EyeRefract` `$Iris` textures whose alpha channel encodes cornea parallax height
/// (`alpha = 1..2` inside dark pupil & iris, `74..170` outside) so the iris & pupil stay rich and sharp,
/// and smoothly blends the outer sclera with `$AmbientOcclTexture` without harsh rings or dark grey bands.
fn composite_eyerefract(rgba: &mut [u8], w: usize, h: usize, ao: Option<(&[u8], usize, usize)>) {
    if w == 0 || h == 0 || rgba.len() < w * h * 4 {
        return;
    }
    let (center_a, border_a, border_luma) = measure_eye_alpha_profile(rgba, w, h);
    let normal_cutout = center_a > 0.55 && border_a < 0.35;
    let needs_outer_sclera = !normal_cutout && (center_a + 0.08 < border_a || border_luma < 175.0 || border_a < 0.90);
    let iris_edge_r = if needs_outer_sclera {
        detect_eyerefract_iris_radius(rgba, w, h)
    } else {
        0.43
    };

    for y in 0..h {
        let v = (y as f32 + 0.5) / h as f32;
        for x in 0..w {
            let u = (x as f32 + 0.5) / w as f32;
            let i = (y * w + x) * 4;
            let ao_tint = if let Some((ao_d, aw, ah)) = ao {
                let s = sample_rgba_bilinear(ao_d, aw, ah, u, v);
                let ao_l = (s[0] * 0.299 + s[1] * 0.587 + s[2] * 0.114) / 255.0;
                // Gentle socket AO modulation so corners have natural depth without dark seams
                let factor = (0.74 + 0.26 * ao_l).clamp(0.72, 1.0);
                [235.0 * factor, 231.0 * factor, 227.0 * factor]
            } else {
                // Soft radial eyelid AO near UV edges
                let edge_ao = (1.0 - (((u - 0.5).abs().max((v - 0.5).abs()) - 0.36).max(0.0) * 1.1)).clamp(0.80, 1.0);
                [235.0 * edge_ao, 231.0 * edge_ao, 227.0 * edge_ao]
            };

            if normal_cutout {
                let a = rgba[i + 3] as f32 / 255.0;
                rgba[i] = (rgba[i] as f32 * a + ao_tint[0] * (1.0 - a)).round().clamp(0.0, 255.0) as u8;
                rgba[i + 1] = (rgba[i + 1] as f32 * a + ao_tint[1] * (1.0 - a)).round().clamp(0.0, 255.0) as u8;
                rgba[i + 2] = (rgba[i + 2] as f32 * a + ao_tint[2] * (1.0 - a)).round().clamp(0.0, 255.0) as u8;
            } else if needs_outer_sclera {
                // Keep 100% of pupil & iris crisp inside `iris_edge_r`; feather cleanly at the limbal ring
                // directly into bright shaded sclera so there is no muddy grey band or sudden corner step.
                let r = ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt();
                let t = ((r - iris_edge_r) / 0.045).clamp(0.0, 1.0);
                let sclera_mix = t * t * (3.0 - 2.0 * t);
                rgba[i] = (rgba[i] as f32 * (1.0 - sclera_mix) + ao_tint[0] * sclera_mix).round().clamp(0.0, 255.0) as u8;
                rgba[i + 1] = (rgba[i + 1] as f32 * (1.0 - sclera_mix) + ao_tint[1] * sclera_mix).round().clamp(0.0, 255.0) as u8;
                rgba[i + 2] = (rgba[i + 2] as f32 * (1.0 - sclera_mix) + ao_tint[2] * sclera_mix).round().clamp(0.0, 255.0) as u8;
            }
            rgba[i + 3] = 255;
        }
    }
}

fn resolve_fallback_eye_texture(read_fn: &dyn Fn(&str) -> Option<Vec<u8>>) -> ResolvedTexture {
    for candidate in [
        "materials/models/survivors/mechanic/mechanic_eyes.vtf",
        "materials/models/survivors/eye-iris-blue.vtf",
        "materials/models/survivors/eye-iris-brown.vtf",
        "materials/models/survivors/green_iris.vtf",
    ] {
        if let Some(bytes) = read_fn(candidate) {
            if let Ok(vtf) = Vtf::parse(&bytes) {
                if let Ok(mut rgba) = vtf.get_image_rgba8888(0, 0, 0, 0) {
                    composite_eyerefract(&mut rgba, vtf.width as usize, vtf.height as usize, None);
                    return ResolvedTexture {
                        rgba,
                        width: vtf.width as u32,
                        height: vtf.height as u32,
                        extra_frames: Vec::new(),
                        health_proxy_frames: Vec::new(),
                        health_proxy_colors: Vec::new(),
                        bump_rgba: None,
                        transparency: TransparencyMode::None,
                        alpha_test_ref: 0.7,
                        vmt_path: candidate.to_string(),
                        shader_props: MaterialShaderProps::default(),
                        no_draw: false,
                    };
                }
            }
        }
    }
    // Procedural 128x128 realistic eye (sclera + iris + limbal ring + pupil + catchlight)
    let w = 128usize;
    let h = 128usize;
    let mut rgba = vec![255u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let nx = (x as f32 + 0.5) / w as f32 * 2.0 - 1.0;
            let ny = (y as f32 + 0.5) / h as f32 * 2.0 - 1.0;
            let r = (nx * nx + ny * ny).sqrt();
            let (cr, cg, cb) = if r < 0.19 {
                (16.0, 18.0, 22.0) // Pupil
            } else if r < 0.44 {
                let t = (r - 0.19) / 0.25;
                let limbal = if t > 0.80 { 0.52 } else { 1.0 };
                let fiber = 0.88 + 0.12 * (ny.atan2(nx) * 18.0).sin();
                (
                    (58.0 + 46.0 * (1.0 - t)) * limbal * fiber,
                    (104.0 + 54.0 * (1.0 - t)) * limbal * fiber,
                    (138.0 + 44.0 * (1.0 - t)) * limbal * fiber,
                )
            } else if r < 0.47 {
                let b = ((r - 0.44) / 0.03).clamp(0.0, 1.0);
                (38.0 * (1.0 - b) + 232.0 * b, 58.0 * (1.0 - b) + 228.0 * b, 74.0 * (1.0 - b) + 224.0 * b)
            } else {
                (232.0, 228.0, 224.0) // Sclera
            };
            let hl_dx = nx + 0.14;
            let hl_dy = ny + 0.15;
            let hl = if hl_dx * hl_dx + hl_dy * hl_dy < 0.008 { 95.0 } else { 0.0 };
            let i = (y * w + x) * 4;
            rgba[i] = (cr + hl).clamp(0.0, 255.0) as u8;
            rgba[i + 1] = (cg + hl).clamp(0.0, 255.0) as u8;
            rgba[i + 2] = (cb + hl).clamp(0.0, 255.0) as u8;
            rgba[i + 3] = 255;
        }
    }
    ResolvedTexture {
        rgba,
        width: w as u32,
        height: h as u32,
        extra_frames: Vec::new(),
        health_proxy_frames: Vec::new(),
        health_proxy_colors: Vec::new(),
        bump_rgba: None,
        transparency: TransparencyMode::None,
        alpha_test_ref: 0.7,
        vmt_path: "procedural:eyeball".into(),
        shader_props: MaterialShaderProps::default(),
        no_draw: false,
    }
}

fn upload_png_bytes(device: &wgpu::Device, queue: &wgpu::Queue, bytes: &[u8]) -> wgpu::TextureView {
    let img = image::load_from_memory(bytes)
        .map(|i| i.to_rgba8())
        .unwrap_or_else(|_| image::RgbaImage::from_pixel(2, 2, image::Rgba([255, 0, 255, 255])));
    upload_rgba_bytes(device, queue, img.width(), img.height(), img.as_raw())
}

fn upload_rgba_bytes(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    w: u32,
    h: u32,
    rgba: &[u8],
) -> wgpu::TextureView {
    let w = w.max(1);
    let h = h.max(1);
    let mip_count = w.max(h).ilog2() + 1;
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("MdlMaterialTex"),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: mip_count,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });

    let mut cur_w = w as usize;
    let mut cur_h = h as usize;
    let expected = cur_w * cur_h * 4;
    let mut cur_buf = if rgba.len() >= expected {
        rgba[..expected].to_vec()
    } else {
        let mut padded = vec![255u8; expected];
        let copy_n = rgba.len().min(expected);
        padded[..copy_n].copy_from_slice(&rgba[..copy_n]);
        padded
    };

    for level in 0..mip_count {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &tex,
                mip_level: level,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &cur_buf,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * cur_w as u32),
                rows_per_image: Some(cur_h as u32),
            },
            wgpu::Extent3d {
                width: cur_w as u32,
                height: cur_h as u32,
                depth_or_array_layers: 1,
            },
        );
        if level + 1 >= mip_count {
            break;
        }
        let next_w = (cur_w / 2).max(1);
        let next_h = (cur_h / 2).max(1);
        let mut next_buf = vec![0u8; next_w * next_h * 4];
        for ny in 0..next_h {
            let sy0 = (ny * 2).min(cur_h - 1);
            let sy1 = (ny * 2 + 1).min(cur_h - 1);
            for nx in 0..next_w {
                let sx0 = (nx * 2).min(cur_w - 1);
                let sx1 = (nx * 2 + 1).min(cur_w - 1);
                let i00 = (sy0 * cur_w + sx0) * 4;
                let i10 = (sy0 * cur_w + sx1) * 4;
                let i01 = (sy1 * cur_w + sx0) * 4;
                let i11 = (sy1 * cur_w + sx1) * 4;
                let di = (ny * next_w + nx) * 4;
                for c in 0..4 {
                    next_buf[di + c] = ((cur_buf[i00 + c] as u16
                        + cur_buf[i10 + c] as u16
                        + cur_buf[i01 + c] as u16
                        + cur_buf[i11 + c] as u16
                        + 2)
                        >> 2) as u8;
                }
            }
        }
        cur_w = next_w;
        cur_h = next_h;
        cur_buf = next_buf;
    }
    tex.create_view(&Default::default())
}

fn create_tex_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    diffuse: &wgpu::TextureView,
    matcap: &wgpu::TextureView,
    bump: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("MdlTexBg"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(diffuse),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(matcap),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(bump),
            },
        ],
    })
}

fn strip_ext(p: &str) -> String {
    if let Some((base, _)) = p.rsplit_once('.') {
        base.to_string()
    } else {
        p.to_string()
    }
}

fn parse_vmt_color_tint(raw: &str) -> Option<[f32; 3]> {
    let trimmed = raw.trim().trim_matches('"').trim();
    let is_byte_braces = trimmed.starts_with('{') && trimmed.ends_with('}');
    let inner = trimmed
        .trim_matches(|c: char| c == '[' || c == ']' || c == '{' || c == '}' || c.is_whitespace());
    let nums: Vec<f32> = inner
        .split_whitespace()
        .filter_map(|p| p.parse::<f32>().ok())
        .collect();
    if nums.len() < 3 {
        return None;
    }
    let scale = if is_byte_braces || nums.iter().any(|&v| v > 1.001) {
        1.0 / 255.0
    } else {
        1.0
    };
    Some([
        (nums[0] * scale).clamp(0.0, 2.0),
        (nums[1] * scale).clamp(0.0, 2.0),
        (nums[2] * scale).clamp(0.0, 2.0),
    ])
}

fn apply_rgb_tint(rgba: &mut [u8], tr: f32, tg: f32, tb: f32) {
    for px in rgba.chunks_exact_mut(4) {
        px[0] = ((px[0] as f32) * tr).round().clamp(0.0, 255.0) as u8;
        px[1] = ((px[1] as f32) * tg).round().clamp(0.0, 255.0) as u8;
        px[2] = ((px[2] as f32) * tb).round().clamp(0.0, 255.0) as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_l4d2_expressions_parse_cleanly_with_neutral_first() {
        for (name, txt) in L4D2_VFE_FILES {
            let (keys, exprs) = parse_vfe_expressions(txt);
            assert!(!keys.is_empty(), "empty $keys for {name}");
            assert!(!exprs.is_empty(), "no expressions parsed for {name}");
        }
        // Check mechanic filtering with real controller set puts Neutral first
        let mut fake = BakedModel {
            name: "survivors/survivor_mechanic.mdl".into(),
            vertices: vec![],
            vertex_weights: vec![],
            bones: vec![],
            meshes: vec![],
            material_names: vec![],
            material_dirs: vec![],
            skins: vec![],
            hull_min: [0.0; 3],
            hull_max: [0.0; 3],
            lod_count: 1,
            vtx_version: 7,
            mdl_version: 49,
            include_models: vec![],
            eyeballs: vec![],
            flex_descs: vec![],
            flex_controllers: vec![
                vpkedit_core::mdl::MdlFlexController {
                    name: "right_wrinkler".into(),
                    group: String::new(),
                    min: 0.0,
                    max: 1.0,
                },
                vpkedit_core::mdl::MdlFlexController {
                    name: "jaw_drop".into(),
                    group: String::new(),
                    min: 0.0,
                    max: 1.0,
                },
                vpkedit_core::mdl::MdlFlexController {
                    name: "right_corner_puller".into(),
                    group: String::new(),
                    min: 0.0,
                    max: 1.0,
                },
            ],
            flex_rules: vec![],
            flex_morphs: vec![],
            bodyparts: vec![],
            embedded_textures: vec![],
            ..Default::default()
        };
        let list = build_l4d2_expressions_for_model("models/survivors/survivor_mechanic", &fake);
        assert_eq!(list[0].name, "Neutral");
        assert!(list.len() > 3);
        fake.flex_controllers.clear();
        let empty = build_l4d2_expressions_for_model("models/props/crate", &fake);
        assert_eq!(empty.len(), 1);
        assert_eq!(empty[0].name, "Neutral");
    }

    #[test]
    fn eyerefract_inverted_alpha_preserves_iris_and_pupil() {
        let w = 32usize;
        let h = 32usize;
        let mut rgba = vec![0u8; w * h * 4];
        for y in 0..h {
            let v = (y as f32 + 0.5) / h as f32;
            for x in 0..w {
                let u = (x as f32 + 0.5) / w as f32;
                let r = ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt();
                let i = (y * w + x) * 4;
                if r < 0.25 {
                    // Simulated L4D2 pupil/iris with inverted low alpha = 1
                    rgba[i] = 20;
                    rgba[i + 1] = 45;
                    rgba[i + 2] = 95;
                    rgba[i + 3] = 1;
                } else {
                    // Outer dark cornea corner with higher alpha = 140
                    rgba[i] = 128;
                    rgba[i + 1] = 112;
                    rgba[i + 2] = 100;
                    rgba[i + 3] = 140;
                }
            }
        }
        composite_eyerefract(&mut rgba, w, h, None);
        let center_i = ((h / 2) * w + (w / 2)) * 4;
        assert_eq!(rgba[center_i], 20);
        assert_eq!(rgba[center_i + 1], 45);
        assert_eq!(rgba[center_i + 2], 95);
        assert_eq!(rgba[center_i + 3], 255);
        assert!(rgba[0] > 175 && rgba[1] > 170 && rgba[2] > 165);
    }

    #[test]
    fn dances_03_and_09_and_music_embedded() {
        for idx in [2usize, 8usize] {
            let pack = load_embedded_dance_pack(idx).expect("embedded dance pack should parse");
            assert!(!pack.lib.playable_anims().is_empty());
            assert!(embedded_dance_wav(idx).is_some(), "music missing for dance {idx}");
        }
    }

    #[test]
    fn sfm_4light_kit_and_environments_build_cleanly() {
        for &preset in InGameEnvPreset::all() {
            let lights = build_sfm_preset_lights(preset, Vec3::new(0.0, 36.0, 0.0), 40.0);
            assert!(!lights.is_empty(), "empty lights for {:?}", preset);
            assert!(lights.len() <= 6);
            let (_, _, _, fog, exp, _) = env_atmosphere(preset);
            if preset == InGameEnvPreset::StudioTcc {
                assert_eq!(fog, 0.0);
                assert_eq!(exp, 0.0);
            } else {
                assert!(exp > 1.0);
            }
        }
        let kit = build_sfm_preset_lights(InGameEnvPreset::SfmFourLightKit, Vec3::ZERO, 32.0);
        assert_eq!(kit.len(), 4);
    }

    #[test]
    fn vmt_phong_rim_bump_params_parse() {
        let mut base_vtf = Vec::new();
        // Build valid 2x2 RGBA8888 VTF via core encoder
        let px = vec![200u8; 2 * 2 * 4];
        let vtf = vpkedit_core::vtf::Vtf::from_rgba8888(
            2,
            2,
            &px,
            &vpkedit_core::vtf::VtfCreateOptions {
                format: vpkedit_core::vtf::ImageFormat::Rgba8888,
                generate_mipmaps: false,
                ..Default::default()
            },
        )
        .unwrap();
        base_vtf.extend_from_slice(vtf.to_bytes());

        let vmt = br#"
"VertexLitGeneric"
{
    "$basetexture" "models/test/albedo"
    "$bumpmap" "models/test/normal"
    "$halflambert" "1"
    "$phong" "1"
    "$phongexponent" "22"
    "$phongboost" "1.8"
    "$phongfresnelranges" "[0.3 1 8]"
    "$rimlight" "1"
    "$rimlightexponent" "5"
    "$rimlightboost" "2.5"
}
"#;
        let read_fn = |p: &str| -> Option<Vec<u8>> {
            let l = p.to_ascii_lowercase();
            if l.ends_with("test.vmt") {
                Some(vmt.to_vec())
            } else if l.ends_with("albedo.vtf") || l.ends_with("normal.vtf") {
                Some(base_vtf.clone())
            } else {
                None
            }
        };
        let resolved = resolve_vmt_texture_with("materials/models/test.vmt", &read_fn).unwrap();
        assert!(resolved.bump_rgba.is_some());
        assert!(resolved.shader_props.halflambert);
        assert!(resolved.shader_props.phong);
        assert!(resolved.shader_props.rimlight);
        assert_eq!(resolved.shader_props.phong_exponent, 22.0);
        assert!((resolved.shader_props.phong_boost - 1.8).abs() < 1e-4);
        assert!((resolved.shader_props.phong_fresnel[0] - 0.3).abs() < 1e-4);
        assert!((resolved.shader_props.phong_fresnel[2] - 8.0).abs() < 1e-4);
        assert_eq!(resolved.shader_props.rimlight_exponent, 5.0);
        assert!((resolved.shader_props.rimlight_boost - 2.5).abs() < 1e-4);
    }

    #[test]
    fn health_proxy_multi_frame_detects_three_nick_glasses_variants() {
        let f0 = vec![200u8; 2 * 2 * 4];
        let f1 = vec![80u8; 2 * 2 * 4];
        let vtf_2frame = vpkedit_core::vtf::Vtf::from_rgba8888_frames(
            2,
            2,
            2,
            1,
            1,
            &[f0, f1],
            &vpkedit_core::vtf::VtfCreateOptions {
                format: vpkedit_core::vtf::ImageFormat::Rgba8888,
                generate_mipmaps: false,
                ..Default::default()
            },
        )
        .unwrap();
        let vtf_bytes = vtf_2frame.to_bytes();

        let vmt_glasses = br#"
"VertexLitGeneric"
{
    "$baseTexture" "models/survivors/gambler/clothes/glasses_d"
    "$alphatest" "1"
    "$currenthp" "1"
    "$stopdrawhp" "0.39"
    "$zero" "0"
    "$one" "1"
    Proxies
    {
        Health { scale "1" resultVar "$currenthp" }
        LessOrEqual { srcVar1 $currenthp srcVar2 $stopdrawhp lessEqualVar $zero greaterVar $one resultVar $frame }
    }
}
"#;
        let vmt_broken = br#"
"VertexLitGeneric"
{
    "$baseTexture" "models/survivors/gambler/clothes/glasses_d"
    "$alphatest" "1"
    "$currenthp" "1"
    "$startdrawhp" "0.39"
    "$stopdrawhp" "0.19"
    "$zero" "0"
    "$one" "1"
    Proxies
    {
        Health { scale "1" resultVar "$currenthp" }
        LessOrEqual { srcVar1 $currenthp srcVar2 $startdrawhp lessEqualVar $one greaterVar $zero resultVar $frame }
        LessOrEqual { srcVar1 $currenthp srcVar2 $stopdrawhp lessEqualVar $zero greaterVar $frame resultVar $frame }
    }
}
"#;
        let read_fn = |p: &str| -> Option<Vec<u8>> {
            let l = p.to_ascii_lowercase();
            if l.ends_with("glasses.vmt") {
                Some(vmt_glasses.to_vec())
            } else if l.ends_with("glasses_broken.vmt") {
                Some(vmt_broken.to_vec())
            } else if l.ends_with(".vtf") {
                Some(vtf_bytes.to_vec())
            } else {
                None
            }
        };
        let t0 = resolve_vmt_texture_with("materials/glasses.vmt", &read_fn).unwrap();
        let t1 = resolve_vmt_texture_with("materials/glasses_broken.vmt", &read_fn).unwrap();
        let fake_mdl = BakedModel {
            name: "gambler".into(),
            vertices: vec![],
            vertex_weights: vec![],
            bones: vec![],
            meshes: vec![],
            material_names: vec!["glasses".into(), "glasses_broken".into()],
            material_dirs: vec![],
            skins: vec![],
            hull_min: [0.0; 3],
            hull_max: [1.0; 3],
            lod_count: 1,
            vtx_version: 7,
            mdl_version: 49,
            include_models: vec![],
            eyeballs: vec![],
            flex_descs: vec![],
            flex_controllers: vec![],
            flex_rules: vec![],
            flex_morphs: vec![],
            bodyparts: vec![],
            embedded_textures: vec![],
            ..Default::default()
        };
        let vars = build_model_variants(&fake_mdl, &[Some(t0), Some(t1)]);
        assert_eq!(vars.len(), 3, "should produce intact, mid-damage, heavy-damage variants");
        assert_eq!(vars[0].tex_frames, vec![1, 0]);
        assert_eq!(vars[1].tex_frames, vec![0, 1]);
        assert_eq!(vars[2].tex_frames, vec![0, 0]);

        // Also verify real workshop addon 3272324208.vpk if present on this machine
        let ws_vpk = std::path::Path::new(r"C:\Program Files (x86)\Steam\steamapps\common\Left 4 Dead 2\left4dead2\addons\workshop\3272324208.vpk");
        if ws_vpk.is_file() {
            if let Ok(pack) = vpkedit_core::PackFile::open(ws_vpk, None) {
                if let (Ok(mdl_b), Ok(vvd_b), Ok(vtx_b)) = (
                    pack.read_entry("models/survivors/survivor_gambler.mdl"),
                    pack.read_entry("models/survivors/survivor_gambler.vvd"),
                    pack.read_entry("models/survivors/survivor_gambler.dx90.vtx"),
                ) {
                    let baked = parse_studio_model(&mdl_b, &vtx_b, &vvd_b, 0).expect("parse real gambler mdl");
                    let texs: Vec<Option<ResolvedTexture>> = baked
                        .material_names
                        .iter()
                        .map(|m| {
                            baked.material_dirs.iter().find_map(|d| {
                                let p = format!("materials/{d}{m}.vmt").replace('\\', "/").replace("//", "/");
                                resolve_vmt_texture_with(&p, &|target| {
                                    let low = target.replace('\\', "/").trim_matches('/').to_ascii_lowercase();
                                    let key = pack.entries().keys().find(|k| k.eq_ignore_ascii_case(&low))?;
                                    pack.read_entry(key).ok()
                                })
                            })
                        })
                        .collect();
                    let real_vars = build_model_variants(&baked, &texs);
                    assert!(
                        real_vars.len() >= 3,
                        "3272324208.vpk gambler must expose >=3 variants, got {}",
                        real_vars.len()
                    );
                }
            }
        }
    }

    #[test]
    fn emissive_blend_with_black_basetexture_loads_real_color_texture() {
        let black_vtf = vpkedit_core::vtf::Vtf::from_rgba8888(
            2,
            2,
            &[0, 0, 0, 255].repeat(4),
            &vpkedit_core::vtf::VtfCreateOptions {
                format: vpkedit_core::vtf::ImageFormat::Rgba8888,
                generate_mipmaps: false,
                ..Default::default()
            },
        )
        .unwrap()
        .to_bytes()
        .to_vec();
        let color_vtf = vpkedit_core::vtf::Vtf::from_rgba8888(
            2,
            2,
            &[40, 210, 220, 255].repeat(4),
            &vpkedit_core::vtf::VtfCreateOptions {
                format: vpkedit_core::vtf::ImageFormat::Rgba8888,
                generate_mipmaps: false,
                ..Default::default()
            },
        )
        .unwrap()
        .to_bytes()
        .to_vec();
        let vmt = br#"
"VertexLitGeneric"
{
    $basetexture "vgui\black"
    $EmissiveBlendEnabled 1
    $EmissiveBlendStrength 1
    $EmissiveBlendBaseTexture "models\textures\miku_texture"
    $EmissiveBlendTint "[ 0.22 0.22 0.22 ]"
}
"#;
        let read_fn = |p: &str| -> Option<Vec<u8>> {
            let l = p.to_ascii_lowercase();
            if l.ends_with("miku_texture.vmt") {
                Some(vmt.to_vec())
            } else if l.ends_with("black.vtf") {
                Some(black_vtf.clone())
            } else if l.ends_with("miku_texture.vtf") {
                Some(color_vtf.clone())
            } else {
                None
            }
        };
        let resolved = resolve_vmt_texture_with("materials/models/textures/miku_texture.vmt", &read_fn)
            .expect("must resolve $EmissiveBlendBaseTexture when $basetexture is black");
        assert!(resolved.rgba[1] > 180 && resolved.rgba[2] > 180, "must load Miku cyan pixels instead of black");
        assert!(resolved.shader_props.selfillum);

        let miku_vpk = std::path::Path::new(r"C:\Program Files (x86)\Steam\steamapps\common\Left 4 Dead 2\left4dead2\addons\workshop\3501317781.vpk");
        if miku_vpk.is_file() {
            if let Ok(pack) = vpkedit_core::PackFile::open(miku_vpk, None) {
                let resolved_miku = resolve_vmt_texture_with(
                    "materials/models/textures/miku_texture.vmt",
                    &|target| {
                        let low = target.replace('\\', "/").trim_matches('/').to_ascii_lowercase();
                        let key = pack.entries().keys().find(|k| k.eq_ignore_ascii_case(&low))?;
                        pack.read_entry(key).ok()
                    },
                )
                .expect("3501317781.vpk miku_texture.vmt must resolve");
                let non_black = resolved_miku
                    .rgba
                    .chunks_exact(4)
                    .any(|p| p[0] > 30 || p[1] > 30 || p[2] > 30);
                assert!(non_black, "3501317781.vpk emissive texture must not be black");

                // Also verify Miku's non-official Pigtail bones are detected for free animation physics
                if let (Ok(mdl_b), Ok(vvd_b), Ok(vtx_b)) = (
                    pack.read_entry("models/survivors/survivor_mechanic.mdl"),
                    pack.read_entry("models/survivors/survivor_mechanic.vvd"),
                    pack.read_entry("models/survivors/survivor_mechanic.dx90.vtx"),
                ) {
                    let miku = parse_studio_model(&mdl_b, &vtx_b, &vvd_b, 0).expect("parse Miku mdl");
                    let libs = discover_native_source_anim_libs();
                    if let Some(lib_entry) = libs.first() {
                        if let Some(anim_pack) = load_native_anim_pack(lib_entry) {
                            let flags = miku.unmapped_anim_bones(&anim_pack.lib);
                            assert_eq!(flags.len(), miku.bones.len());
                            let has_free_pigtail = miku
                                .bones
                                .iter()
                                .zip(flags.iter())
                                .any(|(b, &is_free)| is_free && b.name.to_ascii_lowercase().contains("pigtail"));
                            assert!(has_free_pigtail, "Miku Pigtail bones must be detected as free physics bones");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn resolve_vmt_applies_color_tint_and_additive() {
        let base_vtf = vpkedit_core::vtf::Vtf::from_rgba8888(
            1,
            1,
            &[200, 200, 200, 255],
            &vpkedit_core::vtf::VtfCreateOptions {
                format: ImageFormat::Rgba8888,
                generate_mipmaps: false,
                generate_thumbnail: false,
                ..Default::default()
            },
        )
        .unwrap()
        .to_bytes()
        .to_vec();

        let vmt = br#"
        "UnlitGeneric"
        {
            "$basetexture" "effects/glow"
            "$color2" "{255 128 0}"
            "$additive" "1"
        }"#
        .to_vec();

        let resolved = resolve_vmt_texture_with("materials/effects/glow.vmt", &|path| {
            if path.eq_ignore_ascii_case("materials/effects/glow.vmt") {
                Some(vmt.clone())
            } else if path.eq_ignore_ascii_case("materials/effects/glow.vtf") {
                Some(base_vtf.clone())
            } else {
                None
            }
        })
        .expect("resolve tinted additive vmt");

        assert_eq!(resolved.transparency, TransparencyMode::Translucent);
        assert!(resolved.rgba[0] >= 195);
        assert!(resolved.rgba[1] >= 95 && resolved.rgba[1] <= 105);
        assert_eq!(resolved.rgba[2], 0);
        assert_eq!(resolved.rgba[3], resolved.rgba[0]);
    }

    #[test]
    fn backslash_vmt_paths_with_t_or_n_resolve_worker_textures() {
        let base_vtf = vpkedit_core::vtf::Vtf::from_rgba8888(
            2,
            2,
            &[80, 140, 210, 255].repeat(4),
            &vpkedit_core::vtf::VtfCreateOptions {
                format: ImageFormat::Rgba8888,
                generate_mipmaps: false,
                generate_thumbnail: false,
                ..Default::default()
            },
        )
        .unwrap()
        .to_bytes()
        .to_vec();

        let vmt = br#"
        "VertexLitGeneric"
        {
            "$baseTexture" "models\infected\the_worker\the_worker_body_color"
            "$bumpmap" "models\infected\the_worker\the_worker_body_normal"
        }"#
        .to_vec();

        let resolved = resolve_vmt_texture_with(
            "materials/models/infected/the_worker/the_worker_body.vmt",
            &|path| {
                if path.eq_ignore_ascii_case("materials/models/infected/the_worker/the_worker_body.vmt") {
                    Some(vmt.clone())
                } else if path.eq_ignore_ascii_case("materials/models/infected/the_worker/the_worker_body_color.vtf")
                    || path.eq_ignore_ascii_case("materials/models/infected/the_worker/the_worker_body_normal.vtf")
                {
                    Some(base_vtf.clone())
                } else {
                    None
                }
            },
        )
        .expect("backslash path starting with \\t must resolve VTF texture and bumpmap");
        assert!(resolved.bump_rgba.is_some());
        assert_eq!(resolved.rgba[0], 80);

        let worker_vpk = std::path::Path::new(r"C:\Program Files (x86)\Steam\steamapps\common\Left 4 Dead 2\left4dead2\addons\workshop\3863027565.vpk");
        if worker_vpk.is_file() {
            if let Ok(pack) = vpkedit_core::PackFile::open(worker_vpk, None) {
                let read_ci = |target: &str| {
                    let low = target.replace('\\', "/").trim_matches('/').to_ascii_lowercase();
                    let key = pack.entries().keys().find(|k| k.eq_ignore_ascii_case(&low))?;
                    pack.read_entry(key).ok()
                };
                let t0 = resolve_vmt_texture_with(
                    "materials/models/infected/the_worker/the_worker_body.vmt",
                    &read_ci,
                )
                .expect("3863027565.vpk the_worker_body.vmt must resolve");
                let t1 = resolve_vmt_texture_with(
                    "materials/models/infected/the_worker/the_worker_gear.vmt",
                    &read_ci,
                )
                .expect("3863027565.vpk the_worker_gear.vmt must resolve");
                assert!(t0.width == 2048 && t0.height == 2048 && t0.bump_rgba.is_some());
                assert!(t1.width == 2048 && t1.height == 2048 && t1.bump_rgba.is_some());
            }
        }
    }

    #[test]
    fn patch_missing_include_and_direct_vtf_fallback_resolve_3272324208_materials() {
        let vtf_bytes = vpkedit_core::vtf::Vtf::from_rgba8888(
            2,
            2,
            &[190, 120, 80, 255].repeat(4),
            &vpkedit_core::vtf::VtfCreateOptions {
                format: ImageFormat::Rgba8888,
                generate_mipmaps: false,
                generate_thumbnail: false,
                ..Default::default()
            },
        )
        .unwrap()
        .to_bytes()
        .to_vec();

        let gear_vmt = br#"
        patch
        {
            include "materials/models/survivors/survivors_it_shared.vmt"
            insert
            {
                $baseTexture "models/survivors/gambler/clothes/gear"
                $bumpmap "models\survivors\gambler\clothes\gear_n"
            }
        }"#
        .to_vec();

        // Missing `survivors_it_shared.vmt` must NOT break `gear.vmt`!
        let gear_res = resolve_vmt_texture_with("materials/models/survivors/gambler/clothes/gear.vmt", &|path| {
            if path.eq_ignore_ascii_case("materials/models/survivors/gambler/clothes/gear.vmt") {
                Some(gear_vmt.clone())
            } else if path.eq_ignore_ascii_case("materials/models/survivors/gambler/clothes/gear.vtf") {
                Some(vtf_bytes.clone())
            } else {
                None
            }
        })
        .expect("patch VMT must fall back to insert block when include is missing");
        assert_eq!(gear_res.rgba[0], 190);

        // Direct VTF suffix fallback when `.vmt` is absent (e.g. gambler_head -> gambler_head_color.vtf)
        let dirs = vec!["models/survivors/gambler/".to_string()];
        let direct = resolve_direct_vtf_fallback(&dirs, "gambler_head", &|path| {
            if path.eq_ignore_ascii_case("materials/models/survivors/gambler/gambler_head_color.vtf") {
                Some(vtf_bytes.clone())
            } else {
                None
            }
        })
        .expect("direct _color.vtf fallback must resolve when .vmt is absent");
        assert_eq!(direct.rgba[0], 190);

        // Also test real 3272324208.vpk with LinkedAssetContext::discover_for_pack
        let mod_vpk = std::path::Path::new(r"C:\Users\teqia\Downloads\workshop\3272324208.vpk");
        if mod_vpk.is_file() {
            if let Ok(pack) = vpkedit_core::PackFile::open(mod_vpk, None) {
                let ctx = crate::asset_context::LinkedAssetContext::discover_for_pack(Some(mod_vpk), Some(&pack));
                let read_ci = |target: &str| ctx.read_asset(target, Some(&pack), None).map(|(b, _)| b);
                let gear = resolve_vmt_texture_with("materials/models/survivors/gambler/clothes/gear.vmt", &read_ci)
                    .expect("3272324208 gear.vmt must resolve");
                let watch1 = resolve_vmt_texture_with("materials/models/survivors/gambler/clothes/watch_1.vmt", &read_ci)
                    .expect("3272324208 watch_1.vmt must resolve");
                assert!(gear.width == 2048 && gear.bump_rgba.is_some());
                assert!(watch1.width == 512 && watch1.bump_rgba.is_some());
                // Gambler head: resolves via Steam L4D2 pak01_dir VMT or direct _color fallback
                let head = resolve_vmt_texture_with("materials/models/survivors/gambler/gambler_head.vmt", &read_ci)
                    .or_else(|| resolve_direct_vtf_fallback(&dirs, "gambler_head", &read_ci))
                    .expect("3272324208 gambler_head must resolve");
                assert_eq!(head.width, 2048);
            }
        }
    }

    #[test]
    fn l4d2_infected_anim_libs_and_auto_select() {
        let libs = discover_native_source_anim_libs();
        for tag in ["anim_hulk", "anim_jockey", "anim_hunter", "anim_witch"] {
            if let Some(entry) = libs.iter().find(|e| e.tags == tag) {
                let pack = load_native_anim_pack(entry).expect("infected VPK anim pack should load");
                let playable = pack.lib.playable_anims();
                assert!(!playable.is_empty(), "{tag} must expose playable sequences");
                let (seq_idx, _) = playable[0];
                let sample = pack
                    .lib
                    .sample(seq_idx, &pack.mdl_bytes, &pack.ani_bytes, 0.25);
                assert!(sample.is_some(), "{tag} first sequence must sample cleanly");
            }
        }

        let mut fake_tank = BakedModel {
            name: "infected/hulk.mdl".into(),
            vertices: vec![],
            vertex_weights: vec![],
            bones: vec![],
            meshes: vec![],
            material_names: vec![],
            material_dirs: vec![],
            skins: vec![],
            hull_min: [0.0; 3],
            hull_max: [0.0; 3],
            lod_count: 1,
            vtx_version: 7,
            mdl_version: 49,
            include_models: vec!["infected/anim_hulk.mdl".into()],
            eyeballs: vec![],
            flex_descs: vec![],
            flex_controllers: vec![],
            flex_rules: vec![],
            flex_morphs: vec![],
            bodyparts: vec![],
            embedded_textures: vec![],
            ..Default::default()
        };
        let sel = auto_select_native_lib_for_model(&fake_tank, libs, false);
        if let Some(pos) = libs.iter().position(|e| e.tags == "anim_hulk") {
            assert_eq!(sel, pos);
        }
        fake_tank.name = "infected/the_worker.mdl".into();
        let sel_worker = auto_select_native_lib_for_model(&fake_tank, libs, true);
        if let Some(pos) = libs.iter().position(|e| e.tags == "anim_hulk") {
            assert_eq!(sel_worker, pos + 1);
        }
    }
}

fn resolve_direct_vtf_fallback(
    material_dirs: &[String],
    clean_mat: &str,
    read_fn: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> Option<ResolvedTexture> {
    let mut stems: Vec<String> = Vec::new();
    for dir in material_dirs {
        let mut clean_dir = dir.replace('\\', "/").trim_matches('/').to_ascii_lowercase();
        if let Some(stripped) = clean_dir.strip_prefix("materials/") {
            clean_dir = stripped.to_string();
        } else if clean_dir == "materials" {
            clean_dir.clear();
        }
        let stem = if clean_dir.is_empty() {
            format!("materials/{clean_mat}")
        } else {
            format!("materials/{clean_dir}/{clean_mat}")
        };
        if !stems.contains(&stem) {
            stems.push(stem);
        }
    }
    if clean_mat.contains('/') {
        let direct = format!("materials/{clean_mat}");
        if !stems.contains(&direct) {
            stems.push(direct);
        }
    }

    for stem in stems {
        for suffix in ["", "_color", "_d", "_diffuse", "_albedo", "_c"] {
            let vtf_path = format!("{stem}{suffix}.vtf");
            let Some(bytes) = read_fn(&vtf_path) else {
                continue;
            };
            let Ok(vtf) = Vtf::parse(&bytes) else {
                continue;
            };
            let Ok(rgba) = vtf.get_image_rgba8888(0, 0, 0, 0) else {
                continue;
            };
            let mut extra_frames = Vec::new();
            let total_frames = (vtf.frames as usize).clamp(1, 16);
            for fi in 1..total_frames {
                if let Ok(frgba) = vtf.get_image_rgba8888(0, fi as u16, 0, 0) {
                    extra_frames.push((frgba, vtf.width as u32, vtf.height as u32));
                }
            }
            let bump_rgba = ["_normal.vtf", "_n.vtf", "_bump.vtf"].iter().find_map(|ns| {
                let nb = read_fn(&format!("{stem}{ns}"))?;
                let nv = Vtf::parse(&nb).ok()?;
                let nr = nv.get_image_rgba8888(0, 0, 0, 0).ok()?;
                Some((nr, nv.width as u32, nv.height as u32))
            });
            return Some(ResolvedTexture {
                rgba,
                width: vtf.width as u32,
                height: vtf.height as u32,
                extra_frames,
                health_proxy_frames: Vec::new(),
                health_proxy_colors: Vec::new(),
                bump_rgba,
                transparency: TransparencyMode::None,
                alpha_test_ref: 0.7,
                vmt_path: vtf_path,
                shader_props: MaterialShaderProps {
                    has_bumpmap: true,
                    ..Default::default()
                },
                no_draw: false,
            });
        }
    }
    None
}

#[inline]
fn src_to_yup(v: [f32; 3]) -> Vec3 {
    Vec3::new(v[0], v[2], -v[1])
}

#[inline]
fn bone_local_src_to_yup(bone_origin: Vec3, axes: &[[f32; 3]; 3], v_src: [f32; 3]) -> Vec3 {
    bone_origin
        + Vec3::from_array(axes[0]) * v_src[0]
        + Vec3::from_array(axes[1]) * v_src[1]
        + Vec3::from_array(axes[2]) * v_src[2]
}

fn bone_world_xf(
    model: &BakedModel,
    posed_bones: &[[f32; 3]],
    posed_axes: &[[[f32; 3]; 3]],
    bone_idx: i32,
) -> (Vec3, [[f32; 3]; 3]) {
    let bi = bone_idx.max(0) as usize;
    let origin = posed_bones
        .get(bi)
        .copied()
        .or_else(|| model.bones.get(bi).map(|b| b.bind_pos_yup))
        .map(Vec3::from_array)
        .unwrap_or(Vec3::ZERO);
    let axes = posed_axes
        .get(bi)
        .copied()
        .unwrap_or([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
    (origin, axes)
}

/// Evaluates full 140-byte MDL v49 jigglebones in parent-to-child hierarchy order, including
/// yaw/pitch friction & bounce, base spring bounds, and boing oscillations.
#[allow(clippy::too_many_arguments)]
fn step_jiggle_bones_v49(
    bones: &[vpkedit_core::mdl::MdlBone],
    lin_acc: Vec3,
    dt: f32,
    posed_axes: &[[[f32; 3]; 3]],
    jiggle_angles: &mut Vec<[f32; 2]>,
    jiggle_vels: &mut Vec<[f32; 2]>,
    base_offsets: &mut Vec<[f32; 3]>,
    base_vels: &mut Vec<[f32; 3]>,
    boing_phase: &mut f32,
) -> bool {
    let n = bones.len();
    if jiggle_angles.len() != n || jiggle_vels.len() != n {
        return false;
    }
    if base_offsets.len() != n {
        base_offsets.resize(n, [0.0; 3]);
    }
    if base_vels.len() != n {
        base_vels.resize(n, [0.0; 3]);
    }
    let dt = dt.clamp(1.0 / 240.0, 1.0 / 20.0);
    *boing_phase = (*boing_phase + dt) % 1024.0;

    // Order jigglebone evaluation parent -> child so parent inertia cascades naturally.
    let mut order: Vec<(usize, usize)> = Vec::new();
    for (bi, b) in bones.iter().enumerate() {
        if b.jiggle.is_none() {
            continue;
        }
        let mut depth = 0usize;
        let mut p = b.parent;
        let mut guard = 0usize;
        while p >= 0 && (p as usize) < n && guard < n {
            depth += 1;
            p = bones[p as usize].parent;
            guard += 1;
        }
        order.push((depth, bi));
    }
    order.sort_unstable();

    let mut active = false;
    for (_, bi) in order {
        let Some(jg) = bones[bi].jiggle else { continue };
        let axes = posed_axes
            .get(bi)
            .copied()
            .unwrap_or([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
        let ax_x = Vec3::from_array(axes[0]);
        let ax_y = Vec3::from_array(axes[1]);
        let parent_coupling = usize::try_from(bones[bi].parent)
            .ok()
            .filter(|&pi| pi < n)
            .map(|pi| [jiggle_vels[pi][0] * 0.22, jiggle_vels[pi][1] * 0.22])
            .unwrap_or([0.0, 0.0]);

        let yaw_stiff = jg.yaw_stiffness.clamp(12.0, 320.0);
        let yaw_damp = jg.yaw_damping.clamp(2.5, 28.0);
        let pitch_stiff = jg.pitch_stiffness.clamp(12.0, 320.0);
        let pitch_damp = jg.pitch_damping.clamp(2.5, 28.0);

        let inv_len = (18.0 / jg.length.max(2.0)).clamp(0.4, 2.2);
        let mut drive_yaw = -lin_acc.dot(ax_x) * 0.052 * inv_len + parent_coupling[0];
        let mut drive_pitch = -lin_acc.dot(ax_y) * 0.052 * inv_len + parent_coupling[1];
        if jg.is_boing() && lin_acc.length() > jg.boing_impact_speed.max(8.0) {
            let amp = jg.boing_amplitude.clamp(0.1, 6.0);
            let freq = jg.boing_frequency.clamp(1.0, 24.0);
            let wave = (*boing_phase * freq * std::f32::consts::TAU).sin()
                * (-dt * jg.boing_damping_rate.max(0.5)).exp();
            drive_yaw += wave * amp * 12.0;
            drive_pitch += wave * amp * 9.0;
        }

        let acc_y = drive_yaw - yaw_stiff * jiggle_angles[bi][0] - yaw_damp * jiggle_vels[bi][0];
        let acc_p = drive_pitch - pitch_stiff * jiggle_angles[bi][1] - pitch_damp * jiggle_vels[bi][1];
        jiggle_vels[bi][0] += acc_y * dt;
        jiggle_vels[bi][1] += acc_p * dt;
        if jg.yaw_friction > 0.001 {
            let fr = (1.0 - jg.yaw_friction.clamp(0.0, 12.0) * dt).max(0.0);
            jiggle_vels[bi][0] *= fr;
        }
        if jg.pitch_friction > 0.001 {
            let fr = (1.0 - jg.pitch_friction.clamp(0.0, 12.0) * dt).max(0.0);
            jiggle_vels[bi][1] *= fr;
        }

        jiggle_angles[bi][0] += jiggle_vels[bi][0] * dt;
        jiggle_angles[bi][1] += jiggle_vels[bi][1] * dt;

        let ang_lim = if jg.angle_limit_rad > 0.01 {
            jg.angle_limit_rad.to_degrees().clamp(4.0, 55.0)
        } else {
            28.0
        };
        let (ymin, ymax) = if (jg.flags & vpkedit_core::mdl::MdlJiggleBone::FLAG_HAS_YAW_CONSTRAINT) != 0 {
            (
                jg.min_yaw_rad.to_degrees().clamp(-ang_lim, -1.0),
                jg.max_yaw_rad.to_degrees().clamp(1.0, ang_lim),
            )
        } else {
            (-ang_lim, ang_lim)
        };
        let (pmin, pmax) = if (jg.flags & vpkedit_core::mdl::MdlJiggleBone::FLAG_HAS_PITCH_CONSTRAINT) != 0 {
            (
                jg.min_pitch_rad.to_degrees().clamp(-ang_lim, -1.0),
                jg.max_pitch_rad.to_degrees().clamp(1.0, ang_lim),
            )
        } else {
            (-ang_lim, ang_lim)
        };

        let clamped_y = jiggle_angles[bi][0].clamp(ymin, ymax);
        if (clamped_y - jiggle_angles[bi][0]).abs() > 1e-4 {
            jiggle_angles[bi][0] = clamped_y;
            let bounce = jg.yaw_bounce.clamp(0.0, 0.85);
            jiggle_vels[bi][0] = -jiggle_vels[bi][0] * bounce;
        }
        let clamped_p = jiggle_angles[bi][1].clamp(pmin, pmax);
        if (clamped_p - jiggle_angles[bi][1]).abs() > 1e-4 {
            jiggle_angles[bi][1] = clamped_p;
            let bounce = jg.pitch_bounce.clamp(0.0, 0.85);
            jiggle_vels[bi][1] = -jiggle_vels[bi][1] * bounce;
        }

        if jg.has_base_spring() {
            let bstiff = jg.base_stiffness.clamp(12.0, 260.0);
            let bdamp = jg.base_damping.clamp(2.5, 24.0);
            let drive_b = [-lin_acc.x * 0.015, -lin_acc.y * 0.015, -lin_acc.z * 0.015];
            let mins = [jg.base_min_left, jg.base_min_up, jg.base_min_forward];
            let maxs = [jg.base_max_left, jg.base_max_up, jg.base_max_forward];
            for k in 0..3 {
                let ab = drive_b[k] - bstiff * base_offsets[bi][k] - bdamp * base_vels[bi][k];
                base_vels[bi][k] += ab * dt;
                base_offsets[bi][k] = (base_offsets[bi][k] + base_vels[bi][k] * dt)
                    .clamp(mins[k].min(-0.25), maxs[k].max(0.25));
            }
        }

        if jiggle_angles[bi][0].abs() > 0.04
            || jiggle_angles[bi][1].abs() > 0.04
            || jiggle_vels[bi][0].abs() > 0.08
            || jiggle_vels[bi][1].abs() > 0.08
        {
            active = true;
        }
    }
    active
}

/// Applies MDL v49 `mstudioboneflexdriver_t` mappings into the active Faceposer targets.
fn apply_bone_flex_drivers(model: &BakedModel, bone_rot_deg: &[[f32; 3]], target_fc: &mut [f32]) {
    for drv in &model.ext.bone_flex_drivers {
        let Ok(bi) = usize::try_from(drv.bone_index) else {
            continue;
        };
        let Some(rot_deg) = bone_rot_deg.get(bi) else {
            continue;
        };
        for ctrl in &drv.controls {
            if ctrl.flex_controller >= target_fc.len() {
                continue;
            }
            let val = match ctrl.bone_component {
                3..=5 => rot_deg[(ctrl.bone_component - 3) as usize].to_radians(),
                _ => 0.0,
            };
            let span = ctrl.max - ctrl.min;
            if span.abs() > 1e-4 {
                let t = ((val - ctrl.min) / span).clamp(0.0, 1.0);
                if t > 0.001 {
                    target_fc[ctrl.flex_controller] = target_fc[ctrl.flex_controller].max(t);
                }
            }
        }
    }
}

fn hitbox_group_color(group: i32) -> Color32 {
    match group {
        1 => Color32::from_rgb(245, 78, 78),   // Head
        2 => Color32::from_rgb(245, 162, 54),  // Chest
        3 => Color32::from_rgb(240, 224, 68),  // Stomach
        4 | 5 => Color32::from_rgb(76, 212, 240), // Left/Right Arm
        6 | 7 => Color32::from_rgb(94, 148, 248), // Left/Right Leg
        10 => Color32::from_rgb(198, 118, 248),   // Gear
        _ => Color32::from_rgb(212, 220, 232),    // Generic
    }
}

fn draw_wire_box(
    painter: &egui::Painter,
    pts_w: &[Vec3; 8],
    rect: egui::Rect,
    fov: f32,
    target: Vec3,
    distance: f32,
    rotation: Quat,
    col: Color32,
    width: f32,
) {
    const EDGES: [(usize, usize); 12] = [
        (0, 1), (1, 3), (3, 2), (2, 0),
        (4, 5), (5, 7), (7, 6), (6, 4),
        (0, 4), (1, 5), (2, 6), (3, 7),
    ];
    let proj: [Option<egui::Pos2>; 8] = std::array::from_fn(|i| {
        project_world_to_rect(pts_w[i], rect, fov, target, distance, rotation)
    });
    for (a, b) in EDGES {
        if let (Some(pa), Some(pb)) = (proj[a], proj[b]) {
            painter.line_segment([pa, pb], Stroke::new(width, col));
        }
    }
}

/// Renders toggleable 3D diagnostic overlays (Hitboxes, .phy Collision, Attachments, Jiggle Cones, Eye/Illum).
#[allow(clippy::too_many_arguments)]
fn draw_viewport_3d_overlays(
    painter: &egui::Painter,
    rect: egui::Rect,
    model: &BakedModel,
    phy_data: Option<&MdlPhyData>,
    posed_bones: &[[f32; 3]],
    posed_axes: &[[[f32; 3]; 3]],
    fov: f32,
    target: Vec3,
    distance: f32,
    rotation: Quat,
    hitbox_set_idx: usize,
    show_hitboxes: bool,
    show_phy: bool,
    show_attachments: bool,
    show_jiggle_cones: bool,
    show_eye_illum: bool,
) {
    if show_hitboxes {
        if let Some(hset) = model.ext.hitbox_sets.get(hitbox_set_idx) {
            let show_names = hset.hitboxes.len() <= 32;
            for hb in &hset.hitboxes {
                let (origin, axes) = bone_world_xf(model, posed_bones, posed_axes, hb.bone);
                let ang_q = Quat::from_euler(
                    glam::EulerRot::XYZ,
                    hb.ang_offset_rad[0],
                    hb.ang_offset_rad[1],
                    hb.ang_offset_rad[2],
                );
                let col = hitbox_group_color(hb.group);
                let [x0, y0, z0] = hb.bbmin_src;
                let [x1, y1, z1] = hb.bbmax_src;
                let corners_src = [
                    [x0, y0, z0], [x1, y0, z0], [x0, y1, z0], [x1, y1, z0],
                    [x0, y0, z1], [x1, y0, z1], [x0, y1, z1], [x1, y1, z1],
                ];
                let pts_w: [Vec3; 8] = std::array::from_fn(|i| {
                    let r = ang_q * Vec3::from_array(corners_src[i]);
                    bone_local_src_to_yup(origin, &axes, r.to_array())
                });
                draw_wire_box(painter, &pts_w, rect, fov, target, distance, rotation, col, 1.4_f32);

                if hb.capsule_radius > 0.05 {
                    let cap_a = bone_local_src_to_yup(origin, &axes, (ang_q * Vec3::from_array(hb.bbmin_src)).to_array());
                    let cap_b = bone_local_src_to_yup(origin, &axes, (ang_q * Vec3::from_array(hb.bbmax_src)).to_array());
                    if let (Some(pa), Some(pb)) = (
                        project_world_to_rect(cap_a, rect, fov, target, distance, rotation),
                        project_world_to_rect(cap_b, rect, fov, target, distance, rotation),
                    ) {
                        painter.circle_stroke(pa, 5.0, Stroke::new(1.2_f32, col));
                        painter.circle_stroke(pb, 5.0, Stroke::new(1.2_f32, col));
                    }
                }
                if show_names && !hb.name.is_empty() {
                    let mid = (pts_w[0] + pts_w[7]) * 0.5;
                    if let Some(pm) = project_world_to_rect(mid, rect, fov, target, distance, rotation) {
                        painter.text(pm, egui::Align2::CENTER_CENTER, &hb.name, egui::FontId::monospace(9.5), col);
                    }
                }
            }
        }
    }

    if show_phy {
        if let Some(phy) = phy_data {
            let hull_col = Color32::from_rgba_unmultiplied(64, 232, 168, 210);
            for hull in &phy.hulls {
                let (origin, axes) = bone_world_xf(model, posed_bones, posed_axes, hull.bone);
                let proj_v: Vec<Option<egui::Pos2>> = hull
                    .verts_src
                    .iter()
                    .map(|&v| {
                        let w = bone_local_src_to_yup(origin, &axes, v);
                        project_world_to_rect(w, rect, fov, target, distance, rotation)
                    })
                    .collect();
                for tri in hull.tris.chunks_exact(3) {
                    let (a, b, c) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
                    if let (Some(Some(pa)), Some(Some(pb)), Some(Some(pc))) = (proj_v.get(a), proj_v.get(b), proj_v.get(c)) {
                        painter.line_segment([*pa, *pb], Stroke::new(1.0_f32, hull_col));
                        painter.line_segment([*pb, *pc], Stroke::new(1.0_f32, hull_col));
                        painter.line_segment([*pc, *pa], Stroke::new(1.0_f32, hull_col));
                    }
                }
            }
            let c_col = Color32::from_rgb(248, 178, 64);
            for con in &phy.constraints {
                let find_bone = |solid_idx: i32| -> Option<i32> {
                    let sol = phy.solids.iter().find(|s| s.index == solid_idx)?;
                    model
                        .bones
                        .iter()
                        .position(|b| b.name.eq_ignore_ascii_case(&sol.name))
                        .map(|i| i as i32)
                };
                if let (Some(bp), Some(bc)) = (find_bone(con.parent), find_bone(con.child)) {
                    let (op, _) = bone_world_xf(model, posed_bones, posed_axes, bp);
                    let (oc, _) = bone_world_xf(model, posed_bones, posed_axes, bc);
                    if let (Some(pp), Some(pc)) = (
                        project_world_to_rect(op, rect, fov, target, distance, rotation),
                        project_world_to_rect(oc, rect, fov, target, distance, rotation),
                    ) {
                        painter.line_segment([pp, pc], Stroke::new(2.0_f32, c_col));
                        painter.circle_filled(pc, 3.6, c_col);
                    }
                }
            }
        }
    }

    if show_attachments {
        for att in &model.ext.attachments {
            let (origin, axes) = bone_world_xf(model, posed_bones, posed_axes, att.bone);
            let local_pos = [att.local_src[0][3], att.local_src[1][3], att.local_src[2][3]];
            let att_w = bone_local_src_to_yup(origin, &axes, local_pos);
            let Some(p0) = project_world_to_rect(att_w, rect, fov, target, distance, rotation) else {
                continue;
            };
            let triad_len = (distance * 0.045).clamp(1.6, 8.0);
            for (k, col) in [
                (0usize, Color32::from_rgb(240, 80, 80)),
                (1usize, Color32::from_rgb(80, 220, 110)),
                (2usize, Color32::from_rgb(90, 160, 250)),
            ] {
                let d_src = [att.local_src[0][k], att.local_src[1][k], att.local_src[2][k]];
                let tip_w = bone_local_src_to_yup(
                    origin,
                    &axes,
                    [
                        local_pos[0] + d_src[0] * triad_len,
                        local_pos[1] + d_src[1] * triad_len,
                        local_pos[2] + d_src[2] * triad_len,
                    ],
                );
                if let Some(pt) = project_world_to_rect(tip_w, rect, fov, target, distance, rotation) {
                    painter.line_segment([p0, pt], Stroke::new(1.6_f32, col));
                }
            }
            painter.circle_filled(p0, 3.0, Color32::WHITE);
            painter.text(
                p0 + egui::vec2(5.0, -4.0),
                egui::Align2::LEFT_CENTER,
                &att.name,
                egui::FontId::monospace(10.0),
                Color32::from_rgb(255, 228, 128),
            );
        }
    }

    if show_jiggle_cones {
        for (bi, bone) in model.bones.iter().enumerate() {
            let Some(jg) = bone.jiggle else { continue };
            let (origin, axes) = bone_world_xf(model, posed_bones, posed_axes, bi as i32);
            let len = jg.length.clamp(2.0, 64.0);
            let tip_w = bone_local_src_to_yup(origin, &axes, [len, 0.0, 0.0]);
            if let (Some(p0), Some(pt)) = (
                project_world_to_rect(origin, rect, fov, target, distance, rotation),
                project_world_to_rect(tip_w, rect, fov, target, distance, rotation),
            ) {
                painter.line_segment([p0, pt], Stroke::new(1.8_f32, Color32::from_rgb(245, 228, 90)));
                let cone_ang = jg.angle_limit_rad.clamp(0.08, 1.35);
                let ring_r = len * cone_ang.tan();
                let mut ring_pts = Vec::with_capacity(17);
                for s in 0..=16 {
                    let th = (s as f32 / 16.0) * std::f32::consts::TAU;
                    let rw = bone_local_src_to_yup(origin, &axes, [len, ring_r * th.cos(), ring_r * th.sin()]);
                    if let Some(rp) = project_world_to_rect(rw, rect, fov, target, distance, rotation) {
                        ring_pts.push(rp);
                        if s % 4 == 0 && s < 16 {
                            painter.line_segment([p0, rp], Stroke::new(1.1_f32, Color32::from_rgb(76, 214, 114)));
                        }
                    }
                }
                if ring_pts.len() >= 2 {
                    painter.add(egui::Shape::line(ring_pts, Stroke::new(1.3_f32, Color32::from_rgb(76, 214, 114))));
                }
                // Pitch (red) & Yaw (blue) limit arcs
                for (is_yaw, lo, hi, col) in [
                    (false, jg.min_pitch_rad, jg.max_pitch_rad, Color32::from_rgb(240, 82, 82)),
                    (true, jg.min_yaw_rad, jg.max_yaw_rad, Color32::from_rgb(80, 156, 248)),
                ] {
                    let mut arc = Vec::with_capacity(9);
                    for s in 0..=8 {
                        let a = lo + (hi - lo) * (s as f32 / 8.0);
                        let p_src = if is_yaw {
                            [len * a.cos(), len * a.sin(), 0.0]
                        } else {
                            [len * a.cos(), 0.0, len * a.sin()]
                        };
                        let w = bone_local_src_to_yup(origin, &axes, p_src);
                        if let Some(sp) = project_world_to_rect(w, rect, fov, target, distance, rotation) {
                            arc.push(sp);
                        }
                    }
                    if arc.len() >= 2 {
                        painter.add(egui::Shape::line(arc, Stroke::new(1.4_f32, col)));
                    }
                }
                if jg.has_base_spring() {
                    let pts_b: [Vec3; 8] = std::array::from_fn(|i| {
                        let lx = if i & 1 == 0 { jg.base_min_left } else { jg.base_max_left };
                        let ly = if i & 2 == 0 { jg.base_min_up } else { jg.base_max_up };
                        let lz = if i & 4 == 0 { jg.base_min_forward } else { jg.base_max_forward };
                        bone_local_src_to_yup(origin, &axes, [lz, lx, ly])
                    });
                    draw_wire_box(
                        painter,
                        &pts_b,
                        rect,
                        fov,
                        target,
                        distance,
                        rotation,
                        Color32::from_rgb(76, 232, 238),
                        1.1_f32,
                    );
                }
            }
        }
    }

    if show_eye_illum {
        let illum_w = src_to_yup(model.ext.illum_pos_src);
        if let Some(pi) = project_world_to_rect(illum_w, rect, fov, target, distance, rotation) {
            let illum_col = Color32::from_rgb(255, 224, 68);
            painter.circle_stroke(pi, 6.5, Stroke::new(1.8_f32, illum_col));
            painter.text(pi + egui::vec2(8.0, 0.0), egui::Align2::LEFT_CENTER, "IllumPos", egui::FontId::monospace(10.0), illum_col);
        }
        let eye_w = src_to_yup(model.ext.eye_pos_src);
        if let Some(pe) = project_world_to_rect(eye_w, rect, fov, target, distance, rotation) {
            let eye_col = Color32::from_rgb(96, 198, 255);
            painter.circle_stroke(pe, 5.5, Stroke::new(1.6_f32, eye_col));
            painter.text(pe + egui::vec2(8.0, 0.0), egui::Align2::LEFT_CENTER, "EyePos", egui::FontId::monospace(10.0), eye_col);
        }
        for eb in &model.eyeballs {
            let (origin, axes) = bone_world_xf(model, posed_bones, posed_axes, eb.bone);
            let e_org = bone_local_src_to_yup(origin, &axes, eb.org_src);
            let e_fwd = bone_local_src_to_yup(
                origin,
                &axes,
                [
                    eb.org_src[0] + eb.forward_src[0] * 4.5,
                    eb.org_src[1] + eb.forward_src[1] * 4.5,
                    eb.org_src[2] + eb.forward_src[2] * 4.5,
                ],
            );
            if let (Some(p0), Some(pf)) = (
                project_world_to_rect(e_org, rect, fov, target, distance, rotation),
                project_world_to_rect(e_fwd, rect, fov, target, distance, rotation),
            ) {
                painter.line_segment([p0, pf], Stroke::new(1.8_f32, Color32::from_rgb(130, 224, 255)));
                painter.circle_filled(p0, 3.0, Color32::from_rgb(130, 224, 255));
            }
        }
    }
}

#[cfg(test)]
mod coachbot_tests {
    use super::*;

    #[test]
    fn coachbot_eye_health_proxy_transitions_green_to_yellow_to_red_and_exposes_robot_anim() {
        let eyes_vmt = br#"UnlitGeneric
{
    $baseTexture "vgui/white"
    $color "[0 1 0]"
    $healthorz 1
    $unhealthorz 0
    $one 1
    $zilch 0
    Proxies
    {
        Health { scale $one resultVar $healthorz }
        Equals { srcVar1 $healthorz resultVar "$color[1]" }
        Subtract { srcVar1 $one srcVar2 $healthorz resultVar "$unhealthorz" }
        Equals { srcVar1 $unhealthorz resultVar "$color[0]" }
        LessOrEqual { lessEqualVar $zilch greaterVar $unhealthorz srcVar1 $healthorz srcVar2 $zilch resultVar "$color[0]" }
    }
}"#;
        let read_fn = |p: &str| -> Option<Vec<u8>> {
            if p.eq_ignore_ascii_case("materials/models/survivors/coachbot/coach_bot_eyes.vmt") {
                Some(eyes_vmt.to_vec())
            } else {
                None
            }
        };
        let tex = resolve_vmt_texture_with("materials/models/survivors/coachbot/coach_bot_eyes.vmt", &read_fn)
            .expect("CoachBot eyes VMT must resolve cleanly using built-in vgui/white fallback");
        assert!(tex.shader_props.selfillum);
        assert_eq!(tex.health_proxy_colors.len(), HEALTH_VARIANT_PROBES.len());
        assert_eq!(tex.health_proxy_colors[0], [0.0, 1.0, 0.0]);
        assert!((tex.health_proxy_colors[4][0] - 0.5).abs() < 0.01);
        assert!((tex.health_proxy_colors[4][1] - 0.5).abs() < 0.01);
        assert!((tex.health_proxy_colors[8][0] - 0.95).abs() < 0.01);
        assert!((tex.health_proxy_colors[8][1] - 0.05).abs() < 0.01);

        let ws_coach = std::path::Path::new(r"C:\Program Files (x86)\Steam\steamapps\common\Left 4 Dead 2\left4dead2\addons\workshop\3622984771.vpk");
        if ws_coach.is_file() {
            if let Ok(pack) = vpkedit_core::PackFile::open(ws_coach, None) {
                if let Ok(mdl_b) = pack.read_entry("models/survivors/survivor_coach.mdl") {
                    let lib = StudioAnimLib::parse(&mdl_b).expect("parse CoachBot StudioAnimLib");
                    let playable = lib.playable_anims();
                    assert!(
                        playable.iter().any(|(_, n)| n.contains("Robot")),
                        "CoachBot @Robot additive shake animation must appear in playable_anims(): {:?}",
                        playable
                    );
                }
            }
        }
    }

    #[test]
    fn no_draw_vmt_resolves_as_skipped_mesh_and_ethan_vpk_all_vmts_resolve() {
        let nodraw_vmt = b"VertexLitGeneric\n{\n\t$no_draw 1\n\t$nodecal 1\n}\n";
        let read_fn = |p: &str| -> Option<Vec<u8>> {
            if p.eq_ignore_ascii_case("materials/models/survivors/ethanw/eye_blackout.vmt") {
                Some(nodraw_vmt.to_vec())
            } else {
                None
            }
        };
        let tex = resolve_vmt_texture_with("materials/models/survivors/ethanw/eye_blackout.vmt", &read_fn)
            .expect("$no_draw 1 VMT must resolve as intentional skip instead of missing/clay");
        assert!(tex.no_draw);

        let ws_ethan = std::path::Path::new(r"C:\Users\teqia\OneDrive\Documents\workshop\3692262699.vpk");
        if ws_ethan.is_file() {
            if let Ok(pack) = vpkedit_core::PackFile::open(ws_ethan, None) {
                let mut blackout_found = false;
                for k in pack.entries().keys() {
                    if k.ends_with("eye_blackout.vmt") {
                        let resolved = resolve_vmt_texture_with(k, &|p| pack.read_entry(p).ok());
                        assert!(resolved.as_ref().is_some_and(|t| t.no_draw));
                        blackout_found = true;
                    }
                }
                assert!(blackout_found, "eye_blackout.vmt expected inside 3692262699.vpk");
            }
        }
    }

    #[test]
    fn eyeball_gaze_preserves_atlas_uvs_and_opaque_shader_writes_full_alpha() {
        assert!(!is_eye_material_name("luigi_eyes"));
        assert!(!is_eye_material_name("eye_blackout"));
        assert!(is_eye_material_name("eyeball_l"));
        assert!(is_eye_material_name("eye_r"));
        assert!(is_eye_material_name("ada_eye"));

        let shader = include_str!("../../../assets/shaders/mdl.wgsl");
        assert!(
            shader.contains("select(1.0, diffuse.a, is_translucent)"),
            "mdl.wgsl must force alpha = 1.0 on opaque/alphatest meshes so Light Mode never washes out 3D models"
        );

        // Verify Nick (3272324208) UDIM EyeRefract UVs are projected roundly in [0.01..0.99], not v=1..3 goat slits,
        // Ada (2972801441) & Ethan (3692262699) center properly on their head bones in rest pose,
        // and Luigi (3862619783) preserves its texture atlas UVs.
        let sample_vpks = [
            ("Nick_3272324208", r"C:\Users\teqia\.gemini\antigravity\scratch\b4b_mainmenu\materials\vgui\images-teqiang_menu\workshop\3272324208.vpk", "models/survivors/survivor_gambler.mdl", "models/survivors/survivor_gambler.vvd", "models/survivors/survivor_gambler.dx90.vtx"),
            ("Ada_2972801441", r"C:\Users\teqia\.gemini\antigravity\scratch\b4b_mainmenu\materials\vgui\images-teqiang_menu\workshop\2972801441.vpk", "models/survivors/survivor_producer.mdl", "models/survivors/survivor_producer.vvd", "models/survivors/survivor_producer.dx90.vtx"),
            ("Ethan_3692262699", r"C:\Users\teqia\.gemini\antigravity\scratch\b4b_mainmenu\materials\vgui\images-teqiang_menu\workshop\3692262699.vpk", "models/survivors/survivor_gambler.mdl", "models/survivors/survivor_gambler.vvd", "models/survivors/survivor_gambler.dx90.vtx"),
        ];
        for (tag, vpk_p, mdl_p, vvd_p, vtx_p) in sample_vpks {
            let p = std::path::Path::new(vpk_p);
            if p.is_file() {
                if let Ok(pack) = vpkedit_core::PackFile::open(p, None) {
                    if let (Ok(mdl), Ok(vvd), Ok(vtx)) = (pack.read_entry(mdl_p), pack.read_entry(vvd_p), pack.read_entry(vtx_p)) {
                        let baked = vpkedit_core::mdl::parse_studio_model(&mdl, &vtx, &vvd, 0).unwrap();
                        let mask: Vec<bool> = baked
                            .material_names
                            .iter()
                            .map(|m| is_eye_material_name(&m.to_ascii_lowercase()))
                            .collect();
                        let mut posed = baked.vertices.clone();
                        baked.apply_eyeball_gaze_mode(&mut posed, &[], &[], [0.0, 65.0, 50.0], &mask, true);
                        for sm in &baked.meshes {
                            let mname = baked.material_names.get(sm.material_index as usize).map(|s| s.as_str()).unwrap_or("");
                            if mask.get(sm.material_index as usize).copied().unwrap_or(false) && !mname.contains("blackout") {
                                let (mut u0, mut u1, mut v0, mut v1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
                                for &vi in &sm.indices {
                                    let uv = posed[vi as usize].uv;
                                    assert!(uv[0] >= 0.0 && uv[0] <= 1.0 && uv[1] >= 0.0 && uv[1] <= 1.0, "{tag} UV out of [0..1]: {uv:?}");
                                    u0 = u0.min(uv[0]); u1 = u1.max(uv[0]);
                                    v0 = v0.min(uv[1]); v1 = v1.max(uv[1]);
                                }
                                assert!(u1 - u0 > 0.25 && v1 - v0 > 0.25, "{tag} {mname} eye UV collapsed/white: u=[{u0}..{u1}] v=[{v0}..{v1}]");
                                if tag == "Ada_2972801441" {
                                    assert!(u1 - u0 > 0.85 && v1 - v0 > 0.85, "Ada eye UVs must keep full authored [0..1] size instead of shrinking iris: u=[{u0}..{u1}] v=[{v0}..{v1}]");
                                }
                            }
                        }
                    }
                }
            }
        }

        let luigi_vpk = std::path::Path::new(
            r"C:\Users\teqia\.gemini\antigravity\scratch\b4b_mainmenu\materials\vgui\images-teqiang_menu\workshop\3862619783.vpk",
        );
        if luigi_vpk.is_file() {
            if let Ok(pack) = vpkedit_core::PackFile::open(luigi_vpk, None) {
                if let (Ok(mdl), Ok(vvd), Ok(vtx)) = (
                    pack.read_entry("models/survivors/survivor_mechanic.mdl"),
                    pack.read_entry("models/survivors/survivor_mechanic.vvd"),
                    pack.read_entry("models/survivors/survivor_mechanic.dx90.vtx"),
                ) {
                    let baked = vpkedit_core::mdl::parse_studio_model(&mdl, &vtx, &vvd, 0).expect("parse Luigi");
                    let mask: Vec<bool> = baked
                        .material_names
                        .iter()
                        .map(|m| is_eye_material_name(&m.to_ascii_lowercase()))
                        .collect();
                    let mut posed = baked.vertices.clone();
                    baked.apply_eyeball_gaze(&mut posed, &[], &[], [0.0, 60.0, 80.0], &mask);
                    // Check eyeball meshes preserve compact atlas UVs rather than jumping to [0..1]
                    for sm in &baked.meshes {
                        if mask.get(sm.material_index as usize).copied().unwrap_or(false) {
                            for &vi in &sm.indices {
                                let uv = posed[vi as usize].uv;
                                assert!(
                                    uv[0] < 0.55 && uv[1] < 0.55,
                                    "Luigi atlas eye UV jumped outside atlas quadrant: {:?}",
                                    uv
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn pulse_shader_vmts_decode_npr_pbr_flags_and_surface_scalars() {
        let npr_vmt = b"Pulse_Umamusume\n{\n\t$basetexture \"vgui/white\"\n\t$rimlight 1\n}\n";
        let pbr_vmt = b"Pulse_PBR\n{\n\t$basetexture \"vgui/white\"\n\t$roughness 0.22\n\t$metallic 0.85\n}\n";
        let read_fn = |p: &str| -> Option<Vec<u8>> {
            if p.eq_ignore_ascii_case("materials/test/npr.vmt") {
                Some(npr_vmt.to_vec())
            } else if p.eq_ignore_ascii_case("materials/test/pbr.vmt") {
                Some(pbr_vmt.to_vec())
            } else {
                None
            }
        };
        let t_npr = resolve_vmt_texture_with("materials/test/npr.vmt", &read_fn).expect("NPR VMT");
        assert!(t_npr.shader_props.pulse_npr);
        assert!(!t_npr.shader_props.pulse_pbr);

        let t_pbr = resolve_vmt_texture_with("materials/test/pbr.vmt", &read_fn).expect("PBR VMT");
        assert!(t_pbr.shader_props.pulse_pbr);
        assert!(!t_pbr.shader_props.pulse_npr);
        assert!((t_pbr.shader_props.roughness - 0.22).abs() < 0.001);
        assert!((t_pbr.shader_props.metallic - 0.85).abs() < 0.001);
    }

    #[test]
    fn jigglebone_v49_solver_clamps_and_bounces_across_hierarchy() {
        let jg = vpkedit_core::mdl::MdlJiggleBone {
            flags: vpkedit_core::mdl::MdlJiggleBone::FLAG_IS_FLEXIBLE
                | vpkedit_core::mdl::MdlJiggleBone::FLAG_HAS_YAW_CONSTRAINT
                | vpkedit_core::mdl::MdlJiggleBone::FLAG_HAS_PITCH_CONSTRAINT
                | vpkedit_core::mdl::MdlJiggleBone::FLAG_HAS_BASE_SPRING,
            length: 12.0,
            yaw_stiffness: 90.0,
            yaw_damping: 5.0,
            pitch_stiffness: 90.0,
            pitch_damping: 5.0,
            angle_limit_rad: 20f32.to_radians(),
            min_yaw_rad: (-15f32).to_radians(),
            max_yaw_rad: 15f32.to_radians(),
            yaw_friction: 1.5,
            yaw_bounce: 0.4,
            min_pitch_rad: (-15f32).to_radians(),
            max_pitch_rad: 15f32.to_radians(),
            pitch_friction: 1.5,
            pitch_bounce: 0.4,
            base_stiffness: 80.0,
            base_damping: 6.0,
            base_min_left: -1.5,
            base_max_left: 1.5,
            base_min_up: -1.5,
            base_max_up: 1.5,
            base_min_forward: -1.5,
            base_max_forward: 1.5,
            ..Default::default()
        };
        let bones = vec![
            vpkedit_core::mdl::MdlBone {
                name: "parent_jiggle".into(),
                parent: -1,
                jiggle: Some(jg),
                ..Default::default()
            },
            vpkedit_core::mdl::MdlBone {
                name: "child_jiggle".into(),
                parent: 0,
                jiggle: Some(jg),
                ..Default::default()
            },
        ];
        let axes = vec![[[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]; 2];
        let mut angles = vec![[0.0; 2]; 2];
        let mut vels = vec![[0.0; 2]; 2];
        let mut boff = vec![[0.0; 3]; 2];
        let mut bvel = vec![[0.0; 3]; 2];
        let mut phase = 0.0;
        let mut any = false;
        for _ in 0..8 {
            any |= step_jiggle_bones_v49(
                &bones,
                Vec3::new(400.0, 200.0, 0.0),
                1.0 / 60.0,
                &axes,
                &mut angles,
                &mut vels,
                &mut boff,
                &mut bvel,
                &mut phase,
            );
        }
        assert!(any);
        assert!(angles[0][0].abs() <= 15.001 && angles[1][0].abs() <= 15.001);
        assert!(boff[0][0].abs() <= 1.501);
    }

    #[test]
    fn studio_floor_styles_map_distinct_shader_indices() {
        let styles = [
            StudioFloorStyle::Smooth,
            StudioFloorStyle::Checkerboard,
            StudioFloorStyle::Concrete,
            StudioFloorStyle::None,
        ];
        let indices: Vec<u32> = styles.iter().map(|&s| (s as u8) as u32).collect();
        assert_eq!(indices, vec![0, 1, 2, 3]);
    }
}

pub(crate) fn is_eye_material_name(clean_mat: &str) -> bool {
    let lower = clean_mat.to_ascii_lowercase();
    (lower.contains("eyeball")
        || lower.contains("eye_l")
        || lower.contains("eye_r")
        || lower.ends_with("_eye"))
        && !lower.contains("blackout")
}
