use std::f32::consts::{FRAC_PI_2, PI};

use bevy::{
    light::FogVolume,
    pbr::{DistanceFog, FogFalloff},
    prelude::*,
};

use crate::model::{Diorama, MatrixCorner, VolumetricMode};

use super::geometry::{SceneBuilder, linear_rgb, scaled_box};

pub(crate) struct SceneView {
    pub(crate) camera_position: Vec3,
    pub(crate) camera_target: Vec3,
    pub(crate) signal_floor_y: f32,
    pub(crate) ambient_color: Color,
    pub(crate) ambient_brightness: f32,
    pub(crate) clear_color: Color,
    pub(crate) distance_fog: Option<DistanceFog>,
    pub(crate) volumetric: bool,
    pub(crate) rig_note: &'static str,
}

pub(crate) fn spawn_diorama(
    builder: &mut SceneBuilder,
    scene: Diorama,
    matrix: MatrixCorner,
) -> SceneView {
    match scene {
        Diorama::JapaneseSlats => japanese_slats(builder),
        Diorama::BrutalistMass => brutalist_mass(builder),
        Diorama::Backrooms => backrooms(builder),
        Diorama::Severance => severance(builder),
        Diorama::HaloHall => halo_hall(builder, matrix),
        Diorama::BlameVoid => blame_void(builder),
        Diorama::SiloShaft => silo_shaft(builder),
        Diorama::BabelGallery => babel_gallery(builder),
        Diorama::RudonsPlane => rudons_plane(builder),
    }
}

fn japanese_slats(builder: &mut SceneBuilder) -> SceneView {
    let floor = builder.matte(Color::srgb(0.18, 0.105, 0.045), 0.88);
    let wood = builder.matte(Color::srgb(0.14, 0.065, 0.022), 0.8);
    let dark_wood = builder.matte(Color::srgb(0.025, 0.012, 0.008), 0.94);
    let paper = builder.emissive(
        Color::srgb(0.72, 0.38, 0.12),
        linear_rgb(1.0, 0.42, 0.09, 2.7),
        0.9,
    );
    let seam = builder.emissive(
        Color::srgb(0.3, 0.11, 0.025),
        linear_rgb(1.0, 0.31, 0.055, 1.25),
        0.78,
    );

    builder.cube(
        floor,
        scaled_box(Vec3::new(0.0, -0.15, -13.0), Vec3::new(12.0, 0.3, 38.0)),
        "Slat corridor floor",
    );
    builder.cube(
        wood.clone(),
        scaled_box(Vec3::new(-5.85, 2.4, -13.0), Vec3::new(0.35, 5.1, 38.0)),
        "Timber corridor wall",
    );
    builder.cube(
        dark_wood.clone(),
        scaled_box(Vec3::new(0.0, 4.85, -13.0), Vec3::new(12.0, 0.28, 38.0)),
        "Timber corridor ceiling",
    );
    for z in (-30..=6).step_by(4) {
        builder.cube(
            wood.clone(),
            scaled_box(Vec3::new(0.0, 4.55, z as f32), Vec3::new(12.0, 0.35, 0.34)),
            "Ceiling crossbeam",
        );
    }

    // Simultaneous paper-screen variant: every other bay is a softly emissive
    // shoji panel behind opaque slats, so the shadow-caster remains honest.
    for bay in 0..2 {
        let z = -17.0 - bay as f32 * 4.35;
        builder.cube(
            paper.clone(),
            scaled_box(Vec3::new(5.45, 2.35, z), Vec3::new(0.12, 4.45, 3.75)),
            "Emissive paper screen",
        );
        for cross_y in [0.75_f32, 1.7, 2.65, 3.6] {
            builder.cube(
                dark_wood.clone(),
                scaled_box(Vec3::new(5.27, cross_y, z), Vec3::new(0.16, 0.07, 3.72)),
                "Paper screen muntin",
            );
        }
    }
    for index in 0..32 {
        let z = 3.35 - index as f32 * 0.78;
        builder.cube(
            dark_wood.clone(),
            scaled_box(Vec3::new(4.82, 2.28, z), Vec3::new(0.18, 4.55, 0.28)),
            "Thin vertical shadow slat",
        );
    }
    builder.cube(
        seam,
        scaled_box(Vec3::new(4.58, 0.1, -7.0), Vec3::new(0.08, 0.08, 21.0)),
        "Warm sill seam",
    );
    builder.spot_light(
        SpotLight {
            color: Color::srgb(1.0, 0.48, 0.16),
            intensity: 1_200_000.0,
            range: 28.0,
            radius: 0.02,
            shadows_enabled: true,
            inner_angle: 0.34,
            outer_angle: 0.58,
            shadow_depth_bias: 0.006,
            shadow_normal_bias: 0.42,
            shadow_map_near_z: 0.22,
            ..default()
        },
        Transform::from_xyz(12.0, 4.8, -6.5).looking_at(Vec3::new(-4.0, 0.0, -7.0), Vec3::Y),
        false,
        "Grazing warm shadow key",
    );

    SceneView {
        camera_position: Vec3::new(-1.6, 3.35, 12.0),
        camera_target: Vec3::new(0.8, 0.75, -10.0),
        signal_floor_y: 0.0,
        ambient_color: Color::srgb(0.22, 0.12, 0.055),
        ambient_brightness: 120.0,
        clear_color: Color::srgb(0.008, 0.004, 0.003),
        distance_fog: Some(linear_fog(Color::srgb(0.018, 0.009, 0.005), 27.0, 58.0)),
        volumetric: false,
        rig_note: "4096 shadow map | spot 1.2 Mlm | range 28 m | bias .006/.42 | near .22 m",
    }
}

