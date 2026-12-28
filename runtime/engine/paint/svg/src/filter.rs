//! Filters run in the group's axes. Compile the resolved graph once, in
//! dependency order. Color conversions are shared even across branches.
mod channels;
mod neighborhood;

use super::{Compiler, Frame, image};
use anyhow::{Context, Result, bail, ensure};
use nothing_picture::{
    Artwork, ColorSpace, ImageSource, Items, Picture, Sampling,
    filter::{Composite, Graph, Input, Lighting, Noise, Operation as Op, Reflection, Region},
};
use usvg::{
    Transform,
    filtra_types::{self as ft, Primitive},
};

impl Compiler<'_> {
    pub(super) fn filtered(
        &mut self,
        group: &usvg::Group,
        frame: Frame,
        items: &mut Items,
    ) -> Result<()> {
        let Some((grid, place)) = layer(group, frame) else {
            // Singular transforms and layers entirely outside the allowed region.
            return Ok(());
        };
        self.reserve(grid.size)?;
        let picture = Picture::of(grid.size, self.nodes(group, grid, false)?);
        let mut plan = Plan::new(grid);
        let mut source = Input::SOURCE;
        for filter in group.filters() {
            source = plan.apply(self, source, filter)?;
        }
        // Expose a complete sampled image, with transparent margins even
        // when the last primitive covers only part of the layer.
        let full = Region::grid(grid.size);
        if source != plan.graph.output() || plan.region(source) != full {
            plan.add(full, Op::Offset(source, [0; 2]))?;
        }
        let mut source = ImageSource::Artwork(
            Artwork {
                picture,
                filters: plan.graph,
            }
            .into(),
        );
        if group.clip_path().is_some() || group.mask().is_some() {
            let mut clipped = Items::default();
            let covers = self.wrappers(group, grid, false, &mut clipped)?;
            image(
                &mut clipped,
                Transform::identity(),
                source,
                Sampling::Nearest,
            );
            for cover in covers.into_iter().rev() {
                cover.close(&mut clipped);
            }
            self.reserve(grid.size)?;
            source = Picture::of(grid.size, clipped).into();
        }
        image(items, place, source, Sampling::Bilinear);
        Ok(())
    }
}

fn layer(group: &usvg::Group, frame: Frame) -> Option<(Frame, Transform)> {
    let t = frame.transform;
    let (x, y) = (t.sx.hypot(t.ky), t.kx.hypot(t.sy));
    let rest = Transform::from_row(t.sx / x, t.ky / x, t.kx / y, t.sy / y, 0., 0.);
    let back = rest.invert()?;
    let axis = back.pre_concat(t);
    let bounds = group.layer_bounding_box()?.transform(axis)?;
    // The fitted layer clips its contents. Round the dimensions separately
    // from the origin, as in the 0.51 grid, including fractional placements.
    let min = [bounds.x(), bounds.y()].map(|v| v.floor() as i32);
    let [w, h] = [bounds.width(), bounds.height()].map(|v| v.ceil().max(1.) as i32);
    let max = [min[0].saturating_add(w), min[1].saturating_add(h)];
    let outer = frame.limit.transform(back)?;
    let limit = Region {
        min: [outer.left(), outer.top()].map(|v| v.floor() as i32),
        max: [outer.right(), outer.bottom()].map(|v| v.ceil() as i32),
    };
    let bounds = Region { min, max }.intersect(limit);
    let size = bounds.size();
    if size.contains(&0) {
        return None;
    }
    let [x, y] = bounds.min.map(|v| v as f32);
    let limit = usvg::Rect::from_xywh(
        limit.min[0] as f32 - x,
        limit.min[1] as f32 - y,
        limit.size()[0] as f32,
        limit.size()[1] as f32,
    )?;
    let transform = Transform::from_translate(-x, -y).pre_concat(axis);
    Some((
        Frame {
            size,
            transform,
            limit,
            ..frame
        },
        rest.pre_translate(x, y),
    ))
}

struct Plan {
    graph: Graph,
    frame: Frame,
    scale: [f32; 2],
    origin: [f32; 2],
}

/// The unclipped cell matters when a later tile repeats a cropped result.
#[derive(Clone, Copy)]
struct Output {
    image: Input,
    space: ColorSpace,
    converted: Option<Input>,
    cell: Region,
}

impl Output {
    fn new(image: Input, space: ColorSpace, cell: Region) -> Self {
        Self {
            image,
            space,
            converted: None,
            cell,
        }
    }

    fn read(&mut self, plan: &mut Plan, space: ColorSpace) -> Result<Input> {
        if self.space == space {
            return Ok(self.image);
        }
        if let Some(image) = self.converted {
            return Ok(image);
        }
        let converted = plan.add(plan.region(self.image), Op::Convert(self.image, space))?;
        self.converted = Some(converted);
        Ok(converted)
    }
}

impl Plan {
    fn new(frame: Frame) -> Self {
        let t = frame.transform;
        let (x, y) = t.get_scale();
        Self {
            graph: Graph::default(),
            frame,
            scale: [x, y],
            origin: [t.tx, t.ty],
        }
    }

