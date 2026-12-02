//! Interactive 3D solid primitives: Sphere, Cylinder, Prism and Frustum.
use super::*;
use benchup_core::{CylinderParams, FrustumParams, PrismParams, SphereParams};

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(super) struct Preferences {
    pub patch_width: f64,
    pub patch_depth: f64,
    pub patch_rise: f64,
    pub patch_control: usize,
    pub show_cage: bool,
    pub sphere_radius: f64,
    pub sphere_segments: u32,
    pub sphere_rings: u32,
    pub sphere_smooth: bool,
    pub cylinder_radius: f64,
    pub cylinder_height: f64,
    pub cylinder_segments: u32,
    pub cylinder_smooth: bool,
    pub prism_radius: f64,
    pub prism_height: f64,
    pub prism_sides: u32,
    pub frustum_bottom_radius: f64,
    pub frustum_top_radius: f64,
    pub frustum_height: f64,
    pub frustum_sides: u32,
    pub frustum_smooth: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            patch_width: 1.,
            patch_depth: 1.,
            patch_rise: 0.5,
            patch_control: 4,
            show_cage: true,
            sphere_radius: 0.5,
            sphere_segments: 24,
            sphere_rings: 16,
            sphere_smooth: true,
            cylinder_radius: 0.4,
            cylinder_height: 1.0,
            cylinder_segments: 24,
            cylinder_smooth: true,
            prism_radius: 0.4,
            prism_height: 1.0,
            prism_sides: 6,
            frustum_bottom_radius: 0.5,
            frustum_top_radius: 0.25,
            frustum_height: 1.0,
            frustum_sides: 6,
            frustum_smooth: false,
        }
    }
}

impl Preferences {
    pub(super) fn sanitize(&mut self) {
        let d = Self::default();
        let len = |v: &mut f64, def: f64| {
            if !v.is_finite() || *v <= 1e-6 || *v > 1e6 {
                *v = def;
            }
        };
        len(&mut self.patch_width, d.patch_width);
        len(&mut self.patch_depth, d.patch_depth);
        self.patch_control = self.patch_control.min(8);
        if !self.patch_rise.is_finite() {
            self.patch_rise = d.patch_rise;
        }
        len(&mut self.sphere_radius, d.sphere_radius);
        len(&mut self.cylinder_radius, d.cylinder_radius);
        len(&mut self.cylinder_height, d.cylinder_height);
        len(&mut self.prism_radius, d.prism_radius);
        len(&mut self.prism_height, d.prism_height);
        len(&mut self.frustum_bottom_radius, d.frustum_bottom_radius);
        len(&mut self.frustum_height, d.frustum_height);
        if !self.frustum_top_radius.is_finite() || self.frustum_top_radius < 0. {
            self.frustum_top_radius = d.frustum_top_radius;
        }
        self.sphere_segments = self.sphere_segments.clamp(8, 64);
        self.sphere_rings = self.sphere_rings.clamp(6, 48);
        self.cylinder_segments = self.cylinder_segments.clamp(6, 96);
        self.prism_sides = self.prism_sides.clamp(3, 64);
        self.frustum_sides = self.frustum_sides.clamp(3, 64);
    }