fn brutalist_mass(builder: &mut SceneBuilder) -> SceneView {
    let floor = builder.matte(Color::srgb(0.16, 0.16, 0.17), 0.96);
    let concrete = builder.matte(Color::srgb(0.23, 0.235, 0.24), 0.93);
    let deep = builder.matte(Color::srgb(0.035, 0.037, 0.042), 1.0);
    let lip = builder.matte(Color::srgb(0.24, 0.24, 0.23), 0.87);

    builder.cube(
        floor,
        scaled_box(Vec3::new(0.0, -0.25, -15.0), Vec3::new(34.0, 0.5, 56.0)),
        "Brutalist floor plane",
    );
    for (position, scale) in [
        (Vec3::new(-11.5, 5.0, -8.0), Vec3::new(8.0, 10.5, 31.0)),
        (Vec3::new(10.5, 7.0, -17.0), Vec3::new(10.0, 14.5, 42.0)),
        (Vec3::new(-2.0, 3.2, -34.0), Vec3::new(16.0, 6.5, 8.0)),
        (Vec3::new(1.0, 11.0, -9.0), Vec3::new(9.0, 5.0, 21.0)),
    ] {
        builder.cube(
            concrete.clone(),
            scaled_box(position, scale),
            "Monolithic concrete mass",
        );
    }
    // A single deep ceiling aperture: four massive slabs, one rectangular void.
    for (position, scale) in [
        (Vec3::new(-10.0, 14.0, -8.0), Vec3::new(12.0, 1.8, 24.0)),
        (Vec3::new(10.0, 14.0, -8.0), Vec3::new(12.0, 1.8, 24.0)),
        (Vec3::new(0.0, 14.0, 1.0), Vec3::new(8.0, 1.8, 6.0)),
        (Vec3::new(0.0, 14.0, -18.0), Vec3::new(8.0, 1.8, 8.0)),
    ] {
        builder.cube(
            deep.clone(),
            scaled_box(position, scale),
            "Deep aperture reveal",
        );
    }
    builder.cube(
        lip,
        scaled_box(Vec3::new(-1.0, 0.45, -10.0), Vec3::new(8.0, 0.9, 13.0)),
        "Shaft landing plinth",
    );
    builder.spot_light(
        SpotLight {
            color: Color::srgb(0.95, 0.92, 0.84),
            intensity: 2_000_000.0,
            range: 34.0,
            shadows_enabled: true,
            inner_angle: 0.26,
            outer_angle: 0.52,
            shadow_depth_bias: 0.012,
            shadow_normal_bias: 0.8,
            shadow_map_near_z: 0.4,
            ..default()
        },
        Transform::from_xyz(-2.0, 18.0, -3.0).looking_at(Vec3::new(-1.0, 0.0, -10.0), Vec3::Y),
        false,
        "Single brutalist aperture shaft",
    );

    SceneView {
        camera_position: Vec3::new(0.0, 4.2, 18.0),
        camera_target: Vec3::new(-1.0, 2.2, -12.0),
        signal_floor_y: 0.0,
        ambient_color: Color::BLACK,
        ambient_brightness: 0.0,
        clear_color: Color::srgb(0.004, 0.004, 0.006),
        distance_fog: Some(linear_fog(Color::srgb(0.012, 0.013, 0.016), 34.0, 72.0)),
        volumetric: false,
        rig_note: "zero fill | one 2.0 Mlm hard spot | 30 deg cone | deep aperture reveals",
    }
}

