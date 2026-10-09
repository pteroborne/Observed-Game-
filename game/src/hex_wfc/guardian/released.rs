//! Guardians released after the match began, drawn where the simulation has them.
//!
//! A requisition's major is the Tumbler again, drawn as the match's own is. A minor is a
//! small Roller: an octahedral cage that walks by tipping face to face, one tip for each
//! stride of ground its body actually covers, so it rolls where it goes rather than on
//! the spot. Minors are never frozen by sight, so a minor is only ever drawn hunting. Its
//! eye is self-lit, which keeps its silhouette legible on an unpowered floor.
//!
//! Presentation only: the simulation owns where each is, and nothing here writes back.
//! Their arrival and their loss are heard through the match's event cues (`cues`).
use bevy::audio::{PlaybackMode, SpatialScale, Volume};
use bevy::prelude::*;
use observed_guardian::form::{self, Look, Stage, State};
use observed_guardian::mesh::mesh;
use observed_guardian::roll::{Rest, Roll};
use observed_match::hex_wfc::{HexReleasedGuardian, HexReleasedKind};

use super::super::sim::{EYE_OFFSET, HexWfcRuntime};
use super::{self as guardian, GuardianArt, GuardianPart, Parts};
use crate::GameState;

/// A minor's size against the major Roller the form was drawn at: about a metre tall,
/// knee to chest on a body.
const MINOR_SCALE: f32 = 0.7;
/// The minor's eye against the Roller's, so the slit pupil that tracks its prey reads
/// through the cage's windows. Still inside the cage: 1.4 x 0.42 m against the 0.69 m
/// from its centre to a face.
const MINOR_EYE: f32 = 1.4;
/// The minor's cage panels against each face, opened from the Roller's 0.62 so the eye
/// inside is seen rather than glimpsed.
const MINOR_PANELS: f32 = 0.4;
/// Within this far, plan metres, of its prey a minor's cage beats red.
const MENACE_REACH: f32 = 12.0;
/// The beat's rate at the edge of its reach and at arm's length, beats a second. One flash
/// a beat keeps it under 3 Hz, below the threshold for photosensitive players.
const MENACE_SLOWEST: f32 = 0.8;
const MENACE_FASTEST: f32 = 2.5;

/// The Roller's meshes, and how far one tip carries it.
#[derive(Resource)]
pub(super) struct ReleasedArt {
    /// The minor's parts. Its struts take the major's seam materials rather than brass:
    /// a red-lit cage, dark where the eye looks away, in the 2026-10-09 playtest's words
    /// "not visually scary enough" before.
    roller: Vec<(Handle<Mesh>, Look)>,
    /// Which of those parts are the eye and its pupil.
    eye: (usize, usize),
    /// Plan distance one tip carries the Roller's centre, at the form's own scale.
    stride: f32,
    land: Handle<AudioSource>,
}

/// A released Guardian's persistent voice, faded with its simulation state.
#[derive(Component)]
pub(super) struct ReleasedHum {
    id: u16,
    gain: f32,
}

pub(super) type ReleasedVoices<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut ReleasedHum,
        &'static mut Transform,
        Option<&'static mut SpatialAudioSink>,
    ),
    (Without<ReleasedVisual>, Without<GuardianPart>),
>;

/// One released Guardian as drawn.
#[derive(Component)]
pub(in crate::hex_wfc) struct ReleasedVisual {
    id: u16,
    kind: HexReleasedKind,
    /// Where it is drawn standing, on the floor.
    at: Vec3,
    /// A major's state, and the clock time it began.
    state: State,
    since: f32,
    /// A minor's last landed rest, centred on its own feet, and how far into the next tip
    /// it is, in strides.
    rest: Rest,
    progress: f32,
    heading: Vec3,
}

impl ReleasedArt {
    pub(super) fn new(meshes: &mut Assets<Mesh>, server: &AssetServer) -> Self {
        let start = Rest::on_a_face(Vec3::ZERO);
        Self {
            land: server.load(observed_assets::MINOR_GUARDIAN_STEP.path),
            roller: minor_parts()
                .into_iter()
                .map(|part| (meshes.add(mesh(part.shape)), part.look))
                .collect(),
            eye: eye_parts(),
            stride: Roll::toward(start, Vec3::X)
                .at(1.0)
                .centre
                .with_y(0.0)
                .length(),
        }
    }
}