    fn region(&self, input: Input) -> Region {
        self.graph.region(input, self.frame.size)
    }

    fn add(&mut self, region: Region, operation: Op) -> Result<Input> {
        let region = if region.size().contains(&0) {
            Region::default()
        } else {
            region
        };
        self.graph
            .push(region, operation)
            .context("invalid or excessive SVG filter graph")
    }

    fn pixels(&self, r: ft::Rect) -> Region {
        if r.width <= 0. || r.height <= 0. {
            return Region::default();
        }
        let grid = |p: [f32; 2]| [0, 1].map(|i| p[i] * self.scale[i] + self.origin[i]);
        Region {
            min: grid([r.x, r.y]).map(|x| x.floor() as i32),
            max: grid([r.x + r.width, r.y + r.height]).map(|x| x.ceil() as i32),
        }
    }

    fn offset(&self, x: f32, y: f32) -> [i32; 2] {
        // Offsets beyond the grid are indistinguishable from a clear image.
        [0, 1].map(|i| ([x, y][i] * self.scale[i]).round().clamp(-32768., 32768.) as i32)
    }

    fn apply(
        &mut self,
        compiler: &mut Compiler<'_>,
        source: Input,
        filter: &usvg::filter::Filter,
    ) -> Result<Input> {
        use ft::Input as Read;
        let nodes = filter.nodes();
        compiler.charge(nodes.len())?;
        let Some(last) = nodes.len().checked_sub(1) else {
            return self.add(Region::default(), Op::Flood([0.; 4]));
        };
        let mut used = vec![false; nodes.len() + 2];
        let graphic = nodes.len();
        let alpha = graphic + 1;
        let slot = |input: &Read| match *input {
            Read::SourceGraphic => graphic,
            Read::SourceAlpha => alpha,
            Read::Result(i) => i,
        };
        used[last] = true;
        for i in (0..=last).rev() {
            if used[i] {
                compiler.charge(nodes[i].inputs.len())?;
                for read in &nodes[i].inputs {
                    ensure!(
                        !matches!(read, Read::Result(j) if *j >= i),
                        "cyclic SVG filter"
                    );
                    used[slot(read)] = true;
                }
            }
        }
        let cells = filter.subregions();
        let bounds = self
            .pixels(filter.region)
            .intersect(Region::grid(self.frame.size));
        let mut outputs = vec![Output::new(source, ColorSpace::Srgb, bounds); nodes.len() + 2];
        if used[graphic] && bounds != self.region(source) {
            outputs[graphic].image = self.add(bounds, Op::Offset(source, [0; 2]))?;
        }
        if used[alpha] {
            outputs[alpha].image = self.add(bounds, Op::Alpha(source))?;
        }
        for (i, node) in nodes.iter().enumerate().filter(|(i, _)| used[*i]) {
            let cell = self.pixels(cells[i]);
            let region = cell.intersect(bounds);
            let first = node.inputs.first().map(|read| outputs[slot(read)]);
            let interpolation = match node.color_interpolation {
                ft::ColorInterpolation::LinearRgb => ColorSpace::Linear,
                ft::ColorInterpolation::Srgb | ft::ColorInterpolation::Auto => ColorSpace::Srgb,
            };
            let space = match &node.primitive {
                Primitive::Flood(_) | Primitive::Image(_) => ColorSpace::Srgb,
                Primitive::Offset(_) | Primitive::Tile(_) | Primitive::DisplacementMap(_) => {
                    first.context("missing SVG filter input")?.space
                }
                _ => interpolation,
            };
            let mut inputs = Vec::with_capacity(node.inputs.len());
            for (n, read) in node.inputs.iter().enumerate() {
                let item = &mut outputs[slot(read)];
                inputs.push(match node.primitive {
                    Primitive::DiffuseLighting(_) | Primitive::SpecularLighting(_) => item.image,
                    Primitive::DisplacementMap(_) if n == 1 => item.read(self, interpolation)?,
                    _ => item.read(self, space)?,
                });
            }
            let dst = Target {
                bounds,
                region,
                space,
            };
            let image = if region.size().contains(&0) {
                self.add(Region::default(), Op::Flood([0.; 4]))?
            } else if let Primitive::Image(root) = &node.primitive {
                self.image(compiler, root, region, cells[i])?
            } else {
                self.primitive(
                    dst,
                    &node.primitive,
                    &inputs,
                    first.map(|o| o.cell).unwrap_or_default(),
                    cell,
                )?
            };
            outputs[i] = Output::new(image, space, cell);
        }
        outputs[last].read(self, ColorSpace::Srgb)
    }

