//! `OBSERVED2_MARKER_POSE=<marker.json>`: stand where a playtest marker (F8) was taken
//! and look the way it looked, so a reported view can be rendered again before and after
//! a fix. Run it with the marker's seed (`OBSERVED2_SEED`) and any vista capture
//! directory; the marker's pose replaces that capture's own poses. Only the pose is
//! replayed: the match is a fresh one, so anything the marker's tick had changed (a
//! rewrite, a Guardian, a door) is not there.
use bevy::prelude::*;
use observed_facility::hex_wfc::HexCoord;

use super::{Stage, VistaPose};

/// Turn between sweep stills, radians: a fraction of a pixel's angle at the edge of the
/// screen moves a fighting surface's pattern, and barely moves anything else.
const SWEEP_STEP: f32 = 0.002;

/// The poses recorded by the marker named in `OBSERVED2_MARKER_POSE`, if one is named:
/// the marker's own, or with `OBSERVED2_MARKER_SWEEP=<n>`, `n` stills turning by
/// [`SWEEP_STEP`] from it. Two stills that differ where the scene did not move show where
/// surfaces fight. Exits loudly on a marker it cannot read: a capture that silently fell
/// back to its usual poses would look like a successful replay.
pub(super) fn poses() -> Option<Vec<VistaPose>> {
    let path = std::env::var_os("OBSERVED2_MARKER_POSE")?;
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("read marker {}: {error}", path.to_string_lossy()));
    let record: serde_json::Value = serde_json::from_str(&text).expect("marker JSON");
    let pose = from_record(&record).expect("marker records a body pose");
    let sweep = std::env::var("OBSERVED2_MARKER_SWEEP")
        .ok()
        .and_then(|value| value.trim().parse::<u16>().ok())
        .unwrap_or(1)
        .max(1);
    Some(
        (0..sweep)
            .map(|step| VistaPose {
                yaw: pose.yaw + SWEEP_STEP * f32::from(step),
                ..pose.clone()
            })
            .collect(),
    )
}

pub(super) fn from_record(record: &serde_json::Value) -> Option<VistaPose> {
    let body = record.get("body")?;
    let number = |value: &serde_json::Value| value.as_f64().map(|value| value as f32);
    let cell = body.get("cell")?.as_array()?;
    let position = body.get("position")?.as_array()?;
    let cell = HexCoord {
        q: u16::try_from(cell.first()?.as_u64()?).ok()?,
        r: u16::try_from(cell.get(1)?.as_u64()?).ok()?,
        level: u8::try_from(cell.get(2)?.as_u64()?).ok()?,
    };
    let centre = Vec3::new(
        number(position.first()?)?,
        number(position.get(1)?)?,
        number(position.get(2)?)?,
    );
    Some(VistaPose {
        name: "marker",
        cell,
        // The vista stands the body's centre 0.9 m over its feet.
        feet: centre - Vec3::Y * 0.9,
        yaw: number(body.get("yaw")?)?,
        pitch: number(body.get("pitch")?)?,
        stage: Stage::Nothing,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_marker_record_becomes_the_pose_it_was_taken_from() {
        let record = serde_json::json!({
            "seed": 7,
            "body": {
                "cell": [3, 4, 1],
                "position": [10.0, 9.5, -2.0],
                "yaw": 1.25,
                "pitch": -0.5,
            },
        });
        let pose = from_record(&record).expect("a pose");
        assert_eq!(
            pose.cell,
            HexCoord {
                q: 3,
                r: 4,
                level: 1
            }
        );
        assert_eq!(pose.feet, Vec3::new(10.0, 8.6, -2.0));
        assert_eq!((pose.yaw, pose.pitch), (1.25, -0.5));
        assert!(from_record(&serde_json::json!({ "seed": 7, "body": null })).is_none());
    }
}
