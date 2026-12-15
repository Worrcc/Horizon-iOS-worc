//! A mod-supplied title background: decoded slides crossfaded with a slow zoom,
//! drawn instead of the panorama cube. Data comes from a content mod's
//! `assets/<ns>/title.json` (parsed in horizon-client's `title_theme`).

use wgpu::util::DeviceExt;

/// Decoded slides and timing. Images are RGBA8, any size (cover-fitted).
#[derive(Clone, Default)]
pub struct Slides {
    /// `(width, height, rgba)` per slide.
    pub images: Vec<(u32, u32, Vec<u8>)>,
    /// Seconds each slide is shown (including its fade).
    pub dwell: f32,
    /// Crossfade seconds.
    pub fade: f32,
    /// Extra zoom reached at the end of a slide (0.08 = +8%).
    pub zoom: f32,
}

/// The longer side a slide is uploaded at; larger images are shrunk on the CPU.
const MAX_SIDE: u32 = 2048;

/// Where `t` seconds into the loop of `n` slides is: the slide fading out `a`,
/// the one fading in `b` (always `a + 1` mod `n`), the crossfade `mix` from
/// `a` to `b`, and each slide's zoom. A slide's zoom runs over its own dwell
/// from the moment its fade-in starts, so the zoom is continuous across cuts.
pub fn state(t: f32, dwell: f32, fade: f32, zoom: f32, n: usize) -> (usize, usize, f32, f32, f32) {
    let dwell = dwell.max(0.001);
    let fade = fade.clamp(0.0, dwell);
    let t = t.max(0.0);
    if n <= 1 {
        // One slide has nothing to fade into: zoom in once and hold.
        return (0, 0, 0.0, zoom * (t / dwell).min(1.0), zoom * (t / dwell).min(1.0));
    }
    // Slide k starts fading in at k * dwell - fade (shifted by `fade` here).
    let shifted = t + fade;
    let k = (shifted / dwell).floor();
    let lu = shifted - k * dwell;
    let k = k as usize;
    let progress = lu / dwell;
    if lu < fade {
        // Slide k fades in over slide k-1, which has reached the end of its zoom.
        let a = (k + n - 1) % n;
        let b = k % n;
        (a, b, lu / fade, zoom, zoom * progress)
    } else {
        let zoomed = zoom * progress;
        (k % n, (k + 1) % n, 0.0, zoomed, zoomed)
    }
}

/// `rgba` shrunk so its longer side is at most `MAX_SIDE` (a box filter).
fn fit(w: u32, h: u32, rgba: Vec<u8>) -> (u32, u32, Vec<u8>) {
    let long = w.max(h);
    if long <= MAX_SIDE || w == 0 || h == 0 {
        return (w, h, rgba);
    }
    let scale = |v: u32| ((v as u64 * MAX_SIDE as u64) / long as u64).max(1) as u32;
    let (nw, nh) = (scale(w), scale(h));
    let mut out = vec![0u8; (nw * nh * 4) as usize];
    for y in 0..nh {
        let (y0, y1) = span(y, nh, h);
        for x in 0..nw {
            let (x0, x1) = span(x, nw, w);
            let mut sum = [0u32; 4];
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let i = ((sy * w + sx) * 4) as usize;
                    for c in 0..4 {
                        sum[c] += rgba[i + c] as u32;
                    }
                }
            }
            let count = (x1 - x0) * (y1 - y0);
            let o = ((y * nw + x) * 4) as usize;
            for c in 0..4 {
                out[o + c] = (sum[c] / count) as u8;
            }
        }
    }
    (nw, nh, out)
}

/// The source rows or columns that output `i` of `to` covers out of `from`.
fn span(i: u32, to: u32, from: u32) -> (u32, u32) {
    let a = (i as u64 * from as u64 / to as u64) as u32;
    let b = ((i as u64 + 1) * from as u64 / to as u64) as u32;
    (a, b.max(a + 1))
}