fn backrooms(builder: &mut SceneBuilder) -> SceneView {
    let carpet = builder.matte(Color::srgb(0.34, 0.29, 0.12), 0.98);
    let wall = builder.matte(Color::srgb(0.48, 0.43, 0.22), 0.88);
    let ceiling = builder.matte(Color::srgb(0.36, 0.34, 0.21), 0.94);
    let panel = builder.emissive(
        Color::srgb(0.92, 0.84, 0.46),
        linear_rgb(1.0, 0.84, 0.38, 1.65),
        0.78,
    );

    builder.cube(
        carpet,
        scaled_box(Vec3::new(0.0, -0.12, -18.0), Vec3::new(30.0, 0.24, 66.0)),
        "Backrooms carpet",
    );
    builder.cube(
        ceiling,
        scaled_box(Vec3::new(0.0, 3.55, -18.0), Vec3::new(30.0, 0.18, 66.0)),
        "Oppressive low ceiling",
    );
    for (position, scale) in [
        (Vec3::new(-8.0, 1.7, -8.0), Vec3::new(0.35, 3.4, 24.0)),
        (Vec3::new(7.0, 1.7, -22.0), Vec3::new(0.35, 3.4, 29.0)),
        (Vec3::new(-1.0, 1.7, -32.0), Vec3::new(16.0, 3.4, 0.35)),
        (Vec3::new(2.5, 1.7, -5.0), Vec3::new(0.35, 3.4, 9.0)),
    ] {
        builder.cube(
            wall.clone(),
            scaled_box(position, scale),
            "Backrooms partition",
        );
    }
    for row in 0..8 {
        for column in -2..=2 {
            let position = Vec3::new(column as f32 * 5.0, 3.42, 5.0 - row as f32 * 7.2);
            builder.cube(
                panel.clone(),
                scaled_box(position, Vec3::new(2.7, 0.08, 1.15)),
                "Fluorescent ceiling panel",
            );
            builder.point_light(
                PointLight {
                    color: Color::srgb(1.0, 0.82, 0.42),
                    intensity: 720.0,
                    range: 7.0,
                    shadows_enabled: false,
                    ..default()
                },
                Transform::from_translation(position - Vec3::Y * 0.25),
                "Shadowless fluorescent fill",
            );
        }
    }

    SceneView {
        camera_position: Vec3::new(0.0, 2.15, 12.5),
        camera_target: Vec3::new(-0.8, 1.65, -23.0),
        signal_floor_y: 0.0,
        ambient_color: Color::srgb(1.0, 0.78, 0.35),
        ambient_brightness: 310.0,
        clear_color: Color::srgb(0.18, 0.15, 0.065),
        distance_fog: Some(linear_fog(Color::srgb(0.28, 0.24, 0.11), 31.0, 64.0)),
        volumetric: false,
        rig_note: "40 emissive panels | ambient 310 | zero shadows | fixed indoor exposure",
    }
}

fn severance(builder: &mut SceneBuilder) -> SceneView {
    let white = builder.matte(Color::srgb(0.73, 0.76, 0.75), 0.72);
    let inset = builder.matte(Color::srgb(0.44, 0.49, 0.5), 0.82);
    let carpet = builder.matte(Color::srgb(0.14, 0.24, 0.21), 0.98);
    let strip = builder.emissive(
        Color::srgb(0.72, 0.91, 1.0),
        linear_rgb(0.48, 0.82, 1.0, 3.2),
        0.62,
    );
    let accent = builder.emissive(
        Color::srgb(0.58, 0.045, 0.035),
        linear_rgb(0.75, 0.025, 0.018, 1.1),
        0.8,
    );

    builder.cube(
        carpet,
        scaled_box(Vec3::new(0.0, -0.12, -24.0), Vec3::new(10.0, 0.24, 80.0)),
        "Institutional green carpet",
    );
    for side in [-1.0_f32, 1.0] {
        builder.cube(
            white.clone(),
            scaled_box(Vec3::new(side * 5.0, 2.7, -24.0), Vec3::new(0.3, 5.5, 80.0)),
            "Symmetric white corridor wall",
        );
        for bay in 0..10 {
            let z = 5.0 - bay as f32 * 7.2;
            builder.cube(
                inset.clone(),
                scaled_box(Vec3::new(side * 4.8, 2.6, z), Vec3::new(0.08, 3.3, 3.8)),
                "Recessed institutional wall panel",
            );
            builder.cube(
                white.clone(),
                scaled_box(Vec3::new(side * 4.62, 2.6, z), Vec3::new(0.08, 3.0, 3.45)),
                "Flush wall panel face",
            );
        }
    }
    builder.cube(
        white.clone(),
        scaled_box(Vec3::new(0.0, 5.42, -24.0), Vec3::new(10.0, 0.22, 80.0)),
        "Pristine corridor ceiling",
    );
    builder.cube(
        strip,
        scaled_box(Vec3::new(0.0, 5.25, -24.0), Vec3::new(0.32, 0.12, 79.0)),
        "Continuous cool ceiling strip",
    );
    builder.cube(
        accent,
        scaled_box(Vec3::new(0.0, 2.25, -62.5), Vec3::new(0.5, 4.4, 0.12)),
        "Single restrained red accent",
    );
    for index in 0..8 {
        builder.point_light(
            PointLight {
                color: Color::srgb(0.7, 0.9, 1.0),
                intensity: 1_050.0,
                range: 13.0,
                shadows_enabled: false,
                ..default()
            },
            Transform::from_xyz(0.0, 4.9, 5.0 - index as f32 * 9.5),
            "Continuous-strip shadowless fill",
        );
    }

    SceneView {
        camera_position: Vec3::new(0.0, 2.75, 14.0),
        camera_target: Vec3::new(0.0, 2.15, -35.0),
        signal_floor_y: 0.0,
        ambient_color: Color::srgb(0.72, 0.88, 1.0),
        ambient_brightness: 245.0,
        clear_color: Color::srgb(0.16, 0.19, 0.2),
        distance_fog: Some(linear_fog(Color::srgb(0.28, 0.32, 0.33), 52.0, 92.0)),
        volumetric: false,
        rig_note: "cold ambient 245 | continuous 79 m emissive strip | zero shadows | one red accent",
    }
}

