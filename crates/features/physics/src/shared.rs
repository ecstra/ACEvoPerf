//! What more than one fix reads of the physics' controller, which its thread
//! goes by from step to step.

/// In the physics' controller, the end of the step under way, an `f64` in
/// milliseconds that goes by the same clock as a frame's.
pub const PHYSICS_STEP_END: usize = 0x190;

/// In the physics' controller, whether the physics may be paused and whether
/// it is, a `u8` each. It makes no step while both are set.
pub const PHYSICS_MAY_PAUSE: usize = 0xF4;
pub const PHYSICS_PAUSED: usize = 0x2E34;

/// One traffic car of a server as the physics hands it to a frame, and in it
/// its place, how it is turned and its speed, all `f32`.
pub const SERVER_CAR_BYTES: usize = 0x3C;
pub const SERVER_CAR_PLACE: usize = 0x00;
pub const SERVER_CAR_TURNED: usize = 0x0C;
pub const SERVER_CAR_SPEED: usize = 0x1C;
