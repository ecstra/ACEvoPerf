//! Where the game's objects keep what more than one part of the mod reads,
//! the same on every version the mod knows, since 0.10.2's code reads them
//! through the same instructions as 0.10.1's.

// the platform object, which runs the world that is played

/// Where the platform object lies in the object the game's bar finds it from.
pub const PLATFORM_IN_CLIENT: usize = 0xB0;

// the renderer

/// In the renderer, the pointer to the streaming object.
pub const RENDERER_STREAMING: usize = 0x10;

/// Where a queue's holder keeps its two pointers to it. The second is the one
/// to use where it is not null.
pub const QUEUE_HOLDER: [usize; 2] = [0x00, 0x08];

// the streaming object

/// In the streaming object, the pointer to the texture tile pool, whose size
/// in tiles, tiles in use and peak follow from `+0x08`.
pub const STREAMING_TILE_POOL: usize = 0xD3C0;
pub const TILE_POOL_COUNTS: usize = 0x08;

/// In the streaming object, the tiles its loads still wait for.
pub const STREAMING_TILES_PENDING: usize = 0xD3C8;

/// In the streaming object, where the textures start in the game's whole
/// list of what shaders find textures in.
pub const STREAMING_ENTRIES: usize = 0xA9C8;

/// In the streaming object, the pointer to the renderer's frame counter,
/// which picks the list a freed slot waits in until its frame comes round.
pub const FRAME_COUNTER_POINTER: usize = 0xC0_D6A8;

// a streamed texture

/// In a streamed texture, its path, a `std::wstring`, its width and its
/// height, and its number counted from the first place of the game's whole
/// list, where the textures start at `STREAMING_ENTRIES`.
pub const TEXTURE_PATH: usize = 0x08;
pub const TEXTURE_SIZE: usize = 0x30;
pub const TEXTURE_NUMBER: usize = 0x88;

/// In a streamed texture, the start and the end of its levels, coarsest
/// first, `0x30` bytes each. In a level, the tiles it and all coarser ones
/// take together.
pub const TEXTURE_LEVELS: usize = 0x160;
pub const LEVEL_BYTES: usize = 0x30;

/// In a streamed texture, the finest level loaded, -1 before the first, and
/// the tiles it holds.
pub const TEXTURE_LEVEL: usize = 0x180;
pub const TEXTURE_TILES: usize = 0x188;

/// A streamed texture up to the last of the places above.
pub const TEXTURE_BYTES: usize = 0x18C;

// the texture streamer

/// The texture streamer lies this far before the mesh streamer's budget
/// block, both parts of one object. It starts with the pointer to the
/// streaming object. Read on 0.10.2, as all of its places below.
pub const MESH_BLOCK_AFTER_STREAMER: usize = 0x228;

/// In the texture streamer, the pointer to the loading threads' jobs, and in
/// those how many are unfinished. A pass that starts while any is only drops
/// textures and loads none.
pub const STREAMER_JOBS: usize = 0x08;
pub const JOBS_UNFINISHED: usize = 0x170;

/// In the texture streamer, 0 between two passes, 1 where one is due and 2
/// while one runs.
pub const STREAMER_STATE: usize = 0x20;

/// In the texture streamer, how many textures it looks after.
pub const STREAMER_TEXTURES: usize = 0x48;

/// In the texture streamer, six counts its last pass left. The pool's tiles,
/// the ones it keeps out of its share, what is left to share out, the levels
/// asked for, the ones granted and their tiles. Kept out are 1,024 tiles and
/// all that textures it does not look after hold.
pub const STREAMER_BUDGET: usize = 0x154;

/// In the texture streamer, the head of the tree with a record for every
/// texture it looks after, a `std::map`. In a record lie its two branches at
/// `+0x00` and `+0x10`, whether it is the head, the hash of the texture's
/// path, the texture and the class its best ask was ranked in. The head's
/// `+0x08` leads to the first record.
pub const STREAMER_RECORDS: usize = 0x40;
pub const RECORD_IS_HEAD: usize = 0x19;
pub const RECORD_KEY: usize = 0x20;
pub const RECORD_TEXTURE: usize = 0x28;
pub const RECORD_CLASS: usize = 0x5A;
pub const RECORD_BYTES: usize = 0x60;

/// In the texture streamer, the start and the end of the asks its last pass
/// granted, the highest rank first, 16 bytes each. The ones it turned down
/// follow behind the end. In an ask lie the texture's key, the rank at
/// `+0x08`, the tiles at `+0x0C` and the level at `+0x0E`.
pub const STREAMER_ASKS: usize = 0x50;

/// In the texture streamer, the pointer to what the card saw of each texture.
/// In that lie the frames after which a sight no longer counts, how many
/// textures it has room for, and three lists by a texture's number, the
/// detail wanted, the pixels that showed it and the frames since.
pub const STREAMER_FEEDBACK: usize = 0xD0;
pub const FEEDBACK_OLDEST: usize = 0x00;
pub const FEEDBACK_SIZE: usize = 0x10;
pub const FEEDBACK_DETAILS: usize = 0x40;
pub const FEEDBACK_PIXELS: usize = 0x58;
pub const FEEDBACK_AGES: usize = 0x70;

// the mesh streamer

/// In the mesh streamer's budget block, the budget in bytes the sizing
/// stores.
pub const MESH_BUDGET: usize = 0x98;

/// In the mesh streamer's budget block, how many models it looks after, then
/// the start and the end of the list its last pass made of them, 32 bytes
/// each, and the loads and the drops it began since the start, the drops that
/// wait for their two seconds and the loads the budget held back in that
/// pass. Read on 0.10.2, as the places in a model below.
pub const MODELS_TRACKED: usize = 0x28;
pub const MODELS_LIST: usize = 0x58;
pub const MODELS_LOADS: usize = 0xB0;
pub const MODELS_DROPS: usize = 0xB8;
pub const MODELS_DROPS_WAITING: usize = 0xC0;
pub const MODELS_HELD_BACK: usize = 0xC4;

/// In an entry of that list, the model, the step of its detail the last frame
/// asked for, counted from the coarsest, and its distance.
pub const LISTED_BYTES: usize = 0x20;
pub const LISTED_WANTED: usize = 0x10;
pub const LISTED_METRES: usize = 0x14;

/// In a streamed model, its path, a `std::wstring`, the pointer to the step
/// that is loaded, and the start and the end of its steps, 8 bytes each.
pub const MODEL_PATH: usize = 0x10;
pub const MODEL_LOADED: usize = 0x128;
pub const MODEL_STEPS: usize = 0x130;
pub const MODEL_STEP_BYTES: usize = 0x08;
pub const MODEL_BYTES: usize = 0x140;