fn halo_hall(builder: &mut SceneBuilder, matrix: MatrixCorner) -> SceneView {
    let floor = builder.matte(Color::srgb(0.025, 0.035, 0.048), 0.86);
    let stone = builder.matte(Color::srgb(0.055, 0.075, 0.09), 0.78);
    let deep = builder.matte(Color::srgb(0.012, 0.018, 0.027), 0.94);
    let cove = builder.emissive(
        Color::srgb(0.08, 0.65, 0.78),
        linear_rgb(0.03, 0.68, 1.0, 4.2),
        0.58,
    );

    builder.cube(
        floor,
        scaled_box(Vec3::new(0.0, -0.25, -22.0), Vec3::new(21.0, 0.5, 72.0)),
        "Forerunner hall floor",
    );
    for side in [-1.0_f32, 1.0] {
        builder.cube(
            stone.clone(),
            scaled_box(
                Vec3::new(side * 9.9, 4.3, -22.0),
                Vec3::new(0.75, 9.0, 72.0),
            ),
            "Monumental lower wall",
        );
        builder.cube(
            stone.clone(),
            scaled_box(
                Vec3::new(side * 6.8, 12.0, -22.0),
                Vec3::new(8.2, 0.65, 72.0),
            )
            .with_rotation(Quat::from_rotation_z(side * 0.67)),
            "Obtuse upper wall plane",
        );
        builder.cube(
            cove.clone(),
            scaled_box(
                Vec3::new(side * 9.25, 8.1, -22.0),
                Vec3::new(0.14, 0.16, 70.0),
            ),
            "Emissive wall cove seam",
        );
    }
    builder.cube(
        deep.clone(),
        scaled_box(Vec3::new(0.0, 16.0, -22.0), Vec3::new(7.5, 0.7, 72.0)),
        "High dark ceiling spine",
    );
    builder.cube(
        cove.clone(),
        scaled_box(Vec3::new(0.0, 15.55, -22.0), Vec3::new(0.16, 0.12, 68.0)),
        "Ceiling cove seam",
    );
    for bay in 0..7 {
        let z = 1.0 - bay as f32 * 10.0;
        for side in [-1.0_f32, 1.0] {
            builder.cube(
                deep.clone(),
                scaled_box(Vec3::new(side * 8.4, 6.5, z), Vec3::new(1.2, 13.0, 1.5))
                    .with_rotation(Quat::from_rotation_z(side * 0.18)),
                "Monumental angled buttress",
            );
            builder.cube(
                cove.clone(),
                scaled_box(
                    Vec3::new(side * 7.72, 7.0, z + 0.82),
                    Vec3::new(0.12, 8.5, 0.1),
                )
                .with_rotation(Quat::from_rotation_z(side * 0.18)),
                "Buttress light seam",
            );
        }
    }
    // Vast far portal — a readable human-scale comparison against the hall.
    for (position, scale, roll) in [
        (Vec3::new(-5.8, 7.0, -55.0), Vec3::new(1.4, 14.0, 1.3), -0.2),
        (Vec3::new(5.8, 7.0, -55.0), Vec3::new(1.4, 14.0, 1.3), 0.2),
        (Vec3::new(0.0, 13.2, -55.0), Vec3::new(11.0, 1.3, 1.3), 0.0),
    ] {
        builder.cube(
            stone.clone(),
            scaled_box(position, scale).with_rotation(Quat::from_rotation_z(roll)),
            "Forerunner portal mass",
        );
    }

    let volumetric = matrix.volumetrics == VolumetricMode::Heavy;
    builder.spot_light(
        SpotLight {
            color: Color::srgb(0.56, 0.82, 1.0),
            intensity: 320_000.0,
            range: 52.0,
            radius: 0.04,
            shadows_enabled: true,
            inner_angle: 0.34,
            outer_angle: 0.62,
            shadow_depth_bias: 0.012,
            shadow_normal_bias: 0.75,
            shadow_map_near_z: 0.35,
            ..default()
        },
        Transform::from_xyz(-5.0, 14.5, -27.0).looking_at(Vec3::new(3.0, 0.0, -5.0), Vec3::Y),
        volumetric,
        "Wide high volumetric spot",
    );
    if volumetric {
        builder.element((
            FogVolume {
                fog_color: Color::srgb(0.24, 0.39, 0.52),
                density_factor: 0.12,
                absorption: 0.18,
                scattering: 0.72,
                scattering_asymmetry: 0.76,
                light_tint: Color::srgb(0.54, 0.78, 1.0),
                light_intensity: 2.4,
                ..default()
            },
            Transform::from_xyz(0.0, 8.0, -19.0).with_scale(Vec3::new(32.0, 20.0, 78.0)),
            Name::new("Heavy matrix fog volume"),
        ));
    }

    SceneView {
        camera_position: Vec3::new(0.0, 3.15, 14.0),
        camera_target: Vec3::new(0.0, 4.6, -27.0),
        signal_floor_y: 0.0,
        ambient_color: Color::srgb(0.08, 0.16, 0.25),
        ambient_brightness: 12.0,
        clear_color: Color::srgb(0.003, 0.008, 0.014),
        distance_fog: None,
        volumetric,
        rig_note: "one 320 klm shadowed volumetric spot | 64 steps | density .12 | cove seams",
    }
}