    fn top_ratio(&self) -> f64 {
        (self.frustum_top_radius / self.frustum_bottom_radius.max(1e-6)).clamp(0., 10.)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Stage {
    Radius,
    Height,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Placement {
    pub center: DVec3,
    pub radius: f64,
    pub height: f64,
    pub stage: Stage,
    pub pixel: Pos2,
}

impl BenchUpApp {
    fn ground_point(&self, pos: Pos2, z: f64) -> Option<DVec3> {
        let ray = self
            .doc
            .camera
            .ray(dv(pos - self.viewport.min), dv(self.viewport.size()));
        if ray.direction.z.abs() < 1e-9 {
            return None;
        }
        let t = (z - ray.origin.z) / ray.direction.z;
        (t > 0. && t < 1e7).then(|| ray.origin + ray.direction * t)
    }

    pub(super) fn primitive_hover(&mut self, pos: Pos2) {
        let Some(mut placement) = self.primitive_placement else {
            self.snap = self
                .infer_snap(pos, None, self.lock, self.doc.snap_to_axes)
                .or_else(|| {
                    self.ground_point(pos, 0.).map(|point| Snap {
                        point,
                        kind: Inference::Plane,
                    })
                });
            return;
        };
        if self.tool.is_surface() {
            if let Some(point) = self.ground_point(pos, placement.center.z) {
                placement.radius = point.x - placement.center.x;
                placement.height = point.y - placement.center.y;
            }
            self.primitive_placement = Some(placement);
            return;
        }
        match placement.stage {
            Stage::Radius => {
                let point = self
                    .infer_snap(
                        pos,
                        Some(placement.center),
                        self.lock,
                        self.doc.snap_to_axes,
                    )
                    .map(|s| s.point)
                    .filter(|p| (p.z - placement.center.z).abs() < 1e-6)
                    .or_else(|| self.ground_point(pos, placement.center.z));
                if let Some(point) = point {
                    let d = point - placement.center;
                    placement.radius = DVec2::new(d.x, d.y).length();
                    self.snap = Some(Snap {
                        point,
                        kind: Inference::Plane,
                    });
                }
            }
            Stage::Height => {
                let size = dv(self.viewport.size());
                let ray = self.doc.camera.ray(dv(pos - self.viewport.min), size);
                placement.height = Self::ray_distance_along_axis(
                    &self.doc.camera,
                    placement.center,
                    placement.pixel,
                    DVec3::Z,
                    pos,
                    ray,
                    size,
                );
            }
        }
        self.primitive_placement = Some(placement);
    }

    pub(super) fn primitive_click(&mut self, pos: Pos2, ctx: &egui::Context) {
        if !(self.tool.is_primitive() || self.tool.is_surface()) {
            return;
        }
        self.primitive_hover(pos);
        match self.primitive_placement {
            None => {
                let Some(snap) = self.snap else { return };
                self.primitive_placement = Some(Placement {
                    center: snap.point,
                    radius: 0.,
                    height: 0.,
                    stage: Stage::Radius,
                    pixel: pos,
                });
            }
            Some(p) if self.tool.is_surface() => {
                self.commit_primitive(ctx, p.center, p.radius, p.height, None);
            }
            Some(mut placement) => match placement.stage {
                Stage::Radius => {
                    if placement.radius <= 1e-6 {
                        return;
                    }
                    if self.tool == Tool::Sphere {
                        self.commit_primitive(ctx, placement.center, placement.radius, 0., None);
                    } else {
                        placement.stage = Stage::Height;
                        placement.pixel = pos;
                        placement.height = 0.;
                        self.primitive_placement = Some(placement);
                    }
                }
                Stage::Height => {
                    if placement.height.abs() <= 1e-6 {
                        return;
                    }
                    self.commit_primitive(
                        ctx,
                        placement.center,
                        placement.radius,
                        placement.height,
                        None,
                    );
                }
            },
        }
        ctx.request_repaint();
    }

    /// Creates the active primitive; negative heights extend below the base.
    pub(super) fn commit_primitive(
        &mut self,
        ctx: &egui::Context,
        base: DVec3,
        radius: f64,
        height: f64,
        top: Option<f64>,
    ) {
        let prefs = self.primitive_prefs.clone();
        let signed_height = height;
        let (center, height) = if height < 0. {
            (base + DVec3::Z * height, -height)
        } else {
            (base, height)
        };
        let before = self.doc.model.clone();
        let result = match self.tool {
            Tool::NurbsSurface => {
                if radius.abs() < 1e-6 || height < 1e-6 {
                    self.say(ctx, tr!("nurbs.invalid_surface"));
                    return;
                }
                self.doc
                    .model
                    .add_nurbs_patch(benchup_core::NurbsPatch::rectangle(
                        base,
                        radius,
                        signed_height,
                        prefs.patch_rise,
                    ))
            }
            Tool::Sphere => self.doc.model.add_sphere(SphereParams {
                center: base + DVec3::Z * radius,
                radius,
                segments: prefs.sphere_segments,
                rings: prefs.sphere_rings,
                smooth: prefs.sphere_smooth,
            }),
            Tool::Cylinder => self.doc.model.add_cylinder(CylinderParams {
                center,
                radius,
                height,
                segments: prefs.cylinder_segments,
                smooth: prefs.cylinder_smooth,
            }),
            Tool::Prism => self.doc.model.add_prism(PrismParams {
                center,
                radius,
                height,
                sides: prefs.prism_sides,
            }),
            Tool::Frustum => self.doc.model.add_frustum(FrustumParams {
                center: base,
                bottom_radius: radius,
                top_radius: top.unwrap_or(radius * prefs.top_ratio()),
                height: signed_height,
                sides: prefs.frustum_sides,
                smooth: prefs.frustum_smooth,
            }),
            _ => return,
        };
        match result {
            Ok(group) => {
                match self.tool {
                    Tool::NurbsSurface => {
                        self.primitive_prefs.patch_width = radius.abs();
                        self.primitive_prefs.patch_depth = height;
                    }
                    Tool::Sphere => self.primitive_prefs.sphere_radius = radius,
                    Tool::Cylinder => {
                        self.primitive_prefs.cylinder_radius = radius;
                        self.primitive_prefs.cylinder_height = height;
                    }
                    Tool::Prism => {
                        self.primitive_prefs.prism_radius = radius;
                        self.primitive_prefs.prism_height = height;
                    }
                    Tool::Frustum => {
                        let ratio = prefs.top_ratio();
                        self.primitive_prefs.frustum_bottom_radius = radius;
                        self.primitive_prefs.frustum_top_radius = top.unwrap_or(radius * ratio);
                        self.primitive_prefs.frustum_height = height;
                    }
                    _ => {}
                }
                self.primitive_placement = None;
                self.length_input.clear();
                let label = self.tool.label();
                self.finish_edit(label, before, ctx);
                self.selected = BTreeSet::from([group]);
            }
            Err(message) => {
                self.doc.model = before;
                self.say(ctx, message);
            }
        }
    }

    pub(super) fn place_primitive_at_origin(&mut self, ctx: &egui::Context) {
        let p = self.primitive_prefs.clone();
        let (radius, height, top) = match self.tool {
            Tool::NurbsSurface => (p.patch_width, p.patch_depth, None),
            Tool::Sphere => (p.sphere_radius, 0., None),
            Tool::Cylinder => (p.cylinder_radius, p.cylinder_height, None),
            Tool::Prism => (p.prism_radius, p.prism_height, None),
            Tool::Frustum => (
                p.frustum_bottom_radius,
                p.frustum_height,
                Some(p.frustum_top_radius),
            ),
            _ => return,
        };
        self.commit_primitive(ctx, DVec3::ZERO, radius, height, top);
    }

    /// VCB: `r`, `r, h`, or `bottom, top, h` for the frustum.
    pub(super) fn commit_primitive_input(&mut self, ctx: &egui::Context) -> bool {
        if !(self.tool.is_primitive() || self.tool.is_surface())
            || self.length_input.trim().is_empty()
        {
            return false;
        }
        let unit = self.doc.display.units.length;
        let values: Result<Vec<f64>, _> = self
            .length_input
            .split([',', ';'])
            .map(|part| precision::length(part.trim(), unit))
            .collect();
        let values = match values {
            Ok(v) if v.iter().all(|x| x.is_finite()) => v,
            Ok(_) => {
                self.say(ctx, tr!("primitives.invalid_parameters"));
                return true;
            }
            Err(message) => {
                self.say(ctx, message);
                return true;
            }
        };
        let base = self.primitive_placement.map_or(DVec3::ZERO, |p| p.center);
        let stage = self.primitive_placement.map(|p| p.stage);
        let defaults = self.primitive_prefs.clone();
        let default_height = match self.tool {
            Tool::Cylinder => defaults.cylinder_height,
            Tool::Prism => defaults.prism_height,
            _ => defaults.frustum_height,
        };
        if self.tool.is_surface() {
            if let [w, d] = values.as_slice() {
                self.commit_primitive(ctx, base, *w, *d, None);
            } else {
                self.say(ctx, tr!("nurbs.invalid_surface"));
            }
            return true;
        }
        match (values.as_slice(), self.tool) {
            ([b, t, h], Tool::Frustum) => self.commit_primitive(ctx, base, *b, *h, Some(*t)),
            ([r, h], tool) if tool != Tool::Sphere => {
                self.commit_primitive(ctx, base, *r, *h, None)
            }
            ([v], Tool::Sphere) => self.commit_primitive(ctx, base, *v, 0., None),
            ([v], _) => match stage {
                Some(Stage::Height) => {
                    let radius = self.primitive_placement.unwrap().radius;
                    self.commit_primitive(ctx, base, radius, *v, None);
                }
                Some(Stage::Radius) => {
                    let mut placement = self.primitive_placement.unwrap();
                    placement.radius = *v;
                    placement.stage = Stage::Height;
                    placement.pixel = self.viewport_pointer.unwrap_or(placement.pixel);
                    self.primitive_placement = Some(placement);
                    self.length_input.clear();
                }
                None => self.commit_primitive(ctx, base, *v, default_height, None),
            },
            _ => self.say(ctx, tr!("primitives.invalid_parameters")),
        }
        true
    }

    pub(super) fn primitive_status(&self) -> Option<String> {
        if !(self.tool.is_primitive() || self.tool.is_surface()) {
            return None;
        }
        if self.tool.is_surface() {
            return Some(
                if self.primitive_placement.is_some() {
                    tr!("nurbs.click_opposite_corner")
                } else {
                    self.tool.instructions()
                }
                .into(),
            );
        }
        Some(match self.primitive_placement.map(|p| p.stage) {
            None => tr!("primitives.click_base_or_type").to_owned(),
            Some(Stage::Radius) => tr!("primitives.click_radius_or_type").to_owned(),
            Some(Stage::Height) => tr!("primitives.click_height_or_type").to_owned(),
        })
    }

    fn selected_patch(
        &self,
    ) -> Option<(
        u64,
        &benchup_core::NurbsPatch,
        benchup_core::InstanceTransform,
    )> {
        if !self.tool.is_surface()
            || !self.primitive_prefs.show_cage
            || self.selected.len() != 1
            || self.primitive_placement.is_some()
        {
            return None;
        }
        let id = *self.selected.first()?;
        let object = self.doc.model.objects.get(&id)?;
        Some((
            id,
            object.nurbs.as_ref()?,
            object.transform.unwrap_or_default(),
        ))
    }

    pub(super) fn patch_handle_at(&self, pos: Pos2) -> Option<(u64, usize, DVec3)> {
        let (id, patch, frame) = self.selected_patch()?;
        patch
            .controls
            .iter()
            .flatten()
            .enumerate()
            .filter_map(|(index, p)| {
                let world = frame.linear() * *p + frame.translation;
                let pixel = self.doc.camera.project(world, dv(self.viewport.size()))?;
                let distance = (self.viewport.min + pv(pixel)).distance(pos);
                (distance <= 8.).then_some((distance, index, world))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, index, p)| (id, index, p))
    }

    fn moved_control(&self, point: DVec3, start: Pos2, pos: Pos2) -> DVec3 {
        let size = dv(self.viewport.size());
        let camera = &self.doc.camera;
        let ray = camera.ray(dv(pos - self.viewport.min), size);
        if let Some(axis) = self.lock {
            return point
                + axis.vector()
                    * Self::ray_distance_along_axis(
                        camera,
                        point,
                        start,
                        axis.vector(),
                        pos,
                        ray,
                        size,
                    );
        }
        let normal = camera.right().cross(camera.up());
        let project = |ray: benchup_core::Ray| {
            ray.origin
                + ray.direction * ((point - ray.origin).dot(normal) / ray.direction.dot(normal))
        };
        point + project(ray) - project(camera.ray(dv(start - self.viewport.min), size))
    }

    pub(super) fn drag_patch_control(
        &mut self,
        ctx: &egui::Context,
        id: u64,
        index: usize,
        point: DVec3,
        start: Pos2,
        pos: Pos2,
    ) {
        let Some((_, patch, frame)) = self.selected_patch() else {
            return;
        };
        let mut patch = patch.clone();
        patch.controls[index / 3][index % 3] =
            frame.linear().inverse() * (self.moved_control(point, start, pos) - frame.translation);
        let before = self.doc.model.clone();
        match self.doc.model.edit_nurbs_patch(id, patch) {
            Ok(()) => self.finish_edit(tr!("app.edit_nurbs_control_point"), before, ctx),
            Err(message) => self.say(ctx, message),
        }
    }

    pub(super) fn add_primitive_preview(&self, mesh: &mut renderer::Mesh, camera: &Camera) {
        let color = self.inference_color();
        if let Some((_, patch, frame)) = self.selected_patch() {
            let mut points = patch
                .controls
                .map(|row| row.map(|p| frame.linear() * p + frame.translation));
            if let Some(Gesture {
                kind: GestureKind::PatchControl { index, point, .. },
                start,
                last,
                ..
            }) = self.gesture.as_ref()
            {
                points[index / 3][index % 3] = self.moved_control(*point, *start, *last);
            }

            for u in 0..3 {
                for v in 0..3 {
                    let point = points[u][v];
                    for neighbor in [
                        points.get(u + 1).map(|row| row[v]),
                        points[u].get(v + 1).copied(),
                    ]
                    .into_iter()
                    .flatten()
                    {
                        mesh.world_line(camera, point, neighbor, 1.3, color);
                    }
                    // A short world-space cross uses the same projection as the cage.
                    let width = if u * 3 + v == self.primitive_prefs.patch_control {
                        4.
                    } else {
                        2.5
                    };
                    let size = dv(self.viewport.size());
                    if let Some(pixel) = camera.project(point, size) {
                        let ray = camera.ray(pixel + DVec2::X * width, size);
                        let normal = camera.right().cross(camera.up());
                        let t = (point - ray.origin).dot(normal) / ray.direction.dot(normal);
                        let radius = (ray.origin + ray.direction * t - point).length();
                        for axis in [camera.right(), camera.up()] {
                            mesh.world_line(
                                camera,
                                point - axis * radius,
                                point + axis * radius,
                                2.5,
                                color,
                            );
                        }
                    }
                }
            }
        }
        let Some(pl) = self.primitive_placement else {
            return;
        };
        if !(self.tool.is_primitive() || self.tool.is_surface()) || pl.radius.abs() <= 1e-9 {
            return;
        }
        let mut seg = |a, b| mesh.world_line(camera, a, b, 1.4, color);
        if self.tool.is_surface() {
            let a = pl.center;
            let b = a + DVec3::X * pl.radius;
            let c = b + DVec3::Y * pl.height;
            let d = a + DVec3::Y * pl.height;
            for (x, y) in [(a, b), (b, c), (c, d), (d, a)] {
                seg(x, y);
            }
            return;
        }
        let prefs = &self.primitive_prefs;
        let sides = match self.tool {
            Tool::Prism => prefs.prism_sides as usize,
            Tool::Frustum => prefs.frustum_sides as usize,
            _ => 48,
        };
        let ring = |center: DVec3, r: f64, axis: usize| -> Vec<DVec3> {
            (0..sides)
                .map(|i| {
                    let t = std::f64::consts::TAU * i as f64 / sides as f64;
                    let (c, s) = (t.cos() * r, t.sin() * r);
                    center
                        + match axis {
                            0 => DVec3::new(c, s, 0.),
                            1 => DVec3::new(c, 0., s),
                            _ => DVec3::new(0., c, s),
                        }
                })
                .collect()
        };
        let mut loop_ = |pts: &[DVec3]| {
            for i in 0..pts.len() {
                seg(pts[i], pts[(i + 1) % pts.len()]);
            }
        };
        if self.tool == Tool::Sphere {
            let c = pl.center + DVec3::Z * pl.radius;
            for axis in 0..3 {
                loop_(&ring(c, pl.radius, axis));
            }
            return;
        }
        let bottom = ring(pl.center, pl.radius, 0);
        loop_(&bottom);
        if pl.stage == Stage::Height && pl.height.abs() > 1e-9 {
            let top_r = if self.tool == Tool::Frustum {
                pl.radius * prefs.top_ratio()
            } else {
                pl.radius
            };
            let top = ring(pl.center + DVec3::Z * pl.height, top_r, 0);
            if top_r > 1e-9 {
                loop_(&top);
            }
            let step = (sides / 8).max(1);
            for i in (0..sides).step_by(step) {
                seg(bottom[i], top[i]);
            }
        }
    }

    pub(super) fn primitive_inspector(&mut self, ui: &mut egui::Ui) {
        if !(self.tool.is_primitive() || self.tool.is_surface()) {
            return;
        }
        use crate::inspector_table::inspector_field;
        let units = self.doc.display.units;
        ui.text_heading(tr!("primitives.options"));
        let length = |ui: &mut egui::Ui, value: &mut f64, min: f64| {
            ui.add(
                egui::DragValue::new(value)
                    .speed(0.005)
                    .range(min..=1e6)
                    .custom_formatter(move |v, _| units.format_length(v))
                    .custom_parser(move |s| precision::length(s, units.length).ok()),
            )
        };
        let tool = self.tool;
        let p = &mut self.primitive_prefs;
        match tool {
            Tool::NurbsSurface => {
                ui.checkbox(&mut p.show_cage, tr!("nurbs.show_control_cage"));
                inspector_field(ui, "patch_width", tr!("nurbs.width"), |ui| {
                    length(ui, &mut p.patch_width, 1e-4)
                });
                inspector_field(ui, "patch_depth", tr!("nurbs.depth"), |ui| {
                    length(ui, &mut p.patch_depth, 1e-4)
                });
                inspector_field(ui, "patch_rise", tr!("nurbs.height"), |ui| {
                    length(ui, &mut p.patch_rise, -1e6)
                });
            }
            Tool::Sphere => {
                inspector_field(ui, "prim_sphere_r", tr!("primitives.radius"), |ui| {
                    length(ui, &mut p.sphere_radius, 1e-4)
                });
                inspector_field(ui, "prim_sphere_seg", tr!("primitives.segments"), |ui| {
                    ui.add(egui::DragValue::new(&mut p.sphere_segments).range(8..=64))
                });
                inspector_field(ui, "prim_sphere_rings", tr!("primitives.rings"), |ui| {
                    ui.add(egui::DragValue::new(&mut p.sphere_rings).range(6..=48))
                });
                ui.checkbox(&mut p.sphere_smooth, tr!("primitives.smooth_edges"));
            }
            Tool::Cylinder => {
                inspector_field(ui, "prim_cyl_r", tr!("primitives.radius"), |ui| {
                    length(ui, &mut p.cylinder_radius, 1e-4)
                });
                inspector_field(ui, "prim_cyl_h", tr!("primitives.height"), |ui| {
                    length(ui, &mut p.cylinder_height, 1e-4)
                });
                inspector_field(ui, "prim_cyl_seg", tr!("primitives.segments"), |ui| {
                    ui.add(egui::DragValue::new(&mut p.cylinder_segments).range(6..=96))
                });
                ui.checkbox(&mut p.cylinder_smooth, tr!("primitives.smooth_edges"));
            }
            Tool::Prism => {
                inspector_field(ui, "prim_prism_r", tr!("primitives.radius"), |ui| {
                    length(ui, &mut p.prism_radius, 1e-4)
                });
                inspector_field(ui, "prim_prism_h", tr!("primitives.height"), |ui| {
                    length(ui, &mut p.prism_height, 1e-4)
                });
                inspector_field(ui, "prim_prism_sides", tr!("primitives.sides"), |ui| {
                    ui.add(egui::DragValue::new(&mut p.prism_sides).range(3..=64))
                });
            }
            Tool::Frustum => {
                inspector_field(ui, "prim_fr_b", tr!("primitives.bottom_radius"), |ui| {
                    length(ui, &mut p.frustum_bottom_radius, 1e-4)
                });
                inspector_field(ui, "prim_fr_t", tr!("primitives.top_radius"), |ui| {
                    length(ui, &mut p.frustum_top_radius, 0.)
                });
                inspector_field(ui, "prim_fr_h", tr!("primitives.height"), |ui| {
                    length(ui, &mut p.frustum_height, 1e-4)
                });
                inspector_field(ui, "prim_fr_sides", tr!("primitives.sides"), |ui| {
                    ui.add(egui::DragValue::new(&mut p.frustum_sides).range(3..=64))
                });
                ui.checkbox(&mut p.frustum_smooth, tr!("primitives.smooth_edges"));
            }
            _ => {}
        }
        p.sanitize();
        ui.add_space(4.);
        if ui.button(tr!("app.place_at_origin")).clicked() {
            let ctx = ui.ctx().clone();
            self.place_primitive_at_origin(&ctx);
        }
        if self.tool.is_surface() && self.selected.len() == 1 {
            let id = *self.selected.first().unwrap();
            if let Some(mut patch) = self
                .doc
                .model
                .objects
                .get(&id)
                .and_then(|o| o.nurbs.clone())
            {
                let index = &mut self.primitive_prefs.patch_control;
                inspector_field(ui, "patch_control", tr!("nurbs.control_point"), |ui| {
                    ui.add(egui::DragValue::new(index).range(0..=8))
                });
                let (u, v) = (*index / 3, *index % 3);
                let mut changed = false;
                for (axis, label) in ["X", "Y", "Z"].into_iter().enumerate() {
                    inspector_field(ui, ("patch_coordinate", axis), label, |ui| {
                        let response = length(ui, &mut patch.controls[u][v][axis], -1e6);
                        changed |= response.changed();
                        response
                    });
                }
                inspector_field(ui, "patch_weight", tr!("nurbs.weight"), |ui| {
                    let response = ui.add(
                        egui::DragValue::new(&mut patch.weights[u][v])
                            .speed(0.05)
                            .range(0.001..=1000.),
                    );
                    changed |= response.changed();
                    response
                });
                if changed {
                    let ctx = ui.ctx().clone();
                    let before = self.doc.model.clone();
                    match self.doc.model.edit_nurbs_patch(id, patch) {
                        Ok(()) => self.finish_edit(tr!("app.edit_nurbs_surface"), before, &ctx),
                        Err(e) => self.say(&ctx, e),
                    }
                }
            }
        }
        ui.add_space(8.);
    }
}

#[cfg(test)]
mod primitives_tests {
    use super::*;

    fn app() -> BenchUpApp {
        BenchUpApp::with_document(Document::default(), None, true)
    }

    #[test]
    fn primitives_place_at_origin_for_every_kind_with_single_undo() {
        let ctx = egui::Context::default();
        for tool in [Tool::Sphere, Tool::Cylinder, Tool::Prism, Tool::Frustum] {
            let mut app = app();
            app.set_tool(tool);
            app.place_primitive_at_origin(&ctx);
            app.doc.model.validate().unwrap();
            assert_eq!(app.doc.model.objects.len(), 1, "{tool:?}");
            let group = *app.selected.first().unwrap();
            assert!(app.doc.model.objects.contains_key(&group));
            let (min, _) = app.doc.model.bounds().unwrap();
            assert!(min.z.abs() < 1e-9, "{tool:?} rests on the ground");
            app.undo(&ctx, false);
            assert!(app.doc.model.objects.is_empty());
        }
    }

    #[test]
    fn primitives_vcb_creates_frustum_and_cylinder_from_typed_values() {
        let ctx = egui::Context::default();
        let mut app = app();
        app.set_tool(Tool::Frustum);
        app.length_input = "1m, 0, 2m".into();
        assert!(app.commit_primitive_input(&ctx));
        let (min, max) = app.doc.model.bounds().unwrap();
        assert!((max.z - min.z - 2.).abs() < 1e-9);
        assert_eq!(app.doc.model.faces.len(), 7); // pyramid: base + 6 sides

        let mut app = self::app();
        app.set_tool(Tool::Cylinder);
        app.length_input = "0.5m, 1.5m".into();
        assert!(app.commit_primitive_input(&ctx));
        let (min, max) = app.doc.model.bounds().unwrap();
        assert!((max.z - min.z - 1.5).abs() < 1e-9);
        assert!((max.x - min.x - 1.0).abs() < 1e-9);
        assert!((app.primitive_prefs.cylinder_height - 1.5).abs() < 1e-12);
    }

    #[test]
    fn primitive_preferences_persist_without_a_model_edit() {
        #[derive(Default)]
        struct SavedPreferences(std::collections::BTreeMap<String, String>);
        impl eframe::Storage for SavedPreferences {
            fn get_string(&self, key: &str) -> Option<String> {
                self.0.get(key).cloned()
            }
            fn set_string(&mut self, key: &str, value: String) {
                self.0.insert(key.into(), value);
            }
            fn remove_string(&mut self, key: &str) {
                self.0.remove(key);
            }
            fn flush(&mut self) {}
        }
        let ctx = egui::Context::default();
        let mut storage = SavedPreferences::default();
        let mut app = app();
        app.primitive_prefs.prism_sides = 9;
        app.primitive_prefs.frustum_top_radius = 0.;
        app.persist_inspector_changes(&ctx, Some(&mut storage), false);
        let mut restored = self::app();
        restored.restore_inspector_preferences(&ctx, Some(&storage));
        assert_eq!(restored.primitive_prefs.prism_sides, 9);
        assert_eq!(restored.primitive_prefs.frustum_top_radius, 0.);
        assert!(restored.doc.history.is_empty());
    }
}
