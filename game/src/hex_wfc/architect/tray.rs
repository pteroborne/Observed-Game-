//! The tray: the Architect's own corner of the table, beside the board.
//!
//! The 2026-10-15 playtest asked for diegetic elements: the desk's state as things on the
//! table rather than lines of text. So, in the side panel under the climb, a patch of the
//! same felt the board lies on (`table`), and on it:
//!
//! - **the deck**, a stack of card backs as tall as the cards left to draw, and beside it
//!   the discards, a few cards thrown down askew;
//! - **an hourglass**, its sand the cooldown: all in the top bulb as a play is made, run
//!   through to the bottom when the hand is ready again, and turned over to start each
//!   cooldown; a green ring under it while the hand is ready;
//! - **gold chips**, one for each wonder the team has claimed, inlaid in the colour of
//!   what it gives (the generator's gold, the station's cyan, the archive's white);
//! - **red chips**, stacked as high as what the team owes the Rogue.
//!
//! The text lines stay: these say the same thing at a glance.

use bevy::camera::Viewport;
use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use observed_match::ascent::plan::WonderKind;
use observed_match::ascent::sim::{ARCHITECT_COOLDOWN_TICKS, District};
use observed_style::architect::{Role, color};
use observed_style::board_theme::board_theme;

use super::ArchitectDesk;
use crate::GameState;
use crate::hex_wfc::sim::HexWfcRuntime;

/// The tray's render layer, apart from the board's, the stack's and the cards'.
pub(super) const TRAY_LAYER: usize = 12;
const TRAY_ORDER: isize = 4;
/// Where the tray's little scene is built, far from everything else.
const ORIGIN: Vec3 = Vec3::new(-60_000.0, 0.0, 0.0);
/// How much of the table the tray shows across, in metres.
const ACROSS: f32 = 15.5;
/// How long the hourglass takes to turn over, in seconds.
const TURN_SECONDS: f32 = 0.45;

/// The panel's space the tray's camera draws into.
#[derive(Component)]
pub(super) struct TraySpace;

#[derive(Component)]
pub(super) struct TrayCamera;

/// A piece of the tray rebuilt when what it shows changes.
#[derive(Component)]
pub(super) struct TrayPiece;

/// The hourglass, and its two bulbs' sand.
#[derive(Component)]
pub(super) struct Hourglass;

#[derive(Component)]
pub(super) struct Sand {
    top: bool,
}

/// The felt, in the floor in view's table (`observed_style::board_theme`).
#[derive(Component)]
pub(super) struct TrayFelt;

/// The ring under the hourglass while the hand is ready.
#[derive(Component)]
pub(super) struct ReadyRing;

/// What the tray last showed, and when its hourglass last turned.
#[derive(Resource, Default)]
pub(super) struct Tray {
    shown: Option<(usize, usize, Vec<WonderKind>, u32)>,
    cooldown: u32,
    turned_at: Option<f32>,
    /// The floor the felt was dressed for.
    dressed: Option<u8>,
    meshes: Option<(Handle<Mesh>, Handle<Mesh>, Handle<Mesh>)>,
}

/// How full the top bulb is: the cooldown's share of a whole one.
#[must_use]
pub(super) fn sand_left(cooldown: u32) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    let share = cooldown as f32 / ARCHITECT_COOLDOWN_TICKS as f32;
    share.clamp(0.0, 1.0)
}

/// The colour a claimed wonder's chip is inlaid with.
#[must_use]
pub(super) const fn inlay(kind: WonderKind) -> Role {
    match kind {
        WonderKind::Generator => Role::Fixture,
        WonderKind::Station => Role::Observer,
        WonderKind::Archive => Role::Text,
    }
}

fn lit(materials: &mut Assets<StandardMaterial>, colour: Color) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial {
        base_color: colour,
        perceptual_roughness: 0.6,
        ..default()
    })
}

