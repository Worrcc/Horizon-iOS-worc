//! Native mods' world primitives (`native_world_primitives`): asked once a frame, tessellated
//! here camera-relative into quads from the shared atlas and gizmo lines, and drawn by the
//! renderer's own pipelines (`gfx::world_primitives`) after the entities, before the hand.

use super::Game;
use horizon_client::block_entity_render::{BeamShape, beam};
use horizon_client::gfx::world_primitives::{Batch, StageBatch};
use horizon_client::gizmos::{self, Gizmos, Line};
use horizon_client::mesher::Vertex;
use horizon_client::text::Text;
use horizon_client::world_primitives::{
    MAX_BEAM_HEIGHT, PrimitiveShape, WorldPrimitives, text_unit, vertex_color,
};

/// A frame's primitives as the renderer draws them, depth tested and through walls.
#[derive(Default)]
pub(super) struct PrimitiveGeometry {
    quads: [Vec<Vertex>; 2],
    lines: [Vec<[f32; 8]>; 3],
}

impl PrimitiveGeometry {
    #[cfg(feature = "mods")]
    fn submit(&mut self, budget: impl FnOnce(u32) -> u32) {
        // The line shader expands each instance to a four-vertex strip.
        let vertices = self.quads.iter().map(Vec::len).sum::<usize>()
            + 4 * self.lines.iter().map(Vec::len).sum::<usize>();
        if vertices == 0 {
            return;
        }
        let mut remaining = budget(vertices as u32) as usize / 4;
        for quads in &mut self.quads {
            quads.truncate(remaining * 4);
            remaining -= quads.len() / 4;
        }
        for lines in &mut self.lines {
            lines.truncate(remaining);
            remaining -= lines.len();
        }
    }

    pub(super) fn stage_batch(&self) -> StageBatch<'_> {
        StageBatch {
            quads: &self.quads[0],
            quads_through: &self.quads[1],
            lines: &self.lines[0],
            lines_through: &self.lines[1],
            lines_hidden: &self.lines[2],
        }
    }
}

/// The six engine stages' primitives in render order, for `Frame::world_primitives`.
pub(super) fn stages_batch(geometry: &[PrimitiveGeometry; 6]) -> Batch<'_> {
    Batch {
        stages: std::array::from_fn(|i| geometry[i].stage_batch()),
        ..Default::default()
    }
}

#[cfg(feature = "mods")]
fn push_world_shape(primitives: &mut WorldPrimitives, shape: &horizon_mods::WorldShape) {
    use horizon_mods::WorldShape as S;
    match shape {
        S::Line {
            from,
            to,
            color,
            width,
            through_walls,
        } => {
            let p = primitives.push(PrimitiveShape::Line {
                from: *from,
                to: *to,
                color: *color,
                width: *width,
            });
            if *through_walls {
                p.through_walls();
            }
            return;
        }
        S::BoxOutline {
            min,
            max,
            color,
            width,
            through_walls,
        } => {
            let p = primitives.push(PrimitiveShape::BoxOutline {
                min: *min,
                max: *max,
                color: *color,
                width: *width,
            });
            if *through_walls {
                p.through_walls();
            }
            return;
        }
        S::FilledBox {
            min,
            max,
            color,
            through_walls,
        } => {
            let p = primitives.push(PrimitiveShape::FilledBox {
                min: *min,
                max: *max,
                color: *color,
            });
            if *through_walls {
                p.through_walls();
            }
            return;
        }
        S::Beam {
            base,
            height,
            color,
            through_walls,
        } => {
            let p = primitives.push(PrimitiveShape::Beam {
                base: *base,
                height: *height,
                color: *color,
            });
            if *through_walls {
                p.through_walls();
            }
            return;
        }
        S::Text {
            at,
            text,
            color,
            scale,
            scale_with_distance,
            background,
            through_walls,
        } => {
            let p = primitives.push(PrimitiveShape::Text {
                at: *at,
                text: text.clone(),
                color: *color,
                scale: *scale,
                scale_with_distance: *scale_with_distance,
                background: *background,
            });
            if *through_walls {
                p.through_walls();
            }
            return;
        }
    };
}

