use crate::Model;
use glam::DVec3;
use serde::{Deserialize, Serialize};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

const MIN_DIMENSION: f64 = 1e-6;
const MAX_DIMENSION: f64 = 1e6;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrimitiveKind {
    #[default]
    Sphere,
    Cylinder,
    Prism,
    Frustum,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SphereParams {
    pub center: DVec3,
    pub radius: f64,
    pub segments: u32,
    pub rings: u32,
    pub smooth: bool,
}

impl Default for SphereParams {
    fn default() -> Self {
        Self {
            center: DVec3::ZERO,
            radius: 0.5,
            segments: 24,
            rings: 16,
            smooth: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CylinderParams {
    pub center: DVec3,
    pub radius: f64,
    pub height: f64,
    pub segments: u32,
    pub smooth: bool,
}

impl Default for CylinderParams {
    fn default() -> Self {
        Self {
            center: DVec3::ZERO,
            radius: 0.4,
            height: 1.0,
            segments: 24,
            smooth: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PrismParams {
    pub center: DVec3,
    pub radius: f64,
    pub height: f64,
    pub sides: u32,
}

impl Default for PrismParams {
    fn default() -> Self {
        Self {
            center: DVec3::ZERO,
            radius: 0.4,
            height: 1.0,
            sides: 6,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FrustumParams {
    pub center: DVec3,
    pub bottom_radius: f64,
    pub top_radius: f64,
    pub height: f64,
    pub sides: u32,
    pub smooth: bool,
}

impl Default for FrustumParams {
    fn default() -> Self {
        Self {
            center: DVec3::ZERO,
            bottom_radius: 0.5,
            top_radius: 0.25,
            height: 1.0,
            sides: 6,
            smooth: false,
        }
    }
}

fn valid_positive(value: f64) -> bool {
    value.is_finite() && value > MIN_DIMENSION && value <= MAX_DIMENSION
}

fn valid_non_negative(value: f64) -> bool {
    value.is_finite() && (0.0..=MAX_DIMENSION).contains(&value)
}

impl Model {
    fn finalize_primitive(&mut self, temp: &Model, name: &str) -> Result<u64, &'static str> {
        temp.validate()?;
        let entities = self.paste_entities(temp, DVec3::ZERO);
        let group = self
            .make_object(&entities, false, name)
            .ok_or_else(|| tr!("primitives.invalid_parameters"))?;
        self.validate()?;
        Ok(group)
    }

    pub fn add_sphere(&mut self, params: SphereParams) -> Result<u64, &'static str> {
        if !params.center.is_finite() || !valid_positive(params.radius) {
            return Err(tr!("primitives.invalid_parameters"));
        }
        let segments = params.segments.clamp(8, 64) as usize;
        let rings = params.rings.clamp(6, 48) as usize;
        let mut temp = Model::default();

        let south = temp.raw_vertex(params.center - DVec3::Z * params.radius);
        let mut ring_verts = Vec::with_capacity(rings - 1);
        for ring in 1..rings {
            let phi = -FRAC_PI_2 + PI * (ring as f64) / (rings as f64);
            let z = params.center.z + params.radius * phi.sin();
            let ring_r = params.radius * phi.cos();
            let mut row = Vec::with_capacity(segments);
            for seg in 0..segments {
                let theta = TAU * (seg as f64) / (segments as f64);
                let pos = DVec3::new(
                    params.center.x + ring_r * theta.cos(),
                    params.center.y + ring_r * theta.sin(),
                    z,
                );
                row.push(temp.raw_vertex(pos));
            }
            ring_verts.push(row);
        }
        let north = temp.raw_vertex(params.center + DVec3::Z * params.radius);

        // South pole fan
        let first_ring = &ring_verts[0];
        for j in 0..segments {
            let j_next = (j + 1) % segments;
            temp.raw_face(vec![south, first_ring[j_next], first_ring[j]], vec![], None);
        }

        // Latitude bands (exact planar trapezoids)
        for band in 0..ring_verts.len() - 1 {
            let lo = &ring_verts[band];
            let hi = &ring_verts[band + 1];
            for j in 0..segments {
                let j_next = (j + 1) % segments;
                temp.raw_face(vec![lo[j], lo[j_next], hi[j_next], hi[j]], vec![], None);
            }
        }

        // North pole fan
        let last_ring = ring_verts.last().unwrap();
        for j in 0..segments {
            let j_next = (j + 1) % segments;
            temp.raw_face(vec![last_ring[j], last_ring[j_next], north], vec![], None);
        }

        if params.smooth {
            let all_edges: Vec<u64> = temp.edges.keys().copied().collect();
            temp.hidden.extend(all_edges);
        }

        self.finalize_primitive(&temp, tr!("tools.sphere"))
    }

    fn build_extruded_ring(
        &mut self,
        center: DVec3,
        bottom_radius: f64,
        top_radius: f64,
        height: f64,
        sides: usize,
        smooth: bool,
        name: &str,
    ) -> Result<u64, &'static str> {
        if !center.is_finite()
            || !valid_positive(bottom_radius)
            || !valid_non_negative(top_radius)
            || !valid_positive(height.abs())
            || sides < 3
        {
            return Err(tr!("primitives.invalid_parameters"));
        }
        let mut temp = Model::default();
        let mut bottom = Vec::with_capacity(sides);
        for i in 0..sides {
            let theta = TAU * (i as f64) / (sides as f64);
            bottom.push(temp.raw_vertex(DVec3::new(
                center.x + bottom_radius * theta.cos(),
                center.y + bottom_radius * theta.sin(),
                center.z,
            )));
        }
        let mut bottom_rev = bottom.clone();
        bottom_rev.reverse();
        temp.raw_face(bottom_rev, vec![], None);

        let mut smooth_edges = Vec::with_capacity(sides);
        if top_radius > MIN_DIMENSION {
            let mut top = Vec::with_capacity(sides);
            for i in 0..sides {
                let theta = TAU * (i as f64) / (sides as f64);
                top.push(temp.raw_vertex(DVec3::new(
                    center.x + top_radius * theta.cos(),
                    center.y + top_radius * theta.sin(),
                    center.z + height,
                )));
            }
            temp.raw_face(top.clone(), vec![], None);
            for i in 0..sides {
                let j = (i + 1) % sides;
                temp.raw_face(vec![bottom[i], bottom[j], top[j], top[i]], vec![], None);
                if smooth {
                    smooth_edges.push(temp.insert_edge(bottom[i], top[i]));
                }
            }
        } else {
            let apex = temp.raw_vertex(center + DVec3::Z * height);
            for i in 0..sides {
                let j = (i + 1) % sides;
                temp.raw_face(vec![bottom[i], bottom[j], apex], vec![], None);
                if smooth {
                    smooth_edges.push(temp.insert_edge(bottom[i], apex));
                }
            }
        }

        if smooth {
            temp.hidden.extend(smooth_edges);
        }
        if height < 0. {
            for face in temp.faces.values_mut() {
                face.vertices.reverse();
            }
        }
        self.finalize_primitive(&temp, name)
    }

    pub fn add_cylinder(&mut self, params: CylinderParams) -> Result<u64, &'static str> {
        let segments = params.segments.clamp(6, 96) as usize;
        self.build_extruded_ring(
            params.center,
            params.radius,
            params.radius,
            params.height,
            segments,
            params.smooth,
            tr!("tools.cylinder"),
        )
    }

    pub fn add_prism(&mut self, params: PrismParams) -> Result<u64, &'static str> {
        let sides = params.sides.clamp(3, 64) as usize;
        self.build_extruded_ring(
            params.center,
            params.radius,
            params.radius,
            params.height,
            sides,
            false,
            tr!("tools.prism"),
        )
    }

    pub fn add_frustum(&mut self, params: FrustumParams) -> Result<u64, &'static str> {
        let sides = params.sides.clamp(3, 64) as usize;
        self.build_extruded_ring(
            params.center,
            params.bottom_radius,
            params.top_radius,
            params.height,
            sides,
            params.smooth,
            tr!("tools.frustum"),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Document;
    use std::collections::{BTreeMap, BTreeSet};

    fn assert_watertight(model: &Model) {
        model.validate().unwrap();
        let mut counts: BTreeMap<u64, usize> = BTreeMap::new();
        for face in model.faces.values() {
            for i in 0..face.vertices.len() {
                let a = face.vertices[i];
                let b = face.vertices[(i + 1) % face.vertices.len()];
                let key = if a < b { (a, b) } else { (b, a) };
                let edge_id = model
                    .edges
                    .values()
                    .find(|e| {
                        let ea = e.a.min(e.b);
                        let eb = e.a.max(e.b);
                        (ea, eb) == key
                    })
                    .expect("missing boundary edge")
                    .id;
                *counts.entry(edge_id).or_default() += 1;
            }
        }
        assert_eq!(counts.len(), model.edges.len());
        for (edge_id, count) in counts {
            assert_eq!(count, 2, "edge {edge_id} must belong to exactly 2 faces");
        }
    }

    #[test]
    fn sphere_is_watertight_respects_smoothing_and_bounds() {
        let mut model = Model::default();
        let group = model
            .add_sphere(SphereParams {
                center: DVec3::new(1., 2., 0.5),
                radius: 0.5,
                segments: 16,
                rings: 10,
                smooth: true,
            })
            .unwrap();
        assert_watertight(&model);
        assert!(model.objects.contains_key(&group));
        assert_eq!(model.hidden.len(), model.edges.len());
        let (min, max) = model.bounds().unwrap();
        assert!((min - DVec3::new(0.5, 1.5, 0.0)).length() < 1e-9);
        assert!((max - DVec3::new(1.5, 2.5, 1.0)).length() < 1e-9);

        let mut faceted = Model::default();
        faceted
            .add_sphere(SphereParams {
                smooth: false,
                ..Default::default()
            })
            .unwrap();
        assert_watertight(&faceted);
        assert!(faceted.hidden.is_empty());
    }

    #[test]
    fn cylinder_prism_and_frustum_including_pyramid_validate() {
        let mut model = Model::default();
        let cyl = model
            .add_cylinder(CylinderParams {
                center: DVec3::ZERO,
                radius: 1.0,
                height: 2.0,
                segments: 20,
                smooth: true,
            })
            .unwrap();
        assert_eq!(model.hidden.len(), 20);
        assert!(model.objects.contains_key(&cyl));
        assert_watertight(&model);

        let mut prism_model = Model::default();
        let prism = prism_model
            .add_prism(PrismParams {
                center: DVec3::ZERO,
                radius: 1.0,
                height: 1.5,
                sides: 6,
            })
            .unwrap();
        assert!(prism_model.hidden.is_empty());
        assert_eq!(prism_model.faces.len(), 8);
        assert!(prism_model.objects.contains_key(&prism));
        assert_watertight(&prism_model);

        let mut frustum_model = Model::default();
        frustum_model
            .add_frustum(FrustumParams {
                center: DVec3::ZERO,
                bottom_radius: 1.2,
                top_radius: 0.4,
                height: 2.0,
                sides: 5,
                smooth: false,
            })
            .unwrap();
        assert_eq!(frustum_model.faces.len(), 7);
        assert_watertight(&frustum_model);

        let mut pyramid_model = Model::default();
        pyramid_model
            .add_frustum(FrustumParams {
                center: DVec3::ZERO,
                bottom_radius: 1.0,
                top_radius: 0.0,
                height: 1.5,
                sides: 4,
                smooth: false,
            })
            .unwrap();
        assert_eq!(pyramid_model.faces.len(), 5);
        assert_watertight(&pyramid_model);
    }

    #[test]
    fn primitives_honor_edit_context_undo_redo_and_reject_invalid_params() {
        let mut doc = Document::default();
        let seed = doc.model.add_edge(DVec3::ZERO, DVec3::X).unwrap();
        let container = doc
            .model
            .make_object(&BTreeSet::from([seed]), false, "Container")
            .unwrap();
        doc.model.edit_context = Some(container);
        let before = doc.model.clone();
        let solid = doc.model.add_cylinder(CylinderParams::default()).unwrap();
        assert_eq!(doc.model.parent(solid), Some(container));
        doc.model.validate().unwrap();
        doc.history.record("Cylinder", before.clone(), &doc.model);
        let after = doc.model.clone();
        assert!(doc.history.undo(&mut doc.model));
        assert_eq!(doc.model, before);
        assert!(doc.history.redo(&mut doc.model));
        assert_eq!(doc.model, after);

        assert!(
            doc.model
                .add_sphere(SphereParams {
                    radius: -1.0,
                    ..Default::default()
                })
                .is_err()
        );
        assert!(
            doc.model
                .add_cylinder(CylinderParams {
                    height: 0.0,
                    ..Default::default()
                })
                .is_err()
        );
        assert!(
            doc.model
                .add_frustum(FrustumParams {
                    bottom_radius: f64::NAN,
                    ..Default::default()
                })
                .is_err()
        );
    }
}

/// A biquadratic rational tensor-product patch. Both knot vectors are
/// [0, 0, 0, 1, 1, 1], so the B-spline bases reduce to Bernstein polynomials.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NurbsPatch {
    pub controls: [[DVec3; 3]; 3],
    pub weights: [[f64; 3]; 3],
}

impl NurbsPatch {
    const DIVISIONS: usize = 12;

    pub fn rectangle(base: DVec3, width: f64, depth: f64, rise: f64) -> Self {
        let controls = std::array::from_fn(|u| {
            std::array::from_fn(|v| {
                base + DVec3::new(
                    width * u as f64 / 2.,
                    depth * v as f64 / 2.,
                    if u == 1 && v == 1 { rise } else { 0. },
                )
            })
        });
        Self {
            controls,
            weights: [[1.; 3]; 3],
        }
    }

    pub fn evaluate(&self, u: f64, v: f64) -> DVec3 {
        let basis = |t: f64| [(1. - t).powi(2), 2. * t * (1. - t), t * t];
        let mut point = DVec3::ZERO;
        let mut total = 0.;
        for (i, a) in basis(u).into_iter().enumerate() {
            for (j, b) in basis(v).into_iter().enumerate() {
                let w = a * b * self.weights[i][j];
                point += self.controls[i][j] * w;
                total += w;
            }
        }
        point / total
    }

    fn samples(&self) -> Result<Vec<DVec3>, &'static str> {
        if !self.weights.iter().flatten().all(|w| valid_positive(*w))
            || !self.controls.iter().flatten().all(|p| p.is_finite())
        {
            return Err(tr!("nurbs.invalid_surface"));
        }
        let n = Self::DIVISIONS;
        Ok((0..=n)
            .flat_map(|i| {
                (0..=n).map(move |j| self.evaluate(i as f64 / n as f64, j as f64 / n as f64))
            })
            .collect())
    }
}

impl Model {
    pub fn add_nurbs_patch(&mut self, patch: NurbsPatch) -> Result<u64, &'static str> {
        let mut mesh = Model::default();
        let vertices: Vec<_> = patch
            .samples()?
            .into_iter()
            .map(|p| mesh.raw_vertex(p))
            .collect();
        let n = NurbsPatch::DIVISIONS;
        for u in 0..n {
            for v in 0..n {
                let a = u * (n + 1) + v;
                let b = a + n + 1;
                mesh.raw_face(
                    vec![vertices[a], vertices[b], vertices[b + 1]],
                    vec![],
                    None,
                );
                mesh.raw_face(
                    vec![vertices[a], vertices[b + 1], vertices[a + 1]],
                    vec![],
                    None,
                );
            }
        }
        mesh.validate()?;
        let id = self.finalize_primitive(&mesh, tr!("nurbs.surface"))?;
        self.objects.get_mut(&id).unwrap().nurbs = Some(patch);
        Ok(id)
    }

    pub fn edit_nurbs_patch(&mut self, id: u64, patch: NurbsPatch) -> Result<(), &'static str> {
        let object = self.objects.get(&id).ok_or(tr!("nurbs.invalid_surface"))?;
        let previous = object.nurbs.as_ref().ok_or(tr!("nurbs.invalid_surface"))?;
        let frame = object.transform.unwrap_or_default();
        let world = |p| frame.linear() * p + frame.translation;
        let verts = self.selection_vertices(&[id].into());
        let old = previous.samples()?;
        // Refuse stale control data if the user has edited the tessellated mesh.
        if self.is_locked(id)
            || self.entity_in_context(id) != Some(id)
            || verts.len() != old.len()
            || !verts
                .iter()
                .zip(old)
                .all(|(id, p)| self.vertices[id].position.distance(world(p)) < 1e-6)
        {
            return Err(tr!("nurbs.invalid_surface"));
        }
        let mut next = self.clone();
        for (id, p) in verts.into_iter().zip(patch.samples()?) {
            next.vertices.get_mut(&id).unwrap().position = world(p);
        }
        next.objects.get_mut(&id).unwrap().nurbs = Some(patch);
        next.validate()?;
        *self = next;
        Ok(())
    }
}

#[cfg(test)]
mod patch_tests {
    use super::*;
    #[test]
    fn rational_patch_survives_reload_and_reweights_the_saved_mesh() {
        let base = DVec3::new(2., 3., 4.);
        let patch = NurbsPatch::rectangle(base, 2., 4., 4.);
        assert_eq!(patch.evaluate(0., 0.), base);
        assert_eq!(patch.evaluate(0.5, 0.5), base + DVec3::new(1., 2., 1.));
        let mut model = Model::default();
        let id = model.add_nurbs_patch(patch.clone()).unwrap();
        let mut saved: Model =
            serde_json::from_str(&serde_json::to_string(&model).unwrap()).unwrap();
        let mut weighted = saved.objects[&id].nurbs.clone().unwrap();
        weighted.weights[1][1] = 3.;
        saved.edit_nurbs_patch(id, weighted.clone()).unwrap();
        assert!(
            saved
                .vertices
                .values()
                .any(|v| v.position.distance(weighted.evaluate(0.5, 0.5)) < 1e-8)
        );
        let original = saved.clone();
        weighted.weights[0][0] = 0.;
        assert!(saved.edit_nurbs_patch(id, weighted).is_err());
        assert_eq!(saved, original);
    }
}

impl Model {
    /// Place a rectangular solid from its minimum corner, with independent axis lengths.
    pub fn add_block(&mut self, corner: DVec3, size: DVec3, name: &str) -> Result<u64, &'static str> {
        if !corner.is_finite() || !size.to_array().into_iter().all(valid_positive) {
            return Err(tr!("primitives.invalid_parameters"));
        }
        let mut mesh = Model::default();
        let corners = [DVec3::ZERO,DVec3::X,DVec3::X+DVec3::Y,DVec3::Y,
            DVec3::Z,DVec3::X+DVec3::Z,DVec3::ONE,DVec3::Y+DVec3::Z]
            .map(|offset| mesh.raw_vertex(corner + offset*size));
        for face in [[3,2,1,0],[4,5,6,7],[0,1,5,4],[1,2,6,5],[2,3,7,6],[3,0,4,7]] {
            mesh.raw_face(face.map(|i| corners[i]).to_vec(),vec![],None);
        }
        self.finalize_primitive(&mesh,name)
    }
}