fn blame_void(builder: &mut SceneBuilder) -> SceneView {
    let floor = builder.matte(Color::srgb(0.006, 0.008, 0.012), 0.98);
    let mass = builder.matte(Color::srgb(0.012, 0.016, 0.023), 0.94);
    let edge = builder.matte(Color::srgb(0.034, 0.041, 0.052), 0.9);
    let remote = builder.emissive(
        Color::srgb(0.18, 0.28, 0.36),
        linear_rgb(0.22, 0.4, 0.52, 2.2),
        0.84,
    );

    builder.cube(
        floor,
        scaled_box(Vec3::new(0.0, -0.3, -42.0), Vec3::new(80.0, 0.6, 130.0)),
        "Megastructure void floor",
    );
    for (position, scale, yaw) in [
        (Vec3::new(-16.0, 16.0, -8.0), Vec3::new(5.0, 34.0, 6.0), 0.1),
        (
            Vec3::new(14.0, 23.0, -23.0),
            Vec3::new(7.0, 48.0, 9.0),
            -0.15,
        ),
        (
            Vec3::new(-24.0, 31.0, -52.0),
            Vec3::new(9.0, 64.0, 13.0),
            0.2,
        ),
        (
            Vec3::new(23.0, 38.0, -78.0),
            Vec3::new(12.0, 78.0, 18.0),
            -0.12,
        ),
        (
            Vec3::new(0.0, 45.0, -100.0),
            Vec3::new(25.0, 92.0, 13.0),
            0.0,
        ),
    ] {
        builder.cube(
            mass.clone(),
            scaled_box(position, scale).with_rotation(Quat::from_rotation_y(yaw)),
            "Impossible vertical mass",
        );
    }
    for index in 0..11 {
        let z = -3.0 - index as f32 * 9.2;
        let x = if index % 2 == 0 { -8.5 } else { 7.5 };
        builder.cube(
            edge.clone(),
            scaled_box(
                Vec3::new(x, 6.0 + index as f32 * 1.35, z),
                Vec3::new(0.55, 18.0 + index as f32 * 2.2, 0.55),
            )
            .with_rotation(Quat::from_rotation_z(if index % 2 == 0 {
                -0.22
            } else {
                0.18
            })),
            "Silhouetted structural strut",
        );
    }
    builder.cube(
        remote.clone(),
        scaled_box(Vec3::new(0.0, 14.0, -105.0), Vec3::new(13.0, 18.0, 0.4)),
        "Faint distant terminal light",
    );
    builder.point_light(
        PointLight {
            color: Color::srgb(0.3, 0.5, 0.65),
            intensity: 8_500.0,
            range: 34.0,
            shadows_enabled: false,
            ..default()
        },
        Transform::from_xyz(0.0, 14.0, -101.0),
        "One faint distant light",
    );

    SceneView {
        camera_position: Vec3::new(0.0, 1.45, 12.0),
        camera_target: Vec3::new(0.0, 7.0, -64.0),
        signal_floor_y: 0.0,
        ambient_color: Color::srgb(0.08, 0.11, 0.16),
        ambient_brightness: 28.0,
        clear_color: Color::srgb(0.0015, 0.002, 0.004),
        distance_fog: Some(linear_fog(Color::srgb(0.065, 0.082, 0.11), 15.0, 104.0)),
        volumetric: false,
        rig_note: "low camera | 104 m fog horizon | one 8.5 klm distant source | silhouette-only struts",
    }
}