/// The camera, the light, the felt and the hourglass, once.
pub(super) fn setup(
    mut commands: Commands,
    tray: Option<Res<Tray>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if tray.is_some() {
        return;
    }
    commands.insert_resource(Tray::default());
    let layer = RenderLayers::layer(TRAY_LAYER);
    commands.spawn((
        TrayCamera,
        DespawnOnExit(GameState::HexWfc),
        Camera3d::default(),
        Camera {
            order: TRAY_ORDER,
            clear_color: ClearColorConfig::None,
            viewport: Some(Viewport {
                physical_position: UVec2::ZERO,
                physical_size: UVec2::ONE,
                ..default()
            }),
            ..default()
        },
        Projection::Orthographic(OrthographicProjection::default_3d()),
        layer.clone(),
        Transform::from_translation(ORIGIN + Vec3::new(0.0, 22.0, 26.0))
            .looking_at(ORIGIN + Vec3::new(0.0, 1.2, 0.0), Vec3::Y),
        Name::new("Architect tray camera"),
    ));
    commands.spawn((
        DespawnOnExit(GameState::HexWfc),
        DirectionalLight {
            illuminance: 5_500.0,
            shadow_maps_enabled: true,
            ..default()
        },
        layer.clone(),
        Transform::from_xyz(-8.0, 20.0, 12.0).looking_at(Vec3::ZERO, Vec3::Y),
        Name::new("Architect tray key"),
    ));
    let spawn = |commands: &mut Commands,
                 meshes: &mut Assets<Mesh>,
                 mesh: Mesh,
                 material: Handle<StandardMaterial>,
                 at: Transform| {
        commands
            .spawn((
                DespawnOnExit(GameState::HexWfc),
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(material),
                at,
                layer.clone(),
            ))
            .id()
    };
    // The felt.
    let felt = lit(&mut materials, Color::srgb(0.07, 0.13, 0.13));
    let felt = spawn(
        &mut commands,
        &mut meshes,
        Plane3d::default().mesh().size(40.0, 24.0).build(),
        felt,
        Transform::from_translation(ORIGIN),
    );
    commands.entity(felt).insert(TrayFelt);
    // The hourglass: wooden ends, three posts, two glass bulbs; its sand is `sync`'s.
    let wood = lit(&mut materials, Color::srgb(0.36, 0.22, 0.12));
    let glass = materials.add(StandardMaterial {
        base_color: Color::srgba(0.75, 0.9, 1.0, 0.18),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.1,
        ..default()
    });
    let at = ORIGIN + Vec3::new(1.6, 0.0, 0.0);
    let glass_root = commands
        .spawn((
            Hourglass,
            DespawnOnExit(GameState::HexWfc),
            Transform::from_translation(at + Vec3::Y * 2.0),
            Visibility::default(),
            layer.clone(),
        ))
        .id();
    let mut parts = Vec::new();
    for y in [-1.9, 1.9] {
        parts.push(spawn(
            &mut commands,
            &mut meshes,
            Cylinder::new(1.15, 0.25).into(),
            wood.clone(),
            Transform::from_xyz(0.0, y, 0.0),
        ));
    }
    for turn in 0..3 {
        #[allow(clippy::cast_precision_loss)]
        let angle = turn as f32 * std::f32::consts::TAU / 3.0;
        parts.push(spawn(
            &mut commands,
            &mut meshes,
            Cylinder::new(0.09, 3.6).into(),
            wood.clone(),
            Transform::from_xyz(angle.cos() * 0.95, 0.0, angle.sin() * 0.95),
        ));
    }
    for (y, flip) in [(-0.9, false), (0.9, true)] {
        let rotation = if flip {
            Quat::from_rotation_x(std::f32::consts::PI)
        } else {
            Quat::IDENTITY
        };
        parts.push(spawn(
            &mut commands,
            &mut meshes,
            Cone::new(0.8, 1.75).into(),
            glass.clone(),
            Transform::from_xyz(0.0, y, 0.0).with_rotation(rotation),
        ));
    }
    let sand = lit(&mut materials, Color::srgb(0.92, 0.78, 0.45));
    for top in [true, false] {
        let id = spawn(
            &mut commands,
            &mut meshes,
            Cone::new(0.68, 1.5).into(),
            sand.clone(),
            Transform::default(),
        );
        commands.entity(id).insert(Sand { top });
        parts.push(id);
    }
    commands.entity(glass_root).add_children(&parts);
    let ring = materials.add(StandardMaterial {
        base_color: color(Role::Valid),
        unlit: true,
        ..default()
    });
    let ready = spawn(
        &mut commands,
        &mut meshes,
        Torus::new(1.25, 1.45).into(),
        ring,
        Transform::from_translation(at + Vec3::Y * 0.05),
    );
    commands.entity(ready).insert(ReadyRing);
}