/// Spawn what has been released, draw it where it is, and clear away what is gone.
#[allow(clippy::too_many_arguments)]
pub(super) fn sync(
    mut commands: Commands,
    time: Res<Time>,
    runtime: Res<HexWfcRuntime>,
    guardian_art: Res<GuardianArt>,
    art: Res<ReleasedArt>,
    settings: Res<crate::settings::Settings>,
    mut hums: ReleasedVoices,
    mut visuals: Query<
        (Entity, &mut ReleasedVisual, &mut Transform, &Children),
        Without<GuardianPart>,
    >,
    mut parts: Parts,
) {
    let clock = time.elapsed_secs();
    let released = &runtime.match_state.released;
    let mut drawn = std::collections::BTreeSet::new();
    for (entity, visual, _, _) in &visuals {
        match released.get(&visual.id) {
            Some(guardian) if guardian.kind() == visual.kind => {
                drawn.insert(visual.id);
            }
            _ => commands.entity(entity).despawn(),
        }
    }
    for (&id, guardian) in released {
        if !drawn.contains(&id) {
            spawn(&mut commands, &guardian_art, &art, id, guardian, clock);
        }
    }

    let half_height = runtime
        .match_state
        .content()
        .traversal_profile()
        .requirements()
        .capsule_half_height;
    let mut voices = std::collections::BTreeMap::new();
    for (_, mut visual, mut transform, children) in &mut visuals {
        let Some(guardian) = released.get(&visual.id) else {
            continue;
        };
        match guardian {
            HexReleasedGuardian::Major(major) => {
                let floor = major.feet();
                let before = visual.at;
                visual.at = guardian::drawn_position(
                    Some(visual.at),
                    floor,
                    guardian::state_for(major.status),
                    time.delta_secs(),
                );
                let state = guardian::state_for(major.status);
                if state != visual.state {
                    let source = match guardian::transition(visual.state, state) {
                        Some(guardian::Transition::Latch) => Some(guardian_art.latch.clone()),
                        Some(guardian::Transition::Clamp) => Some(guardian_art.clamp_sound.clone()),
                        Some(guardian::Transition::Release) => Some(guardian_art.release.clone()),
                        None => None,
                    };
                    if let Some(source) = source {
                        guardian::one_shot(
                            &mut commands,
                            source,
                            guardian::ONE_SHOT_VOLUME * settings.effective_sfx_volume(),
                            visual.at + Vec3::Y * 2.5,
                        );
                    }
                    visual.state = state;
                    visual.since = clock;
                }
                let toward = major
                    .target
                    .and_then(|player| runtime.match_state.players.get(&player))
                    .unwrap_or_else(|| runtime.viewed())
                    .position
                    + Vec3::Y * EYE_OFFSET;
                let pose = guardian::major_pose(
                    visual.state,
                    clock - visual.since,
                    clock,
                    Stage {
                        at: visual.at,
                        toward,
                    },
                );
                voices.insert(
                    visual.id,
                    (
                        visual.at + Vec3::Y * 2.5,
                        guardian::slide_gain(
                            visual.state,
                            Some(before),
                            visual.at,
                            time.delta_secs(),
                        ) * guardian::HUM_VOLUME,
                    ),
                );
                *transform = Transform::IDENTITY;
                guardian::apply(&guardian_art, &pose, children, &mut parts);
            }
            HexReleasedGuardian::Minor(minor) => {
                // A plumbed minor stands on whatever its plumb made its floor: its feet
                // are down its own frame, and the whole Roller turns with it. It does not
                // roll while a plumb carries it.
                let frame = minor.visual_frame();
                let feet = minor.position - frame.up() * half_height;
                if minor.plumbed() {
                    visual.at = feet;
                } else {
                    if roll(&mut visual, feet, art.stride * MINOR_SCALE) {
                        super::super::audio::play(
                            &mut commands,
                            art.land.clone(),
                            0.6364 * settings.effective_sfx_volume(),
                            "Minor Guardian box impact",
                            Some(feet + frame.up() * 0.4),
                        );
                    }
                }
                let body = drawn_body(&visual);
                let toward = minor
                    .target
                    .and_then(|player| runtime.match_state.players.get(&player))
                    .unwrap_or_else(|| runtime.viewed())
                    .position
                    + Vec3::Y * EYE_OFFSET;
                let mut pose = form::roller_rolling(body, clock, (toward - feet) / MINOR_SCALE);
                widen_eye(&mut pose, art.eye, MINOR_EYE);
                pose.flare = menace((toward - feet).with_y(0.0).length(), clock);
                *transform = Transform::from_translation(feet)
                    .with_rotation(frame.rotation)
                    .with_scale(Vec3::splat(MINOR_SCALE));
                guardian::apply(&guardian_art, &pose, children, &mut parts);
            }
        }
    }
    for (mut voice, mut transform, sink) in &mut hums {
        let Some(&(at, wanted)) = voices.get(&voice.id) else {
            continue;
        };
        transform.translation = at;
        voice.gain += (wanted - voice.gain) * (guardian::HUM_FADE * time.delta_secs()).min(1.0);
        if let Some(mut sink) = sink {
            sink.set_volume(Volume::Linear(voice.gain * settings.effective_sfx_volume()));
        }
    }
}

