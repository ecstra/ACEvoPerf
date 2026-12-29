//! What more than one fix reads of the physics' controller, which its thread
//! goes by from step to step.

/// In the physics' controller, the end of the step under way, an `f64` in
/// milliseconds that goes by the same clock as a frame's.
pub const PHYSICS_STEP_END: usize = 0x190;

/// In the physics' controller, whether the physics may be paused and whether
/// it is, a `u8` each. It makes no step while both are set.
pub const PHYSICS_MAY_PAUSE: usize = 0xF4;
pub const PHYSICS_PAUSED: usize = 0x2E34;
