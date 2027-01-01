//! How the player stands: the angles of their fourteen joints for every pose, over time.
//!
//! The interface arranges the rest of the pose in `scene.rs`, and photo mode lists the poses in `app/photo.rs`.

/// The limbs for a pose: head x y z, right arm forward and out, left arm forward and out (negative is out),
/// right leg, left leg, body turn, body lean, height, and each arm's turn inwards.
/// The angles are for pose `pose` (as photo mode numbers it), at time `t` seconds.
pub fn joints(pose: usize, t: f32) -> [f32; 14] {
    let b = (t * 1.6).sin();
    match pose {
        1 => [-3.0, -6.0, -6.0, 0.0, 154.0 + (t * 7.0).sin() * 16.0, -b, -5.0, 0.0, 0.0, -4.0, 0.0, 0.0, 0.0, 0.0],
        2 => [2.0 + b, -8.0, 4.0, 34.0, 9.0, 34.0, -9.0, 86.0, 86.0, 0.0, -5.0, -0.5625, 0.0, 0.0],
        3 => {
            // A still picture starts at a full stride, not with both legs together.
            // Held near full stride, so no saved picture catches both legs together.
            let (s, c) = (0.85 + 0.15 * (t * 11.0).sin(), (t * 11.0).cos());
            [-4.0, 0.0, 0.0, s * 62.0, 8.0, -s * 62.0, -8.0, -s * 52.0, s * 52.0, s * 7.0, 11.0, c.abs() * 0.14, 0.0, 0.0]
        }
        // The left arm lies a little higher than the right, so they cross without meeting.
        4 => [-2.0, 0.0, 0.0, 48.0 + b, 2.0, 66.0 + b, -2.0, 0.0, 0.0, 0.0, -1.0, 0.0, 40.0, -40.0],
        5 => [-36.0 - b * 2.0, 8.0, -3.0, -8.0, 7.0, -8.0, -7.0, 0.0, 0.0, 0.0, -5.0, 0.0, 0.0, 0.0],
        6 => [-12.0, 0.0, 0.0, -8.0 + b, 6.0, -8.0 - b, -6.0, 16.0, -18.0, 0.0, 27.0, -0.1, 0.0, 0.0],
        7 => {
            let up = (t * 6.0 + 1.4).sin().abs();
            [-16.0, 0.0, 0.0, 14.0, 146.0 + up * 10.0, 14.0, -146.0 - up * 10.0, up * 8.0, -up * 8.0, 0.0, -3.0, up * 0.3, 0.0, 0.0]
        }
        _ => [0.0, -8.0, 2.0, 3.0 + b, 4.0 + b, -3.0 - b, -4.0 - b, -4.0, 4.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    }
}
