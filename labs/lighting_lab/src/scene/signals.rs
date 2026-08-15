//! The same four semantic signals, staged in every lighting register.

use bevy::prelude::*;
use observed_style::{self as style, MarkerRole, SurfaceRole};

use super::geometry::{SceneBuilder, scaled_box};

#[derive(Component, Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SignalKind {
    Keystone,
    AnchorTorch,
    ExitDoor,
    Rival,
}

impl SignalKind {
    pub(crate) const ALL: [Self; 4] = [
        Self::Keystone,
        Self::AnchorTorch,
        Self::ExitDoor,
        Self::Rival,
    ];
}

pub(crate) fn spawn_signal_kit(
    builder: &mut SceneBuilder,
    camera_position: Vec3,
    camera_target: Vec3,
    floor_y: f32,
) {
    let mut forward = Vec3::new(
        camera_target.x - camera_position.x,
        0.0,
        camera_target.z - camera_position.z,
    )
    .normalize_or_zero();
    if forward.length_squared() < 0.5 {
        forward = Vec3::NEG_Z;
    }
    let right = Vec3::new(-forward.z, 0.0, forward.x);
    // Mid-field keeps all four signals comparable without making them the subject.
    let origin = Vec3::new(camera_position.x, floor_y, camera_position.z) + forward * 12.4;
    let yaw = (-forward.x).atan2(-forward.z);

    let plain = style::surface(SurfaceRole::Plain);
    let pedestal = builder.matte(plain.base_color, 0.82);
    for offset in [-3.9, -1.3, 1.3, 3.9] {
        builder.cylinder(
            pedestal.clone(),
            Transform::from_translation(origin + right * offset + Vec3::Y * 0.09)
                .with_scale(Vec3::new(1.5, 0.18, 1.5)),
            "Signal kit pedestal",
        );
    }

    spawn_keystone(builder, origin + right * -3.9, yaw);
    spawn_anchor(builder, origin + right * -1.3, yaw);
    spawn_exit(builder, origin + right * 1.3, right, forward, yaw);
    spawn_rival(builder, origin + right * 3.9, yaw);
}

fn spawn_keystone(builder: &mut SceneBuilder, base: Vec3, yaw: f32) {
    let treatment = style::marker(MarkerRole::NextRoom);
    let material = builder.treatment(treatment);
    let keystone = builder.cube(
        material.clone(),
        Transform::from_translation(base + Vec3::Y * 1.45)
            .with_rotation(Quat::from_euler(EulerRot::XYZ, 0.62, yaw + 0.78, 0.62))
            .with_scale(Vec3::splat(0.82)),
        "Signal: keystone",
    );
    builder
        .commands
        .entity(keystone)
        .insert(SignalKind::Keystone);
    builder.cylinder(
        material.clone(),
        Transform::from_translation(base + Vec3::Y * 0.28).with_scale(Vec3::new(1.2, 0.035, 1.2)),
        "Keystone halo",
    );
}

fn spawn_anchor(builder: &mut SceneBuilder, base: Vec3, yaw: f32) {
    let treatment = style::marker(MarkerRole::Control);
    let material = builder.treatment(treatment);
    let anchor = builder.cylinder(
        material.clone(),
        Transform::from_translation(base + Vec3::Y * 1.05)
            .with_rotation(Quat::from_rotation_y(yaw))
            .with_scale(Vec3::new(0.28, 1.85, 0.28)),
        "Signal: anchor torch",
    );
    builder
        .commands
        .entity(anchor)
        .insert(SignalKind::AnchorTorch);
    builder.sphere(
        material.clone(),
        Transform::from_translation(base + Vec3::Y * 2.12).with_scale(Vec3::splat(0.62)),
        "Anchor torch crown",
    );
    for angle in [-0.7_f32, 0.0, 0.7] {
        builder.cube(
            material.clone(),
            Transform::from_translation(
                base + Vec3::new(angle.sin() * 0.48, 2.58, angle.cos() * 0.28),
            )
            .with_rotation(Quat::from_euler(EulerRot::XYZ, -angle * 0.55, yaw, angle))
            .with_scale(Vec3::new(0.13, 0.75, 0.13)),
            "Anchor torch tine",
        );
    }
}

fn spawn_exit(builder: &mut SceneBuilder, base: Vec3, right: Vec3, forward: Vec3, yaw: f32) {
    let treatment = style::marker(MarkerRole::Exit);
    let material = builder.treatment(treatment);
    let rotation = Quat::from_rotation_y(yaw);
    let left = builder.cube(
        material.clone(),
        Transform::from_translation(base - right * 0.82 + Vec3::Y * 1.45)
            .with_rotation(rotation)
            .with_scale(Vec3::new(0.24, 2.85, 0.24)),
        "Signal: exit door",
    );
    builder.commands.entity(left).insert(SignalKind::ExitDoor);
    builder.cube(
        material.clone(),
        Transform::from_translation(base + right * 0.82 + Vec3::Y * 1.45)
            .with_rotation(rotation)
            .with_scale(Vec3::new(0.24, 2.85, 0.24)),
        "Exit door frame",
    );
    builder.cube(
        material.clone(),
        Transform::from_translation(base + Vec3::Y * 2.82)
            .with_rotation(rotation)
            .with_scale(Vec3::new(1.88, 0.24, 0.24)),
        "Exit door lintel",
    );
    builder.cube(
        material,
        Transform::from_translation(base + forward * 0.06 + Vec3::Y * 0.6)
            .with_rotation(rotation)
            .with_scale(Vec3::new(0.08, 0.9, 0.06)),
        "Exit door center glyph",
    );
}

fn spawn_rival(builder: &mut SceneBuilder, base: Vec3, yaw: f32) {
    let treatment = style::marker(MarkerRole::Rival);
    let material = builder.treatment(treatment);
    let rival = builder.capsule(
        material.clone(),
        Transform::from_translation(base + Vec3::Y * 1.32)
            .with_rotation(Quat::from_rotation_y(yaw))
            .with_scale(Vec3::new(0.68, 1.32, 0.12)),
        "Signal: rival sprite proxy",
    );
    builder.commands.entity(rival).insert(SignalKind::Rival);
    builder.sphere(
        material.clone(),
        Transform::from_translation(base + Vec3::Y * 2.52)
            .with_rotation(Quat::from_rotation_y(yaw))
            .with_scale(Vec3::new(0.72, 0.72, 0.12)),
        "Rival sprite head",
    );
    for side in [-1.0_f32, 1.0] {
        builder.cube(
            material.clone(),
            scaled_box(
                base + Vec3::new(side * 0.62, 1.38, 0.0),
                Vec3::new(0.18, 1.15, 0.08),
            )
            .with_rotation(Quat::from_euler(EulerRot::XYZ, 0.0, yaw, side * -0.28)),
            "Rival arm",
        );
    }
}