fn silo_shaft(builder: &mut SceneBuilder) -> SceneView {
    let steel = builder.matte(Color::srgb(0.035, 0.045, 0.052), 0.82);
    let catwalk = builder.matte(Color::srgb(0.09, 0.085, 0.07), 0.9);
    let cage = builder.matte(Color::srgb(0.12, 0.075, 0.035), 0.84);
    let lamp = builder.emissive(
        Color::srgb(0.92, 0.48, 0.15),
        linear_rgb(1.0, 0.34, 0.065, 5.4),
        0.58,
    );
    let ring_trim = builder.emissive(
        Color::srgb(0.42, 0.19, 0.055),
        linear_rgb(0.62, 0.22, 0.035, 1.25),
        0.72,
    );
    let center = Vec3::new(0.0, 0.0, -8.0);

    builder.cube(
        catwalk.clone(),
        scaled_box(Vec3::new(7.0, 10.85, 10.0), Vec3::new(20.0, 0.35, 12.0)),
        "Foreground silo catwalk",
    );
    for spoke in 0..10 {
        let angle = spoke as f32 * PI / 5.0;
        let radial = Vec3::new(angle.cos(), 0.0, angle.sin());
        let position = center + radial * 9.5 + Vec3::Y * 1.0;
        builder.cube(
            steel.clone(),
            scaled_box(position, Vec3::new(0.48, 31.0, 0.48))
                .with_rotation(Quat::from_rotation_y(-angle)),
            "Silo vertical rib",
        );
    }
    for (level_index, y) in [11.0_f32, 5.0, -1.0, -7.0, -13.0].into_iter().enumerate() {
        for segment in 0..12 {
            let angle = segment as f32 * PI / 6.0;
            let radial = Vec3::new(angle.cos(), 0.0, angle.sin());
            builder.cube(
                catwalk.clone(),
                scaled_box(
                    center + radial * 8.4 + Vec3::Y * y,
                    Vec3::new(4.25, 0.28, 0.9),
                )
                .with_rotation(Quat::from_rotation_y(-angle + FRAC_PI_2)),
                "Descending ring catwalk",
            );
            if segment % 2 == 0 {
                builder.cube(
                    ring_trim.clone(),
                    scaled_box(
                        center + radial * 7.92 + Vec3::Y * (y + 0.2),
                        Vec3::new(3.95, 0.07, 0.1),
                    )
                    .with_rotation(Quat::from_rotation_y(-angle + FRAC_PI_2)),
                    "Warm ring cadence seam",
                );
            }
        }
        let angle = -0.72 + level_index as f32 * 0.2;
        let lamp_pos =
            center + Vec3::new(angle.cos(), 0.0, angle.sin()) * 7.7 + Vec3::Y * (y + 1.6);
        builder.sphere(
            lamp.clone(),
            Transform::from_translation(lamp_pos).with_scale(Vec3::splat(0.48)),
            "Warm silo practical",
        );
        for bar in 0..4 {
            let cage_angle = bar as f32 * FRAC_PI_2;
            builder.cube(
                cage.clone(),
                scaled_box(
                    lamp_pos + Vec3::new(cage_angle.cos() * 0.62, 0.0, cage_angle.sin() * 0.62),
                    Vec3::new(0.09, 1.55, 0.09),
                ),
                "Practical cage bar",
            );
        }
        builder.point_light(
            PointLight {
                color: Color::srgb(1.0, 0.39, 0.095),
                intensity: 4_800.0,
                range: 5.4,
                shadows_enabled: false,
                ..default()
            },
            Transform::from_translation(lamp_pos),
            "Tight-range warm light island",
        );
    }

    SceneView {
        camera_position: Vec3::new(12.0, 14.8, 18.0),
        camera_target: Vec3::new(0.0, 0.5, -9.0),
        signal_floor_y: 11.05,
        ambient_color: Color::srgb(0.12, 0.09, 0.055),
        ambient_brightness: 26.0,
        clear_color: Color::srgb(0.004, 0.004, 0.004),
        distance_fog: Some(linear_fog(Color::srgb(0.05, 0.035, 0.02), 25.0, 76.0)),
        volumetric: false,
        rig_note: "five warm practicals | 5.4 m ranges | 6 m vertical cadence | intentional dark gaps",
    }
}