/// Fit the tray's camera to its space in the panel.
pub(super) fn frame(
    space: Query<(&ComputedNode, &UiGlobalTransform), With<TraySpace>>,
    mut camera: Query<(&mut Camera, &mut Projection), With<TrayCamera>>,
) {
    let (Ok((node, placed)), Ok((mut camera, mut projection))) =
        (space.single(), camera.single_mut())
    else {
        return;
    };
    let size = node.size();
    if size.x < 2.0 || size.y < 2.0 {
        return;
    }
    let corner = (placed.translation - size * 0.5).max(Vec2::ZERO);
    let Some(viewport) = super::pick::viewport_within(corner, size, camera.physical_target_size())
    else {
        return;
    };
    camera.viewport = Some(viewport);
    *projection = Projection::Orthographic(OrthographicProjection {
        scale: ACROSS / size.x,
        near: 0.1,
        far: 200.0,
        ..OrthographicProjection::default_3d()
    });
}

/// Lay the piles and the chips when they change, and run the hourglass's sand.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn sync(
    mut commands: Commands,
    time: Res<Time>,
    desk: Res<ArchitectDesk>,
    runtime: Res<HexWfcRuntime>,
    mut tray: ResMut<Tray>,
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    laid: Query<Entity, With<TrayPiece>>,
    mut glass: Query<&mut Transform, (With<Hourglass>, Without<Sand>)>,
    mut sand: Query<(&Sand, &mut Transform, &mut Visibility), Without<Hourglass>>,
    mut ready: Query<&mut Visibility, (With<ReadyRing>, Without<Sand>)>,
    felt: Query<&MeshMaterial3d<StandardMaterial>, With<TrayFelt>>,
) {
    let Some(ascent) = runtime.ascent.as_ref() else {
        return;
    };
    let Some(hand) = desk.hand(ascent.session()) else {
        return;
    };
    let rules = ascent.rules();
    let now = time.elapsed_secs();
    // The felt is the floor in view's table.
    if tray.dressed != Some(desk.floor) {
        tray.dressed = Some(desk.floor);
        let theme =
            board_theme(District::for_floor(desk.floor, rules.world.config.levels).register());
        for handle in &felt {
            if let Some(mut material) = materials.get_mut(&handle.0) {
                material.base_color = theme.table_lit;
            }
        }
    }
    // The hourglass turns over as each cooldown starts.
    if hand.cooldown > tray.cooldown {
        tray.turned_at = Some(now);
    }
    tray.cooldown = hand.cooldown;
    let left = sand_left(hand.cooldown);
    let turning = tray
        .turned_at
        .map_or(0.0, |at| ((now - at) / TURN_SECONDS).clamp(0.0, 1.0));
    for mut transform in &mut glass {
        let eased = 1.0 - (1.0 - turning).powi(3);
        transform.rotation = Quat::from_rotation_z(std::f32::consts::PI * (1.0 - eased));
    }
    for (grain, mut transform, mut visibility) in &mut sand {
        let share = if grain.top { left } else { 1.0 - left };
        *visibility = if share > 0.02 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        let height = share.max(0.02).sqrt();
        *transform = if grain.top {
            // Sand in the top bulb sits in its narrowing, point down at the neck.
            Transform::from_xyz(0.0, 0.15 + 0.75 * height, 0.0)
                .with_rotation(Quat::from_rotation_x(std::f32::consts::PI))
                .with_scale(Vec3::new(height, height, height))
        } else {
            // In the bottom bulb, a heap on the floor of it.
            Transform::from_xyz(0.0, -1.75 + 0.75 * height, 0.0)
                .with_scale(Vec3::new(1.0, height, 1.0))
        };
    }
    for mut visibility in &mut ready {
        let wanted = if hand.cooldown == 0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != wanted {
            *visibility = wanted;
        }
    }

    // The piles and the chips, rebuilt when they change.
    let (draw, discard) = hand.deck.piles();
    let claimed: Vec<WonderKind> = if desk.rogue {
        Vec::new()
    } else {
        rules
            .team_rewards
            .get(&desk.team)
            .map(|kinds| kinds.iter().copied().collect())
            .unwrap_or_default()
    };
    let owed = if desk.rogue {
        rules.rogue_debt.values().sum()
    } else {
        rules.rogue_debt.get(&desk.team).copied().unwrap_or(0)
    };
    let shown = (draw, discard, claimed.clone(), owed);
    if tray.shown.as_ref() == Some(&shown) {
        return;
    }
    tray.shown = Some(shown);
    for entity in &laid {
        commands.entity(entity).despawn();
    }
    let (card, chip, inlaid) = tray
        .meshes
        .get_or_insert_with(|| {
            (
                meshes.add(Cuboid::new(2.4, 0.06, 3.4)),
                meshes.add(Cylinder::new(0.62, 0.2)),
                meshes.add(Cylinder::new(0.4, 0.03)),
            )
        })
        .clone();
    let layer = RenderLayers::layer(TRAY_LAYER);
    let mut spawn = |mesh: &Handle<Mesh>, material: Handle<StandardMaterial>, at: Transform| {
        commands.spawn((
            TrayPiece,
            DespawnOnExit(GameState::HexWfc),
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material),
            at,
            layer.clone(),
        ));
    };
    // The deck: card backs, as many as are left (a few dozen at most, to stay on the felt).
    let back = lit(&mut materials, Color::srgb(0.12, 0.18, 0.28));
    let back_top = lit(&mut materials, Color::srgb(0.28, 0.42, 0.58));
    let deck_at = ORIGIN + Vec3::new(-5.2, 0.0, 0.3);
    let cards_left = draw.min(40);
    for index in 0..cards_left {
        #[allow(clippy::cast_precision_loss)]
        let y = 0.03 + index as f32 * 0.07;
        let top = index + 1 == cards_left;
        spawn(
            &card,
            if top { back_top.clone() } else { back.clone() },
            Transform::from_translation(deck_at + Vec3::Y * y)
                .with_rotation(Quat::from_rotation_y(0.04 * ((index % 3) as f32 - 1.0))),
        );
    }
    // The discards, thrown down askew.
    let face = lit(&mut materials, Color::srgb(0.86, 0.82, 0.72));
    for index in 0..discard.min(6) {
        #[allow(clippy::cast_precision_loss)]
        let skew = ((index * 37) % 11) as f32 * 0.12 - 0.6;
        #[allow(clippy::cast_precision_loss)]
        let y = 0.03 + index as f32 * 0.07;
        spawn(
            &card,
            face.clone(),
            Transform::from_translation(ORIGIN + Vec3::new(-2.2, y, 1.0))
                .with_rotation(Quat::from_rotation_y(skew)),
        );
    }
    // Gold chips for the claimed wonders, inlaid by what each gives.
    let gold = lit(&mut materials, Color::srgb(0.85, 0.66, 0.28));
    for (index, &kind) in claimed.iter().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let y = 0.1 + index as f32 * 0.22;
        let at = ORIGIN + Vec3::new(4.6, y, -0.6);
        spawn(&chip, gold.clone(), Transform::from_translation(at));
        let mark = materials.add(StandardMaterial {
            base_color: color(inlay(kind)),
            unlit: true,
            ..default()
        });
        spawn(
            &inlaid,
            mark,
            Transform::from_translation(at + Vec3::Y * 0.11),
        );
    }
    // Red chips for the Rogue's debt.
    let red = lit(&mut materials, color(Role::Guardian));
    for index in 0..owed.min(14) {
        #[allow(clippy::cast_precision_loss)]
        let y = 0.1 + index as f32 * 0.22;
        spawn(
            &chip,
            red.clone(),
            Transform::from_translation(ORIGIN + Vec3::new(6.4, y, 0.9)),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The hourglass's top bulb is full as a cooldown starts and empty when the hand is
    /// ready, and never more or less.
    #[test]
    fn the_sand_is_the_cooldown() {
        assert!((sand_left(ARCHITECT_COOLDOWN_TICKS) - 1.0).abs() < 1e-6);
        assert!(sand_left(0).abs() < 1e-6);
        assert!((sand_left(ARCHITECT_COOLDOWN_TICKS / 2) - 0.5).abs() < 0.01);
        assert!((sand_left(u32::MAX) - 1.0).abs() < 1e-6);
    }

    /// Each claim's chip is inlaid in its own colour.
    #[test]
    fn every_reward_has_its_own_inlay() {
        let colours: std::collections::BTreeSet<_> =
            WonderKind::ALL.into_iter().map(inlay).collect();
        assert_eq!(colours.len(), WonderKind::ALL.len());
    }
}
