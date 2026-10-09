//! Temporal filtering stabilizes subpixel ceiling construction. Cuts and
//! geometry changes discard history instead of dragging old rooms into view.
use crate::{hex_wfc::sim::HexWfcRuntime, view::components::GameCam};
use bevy::{anti_alias::taa::TemporalAntiAliasing, prelude::*};

pub(in crate::hex_wfc) fn stabilize_surfaces(
    runtime: Res<HexWfcRuntime>,
    readiness: Res<super::HexPresentationReadiness>,
    mut previous: Local<Option<(u32, Transform)>>,
    mut camera: Query<(&Transform, &mut TemporalAntiAliasing), With<GameCam>>,
    mut perf: Option<ResMut<crate::hex_wfc::perf::HexPerfMetrics>>,
) {
    let Ok((pose, mut temporal)) = camera.single_mut() else {
        return;
    };
    let generation = runtime.match_state.geometry.generation;
    if readiness.near_changes_this_frame > 0
        || previous.as_ref().is_none_or(|(old, before)| {
            *old != generation
                || before.translation.distance(pose.translation) > 4.0
                || before.rotation.angle_between(pose.rotation) > 1.0
        })
    {
        temporal.reset = true;
        crate::hex_wfc::perf::record_taa_reset(&mut perf);
    }
    *previous = Some((generation, *pose));
}

/// Preset changes are presentation-only, including when made in the pause overlay.
pub(in crate::hex_wfc) fn apply_preset(
    settings: Res<crate::settings::Settings>,
    overview: Res<super::spectate::SpectatorOverview>,
    mut residency: ResMut<super::HexPresentationResidency>,
) {
    if !overview.active {
        residency.set_reach(super::residency::Reach::for_preset(
            settings.presentation_preset,
        ));
    }
}

#[cfg(test)]
mod tests {
    use bevy::anti_alias::taa::TemporalAntiAliasing;
    use bevy::prelude::*;

    use super::stabilize_surfaces;
    use crate::hex_wfc::view::HexPresentationReadiness;
    use crate::view::components::GameCam;

    /// Streaming far off leaves the filter's history alone; a cell arriving beside the
    /// eye starts it again.
    #[test]
    fn only_nearby_streaming_discards_temporal_history() {
        let mut world = World::new();
        world.insert_resource(crate::hex_wfc::view::tests::test_runtime());
        world.insert_resource(HexPresentationReadiness::default());
        let camera = world
            .spawn((
                GameCam,
                Transform::default(),
                TemporalAntiAliasing::default(),
            ))
            .id();
        // Registered once, so the system remembers the frame before as it does in play.
        let system = world.register_system(stabilize_surfaces);
        let reset_after = |world: &mut World, spawned: usize, near: usize| {
            world.get_mut::<TemporalAntiAliasing>(camera).unwrap().reset = false;
            let mut readiness = world.resource_mut::<HexPresentationReadiness>();
            readiness.spawned_this_frame = spawned;
            readiness.near_changes_this_frame = near;
            world.run_system(system).unwrap();
            world.get::<TemporalAntiAliasing>(camera).unwrap().reset
        };
        assert!(
            reset_after(&mut world, 0, 0),
            "the first frame has no history"
        );
        assert!(!reset_after(&mut world, 0, 0), "a still frame keeps it");
        assert!(!reset_after(&mut world, 6, 0), "distant streaming keeps it");
        assert!(reset_after(&mut world, 6, 1), "a nearby cell discards it");
    }
}
