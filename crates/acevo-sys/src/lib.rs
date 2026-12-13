//! Raw bindings to Windows, DirectStorage and the game's own structures.
//!
//! Nothing here is safe to call on its own. `acevo-hook` is the only crate
//! that depends on this one, and it wraps every binding in a safe API.