fn babel_gallery(builder: &mut SceneBuilder) -> SceneView {
    let floor = builder.matte(Color::srgb(0.12, 0.065, 0.028), 0.9);
    let shelf = builder.matte(Color::srgb(0.17, 0.085, 0.025), 0.83);
    let frame = builder.matte(Color::srgb(0.27, 0.145, 0.045), 0.76);
    let lamp = builder.emissive(
        Color::srgb(0.95, 0.58, 0.19),
        linear_rgb(1.0, 0.41, 0.085, 3.5),
        0.66,
    );
    let radius = 8.2;

    builder.hex_prism(
        floor.clone(),
        Transform::from_xyz(0.0, -0.18, 0.0).with_scale(Vec3::new(18.0, 0.35, 18.0)),
        "Hexagonal gallery floor",
    );
    for face in 0..6 {
        let angle = face as f32 * PI / 3.0;
        let direction = Vec3::new(angle.sin(), 0.0, angle.cos());
        let yaw = angle;
        if face % 2 == 0 {
            builder.cube(
                shelf.clone(),
                scaled_box(direction * radius + Vec3::Y * 2.8, Vec3::new(8.2, 5.7, 0.5))
                    .with_rotation(Quat::from_rotation_y(yaw)),
                "Library wall of shelves",
            );
            for row in 0..4 {
                builder.cube(
                    frame.clone(),
                    scaled_box(
                        direction * (radius - 0.28) + Vec3::Y * (0.9 + row as f32 * 1.25),
                        Vec3::new(7.4, 0.11, 0.12),
                    )
                    .with_rotation(Quat::from_rotation_y(yaw)),
                    "Shelf repetition line",
                );
            }
        } else {
            spawn_hex_portal(builder, direction * radius, yaw, frame.clone(), 1.0);
            for depth in 1..=3 {
                let repeated_center = direction * (radius + depth as f32 * 7.8);
                spawn_repeated_hex_gallery(
                    builder,
                    repeated_center,
                    direction,
                    floor.clone(),
                    shelf.clone(),
                    frame.clone(),
                    lamp.clone(),
                );
            }
        }
    }
    builder.sphere(
        lamp,
        Transform::from_xyz(0.0, 4.25, 0.0).with_scale(Vec3::splat(0.78)),
        "Warm center lamp",
    );
    builder.point_light(
        PointLight {
            color: Color::srgb(1.0, 0.43, 0.12),
            intensity: 6_500.0,
            range: 18.0,
            shadows_enabled: false,
            ..default()
        },
        Transform::from_xyz(0.0, 4.1, 0.0),
        "Library center practical",
    );

    SceneView {
        // Face 1 is an open threshold; entering on an odd face keeps the foreground
        // signal row inside the gallery and frames the opposite repeated cells.
        camera_position: Vec3::new(13.0, 3.7, 7.5),
        camera_target: Vec3::new(0.0, 2.25, 0.0),
        signal_floor_y: 0.0,
        ambient_color: Color::srgb(0.28, 0.12, 0.035),
        ambient_brightness: 90.0,
        clear_color: Color::srgb(0.012, 0.005, 0.002),
        distance_fog: Some(linear_fog(Color::srgb(0.065, 0.032, 0.012), 29.0, 68.0)),
        volumetric: false,
        rig_note: "one warm center practical | three mirrored-depth copies behind alternating hex faces",
    }
}

fn spawn_repeated_hex_gallery(
    builder: &mut SceneBuilder,
    center: Vec3,
    outward: Vec3,
    floor: Handle<StandardMaterial>,
    shelf: Handle<StandardMaterial>,
    frame: Handle<StandardMaterial>,
    lamp: Handle<StandardMaterial>,
) {
    const RADIUS: f32 = 3.25;
    builder.hex_prism(
        floor,
        Transform::from_translation(center - Vec3::Y * 0.12).with_scale(Vec3::new(
            RADIUS * 2.0,
            0.24,
            RADIUS * 2.0,
        )),
        "Repeated identical hex floor",
    );
    for face in 0..6 {
        let angle = face as f32 * PI / 3.0;
        let direction = Vec3::new(angle.sin(), 0.0, angle.cos());
        // Both chain-aligned faces stay open so all three repeated cells remain
        // visible through one another instead of the first copy blocking the rest.
        if direction.dot(outward).abs() > 0.78 {
            continue;
        }
        let rotation = Quat::from_rotation_y(angle);
        builder.cube(
            shelf.clone(),
            scaled_box(
                center + direction * RADIUS + Vec3::Y * 2.25,
                Vec3::new(3.45, 4.55, 0.3),
            )
            .with_rotation(rotation),
            "Repeated identical hex shelf wall",
        );
        for row in 0..3 {
            builder.cube(
                frame.clone(),
                scaled_box(
                    center + direction * (RADIUS - 0.2) + Vec3::Y * (0.85 + row as f32 * 1.15),
                    Vec3::new(3.1, 0.08, 0.08),
                )
                .with_rotation(rotation),
                "Repeated identical shelf line",
            );
        }
    }
    let yaw = outward.x.atan2(outward.z);
    spawn_hex_portal(builder, center - outward * RADIUS, yaw, frame.clone(), 0.72);
    spawn_hex_portal(builder, center + outward * RADIUS, yaw, frame, 0.72);
    let lamp_position = center + Vec3::Y * 3.35;
    builder.sphere(
        lamp,
        Transform::from_translation(lamp_position).with_scale(Vec3::splat(0.36)),
        "Repeated identical gallery lamp",
    );
    builder.point_light(
        PointLight {
            color: Color::srgb(1.0, 0.43, 0.12),
            intensity: 1_650.0,
            range: 6.0,
            shadows_enabled: false,
            ..default()
        },
        Transform::from_translation(lamp_position),
        "Repeated identical gallery light",
    );
}