    fn image(
        &mut self,
        compiler: &mut Compiler<'_>,
        root: &usvg::Group,
        region: Region,
        rect: ft::Rect,
    ) -> Result<Input> {
        let size = region.size();
        compiler.reserve(size)?;
        let [sx, sy] = self.scale;
        // The resolver has placed this content relative to the *original*
        // subregion. A crop on the left or top must not move the image.
        let tx = rect.x * sx + self.origin[0] - region.min[0] as f32;
        let ty = rect.y * sy + self.origin[1] - region.min[1] as f32;
        let frame = Frame {
            size,
            transform: Transform::from_row(sx, 0., 0., sy, tx, ty),
            limit: usvg::Rect::from_xywh(0., 0., size[0] as f32, size[1] as f32)
                .context("invalid filter image")?,
            ..self.frame.nested()?
        };
        let picture = Picture::of(size, compiler.nodes(root, frame, false)?);
        self.add(
            region,
            Op::Image(
                Artwork {
                    picture,
                    filters: Graph::default(),
                }
                .into(),
            ),
        )
    }
}

#[derive(Clone, Copy)]
struct Target {
    bounds: Region,
    region: Region,
    space: ColorSpace,
}

impl Plan {
    fn primitive(
        &mut self,
        dst: Target,
        kind: &Primitive<usvg::Group>,
        inputs: &[Input],
        first_cell: Region,
        cell: Region,
    ) -> Result<Input> {
        use Primitive as P;
        let Target { region, space, .. } = dst;
        let op = match (kind, inputs) {
            (P::Flood(f), []) => {
                let c = f.color.with_opacity(f.opacity);
                Op::Flood([c.r * c.a, c.g * c.a, c.b * c.a, c.a])
            }
            (P::Offset(v), &[src]) => Op::Offset(src, self.offset(v.dx, v.dy)),
            (P::Tile(_), &[src]) => Op::Tile(src, first_cell),
            (P::Merge(_), []) => Op::Flood([0.; 4]),
            (P::Merge(_), &[first, ref more @ ..]) => {
                let mut backdrop = first;
                for &source in more {
                    backdrop = self.add(
                        region,
                        Op::Composite {
                            source,
                            backdrop,
                            operator: Composite::Over,
                        },
                    )?;
                }
                if !more.is_empty() {
                    return Ok(backdrop);
                }
                Op::Offset(first, [0; 2])
            }
            (P::Blend(b), &[source, backdrop]) => Op::Blend {
                source,
                backdrop,
                mode: channels::blend(b.mode),
                composite: !b.no_composite,
            },
            (P::Composite(c), &[source, backdrop]) => Op::Composite {
                source,
                backdrop,
                operator: channels::operator(c.operator),
            },
            (P::ColorMatrix(m), &[src]) => Op::Matrix(src, channels::matrix(m)),
            (P::ComponentTransfer(t), &[src]) => Op::Transfer(
                src,
                [&t.red, &t.green, &t.blue, &t.alpha]
                    .map(channels::intervals)
                    .into(),
            ),
            (P::DisplacementMap(d), &[source, map]) => Op::Displace {
                source,
                map,
                scale: self.scale.map(|s| d.scale * s),
                channels: [d.x_channel, d.y_channel].map(|c| match c {
                    ft::ColorChannel::R => 0,
                    ft::ColorChannel::G => 1,
                    ft::ColorChannel::B => 2,
                    ft::ColorChannel::A => 3,
                }),
            },
            (P::GaussianBlur(b), &[src]) => {
                return self.blur(src, region, [b.std_dev_x, b.std_dev_y]);
            }
            (P::DropShadow(s), &[src]) => return self.shadow(src, dst, s),
            (P::Morphology(m), &[src]) => return self.morphology(src, dst, m),
            (P::ConvolveMatrix(k), &[src]) => match neighborhood::kernel(k) {
                Some(k) => Op::Convolve(src, k),
                None => Op::Offset(src, [0; 2]),
            },
            (P::DiffuseLighting(d), &[src]) => Op::Lighting(
                src,
                Lighting {
                    origin: self.origin,
                    scale: self.scale,
                    height: d.surface_scale,
                    light: neighborhood::light(d.light_source),
                    color: channels::rgb(d.lighting_color, space),
                    reflection: Reflection::Diffuse {
                        constant: d.diffuse_constant,
                    },
                },
            ),
            (P::SpecularLighting(s), &[src]) => Op::Lighting(
                src,
                Lighting {
                    origin: self.origin,
                    scale: self.scale,
                    height: s.surface_scale,
                    light: neighborhood::light(s.light_source),
                    color: channels::rgb(s.lighting_color, space),
                    reflection: Reflection::Specular {
                        constant: s.specular_constant,
                        exponent: s.specular_exponent,
                    },
                },
            ),
            (P::Turbulence(t), []) => {
                let frequency = [t.base_frequency_x, t.base_frequency_y];
                let base = if frequency.iter().all(|&v| v >= 0.) {
                    [0, 1].map(|i| frequency[i] / self.scale[i])
                } else {
                    [0.; 2]
                };
                Op::Noise(Noise::new(
                    t.seed as i64,
                    base,
                    self.origin,
                    u32::try_from(t.num_octaves).unwrap_or(1),
                    t.kind == ft::TurbulenceType::FractalNoise,
                    t.stitch_tiles.then_some(cell),
                ))
            }
            _ => bail!("invalid SVG filter input count"),
        };
        self.add(region, op)
    }
}