/// Advance a minor's roll by the ground its feet covered since it was last drawn: a
/// whole tip for every `stride`, landing each on the face it tipped onto.
///
/// A tip keeps the direction it began in until it lands, and progresses by the ground
/// covered along that direction: turning back rolls it back onto the face it rose from,
/// and only then does a tip the new way begin. It never completes or abandons a tip in
/// one frame, which drew the cage leaping half a metre (the 2026-10-09 playtest's
/// "not flopping cleanly").
fn roll(visual: &mut ReleasedVisual, feet: Vec3, stride: f32) -> bool {
    let moved = (feet - visual.at).with_y(0.0);
    visual.at = feet;
    if moved.length() < 1e-4 {
        return false;
    }
    if visual.progress <= 0.0 {
        visual.heading = moved.normalize();
        visual.progress = 0.0;
    }
    visual.progress += moved.dot(visual.heading) / stride;
    if visual.progress < 0.0 {
        // Rolled back onto the face it rose from, and past it: the rest begins a tip
        // the way it is going now.
        let beyond = -visual.progress * stride;
        visual.heading = moved.normalize();
        visual.progress = beyond / stride;
    }
    let mut impact = false;
    while visual.progress >= 1.0 {
        visual.rest = landed(Roll::toward(visual.rest, visual.heading).at(1.0));
        visual.progress -= 1.0;
        visual.heading = moved.normalize();
        impact = true;
    }
    impact
}

/// The minor's cage as drawn, about its own feet: the tip in progress turns and lifts it,
/// and the body carries it along. An octahedron cannot roll straight - each face has three
/// edges to tip over, and the one that leads can be up to sixty degrees off the way it
/// walks - so what the tip itself carries the cage is taken back off, exactly, rather than
/// the stride along the walk.
fn drawn_body(visual: &ReleasedVisual) -> Rest {
    let step = Roll::toward(visual.rest, visual.heading);
    let carried = (step.at(1.0).centre - visual.rest.centre).with_y(0.0);
    let mut body = step.at(visual.progress);
    body.centre -= carried * visual.progress;
    body
}

/// The Roller's parts as a minor wears them: wider windows, and its brass struts become
/// seams.
fn minor_parts() -> Vec<form::Part> {
    form::roller_parts_with_panels(MINOR_PANELS)
        .into_iter()
        .map(|mut part| {
            if part.look == Look::Trim {
                part.look = Look::Seam;
            }
            part
        })
        .collect()
}

/// The indices of the Roller's eye and pupil among its parts.
fn eye_parts() -> (usize, usize) {
    let looks: Vec<Look> = form::parts(form::Form::Roller)
        .into_iter()
        .map(|part| part.look)
        .collect();
    let at = |look| {
        looks
            .iter()
            .position(|&found| found == look)
            .expect("the Roller has an eye and a pupil")
    };
    (at(Look::Eye), at(Look::Pupil))
}

/// Grow the eye and its pupil by `scale` about the eye's own centre.
fn widen_eye(pose: &mut form::Pose, (eye, pupil): (usize, usize), scale: f32) {
    let Some(centre) = pose
        .parts
        .get(eye)
        .copied()
        .flatten()
        .map(|at| at.translation)
    else {
        return;
    };
    for index in [eye, pupil] {
        if let Some(Some(at)) = pose.parts.get_mut(index) {
            at.translation = centre + (at.translation - centre) * scale;
            at.scale *= scale;
        }
    }
}

/// How a minor `distance` plan metres from its prey is lit at `clock`: 1, its cage
/// flaring, on the first fifth of each beat, quickening from [`MENACE_SLOWEST`] at
/// [`MENACE_REACH`] to [`MENACE_FASTEST`] at arm's length; otherwise 0.
fn menace(distance: f32, clock: f32) -> f32 {
    if distance > MENACE_REACH {
        return 0.0;
    }
    let near = 1.0 - (distance / MENACE_REACH).clamp(0.0, 1.0);
    let rate = MENACE_SLOWEST + (MENACE_FASTEST - MENACE_SLOWEST) * near;
    if (clock * rate).fract() < 0.2 {
        1.0
    } else {
        0.0
    }
}