fn spawn_hex_portal(
    builder: &mut SceneBuilder,
    center: Vec3,
    yaw: f32,
    material: Handle<StandardMaterial>,
    scale: f32,
) {
    let rotation = Quat::from_rotation_y(yaw);
    for side in [-1.0_f32, 1.0] {
        builder.cube(
            material.clone(),
            scaled_box(
                center + rotation * Vec3::new(side * 2.7 * scale, 2.4 * scale, 0.0),
                Vec3::new(0.34 * scale, 4.8 * scale, 0.45),
            )
            .with_rotation(rotation * Quat::from_rotation_z(side * -0.28)),
            "Repeated hex portal jamb",
        );
    }
    builder.cube(
        material,
        scaled_box(
            center + Vec3::Y * 4.75 * scale,
            Vec3::new(5.2 * scale, 0.34 * scale, 0.45),
        )
        .with_rotation(rotation),
        "Repeated hex portal lintel",
    );
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RudonDecay {
    pub(crate) saturation: f32,
    pub(crate) trim_count: u8,
    pub(crate) emission: f32,
}

pub(crate) fn rudon_decay(segment: usize) -> RudonDecay {
    let segment = segment.min(8);
    let t = segment as f32 / 8.0;
    RudonDecay {
        saturation: 1.0 - t * 0.92,
        trim_count: 6_u8.saturating_sub(segment as u8).max(1),
        emission: 3.6 - t * 3.15,
    }
}

fn rudons_plane(builder: &mut SceneBuilder) -> SceneView {
    for segment in 0..9 {
        let decay = rudon_decay(segment);
        let t = segment as f32 / 8.0;
        let z = 4.0 - segment as f32 * 14.0;
        let blue = 0.23 * decay.saturation + 0.08 * (1.0 - decay.saturation);
        let red = 0.035 * decay.saturation + 0.075 * (1.0 - decay.saturation);
        let floor = builder.matte(Color::srgb(red, 0.065 + t * 0.015, blue), 0.9);
        let wall = builder.matte(
            Color::srgb(0.07 + t * 0.025, 0.085 + t * 0.012, 0.13 + (1.0 - t) * 0.09),
            0.84,
        );
        let trim = builder.emissive(
            Color::srgb(
                0.12 + 0.2 * decay.saturation,
                0.19,
                0.26 + 0.38 * decay.saturation,
            ),
            linear_rgb(
                0.1 + 0.22 * decay.saturation,
                0.22,
                0.42 + 0.48 * decay.saturation,
                decay.emission,
            ),
            0.65,
        );
        builder.cube(
            floor,
            scaled_box(Vec3::new(0.0, -0.15, z), Vec3::new(14.0, 0.3, 14.1)),
            "Rudon corridor floor band",
        );
        for side in [-1.0_f32, 1.0] {
            builder.cube(
                wall.clone(),
                scaled_box(Vec3::new(side * 7.0, 3.1, z), Vec3::new(0.35, 6.4, 14.1)),
                "Rudon corridor wall band",
            );
        }
        builder.cube(
            wall,
            scaled_box(Vec3::new(0.0, 6.2, z), Vec3::new(14.0, 0.3, 14.1)),
            "Rudon corridor ceiling band",
        );
        for trim_index in 0..decay.trim_count {
            let local = (trim_index as f32 + 0.5) / decay.trim_count as f32;
            let trim_z = z - 7.0 + local * 14.0;
            for side in [-1.0_f32, 1.0] {
                builder.cube(
                    trim.clone(),
                    scaled_box(
                        Vec3::new(side * 6.75, 3.0, trim_z),
                        Vec3::new(0.09, 5.6, 0.09),
                    ),
                    "Decaying corridor trim",
                );
            }
        }
        if segment == 0 || segment % (1 + segment / 3) == 0 {
            builder.cube(
                trim,
                scaled_box(Vec3::new(0.0, 5.92, z), Vec3::new(3.7, 0.11, 0.38)),
                "Increasing-space ceiling fixture",
            );
            builder.point_light(
                PointLight {
                    color: Color::srgb(
                        0.34 + 0.2 * decay.saturation,
                        0.52,
                        0.72 + 0.2 * decay.saturation,
                    ),
                    intensity: 1_150.0 * decay.emission / 3.6,
                    range: 10.0,
                    shadows_enabled: false,
                    ..default()
                },
                Transform::from_xyz(0.0, 5.65, z),
                "Decaying corridor fixture light",
            );
        }
    }

    SceneView {
        camera_position: Vec3::new(0.0, 2.7, 14.0),
        camera_target: Vec3::new(0.0, 2.25, -78.0),
        signal_floor_y: 0.0,
        ambient_color: Color::srgb(0.08, 0.13, 0.21),
        ambient_brightness: 42.0,
        clear_color: Color::srgb(0.005, 0.009, 0.016),
        distance_fog: Some(linear_fog(Color::srgb(0.065, 0.078, 0.098), 36.0, 121.0)),
        volumetric: false,
        rig_note: "126 m corridor | trim 6→1 | emission 3.6→.45 | saturation 1.0→.08 | fog 36→121 m",
    }
}

fn linear_fog(color: Color, start: f32, end: f32) -> DistanceFog {
    DistanceFog {
        color,
        falloff: FogFalloff::Linear { start, end },
        ..default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rudons_detail_decay_is_monotonic_and_never_disappears_entirely() {
        let mut previous = rudon_decay(0);
        for segment in 1..9 {
            let current = rudon_decay(segment);
            assert!(current.saturation < previous.saturation);
            assert!(current.trim_count <= previous.trim_count);
            assert!(current.emission < previous.emission);
            assert!(current.trim_count >= 1);
            previous = current;
        }
    }
}