impl Game<'_> {
    /// API 85: asks the mods for each engine stage in draw order, then tessellates the six
    /// stages. `World` (index 3) also holds the native mods' primitives and `render.set-world-lines`.
    pub(super) fn render_stage_geometry(
        &mut self,
        camera: glam::DVec3,
        alpha: f64,
        view: glam::Mat4,
    ) -> [PrimitiveGeometry; 6] {
        let mut out: [PrimitiveGeometry; 6] = Default::default();
        for stage in 0..6 {
            let mut primitives = WorldPrimitives::default();
            #[cfg(feature = "mods")]
            {
                let stage = match stage {
                    0 => horizon_mods::RenderStage::Sky,
                    1 => horizon_mods::RenderStage::Terrain,
                    2 => horizon_mods::RenderStage::Entities,
                    3 => horizon_mods::RenderStage::World,
                    4 => horizon_mods::RenderStage::Hand,
                    _ => horizon_mods::RenderStage::Camera,
                };
                self.mods.mods.render_stage_frame(stage);
                if stage == horizon_mods::RenderStage::World {
                    self.native_world_primitives(alpha as f32, camera.to_array(), &mut primitives);
                }
                for shape in self.mods.mods.render_stage_world_layers(stage) {
                    push_world_shape(&mut primitives, shape);
                }
            }
            #[cfg(not(feature = "mods"))]
            {
                let _ = stage;
                self.native_world_primitives(alpha as f32, camera.to_array(), &mut primitives);
            }
            out[stage] =
                self.tessellate_world_primitives(camera, alpha, view, &primitives, stage == 3);
            #[cfg(feature = "mods")]
            out[stage].submit(|vertices| {
                let name = ["sky", "terrain", "entities", "world", "hand", "camera"][stage];
                self.mods
                    .mods
                    .pipeline_custom_geometry_submit(name, vertices)
            });
        }
        out
    }

    /// Tessellates one stage's world primitives, `alpha` ticks past the last tick, seen from
    /// `camera` through `view` (the camera's rotation).
    fn tessellate_world_primitives(
        &mut self,
        camera: glam::DVec3,
        alpha: f64,
        view: glam::Mat4,
        primitives: &WorldPrimitives,
        world_lines: bool,
    ) -> PrimitiveGeometry {
        let mut out = PrimitiveGeometry::default();
        let _ = world_lines;

        let atlas = &self.gui.atlas;
        let white = horizon_client::gfx::lightning::white_uv(&atlas.font.white());
        let beam_sprite = atlas.sprites.get("entity/beacon/beacon_beam").copied();
        // BeaconRenderer's animation time: game time mod 40 plus the partial tick.
        let time = self.world.game_time.rem_euclid(40) as f32 + alpha as f32;
        let relative = |p: [f64; 3]| (glam::DVec3::from_array(p) - camera).as_vec3();
        let mut lines: [Vec<Line>; 3] = Default::default();
        let mut texts = Vec::new();
        #[cfg(feature = "mods")]
        if world_lines && !self.ui.hide_gui {
            for batch in self.mods.mods.world_lines() {
                for segment in &batch.lines {
                    for (pass, color) in [(0, batch.color), (2, batch.hidden_color)] {
                        if color >> 24 != 0 {
                            lines[pass].push(Line {
                                start: [segment.x1, segment.y1, segment.z1],
                                end: [segment.x2, segment.y2, segment.z2],
                                color,
                                width: 2.0,
                            });
                        }
                    }
                }
            }
        }
        for primitive in primitives.iter() {
            let through = usize::from(primitive.through_walls);
            let quads = &mut out.quads[through];
            match &primitive.shape {
                PrimitiveShape::Line {
                    from,
                    to,
                    color,
                    width,
                } if finite(from) && finite(to) && width.is_finite() => {
                    lines[through].push(Line {
                        start: *from,
                        end: *to,
                        color: *color,
                        width: *width,
                    });
                }
                PrimitiveShape::BoxOutline {
                    min,
                    max,
                    color,
                    width,
                } if finite(min) && finite(max) && width.is_finite() => {
                    let mut edges = Gizmos::default();
                    edges.cuboid(*min, *max, *color, *width);
                    lines[through].extend(edges.lines);
                }
                PrimitiveShape::FilledBox { min, max, color } if finite(min) && finite(max) => {
                    let color = vertex_color(*color, 255);
                    for quad in gizmos::cuboid_fill_quads(*min, *max) {
                        quads.extend(quad.map(|corner| plain(relative(corner), white, color)));
                    }
                }
                PrimitiveShape::Beam {
                    base,
                    height,
                    color,
                } if finite(base) => {
                    let Some(sprite) = beam_sprite else {
                        continue;
                    };
                    // `beam` draws around the block's centre, half a block in from its corner.
                    let corner = relative(*base) - glam::Vec3::new(0.5, 0.0, 0.5);
                    let start = quads.len();
                    beam(
                        glam::Mat4::from_translation(corner),
                        BeamShape {
                            scale: 1.0,
                            time,
                            start: 0,
                            height: (*height).min(MAX_BEAM_HEIGHT) as i32,
                            color: color & 0xFF_FFFF,
                            solid_radius: 0.2,
                            glow_radius: 0.25,
                        },
                        sprite,
                        quads,
                    );
                    // The colour's alpha scales the beacon's own (the core's 255, the glow's 32).
                    for v in &mut quads[start..] {
                        let a = (v.color >> 24) * (color >> 24) / 255;
                        v.color = a << 24 | v.color & 0xFF_FFFF;
                    }
                }
                PrimitiveShape::Text {
                    at,
                    text,
                    color,
                    scale,
                    scale_with_distance,
                    background,
                } if finite(at) => {
                    let o = glam::DVec3::from_array(*at) - camera;
                    let unit = text_unit(*scale, *scale_with_distance, o.length());
                    if unit > 0.0 {
                        texts.push((through, o, text.clone(), *color, unit, *background));
                    }
                }
                _ => {}
            }
        }
        for (through, o, text, color, unit, background) in texts {
            // A line of text is 9 font pixels tall, hung below its anchor: lift it by half.
            let line = [(
                Text::colored(text, color & 0xFF_FFFF),
                f64::from(unit * 4.5),
            )];
            let patches = self.name_tag_quads(
                o,
                &line,
                color >> 24,
                background,
                0,
                0,
                unit,
                &mut out.quads[through],
            );
            self.map_patches.extend(patches);
        }
        let at = camera.to_array();
        out.lines = lines.map(|lines| gizmos::camera_relative(&lines, at, view));
        out
    }
}

fn finite(p: &[f64; 3]) -> bool {
    p.iter().all(|v| v.is_finite())
}

#[cfg(all(test, feature = "mods"))]
#[test]
fn pipeline_geometry_budget_counts_expanded_lines_and_drops_partial_quads() {
    let mut geometry = PrimitiveGeometry {
        quads: [vec![plain(glam::Vec3::ZERO, [0.; 2], 0); 4], vec![]],
        lines: [vec![[0.; 8]; 2], vec![[0.; 8]], vec![]],
    };
    geometry.submit(|vertices| {
        assert_eq!(vertices, 16);
        11
    });
    let batch = geometry.stage_batch();
    assert_eq!((batch.quads.len(), batch.lines.len()), (4, 1));
    assert!(batch.lines_through.is_empty());
    geometry.submit(|_| 3);
    assert!(geometry.stage_batch().is_empty());
}

/// A vertex of a plain colour: the atlas's white texel.
fn plain(pos: glam::Vec3, white: [f32; 2], color: u32) -> Vertex {
    Vertex {
        pos: pos.to_array(),
        uv: white,
        layer: 0,
        color,
        light: 0,
        normal: [0; 4],
        glint_uv: [0.0, 0.0],
    }
}