/// A landed rest brought back over its own feet, which the body has carried forward.
fn landed(rest: Rest) -> Rest {
    Rest {
        rotation: rest.rotation,
        centre: Vec3::new(0.0, rest.centre.y, 0.0),
    }
}

fn spawn(
    commands: &mut Commands,
    guardian_art: &GuardianArt,
    art: &ReleasedArt,
    id: u16,
    guardian: &HexReleasedGuardian,
    clock: f32,
) {
    let kind = guardian.kind();
    let root = match kind {
        HexReleasedKind::Major => guardian::spawn_tumbler(commands, guardian_art),
        HexReleasedKind::Minor => commands
            .spawn((
                DespawnOnExit(GameState::HexWfc),
                Transform::IDENTITY,
                Visibility::Visible,
            ))
            .with_children(|root| {
                for (index, (mesh, look)) in art.roller.iter().enumerate() {
                    root.spawn((
                        GuardianPart { index, look: *look },
                        Mesh3d(mesh.clone()),
                        MeshMaterial3d(guardian::material(guardian_art, *look, false, 0.0)),
                        Transform::IDENTITY,
                        Visibility::Hidden,
                    ));
                }
            })
            .id(),
    };
    if kind == HexReleasedKind::Major {
        commands.entity(root).with_children(|root| {
            root.spawn((
                ReleasedHum { id, gain: 0.0 },
                AudioPlayer(guardian_art.hum.clone()),
                PlaybackSettings {
                    mode: PlaybackMode::Loop,
                    volume: Volume::Linear(0.0),
                    spatial: true,
                    spatial_scale: Some(SpatialScale::new(guardian::SPATIAL_SCALE)),
                    ..default()
                },
                Transform::IDENTITY,
                Name::new("Released major stone friction"),
            ));
        });
    }
    let position = guardian.position();
    commands.entity(root).insert((
        ReleasedVisual {
            id,
            kind,
            at: match guardian {
                HexReleasedGuardian::Major(major) => major.feet(),
                HexReleasedGuardian::Minor(_) => position,
            },
            state: State::Hunting,
            since: clock,
            rest: Rest::on_a_face(Vec3::ZERO),
            progress: 0.0,
            heading: Vec3::X,
        },
        Name::new(match kind {
            HexReleasedKind::Major => format!("Released major Guardian {id} (Tumbler)"),
            HexReleasedKind::Minor => format!("Minor Guardian {id} (Roller)"),
        }),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn visual() -> ReleasedVisual {
        ReleasedVisual {
            id: 1,
            kind: HexReleasedKind::Minor,
            at: Vec3::ZERO,
            state: State::Hunting,
            since: 0.0,
            rest: Rest::on_a_face(Vec3::ZERO),
            progress: 0.0,
            heading: Vec3::X,
        }
    }

    /// The cage moves as smoothly as its feet. Walking a centimetre a frame - straight at
    /// any heading, then turning back, then turning aside - no frame draws it more than a
    /// few centimetres from the last. Before, every landing jumped it by up to 0.9 m.
    #[test]
    fn the_cage_never_leaps_between_frames() {
        let stride = Roll::toward(Rest::on_a_face(Vec3::ZERO), Vec3::X)
            .at(1.0)
            .centre
            .with_y(0.0)
            .length();
        for degrees in [0.0_f32, 10.0, 20.0, 30.0, 45.0, 60.0, 90.0, 150.0] {
            let heading = Quat::from_rotation_y(degrees.to_radians()) * Vec3::X;
            let aside = Quat::from_rotation_y(1.2) * heading;
            let mut minor = visual();
            let mut feet = Vec3::ZERO;
            let mut last: Option<Vec3> = None;
            for frame in 0..600 {
                let way = match frame {
                    0..250 => heading,
                    250..400 => -heading,
                    _ => aside,
                };
                feet += way * 0.01;
                roll(&mut minor, feet, stride);
                let body = drawn_body(&minor);
                let drawn = feet + body.centre;
                if let Some(last) = last {
                    assert!(
                        drawn.distance(last) < 0.05,
                        "{degrees} degrees, frame {frame}: drawn {:.3} m from the last",
                        drawn.distance(last)
                    );
                }
                last = Some(drawn);
                // And it always stands on the floor: its lowest vertex never sinks.
                let lowest = body
                    .vertices()
                    .into_iter()
                    .map(|v| v.y)
                    .fold(f32::MAX, f32::min);
                assert!(lowest > -1e-3, "{degrees} degrees, frame {frame}: {lowest}");
            }
        }
    }

    /// A minor tips once for every stride it walks, and not at all standing still.
    #[test]
    fn a_minor_rolls_as_far_as_it_walks() {
        let stride = 1.0;
        let mut minor = visual();
        assert!(!roll(&mut minor, Vec3::ZERO, stride));
        assert_eq!(minor.rest, Rest::on_a_face(Vec3::ZERO), "standing still");
        let mut impacts = 0;
        for step in 1..=25 {
            impacts += usize::from(roll(&mut minor, Vec3::X * 0.1 * step as f32, stride));
        }
        assert_eq!(impacts, 2, "one box impact per completed flip");
        assert!((minor.progress - 0.5).abs() < 1e-3, "{}", minor.progress);
        assert_ne!(minor.rest.rotation, Rest::on_a_face(Vec3::ZERO).rotation);
        // Every rest it lands on stands on a face, level with where it began.
        assert!((minor.rest.centre.y - Rest::on_a_face(Vec3::ZERO).centre.y).abs() < 1e-3);
        assert_eq!(minor.rest.centre.with_y(0.0), Vec3::ZERO);
    }

    /// A minor's cage is lit red: no brass strut is left, and every part is still drawn.
    #[test]
    fn a_minors_struts_are_seams() {
        let parts = minor_parts();
        assert_eq!(parts.len(), form::parts(form::Form::Roller).len());
        assert!(parts.iter().all(|part| part.look != Look::Trim));
        assert_eq!(
            parts.iter().filter(|part| part.look == Look::Seam).count(),
            12,
            "the octahedron's twelve edges"
        );
    }

    /// The eye grows about its own centre, so the pupil stays on its surface.
    #[test]
    fn a_minors_eye_grows_where_it_is() {
        let body = Rest::on_a_face(Vec3::ZERO);
        let mut pose = form::roller_rolling(body, 0.0, Vec3::new(0.0, 0.0, 5.0));
        let before = pose.clone();
        let (eye, pupil) = eye_parts();
        widen_eye(&mut pose, (eye, pupil), MINOR_EYE);
        let at = |pose: &form::Pose, index: usize| pose.parts[index].expect("drawn");
        assert_eq!(at(&pose, eye).translation, at(&before, eye).translation);
        let offset = |pose: &form::Pose| at(pose, pupil).translation - at(pose, eye).translation;
        assert!((offset(&pose).length() - offset(&before).length() * MINOR_EYE).abs() < 1e-4);
        assert!((at(&pose, eye).scale - at(&before, eye).scale * MINOR_EYE).length() < 1e-4);
    }

    /// The cage beats only near its prey, faster the nearer, and never past 3 Hz.
    #[test]
    fn a_minor_beats_faster_as_it_closes_and_never_strobes() {
        let flashes = |distance: f32| {
            let mut count = 0;
            let mut lit = false;
            for frame in 0..600 {
                let now = menace(distance, frame as f32 / 60.0) > 0.0;
                count += usize::from(now && !lit);
                lit = now;
            }
            count
        };
        assert_eq!(flashes(MENACE_REACH + 1.0), 0, "out of reach");
        let (far, near) = (flashes(MENACE_REACH - 0.5), flashes(0.5));
        assert!(far < near, "{far} beats far, {near} near");
        assert!(near <= 30, "{near} flashes in ten seconds");
    }

    /// Turning back rolls the tip in progress back down, rather than finishing it.
    #[test]
    fn a_minor_that_turns_back_rolls_its_tip_back() {
        let mut minor = visual();
        roll(&mut minor, Vec3::X * 0.5, 1.0);
        assert!((minor.progress - 0.5).abs() < 1e-3);
        roll(&mut minor, Vec3::X * 0.3, 1.0);
        assert!((minor.progress - 0.3).abs() < 1e-3, "{}", minor.progress);
        assert_eq!(minor.heading, Vec3::X, "still the tip it began");
        assert_eq!(minor.rest, Rest::on_a_face(Vec3::ZERO), "nothing landed");
        // Back past where it started: now it tips the other way.
        roll(&mut minor, -Vec3::X * 0.2, 1.0);
        assert_eq!(minor.heading, -Vec3::X);
        assert!((minor.progress - 0.2).abs() < 1e-3, "{}", minor.progress);
        assert_eq!(minor.rest, Rest::on_a_face(Vec3::ZERO));
    }
}
