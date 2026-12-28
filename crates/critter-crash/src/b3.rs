//! The one place the prototype meets Box3D (`box3d_rust`): glam's vectors and rotations to
//! Box3D's and back, and small builders for the bodies the rig and the room are made of. The
//! world is z up (gravity along -z), the same axes the game draws in, so nothing is swapped.
//!
//! Collision categories: every critter's shapes are `SPIDER`. Legs touch no critter, their own or
//! another, or two of them would tie themselves in a knot; hulls (`HULL` too) touch each other. What can be stood on is `WORLD`; small loose things are `DEBRIS`. A ground
//! probe (`down`) sees only `WORLD`, so it finds what the spider stands on, never the spider
//! or a crate in its way.

use box3d_rust::body::{body_get_mass_data, body_set_mass_data, create_body};
use box3d_rust::geometry::{Capsule, Sphere};
use box3d_rust::hull::{create_hull, make_box_hull, HullData};
use box3d_rust::shape::{create_capsule_shape, create_hull_shape, create_sphere_shape};
use box3d_rust::types::{
    default_body_def, default_query_filter, default_shape_def, BodyType, ShapeDef,
};
use box3d_rust::world::{world_cast_ray_closest, World};
use box3d_rust::{BodyId, Quat as BQuat, Transform, Vec3 as BVec3};
use glam::{Quat, Vec3};

/// The spider's shapes.
pub const SPIDER: u64 = 0x2;
/// A critter's hull, on top of `SPIDER`: hulls bump into one another.
pub const HULL: u64 = 0x8;
/// What can be stood on: the ground, and the big loose pieces (planks, boards, blocks).
pub const WORLD: u64 = 0x1;
/// Small loose things: crates, bricks, rollers. They are hit and shoved like anything else, but
/// the ground probe does not see them, so the spider wades through them and does not climb
/// them.
pub const DEBRIS: u64 = 0x4;

pub fn v(p: Vec3) -> BVec3 {
    BVec3 {
        x: p.x,
        y: p.y,
        z: p.z,
    }
}

pub fn g(p: BVec3) -> Vec3 {
    Vec3::new(p.x, p.y, p.z)
}

pub fn q(r: Quat) -> BQuat {
    BQuat {
        v: v(Vec3::new(r.x, r.y, r.z)),
        s: r.w,
    }
}

pub fn gq(r: BQuat) -> Quat {
    Quat::from_xyzw(r.v.x, r.v.y, r.v.z, r.s).normalize()
}

pub fn xf(p: Vec3, r: Quat) -> Transform {
    Transform { p: v(p), q: q(r) }
}

/// What a shape is made of.
#[derive(Clone, Copy, Debug)]
pub struct Stuff {
    /// kg per cubic metre.
    pub density: f32,
    pub friction: f32,
    pub restitution: f32,
}

fn shape_def(stuff: Stuff, category: u64) -> ShapeDef {
    let mut d = default_shape_def();
    d.density = stuff.density;
    d.base_material.friction = stuff.friction;
    d.base_material.restitution = stuff.restitution;
    d.filter.category_bits = category;
    if category == SPIDER {
        d.filter.mask_bits &= !(SPIDER | HULL);
    } else if category & HULL != 0 {
        d.filter.mask_bits &= !SPIDER;
    }
    d
}

/// A body at `at`, turned by `turn`: static, or moving under physics.
pub fn body(world: &mut World, at: Vec3, turn: Quat, moving: bool) -> BodyId {
    let mut d = default_body_def();
    d.type_ = if moving {
        BodyType::Dynamic
    } else {
        BodyType::Static
    };
    d.position = v(at);
    d.rotation = q(turn);
    create_body(world, &d)
}

/// A box of half sizes `half`, centred on the body's origin.
pub fn add_box(world: &mut World, body: BodyId, half: Vec3, stuff: Stuff, category: u64) {
    let hull = make_box_hull(half.x, half.y, half.z);
    create_hull_shape(world, body, &shape_def(stuff, category), &hull.base);
}

/// A convex hull of `points` (body coordinates).
pub fn add_hull(world: &mut World, body: BodyId, points: &[Vec3], stuff: Stuff, category: u64) {
    let pts: Vec<BVec3> = points.iter().map(|p| v(*p)).collect();
    let hull: HullData = create_hull(&pts, pts.len() as i32).expect("a convex hull of the points");
    create_hull_shape(world, body, &shape_def(stuff, category), &hull);
}

/// A capsule from `a` to `b` (body coordinates).
pub fn add_capsule(
    world: &mut World,
    body: BodyId,
    a: Vec3,
    b: Vec3,
    radius: f32,
    stuff: Stuff,
    category: u64,
) {
    let c = Capsule {
        center1: v(a),
        center2: v(b),
        radius,
    };
    create_capsule_shape(world, body, &shape_def(stuff, category), &c);
}

/// A sphere at `at` (body coordinates).
pub fn add_sphere(
    world: &mut World,
    body: BodyId,
    at: Vec3,
    radius: f32,
    stuff: Stuff,
    category: u64,
) {
    let s = Sphere {
        center: v(at),
        radius,
    };
    create_sphere_shape(world, body, &shape_def(stuff, category), &s);
}

/// Makes `body` harder to turn, by `more` (kilogram square metres) about every axis, its mass as it
/// is. Call it once its shapes are on.
pub fn add_inertia(world: &mut World, body: BodyId, more: f32) {
    let mut data = body_get_mass_data(world, body);
    data.inertia.cx.x += more;
    data.inertia.cy.y += more;
    data.inertia.cz.z += more;
    body_set_mass_data(world, body, data);
}

/// The first world surface straight down from `from`, within `reach` metres: its point, or None.
pub fn down(world: &World, from: Vec3, reach: f32) -> Option<Vec3> {
    let mut filter = default_query_filter();
    filter.mask_bits = WORLD;
    let hit = world_cast_ray_closest(world, v(from), v(Vec3::new(0.0, 0.0, -reach)), &filter);
    (hit.fraction > 0.0 && hit.shape_id.index1 != 0).then(|| g(hit.point))
}