const SHADER: &str = r#"
struct Params {
    fit: vec4<f32>,    // crossfade mix, zoom a, zoom b, screen aspect
    images: vec4<f32>, // aspect of slide a, aspect of slide b
};
@group(0) @binding(0) var<uniform> p: Params;
@group(0) @binding(1) var tex_a: texture_2d<f32>;
@group(0) @binding(2) var tex_b: texture_2d<f32>;
@group(0) @binding(3) var samp: sampler;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_slideshow(@builtin(vertex_index) i: u32) -> VsOut {
    // A fullscreen triangle.
    let x = f32((i << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(i & 2u) * 2.0 - 1.0;
    var o: VsOut;
    o.pos = vec4<f32>(x, y, 0.0, 1.0);
    o.uv = vec2<f32>(x * 0.5 + 0.5, 0.5 - y * 0.5);
    return o;
}

// Cover fit (no stretching), centred, then zoomed in around the centre.
fn cover(uv: vec2<f32>, screen: f32, image: f32, zoom: f32) -> vec2<f32> {
    var c = uv - vec2<f32>(0.5, 0.5);
    if (image > screen) {
        c.x = c.x * (screen / image);
    } else {
        c.y = c.y * (image / screen);
    }
    return c / (1.0 + zoom) + vec2<f32>(0.5, 0.5);
}

@fragment
fn fs_slideshow(in: VsOut) -> @location(0) vec4<f32> {
    let screen = p.fit.w;
    let a = textureSample(tex_a, samp, cover(in.uv, screen, p.images.x, p.fit.y));
    let b = textureSample(tex_b, samp, cover(in.uv, screen, p.images.y, p.fit.z));
    return vec4<f32>(mix(a.rgb, b.rgb, p.fit.x), 1.0);
}
"#;

/// The title's slides on the GPU. A bind group per slide pairs it with the next
/// one, the two a crossfade shows.
pub(super) struct Slideshow {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    uniform: wgpu::Buffer,
    /// Indexed by the slide shown first (`a`); the pair is `a` and `a + 1` mod n.
    pairs: Vec<wgpu::BindGroup>,
    /// Width over height of each slide, after the shrink.
    aspects: Vec<f32>,
    dwell: f32,
    fade: f32,
    zoom: f32,
    /// The pair `prepare` readied for this frame.
    shown: usize,
}

impl Slideshow {
    pub(super) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Title slideshow linear filtering"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Title slideshow parameters"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let texture = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Title slideshow bindings"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                texture(1),
                texture(2),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Title slideshow shader"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Title slideshow layout"),
            bind_group_layouts: &[Some(&layout)],
            ..Default::default()
        });
        // Same state as the panorama pass, so either is valid in the scene pass.
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Title slideshow"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_slideshow"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_slideshow"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        Self {
            pipeline,
            layout,
            sampler,
            uniform,
            pairs: Vec::new(),
            aspects: Vec::new(),
            dwell: 1.0,
            fade: 0.0,
            zoom: 0.0,
            shown: 0,
        }
    }

    /// Whether slides are set, so the title screen draws them instead of the panorama.
    pub(super) fn is_active(&self) -> bool {
        !self.pairs.is_empty()
    }

    /// Upload `slides` (or free the textures for `None`).
    pub(super) fn set(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        slides: Option<Slides>,
    ) {
        self.pairs.clear();
        self.aspects.clear();
        let Some(Slides {
            images,
            dwell,
            fade,
            zoom,
        }) = slides.filter(|s| !s.images.is_empty())
        else {
            return;
        };
        self.dwell = dwell;
        self.fade = fade;
        self.zoom = zoom;
        let mut views = Vec::with_capacity(images.len());
        for (w, h, rgba) in images {
            let (w, h, rgba) = fit(w, h, rgba);
            let (w, h) = (w.max(1), h.max(1));
            self.aspects.push(w as f32 / h as f32);
            let texture = device.create_texture_with_data(
                queue,
                &wgpu::TextureDescriptor {
                    label: Some("Title slide"),
                    size: wgpu::Extent3d {
                        width: w,
                        height: h,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                },
                wgpu::util::TextureDataOrder::LayerMajor,
                &rgba,
            );
            views.push(texture.create_view(&wgpu::TextureViewDescriptor::default()));
        }
        let n = views.len();
        self.pairs = (0..n)
            .map(|a| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Title slideshow pair"),
                    layout: &self.layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: self.uniform.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(&views[a]),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::TextureView(&views[(a + 1) % n]),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: wgpu::BindingResource::Sampler(&self.sampler),
                        },
                    ],
                })
            })
            .collect();
    }

    /// Ready a title frame `t` seconds after the title screen opened.
    pub(super) fn prepare(&mut self, queue: &wgpu::Queue, width: u32, height: u32, t: f32) {
        if !self.is_active() {
            return;
        }
        let (a, b, mix, zoom_a, zoom_b) =
            state(t, self.dwell, self.fade, self.zoom, self.pairs.len());
        self.shown = a;
        let screen = width as f32 / height.max(1) as f32;
        let params: [f32; 8] = [
            mix,
            zoom_a,
            zoom_b,
            screen,
            self.aspects[a],
            self.aspects[b],
            0.0,
            0.0,
        ];
        queue.write_buffer(&self.uniform, 0, bytemuck::cast_slice(&params));
    }

    /// Draw the pair `prepare` readied.
    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        let Some(pair) = self.pairs.get(self.shown) else {
            return;
        };
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, pair, &[]);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crossfade_runs_at_the_end_of_each_dwell_and_loops() {
        // 3 slides, 9 s dwell, 1.5 s fade.
        let (a, b, mix, za, zb) = state(8.0, 9.0, 1.5, 0.08, 3);
        assert_eq!((a, b), (0, 1));
        assert!((mix - 1.0 / 3.0).abs() < 1e-5);
        assert!((za - 0.08).abs() < 1e-6);
        assert!(zb < 0.01);
        // Once the fade is over, the new slide alone.
        let (a, b, mix, _, _) = state(12.0, 9.0, 1.5, 0.08, 3);
        assert_eq!((a, b, mix), (1, 2, 0.0));
        // Looping: a full cycle of all slides later is the same frame.
        let cycle = 3.0 * 9.0;
        for t in [0.0, 4.2, 8.9, 9.3, 17.0] {
            let x = state(t, 9.0, 1.5, 0.08, 3);
            let y = state(t + cycle, 9.0, 1.5, 0.08, 3);
            assert_eq!((x.0, x.1), (y.0, y.1));
            assert!((x.2 - y.2).abs() < 1e-3 && (x.3 - y.3).abs() < 1e-3);
        }
    }

    #[test]
    fn zoom_stays_within_range_and_is_continuous_across_a_cut() {
        let zoom = 0.08;
        let mut t = 0.0;
        while t < 40.0 {
            let (_, _, mix, za, zb) = state(t, 9.0, 1.5, zoom, 4);
            assert!((0.0..=1.0).contains(&mix));
            assert!((0.0..=zoom + 1e-6).contains(&za));
            assert!((0.0..=zoom + 1e-6).contains(&zb));
            t += 0.05;
        }
        // The incoming slide keeps its zoom when the crossfade ends and it is alone.
        let (_, _, mix, _, zb) = state(9.0 - 1e-3, 9.0, 1.5, zoom, 4);
        assert!(mix > 0.99);
        let (_, _, _, za, _) = state(9.0 + 1e-3, 9.0, 1.5, zoom, 4);
        assert!((za - zb).abs() < 1e-3, "{za} vs {zb}");
    }

    #[test]
    fn one_slide_zooms_once_and_holds() {
        assert_eq!(state(0.0, 9.0, 1.5, 0.08, 1), (0, 0, 0.0, 0.0, 0.0));
        let (a, b, mix, za, _) = state(100.0, 9.0, 1.5, 0.08, 1);
        assert_eq!((a, b, mix), (0, 0, 0.0));
        assert!((za - 0.08).abs() < 1e-6);
    }

    #[test]
    fn oversized_slides_shrink_and_small_ones_stay() {
        let (w, h, px) = fit(4000, 2000, vec![200; 4000 * 2000 * 4]);
        assert_eq!((w, h), (2048, 1024));
        assert_eq!(px.len(), 2048 * 1024 * 4);
        assert!(px.iter().all(|&c| c == 200));
        let (w, h, px) = fit(64, 32, vec![7; 64 * 32 * 4]);
        assert_eq!((w, h, px.len()), (64, 32, 64 * 32 * 4));
    }

    #[test]
    fn slideshow_shader_validates() {
        let module = naga::front::wgsl::parse_str(SHADER).unwrap();
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap();
    }
}
