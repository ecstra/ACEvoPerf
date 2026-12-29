//! Places in the game's exe, by the build they were read from. Every
//! address is an RVA from the exe's base. Nothing here checks itself, so
//! `acevo-hook` checks the build stamp and the bytes before any use.

pub mod corner_shaders;
mod frame_calls;
pub mod ground_pieces;
pub mod load_threads;
pub mod pipelines;
pub mod texture_making;
pub mod world_pause;

/// The patch spots of one game build, each read from that build's exe.
pub struct Build {
    /// The build's name, as the exe writes it.
    pub name: &'static str,
    /// The exe's link time stamp.
    pub stamp: u32,

    /// In the texture tile pool's slot loop, the loading of the yield
    /// context and the call to the fiber yield through its thunk,
    /// `mov rax,[rbp+58h]`, `mov rcx,[rax+8]`, `call`.
    pub slot_wait_yield: usize,
    pub slot_wait_yield_bytes: [u8; 13],
    /// The thunk the call goes to, which jumps to the yield.
    pub yield_thunk: usize,

    /// The loop's head, which leaves the loop on a set cancel flag, with
    /// `SLOT_WAIT_FLAG_CHECK_BYTES` there.
    pub slot_wait_flag_check: usize,
    /// The loop's take from the pool, with `SLOT_WAIT_POOL_READ_BYTES` there.
    pub slot_wait_pool_read: usize,

    /// The renderer handing itself (`rcx`) and the mesh streamer's budget
    /// block (`r8`) to the pool sizing, `lea r8,[r15+13B8h]`,
    /// `lea rdx,[r15+1190h]`, `mov rcx,[r15+8]`, `call`.
    pub pool_sizing_handoff: usize,
    pub pool_sizing_handoff_bytes: [u8; 23],
    /// The thunk the call goes to, which jumps to the sizing.
    pub pool_sizing_thunk: usize,

    /// The game's `tile_pool_mb` setting, an `i32` the game reads when it
    /// makes the tile pool, 0 for its own sizing.
    pub tile_pool_mb_setting: usize,

    /// The remaking of the renderer, where it was read from this build.
    pub renderer_remake: Option<RendererRemake>,

    /// The making of the texture pool anew, where it was read from this build.
    pub pool_remake: Option<PoolRemake>,

    /// The handing over of the main view's culling shader, where it was read
    /// from this build.
    pub culling_shader: Option<ShaderHandover>,

    /// The three shaders that shade the corners, where they were read from
    /// this build.
    pub corner_shaders: Option<[corner_shaders::CornerShader; 3]>,

    /// The free roam world's ground, where it was read from this build.
    pub ground: Option<Ground>,

    /// Where the free roam ground loads its textures' finer levels.
    pub ground_loads: Option<GroundLoads>,

    /// Where the texture streamer sorts what its textures ask for.
    pub texture_order: Option<TextureOrder>,

    /// The asking for each tile's detail.
    pub ground_detail: Option<GroundDetail>,

    /// How the game records a drive and saves it as a replay.
    pub replays: Option<Replays>,

    /// The list shaders find textures in, where it was read from this build.
    pub texture_entries: Option<TextureEntries>,

    /// The materials of the free roam ground.
    pub ground_materials: Option<GroundMaterials>,

    /// The end of a frame, where its picture is finished.
    pub frame_end: Option<FrameEnd>,

    /// How the game makes, finds, fills and frees a model's vertex and index
    /// buffers.
    pub model_pieces: Option<ModelPieces>,

    /// Where the game steps its menus, and where it keeps their pictures.
    pub menu_pictures: Option<MenuPictures>,

    /// Where a world begins to load, and how the game empties its store of
    /// car pictures.
    pub car_pictures: Option<CarPictures>,

    /// The skeletons of models that bend.
    pub skeletons: Option<Skeletons>,

    /// Where the texture streamer asks whether a pass may load.
    pub texture_loads: Option<TextureLoads>,

    /// The lists of what a frame draws, and the buffers their places reach
    /// the card in.
    pub drawn_things: Option<DrawnThings>,

    /// Where the physics leaves its cars, and where a frame takes them.
    pub physics_steps: Option<PhysicsSteps>,

    /// Where a frame's time is read and where it gets its cars.
    pub frame_moment: Option<FrameMoment>,

    /// How the game sets its traffic on the ground.
    pub traffic_ground: Option<TrafficGround>,

    /// How the game gives back textures and buffers the card is done with.
    pub old_memory: Option<OldMemory>,

    /// How the game drops ground that is no longer near.
    pub old_ground: Option<OldGround>,

    /// How the physics deletes solid shapes it is done with.
    pub old_shapes: Option<OldShapes>,

    /// How a loading thread places a texture's tiles.
    pub tile_placing: Option<TilePlacing>,

    /// How the draws of a pass are recorded.
    pub pass_draws: Option<PassDraws>,

    /// How the lists of corners of the models are made.
    pub model_lists: Option<ModelLists>,

    /// The game's own switches for more than one view.
    pub view_switches: Option<ViewSwitches>,

    /// The threads the drawing is shared by.
    pub draw_threads: Option<DrawThreads>,

    /// How the physics' thread waits for its next step.
    pub physics_rest: Option<PhysicsRest>,

    /// The calls the game's own thread makes on its way through a frame,
    /// each where it stands and the thunk it goes to, or none.
    pub frame_calls: &'static [usize],

    /// How the game's threads run a job.
    pub jobs: Option<Jobs>,

    /// How the game plans the pictures in the car's mirrors.
    pub mirrors: Option<Mirrors>,

    /// How the game has its pipelines made.
    pub pipelines: Option<pipelines::Pipelines>,

    /// How the game stops the world and lets it go on.
    pub world_pause: Option<world_pause::WorldPause>,

    /// Where the game makes a texture from the description in its file.
    pub texture_making: Option<texture_making::TextureMaking>,

    /// Where the game gives back the threads it borrows for a load.
    pub load_threads: Option<load_threads::LoadThreads>,

    /// Where the game lays out the pieces of the free roam ground.
    pub ground_pieces: Option<ground_pieces::GroundPieces>,
}

/// Once a frame the game goes over the car's mirrors and asks its planner
/// how many of them get a new picture. The planner has a slot for them with
/// a number of times a second, which the game sets to 60 by the number of
/// mirrors in use.
pub struct Mirrors {
    /// The going over them, with all mirrors into `rcx` and the seconds
    /// since the last frame into `xmm1`, the car's matrix in `r15` and the
    /// view the frame is drawn from in `r13`, `vmovaps xmm1,xmm6`,
    /// `mov rcx,rdi`, `call`.
    pub round: CallSpot,
    /// The jump that stands at that call's thunk, and where it goes.
    pub round_thunk_bytes: [u8; 5],
    pub rounds: usize,
    pub rounds_bytes: [u8; 22],
    /// Before that, the taking of that view, `mov r13,r9`, of the car's
    /// matrix, `mov r15,r8`, of all mirrors, `mov rdi,rcx`, and of the
    /// seconds, `vmovaps xmm6,xmm1`.
    pub taking: usize,
    pub taking_bytes: [u8; 13],
    /// In there the asking, with the planner into `rcx`, the slot into `rdx`
    /// and the seconds into `xmm2`, `vmovaps xmm2,xmm6`, `call`,
    /// `mov ebp,eax`.
    pub plan: CallSpot,
    /// The jump that stands at that call's thunk, and the planner, up to its
    /// answer for one that plans nothing.
    pub plan_thunk_bytes: [u8; 5],
    pub planner: usize,
    pub planner_bytes: [u8; 43],
    /// Before the asking, the slot's place in the planner and its number,
    /// `lea rdx,[rax+30h]` and `vmovss [rdx],xmm0` at the end.
    pub slot: usize,
    pub slot_bytes: [u8; 44],
    /// Where the game itself works out the camera's place for a mirror. The
    /// view's matrix, `lea rdx,[r13+2Ch]`, the function that takes a place
    /// out of a matrix, `rdx` into `rcx`, and the adding of a shift that
    /// all mirrors hold, `vmovss xmm0,[rdi+0F8h]` and
    /// `vaddss xmm10,xmm0,[rax]` and so on.
    pub view: usize,
    pub view_bytes: [u8; 4],
    pub place: usize,
    pub place_bytes: [u8; 15],
    pub shift: usize,
    pub shift_bytes: [u8; 50],
    /// Where the going over the mirrors starts, `mov r8,[rdi+0B0h]` and
    /// `mov rcx,[rdi+0B8h]` with a number between them, and where it steps
    /// on, `add rbp,358h` behind two countings.
    pub list: usize,
    pub list_bytes: [u8; 24],
    pub step: usize,
    pub step_bytes: [u8; 11],
    /// Whether a mirror is in use, `cmp byte ptr [rbx+2F0h],0`, and the
    /// taking of its matrix on the car and of the car's own to put one
    /// behind the other, `lea r8,[rbx+260h]`, `mov rdx,r15`.
    pub in_use: usize,
    pub in_use_bytes: [u8; 7],
    pub on_car: usize,
    pub on_car_bytes: [u8; 10],
}

/// Each job of the game's groups of threads is a function object that one
/// loop runs, whatever the group.
pub struct Jobs {
    /// The running in that loop, with the object into `rcx`,
    /// `mov rcx,[rdx+38h]`, `lea rdx,[rsp+40h]`, `mov rax,[rcx]`,
    /// `call [rax+10h]`, `xor edx,edx`.
    pub run: usize,
    pub run_bytes: [u8; 17],
    /// Where in there the last two before the `xor` start, which one call
    /// takes the place of.
    pub call_at: usize,
    /// The thunk of the free roam ground's job, which its object holds right
    /// behind its table.
    pub ground: usize,
    /// The calls in the ground's function, as `frame_calls` has them.
    pub ground_calls: &'static [usize],
}

impl Jobs {
    /// The length of `mov rax,[rcx]` and `call [rax+10h]`.
    pub const CALL_LEN: usize = 6;
}

/// The game shares its work among three groups of threads, made at its start
/// and sized by a fixed rule. The frame loop asks the renderer for the one
/// that draws before it updates the world. While the game loads it starts
/// the groups anew at other sizes by one function.
pub struct DrawThreads {
    /// The loop's asking, with what holds the renderer into `rcx`. The group
    /// comes back in `rax`.
    pub ask: CallSpot,
    /// The jump that stands at that call's thunk, and the function, which
    /// adds the group's place in the renderer, `mov rax,[rcx+68h]`,
    /// `add rax,1020h`.
    pub ask_thunk_bytes: [u8; 5],
    pub ask_function: usize,
    pub ask_function_bytes: [u8; 11],
    /// Ends a group's threads and starts one for each entry of a list, with
    /// the group into `rcx` and the list into `rdx`.
    pub again: Thunk,
    /// In the starting, where the threads stand in the group and the list's
    /// length, `lea r13,[rcx+148h]`, `mov rbx,[rdx+8]`, `sub rbx,[rdx]`,
    /// `sar rbx,3`.
    pub threads: usize,
    pub threads_bytes: [u8; 18],
}

/// The physics has a thread of its own that goes round in a loop. It reads
/// the clock and goes round again while its next step is not due.
pub struct PhysicsRest {
    /// The top of the loop, with the controller in `rsi`, `vzeroupper`,
    /// `call`, `vmovaps xmm7,xmm0`, `xor ebp,ebp`,
    /// `vcomisd xmm0,[rsi+190h]`, `jbe` past the step.
    pub ask: CallSpot,
    /// The jump that stands at the clock's thunk, and the clock.
    pub clock_thunk_bytes: [u8; 5],
    pub clock: usize,
    pub clock_bytes: [u8; 22],
    /// The end of the loop, which goes on until the controller says that it
    /// is over, `cmp byte ptr [rsi+2E36h],0`, `je`.
    pub over: usize,
    pub over_bytes: [u8; 13],
}

/// One function records a stretch of a pass's draws into a command list, on
/// several threads at once, and three small ones of the renderer's hand the
/// models and the draws whose number the card worked out to the driver. All
/// four are reached through a thunk.
pub struct PassDraws {
    /// The recording of a stretch, with the renderer into `rcx`, the pass into
    /// `rdx`, its view into `r8`, the list into `r9` and eight values behind
    /// them.
    pub record: Thunk,
    /// In there, the taking of the pass's kind, `mov ecx,[rsi]`, and of the
    /// part of the picture it draws into, `vmovups xmm0,[rsi+..]`.
    pub kind: usize,
    pub kind_bytes: [u8; 2],
    pub picture: usize,
    pub picture_bytes: [u8; 8],
    /// The list into `rcx`, the holder of the command's signature into `rdx`,
    /// the buffer of commands into `r8`, how far into it into `r9`, and how
    /// many commands behind them.
    pub draw: Thunk,
    /// The list into `rcx` and the view of the indices into `rdx`.
    pub indices: Thunk,
    /// The list into `rcx` and into `rdx` the start and the end of pointers
    /// to the views of the vertices.
    pub vertices: Thunk,
    /// The way of a frame's lists to the card, with the holder of the queue
    /// into `rcx` and into `rdx` the start and the end of pointers to the
    /// lists.
    pub submit: Thunk,
    /// In there, the taking of a list and of the queue.
    pub submitted: usize,
    pub submitted_bytes: [u8; 7],
    pub queue: usize,
    pub queue_bytes: [u8; 14],
    /// In the recording, the taking of its ninth value, `mov rax,[rbp+..]`,
    /// `mov [rbp+78h],rax` and `mov r14,[rbp+78h]`.
    pub ninth: [(usize, &'static [u8]); 3],
    /// What it points to, the card's address of the frame's values and of the
    /// pass's, each `mov r8,[r14+..]`.
    pub values: [(usize, &'static [u8]); 2],
    /// What makes the card's address of a table.
    pub table: usize,
    pub table_bytes: [u8; 19],
    /// The buffer with the places of the things, `mov rcx,[rbx+..]`,
    /// `lea rdx,[rbp+78h]` and `mov rcx,[rcx+..]`, then the start of the
    /// function that makes the card's address of its table, the number of its
    /// entry, `mov r8d,[rcx+..]`, none where that is -1, and the heap,
    /// `mov rcx,[rcx+..]` and `add rcx,..`.
    pub things: usize,
    pub things_bytes: [u8; 15],
    pub things_table: usize,
    pub things_table_bytes: [u8; 21],
    /// Where a list is told which heap its tables lie in,
    /// `mov rax,[r15+..]`.
    pub heap: usize,
    pub heap_bytes: [u8; 4],
    /// All else the recording tells its list, the heaps, the targets, the
    /// viewports, the scissors, the root signature, a buffer of values, a
    /// table, the pipeline, the topology, a few constants, and the shading
    /// rate in two ways. Each takes the list into `rcx`, reads Direct3D's out
    /// of it and has no more than four values.
    pub states: [Thunk; 12],
    /// Whether the recording opens and closes its list by itself,
    /// `cmp byte ptr [rbp+..],0` of its eleventh value.
    pub opens: usize,
    pub opens_bytes: [u8; 7],
    /// In there, the taking of the view of the depth, `mov rcx,[rsi+..]`.
    pub depth: usize,
    pub depth_bytes: [u8; 4],
    /// Where a view is made, the taking of its texture, `mov r9,[rdi+..]`,
    /// and of Direct3D's own texture, `mov rdx,[rdi+..]`.
    pub view: usize,
    pub view_bytes: [u8; 4],
    pub texture: usize,
    pub texture_bytes: [u8; 4],
    /// Where a frame's passes are set up, the writing of the kind at the start
    /// of one, `mov [rbp+..],ebx`, and of the number of the view it draws,
    /// `mov [rbp+..],esi`.
    pub start: usize,
    pub start_bytes: [u8; 6],
    pub number: usize,
    pub number_bytes: [u8; 6],
    /// In the recording, whether the pass draws both eyes at once,
    /// `cmp byte ptr [rsi+..],0`.
    pub both_eyes: usize,
    pub both_eyes_bytes: [u8; 7],
    /// Where the recording looks a pipeline up by its key, the key in an entry
    /// of the table, `cmp rdi,[rax+..]`, and the pipeline behind it,
    /// `add rax,..`.
    pub key: usize,
    pub key_bytes: [u8; 4],
    pub keyed: usize,
    pub keyed_bytes: [u8; 4],
    /// Where a key gets the bit of a pipeline that draws a thing for each eye,
    /// `mov rax,..` and `or rdi,rax`.
    pub each_eye: usize,
    pub each_eye_bytes: [u8; 13],
    /// Where a pipeline is made from its key, the taking of how it cuts a leaf
    /// out, `mov eax,r8d`, `and eax,7` and `mov [rsp+68h],eax`, and of the
    /// kind of pass it is for, `mov rax,r15`, `shr rax,15h` and `and eax,7Fh`.
    pub cut: usize,
    pub cut_bytes: [u8; 10],
    pub pass_of: usize,
    pub pass_of_bytes: [u8; 10],
    /// In there, the first of the four kinds whose shader spreads the samples
    /// of a leaf by the number of its triangle, where the leaf is cut out by
    /// them, `cmp eax,7`, `jne`, `mov rcx,rbx`, `cmp dword ptr [rsp+68h],2`
    /// and `jne`.
    pub numbered: usize,
    pub numbered_bytes: [u8; 15],
    /// In there, the taking of the kind of program a pipeline's corners go
    /// through, `mov r12,r15`, `shr r12,0Dh` and `and r12d,7`, and for the
    /// kind that is a program of its own, the taking of its number in the
    /// game's table of them, `cmp r12d,7`, `jne`, `mov rcx,r15`,
    /// `shr rcx,10h` and `and ecx,1Fh`.
    pub corners: usize,
    pub corners_bytes: [u8; 11],
    pub program: usize,
    pub program_bytes: [u8; 16],
    /// In the recording, the table with a material's own values on its way
    /// into the list, `mov rax,[rsp+78h]`, the renderer, and
    /// `mov edx,[rax+..]`, the number the table has in the root signature.
    pub material: usize,
    pub material_bytes: [u8; 11],
    /// The drawing of one thing by the processor's own numbers, the list into
    /// `rcx`, then how many corners, how many times, the first number of the
    /// list, what is added to each and the first time.
    pub one: Thunk,
    /// In the recording, a thing's own values on their way into the list, the
    /// renderer in `r9` and `mov edx,[r9+..]`, the number they have in the
    /// root signature.
    pub own_values: usize,
    pub own_values_bytes: [u8; 7],
    /// Where a pipeline is made from its key, the three kinds of program for
    /// corners that are neither the plain one nor one of the table's, each
    /// `cmp r12d,..`, and then the plain one, for both eyes and for one,
    /// `test rcx,rcx` and `je`.
    pub kinds: [(usize, [u8; 4]); 3],
    pub plain: usize,
    pub plain_bytes: [u8; 5],
    pub pieces: PassPieces,
}

/// The game can draw the views of a headset or of three screens into a normal
/// window. Its command line does not pass the switches on, and the window
/// takes them over before the game first calls the mod. So a test build sets
/// them in the window, as a renderer is about to be made from it.
pub struct ViewSwitches {
    /// Where the window takes the three over, each `movzx eax,byte ptr
    /// [rip+..]` and `mov [rsi+..],al`.
    pub run: usize,
    pub bytes: &'static [u8],
    /// In the building of a renderer, `mov [rcx],rdx` and `mov rax,[rdx]`, the
    /// holder of the renderer and the app, which starts with the pointer to
    /// the window. Then the place of the renderer in its holder,
    /// `lea rdi,[rbx+..]`.
    pub window: usize,
    pub window_bytes: [u8; 6],
    pub holder: usize,
    pub holder_bytes: [u8; 4],
    /// Where the renderer works out its mode, whether the app wants one view
    /// alone, `cmp byte ptr [rax+..],0`, and the mode for the frame and in
    /// itself, `mov [r15+..],ebx` twice.
    pub alone: usize,
    pub alone_bytes: [u8; 7],
    pub mode: usize,
    pub mode_bytes: [u8; 14],
}

/// A pass of many draws is cut into two pieces or more, each with a list of
/// its own. One of fewer is recorded into the list its preparing is in.
pub struct PassPieces {
    /// From `mov edi,1`, the number of pieces, up to where it is taken,
    /// `mov [rbp-58h],edi`. `r14` holds the pass and `r13d` how many draws it
    /// has.
    pub run: usize,
    pub bytes: &'static [u8],
    /// In there, `cmp r13d,200h` and `jl` to the place for a pass that is not
    /// cut, which give way.
    pub asks_at: usize,
    pub asks_len: usize,
    pub uncut: usize,
    /// In there, where the number of pieces is taken.
    pub taken_at: usize,
    /// Where a renderer makes the lists that all passes of a frame are cut
    /// into, `cmp rcx,30h`, `mov edx,30h` and `cmp edi,30h`, each with where
    /// in it their number stands, a byte.
    pub lists: [(usize, &'static [u8], usize); 3],
}

/// A jump on the way to a function, and the function's first bytes.
pub struct Thunk {
    pub at: usize,
    pub jump: [u8; 5],
    pub function: usize,
    pub bytes: &'static [u8],
}

/// A texture that loads is given its places in the pool before its data
/// comes. One function of the game's hands them to the graphics driver, all
/// of one call at once.
pub struct TilePlacing {
    /// A loading thread's call, with the queue into `rcx`, the texture into
    /// `rdx`, the list of the pool's stretches into `r8`, the pool into `r9`
    /// and the list of the texture's regions behind them.
    pub load: CallSpot,
    /// The jump that stands at that call's thunk, and where it goes.
    pub thunk_bytes: [u8; 5],
    pub place: usize,
    pub place_bytes: [u8; 20],
    /// In there, how many tiles a stretch has, `mov eax,[rdi+..]`, and the
    /// way to the next, `add rdi,..`.
    pub stretch: usize,
    pub stretch_bytes: [u8; 3],
    pub next_stretch: usize,
    pub next_stretch_bytes: [u8; 4],
    /// What kind a stretch is, `mov eax,[rdi]`, and the kind for which the
    /// driver is told to leave as many tiles of the texture as they are,
    /// `cmp eax,2`, `jne`, `mov ebx,eax`.
    pub kind: usize,
    pub kind_bytes: [u8; 2],
    pub skipped: usize,
    pub skipped_bytes: [u8; 7],
    /// Where in a region its size starts, `lea rcx,[rax+..]`, whose first
    /// number is how many tiles it has, and the way to the next,
    /// `add rax,..`.
    pub region: usize,
    pub region_bytes: [u8; 4],
    pub next_region: usize,
    pub next_region_bytes: [u8; 4],
}

/// What the game lets go of stands in one of three lists. As a frame starts,
/// the list of three frames ago is emptied, all of it at once.
pub struct OldMemory {
    /// The two calls that empty a list, with the streaming object into `rcx`
    /// and the list into `rdx`, one as a frame starts and one that goes over
    /// all three lists before a graphics change.
    pub frame: CallSpot,
    pub all: CallSpot,
    /// In the emptying, the giving back of one texture or buffer, which goes
    /// into `rcx`, and right behind it the freeing of the game's own note of
    /// it, with its size into `edx`.
    pub give_back: CallSpot,
    pub free: CallSpot,
    /// The jump that stands at the first one's thunk, and where it goes. The
    /// first bytes there are not looked at, since the pieces of models change
    /// them. Further in, how many bytes of the card's it took,
    /// `mov rdi,[rbx+..]`.
    pub give_back_thunk_bytes: [u8; 5],
    pub given_back: usize,
    pub size: usize,
    pub size_bytes: [u8; 4],
}

/// Once a frame a job lays out the free roam ground, and drops each square
/// that is no longer near.
pub struct OldGround {
    /// The deleting of what a square holds, which goes into `rcx`, right
    /// after the square left the list of all.
    pub drop: CallSpot,
    /// The jump that stands at that call's thunk, and the function. It gives
    /// up the square's share of its file first, `mov rdi,[rcx+0A0h]`, and
    /// passes over a square with none.
    pub thunk_bytes: [u8; 5],
    pub delete: usize,
    pub delete_bytes: [u8; 76],
}

/// The physics takes a group of solid shapes out of its world and then
/// deletes them one by one, outside of its own lock.
pub struct OldShapes {
    /// The going over the group for the second time.
    pub group: usize,
    pub group_bytes: [u8; 40],
    /// Where in it the shape at `rcx` is deleted by its own first function,
    /// `mov rax,[rcx]`, `mov edx,1`, `call [rax]`.
    pub delete_at: usize,
    /// In the taking out, whether a shape is in the world at all,
    /// `cmp byte ptr [rcx+..],0`.
    pub in_world: usize,
    pub in_world_bytes: [u8; 4],
}

impl OldShapes {
    /// How many bytes the deleting takes.
    pub const DELETE_LEN: usize = 10;
}

/// Once a frame the game goes over its traffic. It sets each car within 50 m
/// of the camera on what a ray found below it, and asks for a new ray, which
/// the physics' thread answers. The answers are kept by a car's number and
/// stay as the car leaves the 50 m.
pub struct TrafficGround {
    /// The two calls that go over the traffic, of a server's and of the
    /// game's own, with the world into `rcx`, what goes on in it into `rdx`
    /// and the time that went by into `xmm2`.
    pub passes: [CallSpot; 2],
    /// A car farther off goes without, `test cl,cl`, `je`.
    pub near: usize,
    pub near_bytes: [u8; 8],
    /// The look up of a near car's answer, under the lock over them. The
    /// call makes the place in the list out of the car's number at `rcx`.
    pub look: CallSpot,
    /// The jump that stands at that call's thunk, and where it goes.
    pub number_thunk_bytes: [u8; 5],
    pub number: usize,
    pub number_bytes: [u8; 18],
    /// Where no answer has the number, the car stays on its own way.
    pub none: usize,
    pub none_bytes: [u8; 14],
    /// No ray is asked for beyond the 50 m, `cmp byte ptr [rsp+30h],0`, `je`.
    pub ask: usize,
    pub ask_bytes: [u8; 11],
    /// An answer is there, under the same lock. The call finds or makes its
    /// place in the list at `rcx`, with the car's number at `r8`.
    pub answer: CallSpot,
}

/// The moment a frame shows. The loop works out how long the last frame took
/// at its top, then waits for the card, and copies the physics' cars after
/// that, as the last whole step left them.
pub struct FrameMoment {
    /// The start of a frame, which waits, with the time the last one took
    /// into `xmm1` and the renderer into `rcx`, and right after it the
    /// reading of the clock, whose answer goes into `xmm6`.
    pub waited: CallSpot,
    /// The jump that stands at that reading's thunk, and where it goes.
    pub clock_thunk_bytes: [u8; 5],
    pub clock: usize,
    pub clock_bytes: [u8; 22],
    /// At the top, how long the last frame took, out of the clock onto the
    /// stack, as it is and in the world's time, and then a replay's own or
    /// the world's again.
    pub took: usize,
    pub took_bytes: [u8; 38],
    pub own: usize,
    pub own_bytes: [u8; 6],
    pub same: usize,
    pub same_bytes: [u8; 6],
    /// In the clock's reading, whether it evens the time out,
    /// `cmp byte ptr [rbx+..],0`.
    pub evened: usize,
    pub evened_bytes: [u8; 4],
    /// The copying of the cars, with the controller into `rcx`, the list
    /// they go to into `rdx`, the place for their time into `r8` and twelve
    /// more places behind.
    pub copy: CallSpot,
    /// In the physics' loop, how much of its time goes by in as much of the
    /// clock's, `vmovsd xmm1,[rsi+..]`, and how long a step is,
    /// `lea rbx,[rsi+..]`, `vmovss xmm6,[rbx]`.
    pub rate: usize,
    pub rate_bytes: [u8; 8],
    /// Where a step goes by, on the physics' own time and on the clock. Right
    /// before it the game sets the second to now where it is ten steps
    /// behind, unless a server runs the world.
    pub passes: usize,
    pub passes_bytes: [u8; 51],
    pub length: usize,
    pub length_bytes: [u8; 11],
    /// Whether the physics is paused, `cmp byte ptr [rcx+..],0`, whether it
    /// may be at all, and `add rcx,..`, where it says so.
    pub paused: usize,
    pub paused_bytes: [u8; 20],
    pub car: CarWrites,
}

/// The writing of one car, each the first number of what it writes.
pub struct CarWrites {
    /// Its body, `mov [rdi+..],ecx`, and in the same way its speed, its
    /// place once more and its turning.
    pub body: usize,
    pub body_bytes: [u8; 3],
    pub speed: usize,
    pub speed_bytes: [u8; 6],
    pub place: usize,
    pub place_bytes: [u8; 6],
    pub turning: usize,
    pub turning_bytes: [u8; 6],
    /// The place of the wheels, `lea r12,[rdi+..]`, the first of them,
    /// `mov [r12-8],ecx`, what it hangs on, `mov [r12-..],ecx`, and the way
    /// to the next, `add r12,40h`.
    pub wheels: usize,
    pub wheels_bytes: [u8; 7],
    pub wheel: usize,
    pub wheel_bytes: [u8; 5],
    pub hub: usize,
    pub hub_bytes: [u8; 8],
    pub next: usize,
    pub next_bytes: [u8; 4],
    /// Where the tyres touch the ground, `lea rax,[rdi+..]`, and the first of
    /// it, `mov [rdx-4],ecx`.
    pub ground: usize,
    pub ground_bytes: [u8; 7],
    pub ground_x: usize,
    pub ground_x_bytes: [u8; 3],
}

/// The physics has a thread of its own and makes steps of 3 ms. Each leaves
/// all cars in its controller, and a frame takes them from there as they are.
pub struct PhysicsSteps {
    /// The top of a frame, where the loop reads its clock, with the clock
    /// into `rcx`, and how long the last frame took out of it into `xmm2`.
    pub frame: CallSpot,
    /// The jump that stands at that call's thunk, and where it goes,
    /// `push rbx`, `sub rsp,..`, `vmovsd xmm0,[rcx+..]`.
    pub clock_thunk_bytes: [u8; 5],
    pub clock: usize,
    pub clock_bytes: [u8; 14],
    /// A frame takes the cars. It locks them first, with the lock in the
    /// controller into `rcx`, and goes on where the answer is none.
    pub ask: CallSpot,
    /// It takes the time of their step as well, `mov rax,[rbx+..]`,
    /// `mov [rsi],rax`.
    pub copy: usize,
    pub copy_bytes: [u8; 10],
    /// The end of a step under the same lock, all cars written, with the
    /// physics into `rcx` and the cars in the controller into `rdx`.
    pub step: CallSpot,
    /// The step's end as the time of the cars, `mov rax,[r13+..]`,
    /// `mov [r13+..],rax`, and the physics' own time of the step,
    /// `vmovsd xmm2,[r13+..]`.
    pub end: usize,
    pub end_bytes: [u8; 14],
    pub time: usize,
    pub time_bytes: [u8; 9],
    /// In the writing of the cars, the bytes of one, `imul rbx,r9,..`.
    pub car: usize,
    pub car_bytes: [u8; 7],
}

/// How the places of what a frame draws reach the card. Things drawn one by
/// one stand in lists, houses and plants are instances on the card.
pub struct DrawnThings {
    /// The thunk to the taking of room for a finished list, with the list
    /// into `rdx`, the jump that stands there, and where it goes.
    pub list_thunk: usize,
    pub list_thunk_bytes: [u8; 5],
    pub list: usize,
    pub list_bytes: [u8; 28],
    /// In the writing of one thing, its step to the next, `imul r15,rax,..`,
    /// its mesh, `mov rax,[r15+rsi+..]`, its detail step,
    /// `mov eax,[r15+rdx+..]`, and the number of its place with the step to
    /// the next place, `movsxd rax,[r15+rax+..]`, `imul rcx,rax,..`.
    pub step: usize,
    pub step_bytes: [u8; 4],
    pub mesh: usize,
    pub mesh_bytes: [u8; 5],
    pub detail: usize,
    pub detail_bytes: [u8; 5],
    pub place: usize,
    pub place_bytes: [u8; 11],
    /// The list's places, `mov rdx,[rax+..]`, and a place's way to the one
    /// of the last frame, `add rdx,..`.
    pub places: usize,
    pub places_bytes: [u8; 4],
    pub last: usize,
    pub last_bytes: [u8; 4],
    /// The start of a frame's hand over to the emptying of the oldest upload
    /// buffer, the streaming object out of the renderer into `rcx`.
    pub empty: CallSpot,
    /// In the emptying, the count of frames, `mov rcx,[rdi+..]`, and the
    /// buffer it picks, `mov rcx,[rdi+rcx*8+..]`, `add rcx,..`.
    pub count: usize,
    pub count_bytes: [u8; 7],
    pub buffer: usize,
    pub buffer_bytes: [u8; 12],
    /// The reading of how much of a buffer is taken, `sub rsp,28h`,
    /// `add rcx,..`.
    pub taken: usize,
    pub taken_bytes: [u8; 8],
    /// The two writes of a thing's instances, with where they lie on the card
    /// at `rdx`, the instances in `r8`, their bytes in `r9` and the bytes
    /// before them on the stack.
    pub instances: [CallSpot; 2],
}

/// The texture streamer's question, as a pass comes due, how many loads are
/// open. Unless there are none the pass only drops textures.
pub struct TextureLoads {
    /// The question, asked where the streamer's state is 1, with the pointer
    /// at `layout::STREAMER_JOBS` in `rcx`, and `sete bl` for the answer.
    pub ask: CallSpot,
    /// The jump that stands at the call's thunk.
    pub thunk_bytes: [u8; 5],
    /// Where it goes, the reading of `layout::JOBS_UNFINISHED`.
    pub count: usize,
    pub count_bytes: [u8; 24],
    /// The instruction that sets `layout::STREAMER_EVERY` as the streamer is
    /// made, and what to.
    pub set: usize,
    pub set_bytes: [u8; 10],
    pub every: u32,
    /// The two places that read it, as a pass ends and as one is called off,
    /// each up to where it becomes nanoseconds.
    pub reads: [(usize, &'static [u8]); 2],
    /// The instruction that sets `layout::STREAMER_KEEP` as the streamer is
    /// made, and what to, and where a pass reads it, up to where a time below
    /// none becomes none.
    pub keep_set: usize,
    pub keep_set_bytes: [u8; 10],
    pub keep: u32,
    pub keep_read: (usize, &'static [u8]),
}

/// The start of every load of a world and the game's own emptying of the
/// store it keeps the car selection's pictures in. The object both belong to
/// is the one that holds the platform object, called the client here.
pub struct CarPictures {
    /// The first call of the load, with the platform object into `rcx`,
    /// `PLATFORM_IN_CLIENT` into the client, and what is to be loaded into
    /// `r8`.
    pub load: CallSpot,
    /// The thunk to the emptying, which takes the client in `rcx`, and the
    /// jump that stands there.
    pub empty: usize,
    pub empty_bytes: [u8; 5],
    /// The emptying, which finds the menu's object by the two steps below
    /// and calls an entry of its table, `sub rsp,28h`, `call`,
    /// `mov rcx,[rax]`, `mov rdx,[rcx+..]`, `mov rcx,rax`, `add rsp,28h`,
    /// `jmp rdx`.
    pub code: usize,
    pub code_bytes: [u8; 29],
    /// The two steps, `mov rcx,[rcx+..]`, `jmp` and `mov rax,[rcx+..]`,
    /// `ret`.
    pub parts: usize,
    pub parts_bytes: [u8; 12],
    pub menu: usize,
    pub menu_bytes: [u8; 8],
    /// The table of the menu's object.
    pub table: usize,
    /// The entry the table has for it, `mov rcx,[rcx+..]`, `jmp`, and where
    /// that goes, `mov rcx,[rcx]`, `jmp`, the step to the interface object.
    pub entry: usize,
    pub entry_bytes: [u8; 12],
    pub interface: usize,
    pub interface_bytes: [u8; 8],
    /// Setting the count of the emptied store to none, `mov [rsi+..],rdi`.
    pub count: usize,
    pub count_bytes: [u8; 7],
    /// Where the menu's engine says that a page has loaded. The game keeps
    /// the page's address, with its bytes into `rdx` and how many into `r8`,
    /// and then looks for the driving screen's name in it, nine bytes into
    /// `r9` and the name into `r8`. A helper of the game's runs it.
    pub page: CallSpot,
    pub name: usize,
    pub name_bytes: [u8; 16],
    /// In the game's main loop, a call it makes in each frame, with the
    /// client into `rcx`.
    pub frame: CallSpot,
    /// Where the menu says which of its pages it shows, with the state it
    /// tells in `rdx`, `mov rcx,[rcx+..]` for the one the game keeps and a
    /// jump to its copying, and the thunk that jump goes to.
    pub state: usize,
    pub state_bytes: [u8; 12],
    pub state_thunk: usize,
    /// The first name in such a state, the page's, and its length,
    /// `mov rcx,[rcx+..]` and `mov rdx,[rcx+10h]`.
    pub menu_name: usize,
    pub menu_name_bytes: [u8; 11],
    /// Where the game loads the pictures of all car models, one after the
    /// other, with the client into `rcx` and what is to be loaded into `rdx`.
    pub picture: CallSpot,
}

impl CarPictures {
    /// Where in `state_bytes` the jump stands.
    pub const STATE_JUMP: usize = 7;
}

/// A run of the game's code of which a few instructions, whole ones, give
/// way to a call.
pub struct CodeSpot {
    /// Where the run of bytes starts.
    pub run: usize,
    pub bytes: &'static [u8],
    /// Where the instructions start in the run, and how many bytes they are.
    pub at: usize,
    pub len: usize,
}

/// The two buffers with the bones of a model that bends, one for each of
/// two frames, and the three functions they go through.
pub struct Skeletons {
    /// Asking for one, with the bytes of a bone into `r9` and how many bones
    /// there is room for into `r8`.
    pub ask: CallSpot,
    /// Before that, its kind, `mov dword ptr [rbp-..],kind`.
    pub kind: usize,
    pub kind_bytes: [u8; 7],
    /// The making of a buffer the card may write to, for this and others of
    /// its sort, with the flags and the heap's type onto the stack.
    pub make: CallSpot,
    /// Filling a view for reading, with the card's holder in `rbx`, the
    /// buffer's object in `rdi` and the bytes of an element in `eax`, up to
    /// `mov rcx,[rbx+18h]`, `mov [rsp+3Ch],eax`.
    pub read_view: CodeSpot,
    /// Filling a view for writing, with the buffer's object in `rdi`, up to
    /// `mov eax,[rsp+0A0h]`, `mov [rsp+44h],eax`.
    pub write_view: CodeSpot,
    /// Copying into a buffer, with its object in `r11`, up to
    /// `mov r8,[rsp+60h]`, where in it the copy goes.
    pub copy: CodeSpot,
}

/// The step of the menus, the HUD and the car's displays once a frame, and
/// the reads that name where their pictures are kept.
pub struct MenuPictures {
    /// The three calls of the step, each with the interface object into
    /// `rcx`. Which of them runs depends on how the frame was started.
    pub steps: [CallSpot; 3],
    /// Putting the resource handler into the interface object,
    /// `mov [rbx+..],rax`.
    pub handler: usize,
    pub handler_bytes: [u8; 7],
    /// Taking the engine out of the interface object, `mov rcx,[rbp+..]`.
    pub engine: usize,
    pub engine_bytes: [u8; 7],
    /// In the handler, taking the two lists of pictures that still load,
    /// `mov rax,[r12+..]`.
    pub waiting: [usize; 2],
    pub waiting_bytes: [[u8; 8]; 2],
    /// Counting a picture handed to the engine, `inc qword ptr [r12+..]`.
    pub handed: usize,
    pub handed_bytes: [u8; 8],
}

/// How the game handles the vertex and index buffers of its models. Each is
/// a buffer of the card's own behind an object of `BUFFER_BYTES`.
pub struct ModelPieces {
    /// The calls that make a vertex and an index buffer whose data is at
    /// hand. `rcx` has the renderer's memory, `rdx` the bytes, `r8d` the
    /// state and `r9d` the kind. The stack has the pointer to the heap's
    /// type, then the flags and two numbers that are zero.
    pub make: [CallSpot; 2],
    /// Right after each, whether what is in `r15` has a list of commands to
    /// fill the buffer through. Without one a load of its own fills it.
    pub filling: [usize; 2],
    pub filling_bytes: [u8; 4],

    /// The function that answers a buffer's address on the card, whole.
    pub address: usize,
    pub address_bytes: [u8; 11],

    /// The function that frees what an object holds, as it starts. The
    /// objects of deleted models wait three frames before it is called.
    pub free: usize,
    pub free_bytes: [u8; 28],
    /// Its first instruction, whole.
    pub free_first: usize,

    /// The two places where a load is told where in the buffer it goes, with
    /// the object in `rax`'s place in the load, which `rbx` and `r14` hold.
    pub fill: [usize; 2],
    pub fill_bytes: [[u8; 10]; 2],
    /// Where each of them took the card's buffer out of the object before.
    pub filled: [usize; 2],
    pub filled_bytes: [[u8; 8]; 2],

    /// The making of an object's memory, and how it is given back.
    pub new: CallSpot,
    pub delete: usize,
    pub delete_bytes: [u8; 18],
    /// The thunk that jump goes to.
    pub delete_thunk: usize,
}

/// How the game makes the list that names the corners of a model's triangles,
/// for each level of its detail, and lets go of it. The game keeps a holder
/// for each list, and the corners stay in its memory while it is made.
pub struct ModelLists {
    /// The making of a list with numbers of 16 bits and of one with 32. The
    /// holder goes into `rcx`, the renderer's memory into `rdx`, what loads it
    /// into `r8`, the numbers into `r9`, and behind them their bytes, a zero
    /// for 16 bits or a one, and the name. The level is in `rsi`.
    pub make: [CallSpot; 2],
    /// The function that makes it, and in there the writing of the bytes into
    /// the holder and the making of the view a draw is handed.
    pub made: Thunk,
    pub bytes: usize,
    pub bytes_bytes: [u8; 3],
    pub view: usize,
    pub view_bytes: [u8; 4],
    /// The start of the function that fills the view, with it in `rcx`, the
    /// card's address in `rdx` and the bytes in `r8d`.
    pub fill: usize,
    pub fill_bytes: [u8; 23],
    /// The letting go, with the holder in `rcx`.
    pub gone: Thunk,

    /// The function that answers where a level's corners are, which is
    /// another level or itself.
    pub source: usize,
    pub source_bytes: [u8; 18],
    /// Whether a level has the corners with bones, `cmp byte ptr [rsi+..],0`.
    pub bones: usize,
    pub bones_bytes: [u8; 7],
    /// The end and the start of the corners without bones, the ones with, and
    /// the outlines a shadow is drawn by, `mov rax,[r15+..]` and
    /// `cmp [r15+..],rax` each.
    pub corners: [(usize, [u8; 14]); 3],
    /// How long one of each is, `add rdi,..`, `imul rcx,r13,..` and
    /// `shl rax,..`.
    pub steps: [(usize, [u8; 4]); 3],

    /// Where a level is given the holder of its corners on the card, those
    /// without bones and those with, `mov rdi,[rsi+..]`, `mov [rsi+..],rax`.
    pub on_card: [(usize, [u8; 14]); 2],
    /// Where the view a draw is handed is made in there, `lea rcx,[r14+..]`,
    /// and the function that fills it, with the card's address in `rdx`.
    pub corners_view: usize,
    pub corners_view_bytes: [u8; 4],
    pub corners_fill: usize,
    pub corners_fill_bytes: [u8; 15],
}

/// The list of textures and buffers a shader finds by their number. As its
/// renderer starts the game fills it with empty entries, in a copy of its own
/// first and from there in the list the card reads. When a texture is deleted
/// its number is given back and its entry left standing.
pub struct TextureEntries {
    /// Giving one number back, with `layout::STREAMING_ENTRIES` of the
    /// streaming object into `rcx` and the number into `rdx`.
    pub give_back: CallSpot,
    /// Writing one empty entry into the game's copy as the renderer starts,
    /// with the copy into `rcx`, the card into `rdx`, the number into `r8d`
    /// and `EMPTY_ENTRY_KIND` into `r9d`.
    pub empty: CallSpot,
    /// Handing entries on to the card, with the streaming object into `rcx`,
    /// the first number into `edx` and how many into `r8d`.
    pub hand_on: CallSpot,
}

/// The kind of thing an empty entry stands for, `D3D12_SRV_DIMENSION_TEXTURE2D`.
pub const EMPTY_ENTRY_KIND: u32 = 4;

/// Where the game works with the values of the ground's materials.
pub struct GroundMaterials {
    /// The setting of the ground's own values, once a frame, with the values
    /// object into `rcx` and `layout::GROUND_VALUES` of the ground into `rdx`.
    pub set: CallSpot,
    /// Reading the start and the end of the ground's list of materials,
    /// `mov rcx,[r12+..]`, `mov rax,[r12+..]`.
    pub list: usize,
    pub list_bytes: [u8; 16],
    /// The look for a material's values by their place in the shader, from
    /// `mov rax,[rcx+..]`, `mov r8,[rcx+..]` to `cmp [rcx+..],edx`.
    pub find: usize,
    pub find_bytes: [u8; 22],
    /// Handing a material's values on to the card, with the place on the card
    /// into `rdx`, the values into `r8` and their length into `r9`.
    pub upload: CallSpot,
}

/// The step the game's platform object takes once a frame, in which it also
/// writes a replay it was asked for, and the asking.
pub struct Replays {
    /// The step, with the platform object in `rcx` and the frame in `rdx`.
    pub step: CallSpot,
    /// The thunk to the asking, which takes the platform object in `rcx` and
    /// a string in `rdx`, empty for a name the game makes up itself, and the
    /// jump that stands there.
    pub save: usize,
    pub save_bytes: [u8; 5],
    /// In the asking, the look at `layout::PLATFORM_SAVE_ASKED` and its
    /// setting, `cmp byte ptr [rcx+..],0`, `jne`, `mov byte ptr [rcx+..],1`.
    pub asking: usize,
    pub asking_bytes: [u8; 20],
    /// Where the game works out how long a recording is, from its
    /// `layout::PLATFORM_WORLD` on, `mov rax,[rdi+..]`, `mov rcx,[rax+..]`,
    /// `vmovsd xmm0,[rcx+..]`, `vsubsd xmm2,xmm0,[rcx+..]`.
    pub length: usize,
    pub length_bytes: [u8; 27],
    /// The entry in the free roam mode's table of functions that says whether
    /// the mode is recorded. It goes to `no`, and that of a mode which says
    /// nothing of its own goes to `yes`.
    pub free_roam_answer: usize,
    pub no: Answer,
    pub yes: Answer,
    /// The thunk to the jump to a moment of a replay, which takes the replay
    /// in `rcx` and the seconds from its start in `xmm1`, and the jump that
    /// stands there.
    pub jump: usize,
    pub jump_bytes: [u8; 5],
    /// Where the game's bar looks for the replay before it jumps, with the
    /// platform object `PLATFORM_IN_CLIENT` into what `r14` holds,
    /// `mov rcx,[r14+..]`, `test rcx,rcx`, `je`, `cmp byte ptr [rcx+..],0`,
    /// `je`.
    pub bar: usize,
    pub bar_bytes: [u8; 21],
    /// Where the jump sets the moment, `vmovsd xmm4,[rdi+..]`, the start,
    /// `vcvtss2sd xmm0,xmm6,xmm6`, `vaddsd xmm0,xmm0,[rdi+..]`, the offset,
    /// `vaddsd xmm1,xmm0,xmm4`, `vmovsd [rdi+..],xmm1`.
    pub moment: usize,
    pub moment_bytes: [u8; 32],
    /// Where the playing sees that it is over, `vcomisd xmm2,[rcx+..]`.
    pub over: usize,
    pub over_bytes: [u8; 8],
    /// The thunk to the setting of a replay's pace, which takes the replay in
    /// `rcx`, the pace in `xmm1`, 1 for its own and 0 to stand still, and in
    /// `r8b` whether to go back to the pace before, and the jump that stands
    /// there.
    pub pace: usize,
    pub pace_bytes: [u8; 5],
    /// Where the setting asks for the last of those and else notes the pace,
    /// from `test r8b,r8b`, `je` to `mov al,1`, `ret`.
    pub pacing: usize,
    pub pacing_bytes: [u8; 55],
    /// Where the playing moves on by the frame's seconds in `xmm2` at its
    /// pace, `vmulss xmm5,xmm2,[rcx+..]`, `vmovsd xmm0,[rcx+..]`.
    pub walk: usize,
    pub walk_bytes: [u8; 16],
    /// Where the step looks for the frame's seconds, `mov rdx,[rdi]` with the
    /// frame in `rdi`, some moves of other things and `mov rdx,[rdx+..]`.
    pub frame: usize,
    pub frame_bytes: [u8; 25],
    /// Where those seconds go to the playing, `vmovss xmm2,[r13]`,
    /// `lea rdx,[rbp-40h]`, `mov rcx,[r12+..]`.
    pub seconds: usize,
    pub seconds_bytes: [u8; 18],
    /// Where the game notes how long the frame took and right behind it the
    /// same by its own measure of time, `vmovss [rsp+..],xmm2`,
    /// `vcvtss2sd xmm0,xmm2,xmm2`, `vmulsd xmm1,xmm0,[r14+..]`,
    /// `vcvtsd2ss xmm3,xmm1,xmm1`, `vmovss [rsp+..],xmm3`.
    pub lengths: usize,
    pub lengths_bytes: [u8; 29],
    /// Where a replay that plays makes a third of the first one and its pace,
    /// `vmulss xmm0,xmm2,[rax+..]`, `vmovss [rsp+..],xmm0`.
    pub replay_length: usize,
    pub replay_length_bytes: [u8; 14],
    /// Where the pointer to the first of the three goes into what every part
    /// of the frame gets, `lea rax,[rsp+..]`, `mov [rbp+..],rax`.
    pub handed_lengths: usize,
    pub handed_lengths_bytes: [u8; 9],
    /// Where the game finds the scene to draw from what holds the platform
    /// object `PLATFORM_IN_CLIENT` into it, `mov rdi,[r14+..]`.
    pub scene: usize,
    pub scene_bytes: [u8; 7],
    /// Where the scene finds its camera's place, `mov rdx,[r14+..]`,
    /// `add rdx,..`.
    pub camera: usize,
    pub camera_bytes: [u8; 11],
}

/// Where the game ends a frame. Every list of the frame is on its way to the
/// card by then, the picture is finished, and Windows gets it next.
pub struct FrameEnd {
    /// The last call before the picture is handed on, with the renderer into
    /// `rcx`, then `vmovaps xmm2,xmm6`, `mov edx,ebx` and
    /// `mov rcx,[rsi+..]`, the swap chain's holder out of the renderer.
    pub done: CallSpot,
    /// Taking the queue's holder out of the renderer, `mov rcx,[rsi+..]`.
    pub queue: usize,
    pub queue_bytes: [u8; 7],
    /// Taking the queue out of its holder, the second of its two pointers and
    /// the first where that is null, `mov rcx,[rcx+..]`, `test rcx,rcx`,
    /// `jne`, `mov rcx,[rbx]`.
    pub queue_of: usize,
    pub queue_of_bytes: [u8; 12],
    /// Taking the swap chain out of its holder the same way and asking it for
    /// its current picture's number, `mov rcx,[rcx+..]`, `test rcx,rcx`,
    /// `jne`, `mov rcx,[rax+..]`, `mov rax,[rcx]`, `jmp [rax+..]`.
    pub chain_of: usize,
    pub chain_of_bytes: [u8; 23],
}

/// Where the platform object lies in the object the game's bar finds it from.
pub const PLATFORM_IN_CLIENT: usize = 0xB0;

/// What the game looks for in a page's address to tell the driving screen.
pub const DRIVING_PAGE: &[u8] = b"/hud.html";

/// The name of the menu's page with the map of free roam.
pub const MAP_PAGE: [u8; 12] = *b"freeroam-map";

/// A function of the game's that only answers yes or no.
pub struct Answer {
    /// The thunk to it and the jump that stands there.
    pub thunk: usize,
    pub thunk_bytes: [u8; 5],
    pub code: usize,
    pub code_bytes: [u8; 3],
}

/// The loads of the ground's textures, which start with no look at the
/// texture tile pool, and what the texture streamer keeps free of it.
pub struct GroundLoads {
    /// The calls that load a square's heights and its picture. Each takes
    /// the texture, a place for its answer, the loading threads and the level.
    pub loads: [CallSpot; 2],
    /// Where a pass of the streamer takes its margin of 1,024 tiles, with
    /// the streaming object in `rbx` and only `edx` still in use of the
    /// registers a call may change.
    pub margin: usize,
    pub margin_bytes: &'static [u8],
    /// The five bytes among them that load the margin into `ecx`.
    pub margin_load_at: usize,
}

/// Where a pass of the texture streamer sorts what its textures ask for,
/// before it counts its room and grants them from the first on.
pub struct TextureOrder {
    /// The call that sorts the asks. It takes their start, their end, their
    /// count and the rule to sort by, with the streamer in `r13`. The asks of
    /// one texture and level are down to one by then.
    pub sort: CallSpot,
    /// The thunk of that rule, which has the higher rank first and of equal
    /// ranks the coarser level.
    pub rule: usize,
    pub rule_bytes: [u8; 5],
    /// The rule itself, and how it starts.
    pub before: usize,
    pub before_bytes: [u8; 12],

    /// Where the pass has counted its room, in `edi`. It keeps that in its
    /// frame, which its loads are held against later, and notes it in the
    /// streamer. Then it takes each ask it grants off `edi`. No register a
    /// call may change is in use there.
    pub room: usize,
    pub room_bytes: &'static [u8],
    /// The seven bytes among them that note it in the streamer.
    pub room_note_at: usize,
}

/// Where the game asks for each tile of the ground whether its detail is
/// loaded, and how it gets from a texture to the card's own.
pub struct GroundDetail {
    /// The asking, with the heights of the tile's square into `rcx`. The
    /// answer is the finest level loaded, in `eax`.
    pub ask: CallSpot,
    /// Storing the tile's place among those of its level a few steps before,
    /// `mov [rbp+..],r15d`, `mov eax,[rbp-70h]`, `mov [rbp+..],eax`, so its x
    /// is in `r15d` and its z in `[rbp-70h]` at the asking too.
    pub place: usize,
    pub place_bytes: [u8; 16],
    /// Turning the tile's level into the one the asking has to reach,
    /// `mov ecx,r14d`, `not ecx`, `add eax,ecx`, so it is in `r14d`.
    pub level: usize,
    pub level_bytes: [u8; 7],
    /// Taking a texture's memory out of it, `mov rax,[r13+60h]`,
    /// `mov [rbp],rax`.
    pub memory: usize,
    pub memory_bytes: [u8; 8],
    /// Taking the card's texture out of that for the call that maps its
    /// blocks, `mov rdx,[rbp+67h]`, `mov rdx,[rdx+10h]`, `call r10`.
    pub card_texture: usize,
    pub card_texture_bytes: [u8; 11],
}

/// Where the game places the ground's tiles and decides how they are culled.
pub struct Ground {
    /// The handing over of the lists of tiles, made once a frame. The builder
    /// is in `rcx`, one in `xmm1`, and on the stack from `[rsp+20h]` lie the
    /// tiles' count, their places, and a pointer each to the rotations, the
    /// scales, a list left out, and the marks, 16 bits a tile with its detail
    /// level in the low eight.
    pub hand_over: CallSpot,
    /// `cmp dword ptr [rdi+30h],5`, `je`, which keeps the ground out of the
    /// test for hidden things.
    pub exemption: usize,
    pub exemption_bytes: [u8; 6],
    /// `mov r8d,1000`, the height of the box every tile is given, in metres
    /// for a scale of one.
    pub box_height: usize,
    pub box_height_bytes: [u8; 6],
}

/// Where the game hands one of its compiled shaders over to be made into a
/// pipeline, each time it builds its renderer.
pub struct ShaderHandover {
    /// Loading the shader's length into `r8` and its place into `rdx`, and
    /// the call that notes both in the pipeline's description at `rcx`.
    pub take: CallSpot,
    /// The shader's place in the exe.
    pub shader: usize,
    /// How the shader starts, its signature, digest, version and length, so
    /// a changed shader is seen.
    pub shader_start: [u8; 28],
}

/// A call in the exe, with the bytes that set up its arguments.
pub struct CallSpot {
    /// Where the run of bytes starts.
    pub run: usize,
    pub bytes: &'static [u8],
    /// Where the call starts in the run.
    pub call_at: usize,
    /// The thunk the call goes to.
    pub thunk: usize,
}

/// How the game makes its renderer, at startup and again on every graphics
/// change. It empties the queue of memory to free, destroys the old
/// renderer where there is one, and builds the new one, which sizes the
/// texture pool and the mesh budget last.
pub struct RendererRemake {
    /// Building the renderer in the memory at `rcx`, from the object at
    /// `rdx` that `layout::RENDERER_STREAMING` starts from and the settings
    /// at `r8`.
    pub build: CallSpot,
    /// The two reads of the remainder for the streaming object (`rcx`), the
    /// mesh budget's and the texture pool's. Each answers in MB, -1 where
    /// the budget could not be asked for.
    pub remainder: [CallSpot; 2],
    /// The megabytes the remainder leaves out for the world, an `i32`.
    pub world_reserve_mb: usize,
}

/// How the game makes its texture pool anew, at a sizing that comes to
/// another size. Every texture has let go of its tiles by then and the card
/// is done with them all, and right after it each is loaded again.
pub struct PoolRemake {
    /// The call that makes the new pool, with the streaming object in `rcx`
    /// and the size in MB in `rdx`. It makes the new memory first and frees
    /// the old after, so for that moment the card holds both.
    pub make: CallSpot,
    /// Where it takes the old memory's object from
    /// `layout::STREAMING_TILES_HEAP` to free it, with the new one's put
    /// there.
    pub old: usize,
    pub old_bytes: [u8; 14],
    /// Where the memory in that object is let go of, at
    /// `layout::HEAP_MEMORY`.
    pub memory: usize,
    pub memory_bytes: [u8; 10],
}

/// Where the call starts in the slot wait's yield run.
pub const SLOT_WAIT_YIELD_CALL_AT: usize = 8;
/// `movzx ecx,byte ptr [rdi]`, `nop`, `test cl,cl`, `jne`.
pub const SLOT_WAIT_FLAG_CHECK_BYTES: [u8; 8] = [0x0F, 0xB6, 0x0F, 0x90, 0x84, 0xC9, 0x0F, 0x85];
/// `mov r12,[rbp+68h]`, `mov r13,[rbp+60h]` and a no-op of seven bytes, right
/// before the flag check. From there on `r12` holds the address of the
/// waiting texture's `TEXTURE_TILES`.
pub const SLOT_WAIT_TEXTURE_BYTES: [u8; 15] = [
    0x4C, 0x8B, 0x65, 0x68, 0x4C, 0x8B, 0x6D, 0x60, 0x0F, 0x1F, 0x80, 0x00, 0x00, 0x00, 0x00,
];
/// `mov rcx,[r14+0D3C0h]`, which shows `r14` holds the streaming object.
pub const SLOT_WAIT_POOL_READ_BYTES: [u8; 7] = [0x49, 0x8B, 0x8E, 0xC0, 0xD3, 0x00, 0x00];
/// Where the call starts in the pool sizing handoff.
pub const POOL_SIZING_CALL_AT: usize = 18;

/// 0.10.1+release.112, its slot loop at RVA `0x1E82A10`, the yield at
/// `0x2A78B10` and the pool sizing at `0x1ED5E50`.
pub const V0_10_1: Build = Build {
    name: "0.10.1+release.112",
    stamp: 0x6B1B_DFE2,
    slot_wait_yield: 0x1E8_2BC5,
    slot_wait_yield_bytes: [
        0x48, 0x8B, 0x45, 0x58, 0x48, 0x8B, 0x48, 0x08, 0xE8, 0x64, 0xD7, 0x2F, 0xFE,
    ],
    yield_thunk: 0x18_0336,
    slot_wait_flag_check: 0x1E8_2B50,
    slot_wait_pool_read: 0x1E8_2B66,
    pool_sizing_handoff: 0x1F5_8E68,
    pool_sizing_handoff_bytes: [
        0x4D, 0x8D, 0x87, 0xB8, 0x13, 0x00, 0x00, 0x49, 0x8D, 0x97, 0x90, 0x11, 0x00, 0x00, 0x49,
        0x8B, 0x4F, 0x08, 0xE8, 0x77, 0x86, 0x14, 0xFE,
    ],
    pool_sizing_thunk: 0xA_14F6,
    tile_pool_mb_setting: 0x720_3520,
    renderer_remake: None,
    pool_remake: None,
    culling_shader: None,
    corner_shaders: None,
    ground: None,
    ground_loads: None,
    texture_order: None,
    ground_detail: None,
    replays: None,
    texture_entries: None,
    ground_materials: None,
    frame_end: None,
    model_pieces: None,
    menu_pictures: None,
    car_pictures: None,
    skeletons: None,
    texture_loads: None,
    drawn_things: None,
    physics_steps: None,
    frame_moment: None,
    traffic_ground: None,
    old_memory: None,
    old_ground: None,
    old_shapes: None,
    tile_placing: None,
    pass_draws: None,
    model_lists: None,
    view_switches: None,
    draw_threads: None,
    physics_rest: None,
    frame_calls: &[],
    jobs: None,
    mirrors: None,
    pipelines: None,
    world_pause: None,
    texture_making: None,
    load_threads: None,
    ground_pieces: None,
};

/// 0.10.2+release.122, read on 2026-12-17, the same code as 0.10.1's moved
/// whole, its yield at `0x2A96250` and the pool sizing at `0x1EF3710`.
pub const V0_10_2: Build = Build {
    name: "0.10.2+release.122",
    stamp: 0x6B22_C5E3,
    slot_wait_yield: 0x1EA_0485,
    slot_wait_yield_bytes: [
        0x48, 0x8B, 0x45, 0x58, 0x48, 0x8B, 0x48, 0x08, 0xE8, 0xFF, 0x11, 0x2E, 0xFE,
    ],
    yield_thunk: 0x18_1691,
    slot_wait_flag_check: 0x1EA_0410,
    slot_wait_pool_read: 0x1EA_0426,
    pool_sizing_handoff: 0x1F7_65F8,
    pool_sizing_handoff_bytes: [
        0x4D, 0x8D, 0x87, 0xB8, 0x13, 0x00, 0x00, 0x49, 0x8D, 0x97, 0x90, 0x11, 0x00, 0x00, 0x49,
        0x8B, 0x4F, 0x08, 0xE8, 0x76, 0xB6, 0x12, 0xFE,
    ],
    pool_sizing_thunk: 0xA_1C85,
    tile_pool_mb_setting: 0x722_A760,
    renderer_remake: Some(RendererRemake {
        // mov r8,rax; mov rdx,r14; mov rcx,rbx; call
        build: CallSpot {
            run: 0x8F_C37F,
            bytes: &[
                0x4C, 0x8B, 0xC0, 0x49, 0x8B, 0xD6, 0x48, 0x8B, 0xCB, 0xE8, 0xD0, 0x93, 0x8A, 0xFF,
            ],
            call_at: 9,
            thunk: 0x1A_575D,
        },
        remainder: [
            // call; mov [rbp+77h],rax; test rax,rax
            CallSpot {
                run: 0x1EA_1C2B,
                bytes: &[
                    0xE8, 0xE6, 0xF1, 0x1F, 0xFE, 0x48, 0x89, 0x45, 0x77, 0x48, 0x85, 0xC0,
                ],
                call_at: 0,
                thunk: 0xA_0E16,
            },
            // call; mov [rbp-29h],rax; mov rdx,rax; test rax,rax
            CallSpot {
                run: 0x1EA_1E2B,
                bytes: &[
                    0xE8, 0xE6, 0xEF, 0x1F, 0xFE, 0x48, 0x89, 0x45, 0xD7, 0x48, 0x8B, 0xD0, 0x48,
                    0x85, 0xC0,
                ],
                call_at: 0,
                thunk: 0xA_0E16,
            },
        ],
        world_reserve_mb: 0x675_1F18,
    }),
    pool_remake: Some(PoolRemake {
        make: CallSpot {
            run: 0x1EB_0879,
            bytes: &[
                0x48, 0x8B, 0x55, 0x50, // mov rdx,[rbp+50h], the size
                0x49, 0x8B, 0xCC, // mov rcx,r12, the streaming object
                0xE8, 0xA6, 0x3E, 0x17, 0xFE, // call
            ],
            call_at: 7,
            thunk: 0x2_472B,
        },
        old: 0x1EB_0389,
        old_bytes: [
            0x48, 0x8B, 0x9F, 0xB8, 0xD3, 0x00, 0x00, // mov rbx,[rdi+0D3B8h], the old one
            0x48, 0x89, 0x87, 0xB8, 0xD3, 0x00, 0x00, // mov [rdi+0D3B8h],rax, the new one
        ],
        memory: 0x206_D187,
        memory_bytes: [
            0x48, 0x8B, 0x4B, 0x08, // mov rcx,[rbx+8]
            0x48, 0x8B, 0x01, // mov rax,[rcx]
            0xFF, 0x50, 0x10, // call [rax+10h], its Release
        ],
    }),
    corner_shaders: Some(corner_shaders::BUILD_0_10_2),
    // `InstanceVisibilityInstanceCullWithHiZOcclusionCulling`, 24,760 bytes
    culling_shader: Some(ShaderHandover {
        // mov r8d,60B8h; lea rdx,[shader]; lea rcx,[rbp+48h]; call
        take: CallSpot {
            run: 0x213_60B8,
            bytes: &[
                0x41, 0xB8, 0xB8, 0x60, 0x00, 0x00, 0x48, 0x8D, 0x15, 0x8B, 0xFB, 0x5F, 0x01, 0x48,
                0x8D, 0x4D, 0x48, 0xE8, 0xDA, 0x67, 0x04, 0xFE,
            ],
            call_at: 17,
            thunk: 0x17_C8A8,
        },
        shader: 0x373_5C50,
        shader_start: [
            0x44, 0x58, 0x42, 0x43, 0x22, 0x18, 0x7B, 0xCB, 0x49, 0x8A, 0x94, 0xAC, 0xBA, 0x33,
            0xE8, 0x97, 0x00, 0x13, 0xF0, 0x72, 0x01, 0x00, 0x00, 0x00, 0xB8, 0x60, 0x00, 0x00,
        ],
    }),
    ground: Some(Ground {
        hand_over: CallSpot {
            run: 0xCA_13EF,
            bytes: &[
                0x48, 0x8D, 0x85, 0xB0, 0x00, 0x00, 0x00, // lea rax,[rbp+0B0h]
                0x48, 0x89, 0x44, 0x24, 0x48, // mov [rsp+48h],rax, the marks
                0x48, 0x8D, 0x85, 0x00, 0x01, 0x00, 0x00, // lea rax,[rbp+100h]
                0x48, 0x89, 0x44, 0x24, 0x40, // mov [rsp+40h],rax, left out
                0x48, 0x8D, 0x85, 0xE0, 0x01, 0x00, 0x00, // lea rax,[rbp+1E0h]
                0x48, 0x89, 0x44, 0x24, 0x38, // mov [rsp+38h],rax, the scales
                0x48, 0x8D, 0x45, 0xF0, // lea rax,[rbp-10h]
                0x48, 0x89, 0x44, 0x24, 0x30, // mov [rsp+30h],rax, the rotations
                0x48, 0x8B, 0x85, 0xE8, 0x00, 0x00, 0x00, // mov rax,[rbp+0E8h]
                0x48, 0x89, 0x44, 0x24, 0x28, // mov [rsp+28h],rax, the places
                0x89, 0x4C, 0x24, 0x20, // mov [rsp+20h],ecx, the count
                0x4C, 0x8D, 0x8D, 0x40, 0x08, 0x00, 0x00, // lea r9,[rbp+840h]
                0x4C, 0x8D, 0x85, 0xE8, 0x08, 0x00, 0x00, // lea r8,[rbp+8E8h]
                0xC4, 0xC1, 0x78, 0x28, 0xC9, // vmovaps xmm1,xmm9
                0x48, 0x8B, 0xCB, // mov rcx,rbx
                0xE8, 0x96, 0xB1, 0x39, 0xFF, // call
            ],
            call_at: 83,
            thunk: 0x3_C5DD,
        },
        exemption: 0x212_A9D0,
        exemption_bytes: [0x83, 0x7F, 0x30, 0x05, 0x74, 0x09],
        box_height: 0xC7_EE7E,
        box_height_bytes: [0x41, 0xB8, 0xE8, 0x03, 0x00, 0x00],
    }),
    ground_loads: Some(GroundLoads {
        loads: [
            CallSpot {
                run: 0xCA_1E15,
                bytes: &[
                    0x49, 0x8B, 0x44, 0x24, 0x18, // mov rax,[r12+18h]
                    0x4C, 0x8B, 0x80, 0xA0, 0x00, 0x00, 0x00, // mov r8,[rax+0A0h]
                    0x45, 0x8B, 0x4D, 0x00, // mov r9d,[r13], the level
                    0x4D, 0x8B, 0x00, // mov r8,[r8], the loading threads
                    0x48, 0x8D, 0x95, 0xC0, 0x06, 0x00, 0x00, // lea rdx,[rbp+6C0h]
                    0x48, 0x8B, 0x4B, 0x50, // mov rcx,[rbx+50h], the heights
                    0xE8, 0xA0, 0x63, 0x41, 0xFF, // call
                ],
                call_at: 30,
                thunk: 0xB_81D8,
            },
            CallSpot {
                run: 0xCA_1FC7,
                bytes: &[
                    0x49, 0x8B, 0x44, 0x24, 0x18, // mov rax,[r12+18h]
                    0x4C, 0x8B, 0x80, 0xA0, 0x00, 0x00, 0x00, // mov r8,[rax+0A0h]
                    0x45, 0x8B, 0x0F, // mov r9d,[r15], the level
                    0x4D, 0x8B, 0x00, // mov r8,[r8], the loading threads
                    0x48, 0x8D, 0x95, 0xD0, 0x06, 0x00, 0x00, // lea rdx,[rbp+6D0h]
                    0x48, 0x8B, 0x8B, 0x80, 0x00, 0x00,
                    0x00, // mov rcx,[rbx+80h], the picture
                    0xE8, 0xEC, 0x61, 0x41, 0xFF, // call
                ],
                call_at: 32,
                thunk: 0xB_81D8,
            },
        ],
        margin: 0x218_98B9,
        margin_bytes: &[
            0x49, 0x8B, 0x5D, 0x00, // mov rbx,[r13], the streaming object
            0x48, 0x8B, 0xCB, // mov rcx,rbx
            0xE8, 0xAA, 0x7F, 0xE8, 0xFD, // call, the tiles waited for
            0x8B, 0xF8, // mov edi,eax
            0x48, 0x8B, 0xCB, // mov rcx,rbx
            0xE8, 0x24, 0x1A, 0x01, 0xFE, // call, the tiles in use
            0x8D, 0x14, 0x38, // lea edx,[rax+rdi]
            0xB9, 0x00, 0x04, 0x00, 0x00, // mov ecx,400h
            0x41, 0x2B, 0xCC, // sub ecx,r12d
            0x41, 0x2B, 0xCF, // sub ecx,r15d
            0x03, 0xD1, // add edx,ecx
        ],
        margin_load_at: 25,
    }),
    texture_order: Some(TextureOrder {
        sort: CallSpot {
            run: 0x218_9712,
            bytes: &[
                0x49, 0x8B, 0x55, 0x58, // mov rdx,[r13+58h], the asks' end
                0x49, 0x8B, 0x4D, 0x50, // mov rcx,[r13+50h], their start
                0x4C, 0x8B, 0xC2, // mov r8,rdx
                0x4C, 0x2B, 0xC1, // sub r8,rcx
                0x49, 0xC1, 0xF8, 0x04, // sar r8,4, their count
                0x4C, 0x8D, 0x0D, 0xE2, 0x55, 0x02, 0xFE, // lea r9, the rule's thunk
                0xE8, 0xA2, 0x22, 0xF8, 0xFD, // call
                0x45, 0x33, 0xF6, // xor r14d,r14d
            ],
            call_at: 25,
            thunk: 0x10_B9D2,
        },
        rule: 0x1A_ED0D,
        rule_bytes: [0xE9, 0xAE, 0xC2, 0xFD, 0x01],
        before: 0x218_AFC0,
        before_bytes: [
            0x0F, 0xB6, 0x42, 0x0A, // movzx eax,byte ptr [rdx+0Ah]
            0x44, 0x0F, 0xB6, 0x41, 0x0A, // movzx r8d,byte ptr [rcx+0Ah]
            0x44, 0x3A, 0xC0, // cmp r8b,al
        ],
        room: 0x218_98E6,
        room_bytes: &[
            0x8B, 0xF9, // mov edi,ecx, none
            0x85, 0xC0, // test eax,eax
            0x0F, 0x4F, 0xF8, // cmovg edi,eax, the room
            0x89, 0x7D, 0x2C, // mov [rbp+2Ch],edi
            0x8B, 0xF1, // mov esi,ecx
            0x45, 0x89, 0xB5, 0x54, 0x01, 0x00, 0x00, // mov [r13+154h],r14d
            0x41, 0x89, 0x95, 0x58, 0x01, 0x00, 0x00, // mov [r13+158h],edx
            0x41, 0x89, 0xBD, 0x5C, 0x01, 0x00, 0x00, // mov [r13+15Ch],edi
            0x45, 0x33, 0xF6, // xor r14d,r14d
        ],
        room_note_at: 26,
    }),
    ground_detail: Some(GroundDetail {
        ask: CallSpot {
            run: 0xC9_FB8B,
            bytes: &[
                0x89, 0x44, 0x24, 0x58, // mov [rsp+58h],eax, the level to reach
                0x49, 0x8B, 0x4D, 0x28, // mov rcx,[r13+28h], the heights
                0xE8, 0xC7, 0x9C, 0x44, 0xFF, // call
                0x89, 0x85, 0x40, 0x01, 0x00, 0x00, // mov [rbp+140h],eax
            ],
            call_at: 8,
            thunk: 0xE_985F,
        },
        place: 0xC9_FB0D,
        place_bytes: [
            0x44, 0x89, 0xBD, 0xA0, 0x02, 0x00, 0x00, 0x8B, 0x45, 0x90, 0x89, 0x85, 0xA4, 0x02,
            0x00, 0x00,
        ],
        level: 0xC9_FB62,
        level_bytes: [0x41, 0x8B, 0xCE, 0xF7, 0xD1, 0x03, 0xC1],
        memory: 0x1EA_79D3,
        memory_bytes: [0x49, 0x8B, 0x45, 0x60, 0x48, 0x89, 0x45, 0x00],
        card_texture: 0x208_3C76,
        card_texture_bytes: [
            0x48, 0x8B, 0x55, 0x67, 0x48, 0x8B, 0x52, 0x10, 0x41, 0xFF, 0xD2,
        ],
    }),
    replays: Some(Replays {
        step: CallSpot {
            run: 0x79_E4FC,
            bytes: &[
                0x48, 0x8D, 0x95, 0x00, 0x04, 0x00, 0x00, // lea rdx,[rbp+400h]
                0x49, 0x8D, 0x8E, 0xB0, 0x00, 0x00, 0x00, // lea rcx,[r14+0B0h]
                0xE8, 0x18, 0x91, 0x8A, 0xFF, // call
            ],
            call_at: 14,
            thunk: 0x4_7627,
        },
        save: 0x1C_0CE2,
        save_bytes: [0xE9, 0xA9, 0xF4, 0x1E, 0x01],
        asking: 0x13B_01DB,
        asking_bytes: [
            0x80, 0xB9, 0xB8, 0x10, 0x00, 0x00, 0x00, 0x0F, 0x85, 0x98, 0x06, 0x00, 0x00, 0xC6,
            0x81, 0xB8, 0x10, 0x00, 0x00, 0x01,
        ],
        length: 0x13A_0044,
        length_bytes: [
            0x48, 0x8B, 0x87, 0xC8, 0x11, 0x00, 0x00, 0x48, 0x8B, 0x88, 0xC8, 0x03, 0x00, 0x00,
            0xC5, 0xFB, 0x10, 0x41, 0x18, 0xC5, 0xFB, 0x5C, 0x91, 0x00, 0x06, 0x00, 0x00,
        ],
        free_roam_answer: 0x356_FAF8,
        no: Answer {
            thunk: 0x19_3837,
            thunk_bytes: [0xE9, 0xD4, 0x3B, 0x32, 0x01],
            code: 0x14B_7410,
            code_bytes: [0x32, 0xC0, 0xC3], // xor al,al; ret
        },
        yes: Answer {
            thunk: 0x1B_E604,
            thunk_bytes: [0xE9, 0xB7, 0xAF, 0x15, 0x01],
            code: 0x131_95C0,
            code_bytes: [0xB0, 0x01, 0xC3], // mov al,1; ret
        },
        jump: 0xD_DBE0,
        jump_bytes: [0xE9, 0x0B, 0x93, 0x26, 0x01],
        bar: 0x7D_7D79,
        bar_bytes: [
            0x49, 0x8B, 0x8E, 0x78, 0x02, 0x00, 0x00, 0x48, 0x85, 0xC9, 0x74, 0x56, 0x80, 0xB9,
            0xA0, 0x19, 0x00, 0x00, 0x00, 0x74, 0x4D,
        ],
        moment: 0x134_6FF3,
        moment_bytes: [
            0xC5, 0xFB, 0x10, 0xA7, 0xC8, 0x18, 0x00, 0x00, 0xC5, 0xCA, 0x5A, 0xC6, 0xC5, 0xFB,
            0x58, 0x87, 0xB8, 0x18, 0x00, 0x00, 0xC5, 0xFB, 0x58, 0xCC, 0xC5, 0xFB, 0x11, 0x8F,
            0xB0, 0x18, 0x00, 0x00,
        ],
        over: 0x133_8F62,
        over_bytes: [0xC5, 0xF9, 0x2F, 0x91, 0xC0, 0x18, 0x00, 0x00],
        pace: 0x1_CC83,
        pace_bytes: [0xE9, 0x48, 0xA4, 0x32, 0x01],
        pacing: 0x134_70D8,
        pacing_bytes: [
            0x45, 0x84, 0xC0, 0x74, 0x1F, 0xC5, 0xF8, 0x57, 0xC0, 0xC5, 0xF8, 0x2E, 0xC8, 0x7A,
            0x02, 0x74, 0x1B, 0xC5, 0xFA, 0x10, 0x89, 0xB4, 0x19, 0x00, 0x00, 0xC5, 0xFA, 0x11,
            0x89, 0xB0, 0x19, 0x00, 0x00, 0xB0, 0x01, 0xC3, 0xC5, 0xFA, 0x11, 0x89, 0xB4, 0x19,
            0x00, 0x00, 0xC5, 0xFA, 0x11, 0x89, 0xB0, 0x19, 0x00, 0x00, 0xB0, 0x01, 0xC3,
        ],
        walk: 0x133_8EDF,
        walk_bytes: [
            0xC5, 0xEA, 0x59, 0xA9, 0xB0, 0x19, 0x00, 0x00, 0xC5, 0xFB, 0x10, 0x81, 0xB0, 0x18,
            0x00, 0x00,
        ],
        frame: 0x13A_DB18,
        frame_bytes: [
            0x48, 0x8B, 0x17, 0x4C, 0x8D, 0x44, 0x24, 0x50, 0x48, 0x8B, 0xCB, 0xC5, 0xF8, 0x10,
            0x00, 0xC5, 0xF8, 0x11, 0x44, 0x24, 0x50, 0x48, 0x8B, 0x52, 0x08,
        ],
        seconds: 0x13A_E9F8,
        seconds_bytes: [
            0xC4, 0xC1, 0x7A, 0x10, 0x55, 0x00, 0x48, 0x8D, 0x55, 0xC0, 0x49, 0x8B, 0x8C, 0x24,
            0xC8, 0x01, 0x00, 0x00,
        ],
        lengths: 0x79_D933,
        lengths_bytes: [
            0xC5, 0xFA, 0x11, 0x54, 0x24, 0x58, 0xC5, 0xEA, 0x5A, 0xC2, 0xC4, 0xC1, 0x7B, 0x59,
            0x8E, 0x10, 0x14, 0x00, 0x00, 0xC5, 0xF3, 0x5A, 0xD9, 0xC5, 0xFA, 0x11, 0x5C, 0x24,
            0x5C,
        ],
        replay_length: 0x79_D989,
        replay_length_bytes: [
            0xC5, 0xEA, 0x59, 0x80, 0xB0, 0x19, 0x00, 0x00, 0xC5, 0xFA, 0x11, 0x44, 0x24, 0x60,
        ],
        handed_lengths: 0x79_D9B9,
        handed_lengths_bytes: [0x48, 0x8D, 0x44, 0x24, 0x58, 0x48, 0x89, 0x45, 0x20],
        scene: 0x79_EF30,
        scene_bytes: [0x49, 0x8B, 0xBE, 0x90, 0x12, 0x00, 0x00],
        camera: 0x9C_F04D,
        camera_bytes: [
            0x49, 0x8B, 0x96, 0x10, 0x09, 0x00, 0x00, 0x48, 0x83, 0xC2, 0x2C,
        ],
    }),
    texture_entries: Some(TextureEntries {
        give_back: CallSpot {
            run: 0x1EA_3C90,
            bytes: &[
                0x48, 0x63, 0x13, // movsxd rdx,dword ptr [rbx], the number
                0x48, 0x8D, 0x8D, 0xC8, 0xA9, 0x00, 0x00, // lea rcx,[rbp+0A9C8h]
                0xE8, 0x69, 0x51, 0x26, 0xFE, // call
            ],
            call_at: 10,
            thunk: 0x10_8E08,
        },
        empty: CallSpot {
            run: 0x1E9_0A90,
            bytes: &[
                0x44, 0x8B, 0x86, 0xC8, 0xA9, 0x00, 0x00, // mov r8d,[rsi+0A9C8h], the first
                0x44, 0x03, 0xC7, // add r8d,edi
                0x41, 0xB9, 0x04, 0x00, 0x00, 0x00, // mov r9d,4
                0x48, 0x8B, 0x16, // mov rdx,[rsi], the card
                0x48, 0x8D, 0x8E, 0x00, 0x03, 0x00, 0x00, // lea rcx,[rsi+300h], the copy
                0xE8, 0xE0, 0x06, 0x2C, 0xFE, // call
                0xFF, 0xC7, // inc edi
                0x48, 0x8B, 0x8E, 0xD0, 0xA9, 0x00, 0x00, // mov rcx,[rsi+0A9D0h], how many
            ],
            call_at: 26,
            thunk: 0x15_118F,
        },
        hand_on: CallSpot {
            run: 0x1E9_0AC0,
            bytes: &[
                0x44, 0x8B, 0xC1, // mov r8d,ecx, how many
                0x8B, 0x96, 0xC8, 0xA9, 0x00, 0x00, // mov edx,[rsi+0A9C8h], the first
                0x48, 0x8B, 0xCE, // mov rcx,rsi
                0xE8, 0x43, 0x43, 0x24, 0xFE, // call
            ],
            call_at: 12,
            thunk: 0xD_4E14,
        },
    }),
    ground_materials: Some(GroundMaterials {
        set: CallSpot {
            run: 0xCA_2C78,
            bytes: &[
                0x49, 0x8D, 0x94, 0x24, 0xF8, 0x00, 0x00, 0x00, // lea rdx,[r12+0F8h]
                0x41, 0xB9, 0x40, 0x03, 0x00, 0x00, // mov r9d,340h
                0x45, 0x33, 0xC0, // xor r8d,r8d
                0x48, 0x8B, 0xC8, // mov rcx,rax
                0xE8, 0xCB, 0x34, 0x51, 0xFF, // call
            ],
            call_at: 20,
            thunk: 0x1B_615C,
        },
        list: 0xCA_2C09,
        list_bytes: [
            0x49, 0x8B, 0x8C, 0x24, 0x40, 0x05, 0x00, 0x00, 0x49, 0x8B, 0x84, 0x24, 0x48, 0x05,
            0x00, 0x00,
        ],
        find: 0x209_AE20,
        find_bytes: [
            0x48, 0x8B, 0x41, 0x60, 0x4C, 0x8B, 0x41, 0x68, 0x49, 0x3B, 0xC0, 0x74, 0x14, 0x0F,
            0x1F, 0x00, 0x48, 0x8B, 0x08, 0x39, 0x51, 0x0C,
        ],
        upload: CallSpot {
            run: 0x213_C864,
            bytes: &[
                0x48, 0x8B, 0x41, 0x18, // mov rax,[rcx+18h], what it is on the card
                0x48, 0x85, 0xC0, // test rax,rax
                0x74, 0x1D, // je
                0x4C, 0x63, 0x49, 0x08, // movsxd r9,dword ptr [rcx+8], the length
                0x48, 0x8D, 0x50, 0x10, // lea rdx,[rax+10h], the place
                0x4C, 0x8B, 0x41, 0x10, // mov r8,[rcx+10h], the values
                0x48, 0x8B, 0x08, // mov rcx,[rax]
                0x48, 0xC7, 0x44, 0x24, 0x20, 0x00, 0x00, 0x00,
                0x00, // mov qword ptr [rsp+20h],0
                0xE8, 0x77, 0x71, 0xF3, 0xFD, // call
            ],
            call_at: 33,
            thunk: 0x7_3A01,
        },
    }),
    frame_end: Some(FrameEnd {
        done: CallSpot {
            run: 0x1F1_CDB8,
            bytes: &[
                0x48, 0x8B, 0xCE, // mov rcx,rsi, the renderer
                0xE8, 0x79, 0x37, 0x17, 0xFE, // call
                0xC5, 0xF8, 0x28, 0xD6, // vmovaps xmm2,xmm6
                0x8B, 0xD3, // mov edx,ebx
                0x48, 0x8B, 0x8E, 0xB8, 0x01, 0x00, 0x00, // mov rcx,[rsi+1B8h]
            ],
            call_at: 3,
            thunk: 0x9_0539,
        },
        queue: 0x1F1_CDF6,
        queue_bytes: [0x48, 0x8B, 0x8E, 0x50, 0x01, 0x00, 0x00],
        queue_of: 0x208_90AE,
        queue_of_bytes: [
            0x48, 0x8B, 0x49, 0x08, 0x48, 0x85, 0xC9, 0x75, 0x03, 0x48, 0x8B, 0x0B,
        ],
        chain_of: 0x207_F663,
        chain_of_bytes: [
            0x48, 0x8B, 0x49, 0x28, 0x48, 0x85, 0xC9, 0x75, 0x04, 0x48, 0x8B, 0x48, 0x20, 0x48,
            0x8B, 0x01, 0x48, 0xFF, 0xA0, 0x20, 0x01, 0x00, 0x00,
        ],
    }),
    model_pieces: Some(ModelPieces {
        make: [
            CallSpot {
                run: 0x1E9_46B3,
                bytes: &[
                    0x44, 0x8B, 0x4E, 0x20, // mov r9d,[rsi+20h], the kind
                    0x41, 0xB8, 0x01, 0x00, 0x00, 0x00, // mov r8d,1, for vertices
                    0x49, 0x8B, 0x0A, // mov rcx,[r10]
                    0xE8, 0x9A, 0xCC, 0x27, 0xFE, // call
                ],
                call_at: 13,
                thunk: 0x11_135F,
            },
            CallSpot {
                run: 0x1E9_2348,
                bytes: &[
                    0x44, 0x8B, 0x4E, 0x20, // mov r9d,[rsi+20h], the kind
                    0x41, 0xB8, 0x02, 0x00, 0x00, 0x00, // mov r8d,2, for indices
                    0x49, 0x8B, 0x0A, // mov rcx,[r10]
                    0xE8, 0x05, 0xF0, 0x27, 0xFE, // call
                ],
                call_at: 13,
                thunk: 0x11_135F,
            },
        ],
        filling: [0x1E9_46FA, 0x1E9_238B],
        filling_bytes: [0x4D, 0x39, 0x6F, 0x08], // cmp [r15+8],r13, none
        address: 0x207_FA20,
        address_bytes: [
            0x48, 0x8B, 0x49, 0x10, // mov rcx,[rcx+10h]
            0x48, 0x8B, 0x01, // mov rax,[rcx]
            0x48, 0xFF, 0x60, 0x58, // jmp [rax+58h]
        ],
        free: 0x206_D000,
        free_bytes: [
            0x48, 0x89, 0x5C, 0x24, 0x08, // mov [rsp+8],rbx
            0x48, 0x89, 0x74, 0x24, 0x10, // mov [rsp+10h],rsi
            0x57, // push rdi
            0x48, 0x83, 0xEC, 0x20, // sub rsp,20h
            0x48, 0x8B, 0xD9, // mov rbx,rcx
            0x33, 0xF6, // xor esi,esi
            0x48, 0x39, 0x71, 0x10, // cmp [rcx+10h],rsi
            0x74, 0x7B, // je
            0x48, 0x8B, // the start of the next
        ],
        free_first: 5,
        fill: [0x21A_F3AC, 0x21A_F8FB],
        fill_bytes: [
            [0x48, 0x8B, 0x8B, 0x80, 0x00, 0x00, 0x00, 0x48, 0x03, 0xCF], // mov rcx,[rbx+80h], add rcx,rdi
            [0x49, 0x8B, 0x8E, 0x80, 0x00, 0x00, 0x00, 0x48, 0x03, 0xCB], // mov rcx,[r14+80h], add rcx,rbx
        ],
        filled: [0x21A_F34E, 0x21A_F8A5],
        filled_bytes: [
            [0x48, 0x8B, 0x43, 0x68, 0x48, 0x8B, 0x48, 0x10], // mov rax,[rbx+68h], mov rcx,[rax+10h]
            [0x49, 0x8B, 0x46, 0x68, 0x48, 0x8B, 0x48, 0x10], // mov rax,[r14+68h], mov rcx,[rax+10h]
        ],
        new: CallSpot {
            run: 0x207_8C21,
            bytes: &[
                0xB9, 0x38, 0x00, 0x00, 0x00, // mov ecx,38h
                0xE8, 0x61, 0x8D, 0xF9, 0xFD, // call
            ],
            call_at: 5,
            thunk: 0x1_198C,
        },
        delete: 0x1E9_7546,
        delete_bytes: [
            0xBA, 0x38, 0x00, 0x00, 0x00, // mov edx,38h
            0x48, 0x8B, 0xCB, // mov rcx,rbx
            0x48, 0x83, 0xC4, 0x20, // add rsp,20h
            0x5B, // pop rbx
            0xE9, 0x09, 0xD4, 0x2B, 0xFE, // jmp
        ],
        delete_thunk: 0x15_4961,
    }),
    menu_pictures: Some(MenuPictures {
        steps: [
            CallSpot {
                run: 0xE4_5D79,
                bytes: &[
                    0x48, 0x8B, 0x0F, // mov rcx,[rdi], the interface object
                    0x4C, 0x8D, 0x87, 0x68, 0x02, 0x00, 0x00, // lea r8,[rdi+268h]
                    0xE8, 0x84, 0xDC, 0x21, 0xFF, // call
                ],
                call_at: 10,
                thunk: 0x6_3A0C,
            },
            CallSpot {
                run: 0xE5_8259,
                bytes: &[
                    0x48, 0x8B, 0x0F, // mov rcx,[rdi], the interface object
                    0x4C, 0x8D, 0x87, 0x68, 0x02, 0x00, 0x00, // lea r8,[rdi+268h]
                    0xE8, 0xA4, 0xB7, 0x20, 0xFF, // call
                ],
                call_at: 10,
                thunk: 0x6_3A0C,
            },
            CallSpot {
                run: 0xE6_4C2B,
                bytes: &[
                    0x48, 0x8B, 0x4F, 0x08, // mov rcx,[rdi+8], the interface object
                    0x4C, 0x8D, 0x87, 0x70, 0x02, 0x00, 0x00, // lea r8,[rdi+270h]
                    0xE8, 0xD1, 0xED, 0x1F, 0xFF, // call
                ],
                call_at: 11,
                thunk: 0x6_3A0C,
            },
        ],
        handler: 0xE7_A4FA,
        handler_bytes: [0x48, 0x89, 0x83, 0xE8, 0x00, 0x00, 0x00],
        engine: 0xE6_FEA0,
        engine_bytes: [0x48, 0x8B, 0x8D, 0xF8, 0x00, 0x00, 0x00],
        waiting: [0xE7_7652, 0xE7_7A3A],
        waiting_bytes: [
            [0x49, 0x8B, 0x84, 0x24, 0x68, 0x01, 0x00, 0x00],
            [0x49, 0x8B, 0x84, 0x24, 0x78, 0x01, 0x00, 0x00],
        ],
        handed: 0xE7_7968,
        handed_bytes: [0x49, 0xFF, 0x84, 0x24, 0xA8, 0x00, 0x00, 0x00],
    }),
    car_pictures: Some(CarPictures {
        load: CallSpot {
            run: 0x7D_CD61,
            bytes: &[
                0x48, 0x81, 0xC1, 0xB0, 0x00, 0x00, 0x00, // add rcx,0B0h
                0x4C, 0x8B, 0xC6, // mov r8,rsi
                0xE8, 0x46, 0x2B, 0x84, 0xFF, // call
            ],
            call_at: 10,
            thunk: 0x1_F8B6,
        },
        empty: 0x18_54A3,
        empty_bytes: [0xE9, 0x18, 0x20, 0x65, 0x00],
        code: 0x7D_74C0,
        code_bytes: [
            0x48, 0x83, 0xEC, 0x28, // sub rsp,28h
            0xE8, 0xA7, 0x68, 0x9A, 0xFF, // call
            0x48, 0x8B, 0x08, // mov rcx,[rax]
            0x48, 0x8B, 0x91, 0x98, 0x00, 0x00, 0x00, // mov rdx,[rcx+98h]
            0x48, 0x8B, 0xC8, // mov rcx,rax
            0x48, 0x83, 0xC4, 0x28, // add rsp,28h
            0x48, 0xFF, 0xE2, // jmp rdx
        ],
        parts: 0x7C_D650,
        parts_bytes: [
            0x48, 0x8B, 0x89, 0xA8, 0x00, 0x00, 0x00, 0xE9, 0xB1, 0xBA, 0x8B, 0xFF,
        ],
        menu: 0x70_AE50,
        menu_bytes: [0x48, 0x8B, 0x81, 0x00, 0x01, 0x00, 0x00, 0xC3],
        table: 0x34B_C6F0,
        entry: 0x87_E580,
        entry_bytes: [
            0x48, 0x8B, 0x89, 0xA8, 0x00, 0x00, 0x00, 0xE9, 0x37, 0x96, 0x7B, 0xFF,
        ],
        interface: 0xE7_2290,
        interface_bytes: [0x48, 0x8B, 0x09, 0xE9, 0xE9, 0xF5, 0x2A, 0xFF],
        count: 0xE7_230C,
        count_bytes: [0x48, 0x89, 0xBE, 0x88, 0x05, 0x00, 0x00],
        page: CallSpot {
            run: 0xE5_C6B4,
            bytes: &[
                0x4C, 0x8B, 0xC0, // mov r8,rax
                0x48, 0x8B, 0xCE, // mov rcx,rsi
                0x48, 0x8B, 0xD3, // mov rdx,rbx
                0xE8, 0x33, 0xD5, 0x25, 0xFF, // call
            ],
            call_at: 9,
            thunk: 0xB_9BF5,
        },
        name: 0xE5_C6DA,
        name_bytes: [
            0x41, 0xB9, 0x09, 0x00, 0x00, 0x00, // mov r9d,9
            0x48, 0x8B, 0xD3, // mov rdx,rbx
            0x4C, 0x8D, 0x05, 0x86, 0x97, 0x69, 0x02, // lea r8,[..], "/hud.html"
        ],
        frame: CallSpot {
            run: 0x79_E39E,
            bytes: &[
                0x4C, 0x8D, 0x45, 0xB0, // lea r8,[rbp-50h]
                0x48, 0x8D, 0x54, 0x24, 0x58, // lea rdx,[rsp+58h]
                0x49, 0x8B, 0xCE, // mov rcx,r14
                0xE8, 0x9E, 0x43, 0x9A, 0xFF, // call
            ],
            call_at: 12,
            thunk: 0x14_274D,
        },
        state: 0x88_1DD0,
        state_bytes: [
            0x48, 0x8B, 0x89, 0x70, 0x03, 0x00, 0x00, // mov rcx,[rcx+370h]
            0xE9, 0xAA, 0x81, 0x7B, 0xFF, // jmp
        ],
        state_thunk: 0x3_9F86,
        menu_name: 0x117_C37F,
        menu_name_bytes: [
            0x48, 0x8B, 0x89, 0x98, 0x00, 0x00, 0x00, // mov rcx,[rcx+98h]
            0x48, 0x8B, 0x51, 0x10, // mov rdx,[rcx+10h]
        ],
        picture: CallSpot {
            run: 0x7D_67A0,
            bytes: &[
                0x48, 0x8B, 0x13, // mov rdx,[rbx]
                0x48, 0x8B, 0xCE, // mov rcx,rsi
                0xE8, 0xB1, 0xCD, 0x83, 0xFF, // call
            ],
            call_at: 6,
            thunk: 0x1_355C,
        },
    }),
    drawn_things: Some(DrawnThings {
        list_thunk: 0x13_64D9,
        list_thunk_bytes: [0xE9, 0x72, 0xB3, 0xE6, 0x01],
        list: 0x1FA_1850,
        list_bytes: [
            0x48, 0x89, 0x6C, 0x24, 0x20, // mov [rsp+20h],rbp
            0x57, 0x41, 0x54, 0x41, 0x57, // push rdi, r12, r15
            0x48, 0x83, 0xEC, 0x50, // sub rsp,50h
            0x4C, 0x8B, 0x42, 0x08, // mov r8,[rdx+8]
            0x48, 0xB8, 0x89, 0x88, 0x88, 0x88, 0x88, 0x88, 0x88, 0x88, // mov rax,..
        ],
        step: 0x1FE_F243,
        step_bytes: [0x4C, 0x6B, 0xF8, 0x78],
        mesh: 0x1FE_F24B,
        mesh_bytes: [0x49, 0x8B, 0x44, 0x37, 0x08],
        detail: 0x1FE_FFCD,
        detail_bytes: [0x41, 0x8B, 0x44, 0x17, 0x58],
        place: 0x1FE_FBE5,
        place_bytes: [
            0x49, 0x63, 0x44, 0x07, 0x30, 0x48, 0x69, 0xC8, 0x84, 0x00, 0x00,
        ],
        places: 0x1FE_FBFA,
        places_bytes: [0x48, 0x8B, 0x50, 0x18],
        last: 0x1FE_FC74,
        last_bytes: [0x48, 0x83, 0xC2, 0x40],
        empty: CallSpot {
            run: 0x1F1_C28A,
            bytes: &[
                0x48, 0x8B, 0x8F, 0x60, 0x01, 0x00, 0x00, // mov rcx,[rdi+160h]
                0xE8, 0x48, 0x3B, 0x29, 0xFE, // call
            ],
            call_at: 7,
            thunk: 0x1A_FDDE,
        },
        count: 0x1EA_10A6,
        count_bytes: [0x48, 0x8B, 0x8F, 0x58, 0x01, 0x00, 0x00],
        buffer: 0x1EA_10D1,
        buffer_bytes: [
            0x48, 0x8B, 0x8C, 0xCF, 0x48, 0x01, 0x00, 0x00, 0x48, 0x83, 0xC1, 0x10,
        ],
        taken: 0x2A8_0870,
        taken_bytes: [0x48, 0x83, 0xEC, 0x28, 0x48, 0x83, 0xC1, 0x10],
        instances: [
            CallSpot {
                run: 0x20E_E087,
                bytes: &[
                    0x48, 0x8D, 0x51, 0x18, // lea rdx,[rcx+18h]
                    0x48, 0xC7, 0x44, 0x24, 0x20, 0x20, 0x00, 0x00,
                    0x00, // mov qword ptr [rsp+20h],20h
                    0x48, 0x8B, 0x09, // mov rcx,[rcx]
                    0xE8, 0x65, 0x59, 0xF8, 0xFD, // call
                ],
                call_at: 16,
                thunk: 0x7_3A01,
            },
            CallSpot {
                run: 0x20E_E0D1,
                bytes: &[
                    0x48, 0x8D, 0x51, 0x18, // lea rdx,[rcx+18h]
                    0x48, 0x89, 0x44, 0x24, 0x20, // mov [rsp+20h],rax
                    0x48, 0x8B, 0x09, // mov rcx,[rcx]
                    0xE8, 0x1F, 0x59, 0xF8, 0xFD, // call
                ],
                call_at: 12,
                thunk: 0x7_3A01,
            },
        ],
    }),
    texture_loads: Some(TextureLoads {
        ask: CallSpot {
            run: 0x218_480A,
            bytes: &[
                0x83, 0x7E, 0x20, 0x01, // cmp dword ptr [rsi+20h],1
                0x0F, 0x85, 0xB6, 0x00, 0x00, 0x00, // jne
                0x48, 0x8B, 0x4E, 0x08, // mov rcx,[rsi+8]
                0xE8, 0x3B, 0x09, 0xFE, 0xFD, // call
                0x85, 0xC0, // test eax,eax
                0x0F, 0x94, 0xC3, // sete bl
            ],
            call_at: 14,
            thunk: 0x16_5158,
        },
        thunk_bytes: [0xE9, 0xB3, 0x2C, 0x94, 0x02],
        count: 0x2AA_7E10,
        count_bytes: [
            0x48, 0x83, 0xEC, 0x28, // sub rsp,28h
            0x48, 0x81, 0xC1, 0x70, 0x01, 0x00, 0x00, // add rcx,170h
            0xE8, 0x9B, 0xC9, 0x6C, 0xFD, // call, which answers rcx
            0x8B, 0x00, // mov eax,[rax]
            0x90, // nop
            0x48, 0x83, 0xC4, 0x28, // add rsp,28h
            0xC3, // ret
        ],
        set: 0x217_8DDE,
        // mov dword ptr [rdi+0E0h],3E8h
        set_bytes: [0xC7, 0x87, 0xE0, 0x00, 0x00, 0x00, 0xE8, 0x03, 0x00, 0x00],
        every: 1_000,
        reads: [
            (
                0x218_1166,
                &[
                    0x49, 0x63, 0x9E, 0xE0, 0x00, 0x00, 0x00, // movsxd rbx,[r14+0E0h]
                    0x48, 0x8D, 0x4C, 0x24, 0x40, // lea rcx,[rsp+40h]
                    0xE8, 0x60, 0x8A, 0xF8, 0xFD, // call the clock
                    0x48, 0x69, 0xCB, 0x40, 0x42, 0x0F, 0x00, // imul rcx,rbx,0F4240h
                ],
            ),
            (
                0x218_BA5F,
                &[
                    0x48, 0x63, 0x9F, 0xE0, 0x00, 0x00, 0x00, // movsxd rbx,[rdi+0E0h]
                    0x48, 0x8D, 0x4C, 0x24, 0x30, // lea rcx,[rsp+30h]
                    0xE8, 0x67, 0xE1, 0xF7, 0xFD, // call the clock
                    0x48, 0x69, 0xCB, 0x40, 0x42, 0x0F, 0x00, // imul rcx,rbx,0F4240h
                ],
            ),
        ],
        keep_set: 0x217_8E06,
        // mov dword ptr [rdi+0F0h],7D0h
        keep_set_bytes: [0xC7, 0x87, 0xF0, 0x00, 0x00, 0x00, 0xD0, 0x07, 0x00, 0x00],
        keep: 2_000,
        keep_read: (
            0x218_9CF9,
            &[
                0x41, 0x8B, 0x8D, 0xF0, 0x00, 0x00, 0x00, // mov ecx,[r13+0F0h]
                0x41, 0x8B, 0xC6, // mov eax,r14d
                0x85, 0xC9, // test ecx,ecx
                0x0F, 0x4F, 0xC1, // cmovg eax,ecx
            ],
        ),
    }),
    physics_steps: Some(PhysicsSteps {
        frame: CallSpot {
            run: 0x79_D91E,
            bytes: &[
                0x49, 0x8D, 0x8E, 0xC8, 0x13, 0x00, 0x00, // lea rcx,[r14+13C8h]
                0xE8, 0x6A, 0xD5, 0x8F, 0xFF, // call
                0xC4, 0xC1, 0x7A, 0x10, 0x96, 0xD8, 0x13, 0x00,
                0x00, // vmovss xmm2,[r14+13D8h]
            ],
            call_at: 7,
            thunk: 0x9_AE94,
        },
        clock_thunk_bytes: [0xE9, 0xB7, 0x18, 0x1D, 0x01],
        clock: 0x126_C750,
        clock_bytes: [
            0x40, 0x53, // push rbx
            0x48, 0x81, 0xEC, 0xA0, 0x00, 0x00, 0x00, // sub rsp,0A0h
            0xC5, 0xFB, 0x10, 0x41, 0x08, // vmovsd xmm0,[rcx+8]
        ],
        ask: CallSpot {
            run: 0x157_EDB8,
            bytes: &[
                0x48, 0x8D, 0x99, 0xE8, 0x2B, 0x00, 0x00, // lea rbx,[rcx+2BE8h]
                0x48, 0x89, 0x5D, 0x18, // mov [rbp+18h],rbx
                0x48, 0x8B, 0xCB, // mov rcx,rbx
                0xE8, 0xA6, 0x8A, 0xB9, 0x01, // call
                0x85, 0xC0, // test eax,eax
            ],
            call_at: 14,
            thunk: 0x311_7871,
        },
        copy: 0x12B_01B8,
        copy_bytes: [0x48, 0x8B, 0x83, 0x20, 0x01, 0x00, 0x00, 0x48, 0x89, 0x06],
        step: CallSpot {
            run: 0x159_37C5,
            bytes: &[
                0x49, 0x8D, 0x95, 0x08, 0x01, 0x00, 0x00, // lea rdx,[r13+108h]
                0x49, 0x8B, 0x8D, 0x10, 0x2E, 0x00, 0x00, // mov rcx,[r13+2E10h]
                0xE8, 0xD6, 0xB1, 0xAB, 0xFE, // call
            ],
            call_at: 14,
            thunk: 0x4_E9AE,
        },
        end: 0x159_37EB,
        end_bytes: [
            0x49, 0x8B, 0x85, 0x90, 0x01, 0x00, 0x00, 0x49, 0x89, 0x85, 0x20, 0x01, 0x00, 0x00,
        ],
        time: 0x159_36CF,
        time_bytes: [0xC4, 0xC1, 0x7B, 0x10, 0x95, 0x70, 0x01, 0x00, 0x00],
        car: 0x252_9A87,
        car_bytes: [0x49, 0x69, 0xD9, 0x28, 0x0B, 0x00, 0x00],
    }),
    frame_moment: Some(FrameMoment {
        waited: CallSpot {
            run: 0x79_E020,
            bytes: &[
                0xC5, 0xFA, 0x10, 0x4C, 0x24, 0x58, // vmovss xmm1,[rsp+58h]
                0x49, 0x8B, 0x8E, 0x88, 0x12, 0x00, 0x00, // mov rcx,[r14+1288h]
                0xE8, 0xCC, 0xEC, 0x93, 0xFF, // call
                0xE8, 0xDF, 0xDC, 0x9F, 0xFF, // call
                0xC5, 0xF8, 0x28, 0xF0, // vmovaps xmm6,xmm0
            ],
            call_at: 18,
            thunk: 0x19_BD16,
        },
        clock_thunk_bytes: [0xE9, 0xC5, 0x9E, 0x96, 0x02],
        clock: 0x2B0_5BE0,
        clock_bytes: [
            0x48, 0x83, 0xEC, 0x28, // sub rsp,28h
            0x80, 0x3D, 0x9B, 0x44, 0xC7, 0x03, 0x00, // cmp byte ptr [..],0
            0x74, 0x09, // je
            0x48, 0x83, 0xC4, 0x28, // add rsp,28h
            0xE9, 0x21, 0x4C, 0x50, 0xFD, // jmp
        ],
        took: 0x79_D92A,
        took_bytes: [
            0xC4, 0xC1, 0x7A, 0x10, 0x96, 0xD8, 0x13, 0x00, 0x00, // vmovss xmm2,[r14+13D8h]
            0xC5, 0xFA, 0x11, 0x54, 0x24, 0x58, // vmovss [rsp+58h],xmm2
            0xC5, 0xEA, 0x5A, 0xC2, // vcvtss2sd xmm0,xmm2,xmm2
            0xC4, 0xC1, 0x7B, 0x59, 0x8E, 0x10, 0x14, 0x00, 0x00, // vmulsd xmm1,xmm0,[..]
            0xC5, 0xF3, 0x5A, 0xD9, // vcvtsd2ss xmm3,xmm1,xmm1
            0xC5, 0xFA, 0x11, 0x5C, 0x24, 0x5C, // vmovss [rsp+5Ch],xmm3
        ],
        own: 0x79_D991,
        own_bytes: [0xC5, 0xFA, 0x11, 0x44, 0x24, 0x60],
        same: 0x79_D9AA,
        same_bytes: [0xC5, 0xFA, 0x11, 0x5C, 0x24, 0x60],
        evened: 0x126_C8E9,
        evened_bytes: [0x80, 0x7B, 0x34, 0x00],
        copy: CallSpot {
            run: 0x157_EE72,
            bytes: &[
                0x4C, 0x8B, 0xCF, // mov r9,rdi
                0x4C, 0x8B, 0xC6, // mov r8,rsi
                0x49, 0x8B, 0xD7, // mov rdx,r15
                0x49, 0x8B, 0xCD, // mov rcx,r13
                0xE8, 0x26, 0x84, 0xC4, 0xFE, // call
            ],
            call_at: 12,
            thunk: 0x1C_72A9,
        },
        rate: 0x158_F77E,
        rate_bytes: [0xC5, 0xFB, 0x10, 0x8E, 0x98, 0x01, 0x00, 0x00],
        passes: 0x158_F76A,
        passes_bytes: [
            0xC5, 0xCA, 0x5A, 0xC6, // vcvtss2sd xmm0,xmm6,xmm6
            0xC5, 0xFB, 0x58, 0x9E, 0x70, 0x01, 0x00, 0x00, // vaddsd xmm3,xmm0,[rsi+170h]
            0xC5, 0xFB, 0x11, 0x9E, 0x70, 0x01, 0x00, 0x00, // vmovsd [rsi+170h],xmm3
            0xC5, 0xFB, 0x10, 0x8E, 0x98, 0x01, 0x00, 0x00, // vmovsd xmm1,[rsi+198h]
            0xC4, 0xC1, 0x79, 0x2F, 0xCA, // vcomisd xmm1,xmm10
            0x76, 0x13, // jbe
            0xC5, 0xFB, 0x5E, 0xC1, // vdivsd xmm0,xmm0,xmm1
            0xC5, 0xFB, 0x58, 0xCA, // vaddsd xmm1,xmm0,xmm2
            0xC5, 0xFB, 0x11, 0x8E, 0x90, 0x01, 0x00, 0x00, // vmovsd [rsi+190h],xmm1
        ],
        length: 0x158_F709,
        length_bytes: [
            0x48, 0x8D, 0x9E, 0xF0, 0x00, 0x00, 0x00, 0xC5, 0xFA, 0x10, 0x33,
        ],
        paused: 0x158_2CD0,
        paused_bytes: [
            0x48, 0x83, 0xEC, 0x28, // sub rsp,28h
            0x80, 0xB9, 0xF4, 0x00, 0x00, 0x00, 0x00, // cmp byte ptr [rcx+0F4h],0
            0x74, 0x1B, // je
            0x48, 0x81, 0xC1, 0x34, 0x2E, 0x00, 0x00, // add rcx,2E34h
        ],
        car: CarWrites {
            body: 0x249_1A63,
            body_bytes: [0x89, 0x4F, 0x14],
            speed: 0x249_1B1D,
            speed_bytes: [0x89, 0x8F, 0xC8, 0x02, 0x00, 0x00],
            place: 0x249_1BFE,
            place_bytes: [0x89, 0x8F, 0xD4, 0x02, 0x00, 0x00],
            turning: 0x249_1B8B,
            turning_bytes: [0x89, 0x8F, 0xF8, 0x02, 0x00, 0x00],
            wheels: 0x249_1361,
            wheels_bytes: [0x4C, 0x8D, 0xA7, 0x5C, 0x01, 0x00, 0x00],
            wheel: 0x249_14F0,
            wheel_bytes: [0x41, 0x89, 0x4C, 0x24, 0xF8],
            hub: 0x249_158C,
            hub_bytes: [0x41, 0x89, 0x8C, 0x24, 0xF8, 0xFE, 0xFF, 0xFF],
            next: 0x249_1993,
            next_bytes: [0x49, 0x83, 0xC4, 0x40],
            ground: 0x249_1331,
            ground_bytes: [0x48, 0x8D, 0x87, 0xD4, 0x05, 0x00, 0x00],
            ground_x: 0x249_1651,
            ground_x_bytes: [0x89, 0x4A, 0xFC],
        },
    }),
    traffic_ground: Some(TrafficGround {
        passes: [
            CallSpot {
                run: 0x9E_6E2B,
                bytes: &[
                    0xC5, 0xF8, 0x28, 0xD6, // vmovaps xmm2,xmm6
                    0x48, 0x8B, 0xD5, // mov rdx,rbp
                    0x48, 0x8B, 0xCF, // mov rcx,rdi
                    0xE8, 0x20, 0x24, 0x76, 0xFF, // call
                ],
                call_at: 10,
                thunk: 0x14_925A,
            },
            CallSpot {
                run: 0x9E_74CC,
                bytes: &[
                    0xC5, 0xF8, 0x28, 0xD6, // vmovaps xmm2,xmm6
                    0x48, 0x8B, 0xD6, // mov rdx,rsi
                    0x48, 0x8B, 0xCB, // mov rcx,rbx
                    0xE8, 0x7F, 0x1D, 0x76, 0xFF, // call
                ],
                call_at: 10,
                thunk: 0x14_925A,
            },
        ],
        near: 0x9B_AF4C,
        near_bytes: [0x84, 0xC9, 0x0F, 0x84, 0x60, 0x09, 0x00, 0x00],
        look: CallSpot {
            run: 0x9B_AF89,
            bytes: &[
                0x48, 0x8D, 0x4F, 0x20, // lea rcx,[rdi+20h]
                0xE8, 0xA4, 0xCC, 0x80, 0xFF, // call
                0x49, 0x23, 0x85, 0xD0, 0x1F, 0x00, 0x00, // and rax,[r13+1FD0h]
                0x48, 0x03, 0xC0, // add rax,rax
            ],
            call_at: 4,
            thunk: 0x1C_7C36,
        },
        number_thunk_bytes: [0xE9, 0x15, 0xD2, 0x6C, 0x00],
        number: 0x89_4E50,
        number_bytes: [
            0x48, 0x8B, 0xD1, // mov rdx,rcx
            0x48, 0xB9, 0x25, 0x23, 0x22, 0x84, 0xE4, 0x9C, 0xF2, 0xCB, // mov rcx,..
            0xE9, 0xA1, 0xB0, 0x84, 0xFF, // jmp
        ],
        none: 0x9B_AFD3,
        none_bytes: [
            0x33, 0xC9, // xor ecx,ecx
            0x48, 0x85, 0xC9, // test rcx,rcx
            0x49, 0x0F, 0x44, 0xC8, // cmove rcx,r8
            0x49, 0x3B, 0xC8, // cmp rcx,r8
            0x74, 0x20, // je
        ],
        ask: 0x9B_BB34,
        ask_bytes: [
            0x80, 0x7C, 0x24, 0x30, 0x00, 0x0F, 0x84, 0x9A, 0x00, 0x00, 0x00,
        ],
        answer: CallSpot {
            run: 0x98_91ED,
            bytes: &[
                0x4C, 0x8D, 0x47, 0x10, // lea r8,[rdi+10h]
                0x48, 0x8B, 0x0F, // mov rcx,[rdi]
                0x48, 0x81, 0xC1, 0xA0, 0x1F, 0x00, 0x00, // add rcx,1FA0h
                0x48, 0x8D, 0x54, 0x24, 0x30, // lea rdx,[rsp+30h]
                0xE8, 0xA3, 0x99, 0x76, 0xFF, // call
            ],
            call_at: 19,
            thunk: 0xF_2BA8,
        },
    }),
    old_memory: Some(OldMemory {
        frame: CallSpot {
            run: 0x1EA_1290,
            bytes: &[
                0x49, 0x8B, 0xD6, // mov rdx,r14
                0x48, 0x8B, 0xCF, // mov rcx,rdi
                0xE8, 0xC0, 0xB3, 0x2C, 0xFE, // call
            ],
            call_at: 6,
            thunk: 0x16_C65B,
        },
        all: CallSpot {
            run: 0x1EA_403F,
            bytes: &[
                0x48, 0x8B, 0xCB, // mov rcx,rbx
                0x48, 0x81, 0xC2, 0x68, 0xD4, 0x00, 0x00, // add rdx,0D468h
                0x48, 0x03, 0xD3, // add rdx,rbx
                0xE8, 0x0A, 0x86, 0x2C, 0xFE, // call
            ],
            call_at: 13,
            thunk: 0x16_C65B,
        },
        give_back: CallSpot {
            run: 0x1EA_3D80,
            bytes: &[
                0x48, 0x8B, 0x33, // mov rsi,[rbx]
                0x4C, 0x89, 0x23, // mov [rbx],r12
                0x48, 0x85, 0xF6, // test rsi,rsi
                0x74, 0x15, // je
                0x48, 0x8B, 0xCE, // mov rcx,rsi
                0xE8, 0x52, 0x22, 0x1D, 0xFE, // call
            ],
            call_at: 14,
            thunk: 0x7_5FE5,
        },
        free: CallSpot {
            run: 0x1EA_3D93,
            bytes: &[
                0xBA, 0x38, 0x00, 0x00, 0x00, // mov edx,38h
                0x48, 0x8B, 0xCE, // mov rcx,rsi
                0xE8, 0xC1, 0x0B, 0x2B, 0xFE, // call
            ],
            call_at: 8,
            thunk: 0x15_4961,
        },
        give_back_thunk_bytes: [0xE9, 0x16, 0x70, 0xFF, 0x01],
        given_back: 0x206_D000,
        size: 0x206_D025,
        size_bytes: [0x48, 0x8B, 0x7B, 0x28],
    }),
    old_ground: Some(OldGround {
        drop: CallSpot {
            run: 0xCA_1D18,
            bytes: &[
                0x48, 0x8B, 0xD8, // mov rbx,rax
                0x48, 0x8D, 0x48, 0x28, // lea rcx,[rax+28h]
                0xE8, 0xC7, 0x00, 0x3D, 0xFF, // call
                0xBA, 0xD0, 0x00, 0x00, 0x00, // mov edx,0D0h, the size of what is freed next
            ],
            call_at: 7,
            thunk: 0x7_1DEB,
        },
        thunk_bytes: [0xE9, 0xC0, 0x11, 0xC1, 0x00],
        delete: 0xC8_2FB0,
        delete_bytes: [
            0x48, 0x89, 0x5C, 0x24, 0x08, // mov [rsp+8],rbx
            0x48, 0x89, 0x74, 0x24, 0x10, // mov [rsp+10h],rsi
            0x57, // push rdi
            0x48, 0x83, 0xEC, 0x20, // sub rsp,20h
            0x48, 0x8B, 0xB9, 0xA0, 0x00, 0x00, 0x00, // mov rdi,[rcx+0A0h]
            0x48, 0x8B, 0xF1, // mov rsi,rcx
            0xBB, 0xFF, 0xFF, 0xFF, 0xFF, // mov ebx,-1
            0x48, 0x85, 0xFF, // test rdi,rdi
            0x74, 0x29, // je
            0x8B, 0xC3, // mov eax,ebx
            0xF0, 0x0F, 0xC1, 0x47, 0x08, // lock xadd [rdi+8],eax
            0x83, 0xF8, 0x01, // cmp eax,1
            0x75, 0x1D, // jne
            0x48, 0x8B, 0x07, // mov rax,[rdi]
            0x48, 0x8B, 0xCF, // mov rcx,rdi
            0xFF, 0x10, // call [rax]
            0x8B, 0xC3, // mov eax,ebx
            0xF0, 0x0F, 0xC1, 0x47, 0x0C, // lock xadd [rdi+0Ch],eax
            0x83, 0xF8, 0x01, // cmp eax,1
            0x75, 0x09, // jne
            0x48, 0x8B, 0x07, // mov rax,[rdi]
            0x48, 0x8B, 0xCF, // mov rcx,rdi
            0xFF, 0x50, 0x08, // call [rax+8]
        ],
    }),
    old_shapes: Some(OldShapes {
        group: 0x12A_E26B,
        group_bytes: [
            0x48, 0x8B, 0x7E, 0x18, // mov rdi,[rsi+18h]
            0x48, 0x8B, 0x5E, 0x10, // mov rbx,[rsi+10h]
            0x48, 0x3B, 0xDF, // cmp rbx,rdi
            0x74, 0x1B, // je
            0x48, 0x8B, 0x0B, // mov rcx,[rbx]
            0x48, 0x85, 0xC9, // test rcx,rcx
            0x74, 0x0A, // je
            0x48, 0x8B, 0x01, // mov rax,[rcx]
            0xBA, 0x01, 0x00, 0x00, 0x00, // mov edx,1
            0xFF, 0x10, // call [rax]
            0x48, 0x83, 0xC3, 0x08, // add rbx,8
            0x48, 0x3B, 0xDF, // cmp rbx,rdi
            0x75, 0xE5, // jne
        ],
        delete_at: 21,
        in_world: 0x280_8486,
        in_world_bytes: [0x80, 0x79, 0x40, 0x00],
    }),
    tile_placing: Some(TilePlacing {
        load: CallSpot {
            run: 0x21A_ECBC,
            bytes: &[
                0x48, 0x8D, 0x83, 0x00, 0x01, 0x00, 0x00, // lea rax,[rbx+100h]
                0x4D, 0x8B, 0x8D, 0xB8, 0x00, 0x00, 0x00, // mov r9,[r13+0B8h]
                0x4C, 0x8D, 0x83, 0xE8, 0x00, 0x00, 0x00, // lea r8,[rbx+0E8h]
                0x49, 0x8D, 0x8D, 0xC0, 0x00, 0x00, 0x00, // lea rcx,[r13+0C0h]
                0x48, 0x89, 0x44, 0x24, 0x20, // mov [rsp+20h],rax
                0x4D, 0x8B, 0x89, 0xB8, 0xD3, 0x00, 0x00, // mov r9,[r9+0D3B8h]
                0x48, 0x8B, 0x93, 0xE0, 0x00, 0x00, 0x00, // mov rdx,[rbx+0E0h]
                0xE8, 0x1F, 0xA7, 0xF2, 0xFD, // call
            ],
            call_at: 47,
            thunk: 0xD_940F,
        },
        thunk_bytes: [0xE9, 0x5C, 0xA5, 0xFA, 0x01],
        place: 0x208_3970,
        place_bytes: [
            0x4C, 0x89, 0x4C, 0x24, 0x20, 0x4C, 0x89, 0x44, 0x24, 0x18, 0x48, 0x89, 0x54, 0x24,
            0x10, 0x48, 0x89, 0x4C, 0x24, 0x08,
        ],
        stretch: 0x208_3BCF,
        stretch_bytes: [0x8B, 0x47, 0x10],
        next_stretch: 0x208_3BF4,
        next_stretch_bytes: [0x48, 0x83, 0xC7, 0x18],
        kind: 0x208_3B60,
        kind_bytes: [0x8B, 0x07],
        skipped: 0x208_3B73,
        skipped_bytes: [0x83, 0xF8, 0x02, 0x75, 0x04, 0x8B, 0xD8],
        region: 0x208_3AE4,
        region_bytes: [0x48, 0x8D, 0x48, 0x10],
        next_region: 0x208_3AC8,
        next_region_bytes: [0x48, 0x83, 0xC0, 0x20],
    }),
    model_lists: Some(ModelLists {
        make: [
            CallSpot {
                run: 0x20E_3787,
                bytes: &[
                    0x48, 0x63, 0x86, 0xBC, 0x00, 0x00,
                    0x00, // movsxd rax,[rsi+BCh], how many
                    0x48, 0x03, 0xC0, // add rax,rax
                    0x48, 0x8D, 0x4D, 0xF7, // lea rcx,[rbp-9]
                    0x48, 0x89, 0x4C, 0x24, 0x30, // mov [rsp+30h],rcx
                    0xC7, 0x44, 0x24, 0x28, 0x00, 0x00, 0x00,
                    0x00, // mov dword ptr [rsp+28h],0
                    0x48, 0x89, 0x44, 0x24, 0x20, // mov [rsp+20h],rax
                    0x4C, 0x8B, 0xCB, // mov r9,rbx
                    0x4D, 0x8B, 0xC4, // mov r8,r12
                    0x48, 0x8B, 0x16, // mov rdx,[rsi]
                    0x49, 0x8B, 0xCF, // mov rcx,r15
                    0xE8, 0x23, 0x11, 0x0B, 0xFE, // call
                ],
                call_at: 44,
                thunk: 0x19_48DB,
            },
            CallSpot {
                run: 0x20E_3938,
                bytes: &[
                    0x48, 0x63, 0x86, 0xBC, 0x00, 0x00,
                    0x00, // movsxd rax,[rsi+BCh], how many
                    0x48, 0xC1, 0xE0, 0x02, // shl rax,2
                    0x48, 0x8D, 0x4D, 0xF7, // lea rcx,[rbp-9]
                    0x48, 0x89, 0x4C, 0x24, 0x30, // mov [rsp+30h],rcx
                    0xC7, 0x44, 0x24, 0x28, 0x01, 0x00, 0x00,
                    0x00, // mov dword ptr [rsp+28h],1
                    0x48, 0x89, 0x44, 0x24, 0x20, // mov [rsp+20h],rax
                    0x4D, 0x8B, 0x8F, 0x40, 0x01, 0x00, 0x00, // mov r9,[r15+140h]
                    0x4D, 0x8B, 0xC4, // mov r8,r12
                    0x48, 0x8B, 0x16, // mov rdx,[rsi]
                    0x48, 0x8B, 0xCB, // mov rcx,rbx
                    0xE8, 0x6D, 0x0F, 0x0B, 0xFE, // call
                ],
                call_at: 49,
                thunk: 0x19_48DB,
            },
        ],
        made: Thunk {
            at: 0x19_48DB,
            jump: [0xE9, 0xE0, 0xD9, 0xCF, 0x01],
            function: 0x1E9_22C0,
            bytes: &[
                0x48, 0x89, 0x5C, 0x24, 0x10, // mov [rsp+10h],rbx
                0x55, 0x56, 0x57, // push rbp, rsi, rdi
                0x41, 0x54, 0x41, 0x55, 0x41, 0x56, 0x41, 0x57, // push r12 to r15
                0x48, 0x8D, 0xAC, 0x24, 0x10, 0xFF, 0xFF, 0xFF, // lea rbp,[rsp-F0h]
                0x48, 0x81, 0xEC, 0xF0, 0x01, 0x00, 0x00, // sub rsp,1F0h
            ],
        },
        bytes: 0x1E9_230E,
        bytes_bytes: [0x48, 0x89, 0x11], // mov [rcx],rdx
        view: 0x1E9_236D,
        view_bytes: [0x49, 0x8D, 0x4E, 0x20], // lea rcx,[r14+20h]
        fill: 0x206_A120,
        fill_bytes: [
            0x40, 0x53, // push rbx
            0x48, 0x83, 0xEC, 0x20, // sub rsp,20h
            0xC7, 0x41, 0x0C, 0x00, 0x00, 0x00, 0x00, // mov dword ptr [rcx+0Ch],0
            0x48, 0x8B, 0xD9, // mov rbx,rcx
            0x48, 0x89, 0x11, // mov [rcx],rdx
            0x44, 0x89, 0x41, 0x08, // mov [rcx+8],r8d
        ],
        gone: Thunk {
            at: 0x11_B396,
            jump: [0xE9, 0x35, 0xBC, 0xD7, 0x01],
            function: 0x1E9_6FD0,
            bytes: &[
                0x40, 0x53, // push rbx
                0x48, 0x83, 0xEC, 0x20, // sub rsp,20h
                0x48, 0x8D, 0x59, 0x18, // lea rbx,[rcx+18h]
                0x48, 0x8B, 0xD3, // mov rdx,rbx
                0x48, 0x8B, 0x49, 0x10, // mov rcx,[rcx+10h]
            ],
        },
        source: 0x20E_0470,
        source_bytes: [
            0x48, 0x8B, 0xC1, // mov rax,rcx
            0x48, 0x8B, 0x89, 0x58, 0x01, 0x00, 0x00, // mov rcx,[rcx+158h]
            0x48, 0x85, 0xC9, // test rcx,rcx
            0x48, 0x0F, 0x45, 0xC1, // cmovne rax,rcx
            0xC3, // ret
        ],
        bones: 0x20E_2954,
        bones_bytes: [0x80, 0xBE, 0x20, 0x01, 0x00, 0x00, 0x00],
        corners: [
            (
                0x20E_2961,
                [
                    0x49, 0x8B, 0x87, 0xF8, 0x00, 0x00, 0x00, // mov rax,[r15+F8h]
                    0x49, 0x39, 0x87, 0xF0, 0x00, 0x00, 0x00, // cmp [r15+F0h],rax
                ],
            ),
            (
                0x20E_2802,
                [
                    0x49, 0x8B, 0x87, 0x10, 0x01, 0x00, 0x00, // mov rax,[r15+110h]
                    0x49, 0x39, 0x87, 0x08, 0x01, 0x00, 0x00, // cmp [r15+108h],rax
                ],
            ),
            (
                0x20E_34BC,
                [
                    0x49, 0x8B, 0x87, 0x30, 0x01, 0x00, 0x00, // mov rax,[r15+130h]
                    0x49, 0x39, 0x87, 0x28, 0x01, 0x00, 0x00, // cmp [r15+128h],rax
                ],
            ),
        ],
        steps: [
            (0x20E_289A, [0x48, 0x83, 0xC7, 0x2C]), // add rdi,2Ch
            (0x20E_28C0, [0x49, 0x6B, 0xCD, 0x3C]), // imul rcx,r13,3Ch
            (0x20E_35F4, [0x48, 0xC1, 0xE0, 0x04]), // shl rax,4
        ],
        on_card: [
            (
                0x20E_2AE9,
                [
                    0x48, 0x8B, 0xBE, 0xD0, 0x00, 0x00, 0x00, // mov rdi,[rsi+D0h]
                    0x48, 0x89, 0x86, 0xD0, 0x00, 0x00, 0x00, // mov [rsi+D0h],rax
                ],
            ),
            (
                0x20E_2EDC,
                [
                    0x48, 0x8B, 0xBE, 0xD0, 0x00, 0x00, 0x00, // mov rdi,[rsi+D0h]
                    0x48, 0x89, 0x86, 0xD0, 0x00, 0x00, 0x00, // mov [rsi+D0h],rax
                ],
            ),
        ],
        corners_view: 0x1E9_46D8,
        corners_view_bytes: [0x49, 0x8D, 0x4E, 0x28], // lea rcx,[r14+28h]
        corners_fill: 0x206_BAC0,
        corners_fill_bytes: [
            0x48, 0x89, 0x11, // mov [rcx],rdx
            0x48, 0x8B, 0xC1, // mov rax,rcx
            0x44, 0x89, 0x41, 0x08, // mov [rcx+8],r8d
            0x44, 0x89, 0x49, 0x0C, // mov [rcx+0Ch],r9d
            0xC3, // ret
        ],
    }),
    pass_draws: Some(PassDraws {
        record: Thunk {
            at: 0xE_4ACB,
            jump: [0xE9, 0x30, 0xA0, 0xF0, 0x01],
            function: 0x1FE_EB00,
            bytes: &[
                0x40, 0x55, 0x53, 0x56, 0x57, // push rbp, rbx, rsi, rdi
                0x41, 0x54, 0x41, 0x55, 0x41, 0x56, // push r12, r13, r14
                0x48, 0x8D, 0xAC, 0x24, 0xB0, 0xFD, 0xFF, 0xFF, // lea rbp,[rsp-250h]
            ],
        },
        kind: 0x1FE_EF07,
        kind_bytes: [0x8B, 0x0E],
        picture: 0x1FE_EED5,
        picture_bytes: [0xC5, 0xF8, 0x10, 0x86, 0x6C, 0x0A, 0x00, 0x00],
        draw: Thunk {
            at: 0x12_1110,
            jump: [0xE9, 0xCB, 0xC3, 0xF5, 0x01],
            function: 0x207_D4E0,
            bytes: &[
                0x48, 0x83, 0xEC, 0x48, // sub rsp,48h
                0x48, 0x8B, 0x49, 0x08, // mov rcx,[rcx+8]
                0x45, 0x33, 0xD2, // xor r10d,r10d
                0x48, 0x8B, 0x12, // mov rdx,[rdx]
                0x4C, 0x89, 0x54, 0x24, 0x30, // mov [rsp+30h],r10
                0x4C, 0x89, 0x54, 0x24, 0x28, // mov [rsp+28h],r10
                0x48, 0x8B, 0x01, // mov rax,[rcx]
                0x4C, 0x89, 0x4C, 0x24, 0x20, // mov [rsp+20h],r9
                0x4D, 0x8B, 0x48, 0x10, // mov r9,[r8+10h]
                0x44, 0x8B, 0x44, 0x24, 0x70, // mov r8d,[rsp+70h]
                0xFF, 0x90, 0xD8, 0x01, 0x00, 0x00, // call [rax+1D8h]
            ],
        },
        indices: Thunk {
            at: 0xD_3087,
            jump: [0xE9, 0x34, 0x55, 0xFB, 0x01],
            function: 0x208_85C0,
            bytes: &[
                0x48, 0x8B, 0x49, 0x08, // mov rcx,[rcx+8]
                0x48, 0x8B, 0x01, // mov rax,[rcx]
                0x48, 0xFF, 0xA0, 0x58, 0x01, 0x00, 0x00, // jmp [rax+158h]
            ],
        },
        vertices: Thunk {
            at: 0x9_9A99,
            jump: [0xE9, 0xC2, 0xEF, 0xFE, 0x01],
            function: 0x208_8A60,
            bytes: &[
                0x48, 0x81, 0xEC, 0x38, 0x02, 0x00, 0x00, // sub rsp,238h
                0x48, 0x8B, 0x05, 0x52, 0x98, 0x6F, 0x04, // mov rax,[..]
                0x48, 0x33, 0xC4, // xor rax,rsp
                0x48, 0x89, 0x84, 0x24, 0x20, 0x02, 0x00, 0x00, // mov [rsp+220h],rax
                0x4C, 0x8B, 0x12, // mov r10,[rdx]
                0x4C, 0x8B, 0x42, 0x08, // mov r8,[rdx+8]
                0x49, 0x8B, 0xD2, // mov rdx,r10
                0x4D, 0x3B, 0xD0, // cmp r10,r8
                0x74, 0x22, // je
                0x4C, 0x8D, 0x4C, 0x24, 0x20, // lea r9,[rsp+20h]
                0x0F, 0x1F, 0x00, // nop
                0x48, 0x8B, 0x02, // mov rax,[rdx]
                0x4D, 0x8D, 0x49, 0x10, // lea r9,[r9+10h]
                0x48, 0x83, 0xC2, 0x08, // add rdx,8
            ],
        },
        submit: Thunk {
            at: 0xF_7919,
            jump: [0xE9, 0x82, 0x57, 0xF8, 0x01],
            function: 0x207_D0A0,
            bytes: &[
                0x48, 0x89, 0x5C, 0x24, 0x18, // mov [rsp+18h],rbx
                0x48, 0x89, 0x4C, 0x24, 0x08, // mov [rsp+8],rcx
                0x55, 0x56, 0x57, // push rbp, rsi, rdi
                0x41, 0x54, 0x41, 0x55, 0x41, 0x56, 0x41, 0x57, // push r12 to r15
                0x48, 0x8B, 0xEC, // mov rbp,rsp
                0x48, 0x83, 0xEC, 0x50, // sub rsp,50h
                0x4C, 0x8B, 0xF2, // mov r14,rdx
                0x4C, 0x8B, 0xE1, // mov r12,rcx
            ],
        },
        submitted: 0x207_D1B0,
        submitted_bytes: [
            0x49, 0x8B, 0x07, // mov rax,[r15]
            0x4C, 0x8B, 0x60, 0x08, // mov r12,[rax+8]
        ],
        queue: 0x207_D315,
        queue_bytes: [
            0x49, 0x8B, 0x4C, 0x24, 0x08, // mov rcx,[r12+8]
            0x48, 0x85, 0xC9, // test rcx,rcx
            0x75, 0x04, // jne
            0x49, 0x8B, 0x0C, 0x24, // mov rcx,[r12]
        ],
        ninth: [
            (0x1FE_EB5A, &[0x48, 0x8B, 0x85, 0xD0, 0x02, 0x00, 0x00]),
            (0x1FE_EB6D, &[0x48, 0x89, 0x45, 0x78]),
            (0x1FE_EF39, &[0x4C, 0x8B, 0x75, 0x78]),
        ],
        values: [
            (0x1FE_EF46, &[0x4D, 0x8B, 0x06]),
            (0x1FE_EF4E, &[0x4D, 0x8B, 0x46, 0x08]),
        ],
        table: 0x207_FA30,
        table_bytes: [
            0x49, 0x63, 0xC0, // movsxd rax,r8d
            0x48, 0x0F, 0xAF, 0x41, 0x08, // imul rax,[rcx+8]
            0x48, 0x03, 0x41, 0x18, // add rax,[rcx+18h]
            0x48, 0x89, 0x02, // mov [rdx],rax
            0x48, 0x8B, 0xC2, // mov rax,rdx
            0xC3, // ret
        ],
        things: 0x1FE_F0AF,
        things_bytes: [
            0x48, 0x8B, 0x4B, 0x28, // mov rcx,[rbx+28h]
            0x48, 0x8D, 0x55, 0x78, // lea rdx,[rbp+78h]
            0x48, 0x8B, 0x89, 0xB0, 0xD3, 0x00, 0x00, // mov rcx,[rcx+0D3B0h]
        ],
        things_table: 0x1EA_5B4B,
        things_table_bytes: [
            0x44, 0x8B, 0x41, 0x40, // mov r8d,[rcx+40h]
            0x41, 0x83, 0xF8, 0xFF, // cmp r8d,-1
            0x74, 0x29, // je
            0x48, 0x8B, 0x49, 0x20, // mov rcx,[rcx+20h]
            0x48, 0x81, 0xC1, 0xD8, 0x02, 0x00, 0x00, // add rcx,2D8h
        ],
        heap: 0x208_8229,
        heap_bytes: [0x49, 0x8B, 0x47, 0x20],
        states: [
            // the heaps
            Thunk {
                at: 0x9_1E48,
                jump: [0xE9, 0xC3, 0x62, 0xFF, 0x01],
                function: 0x208_8110,
                bytes: &[
                    0x48, 0x89, 0x5C, 0x24, 0x18, // mov [rsp+18h],rbx
                    0x48, 0x89, 0x4C, 0x24, 0x08, // mov [rsp+8],rcx
                    0x55, 0x56, 0x57, // push rbp, rsi, rdi
                    0x41, 0x54, 0x41, 0x55, 0x41, 0x56, 0x41, 0x57, // push r12 to r15
                    0x48, 0x8B, 0xEC, // mov rbp,rsp
                ],
            },
            // the targets and the depth
            Thunk {
                at: 0x13_92A1,
                jump: [0xE9, 0xCA, 0xF3, 0xF4, 0x01],
                function: 0x208_8670,
                bytes: &[
                    0x48, 0x81, 0xEC, 0x98, 0x00, 0x00, 0x00, // sub rsp,98h
                    0x48, 0x8B, 0x05, 0x42, 0x9C, 0x6F, 0x04, // mov rax,[..]
                    0x48, 0x33, 0xC4, // xor rax,rsp
                    0x48, 0x89, 0x84, 0x24, 0x80, 0x00, 0x00, 0x00, // mov [rsp+80h],rax
                    0x4C, 0x8B, 0x0A, // mov r9,[rdx]
                    0x4C, 0x8B, 0xD9, // mov r11,rcx
                    0x4C, 0x8B, 0x52, 0x08, // mov r10,[rdx+8]
                ],
            },
            // the viewports
            Thunk {
                at: 0x13_AF16,
                jump: [0xE9, 0xE5, 0xDB, 0xF4, 0x01],
                function: 0x208_8B00,
                bytes: &[
                    0x48, 0x81, 0xEC, 0xB8, 0x01, 0x00, 0x00, // sub rsp,1B8h
                    0x48, 0x8B, 0x05, 0xB2, 0x97, 0x6F, 0x04, // mov rax,[..]
                    0x48, 0x33, 0xC4, // xor rax,rsp
                    0x48, 0x89, 0x84, 0x24, 0xA0, 0x01, 0x00, 0x00, // mov [rsp+1A0h],rax
                    0x4C, 0x8B, 0x4A, 0x08, // mov r9,[rdx+8]
                    0x4C, 0x8B, 0xD2, // mov r10,rdx
                    0x4C, 0x8B, 0x02, // mov r8,[rdx]
                ],
            },
            // the scissors
            Thunk {
                at: 0xB_8EA8,
                jump: [0xE9, 0xC3, 0xF9, 0xFC, 0x01],
                function: 0x208_8870,
                bytes: &[
                    0x48, 0x89, 0x5C, 0x24, 0x18, // mov [rsp+18h],rbx
                    0x57, // push rdi
                    0x48, 0x81, 0xEC, 0x30, 0x01, 0x00, 0x00, // sub rsp,130h
                    0x48, 0x8B, 0x05, 0x3C, 0x9A, 0x6F, 0x04, // mov rax,[..]
                    0x48, 0x33, 0xC4, // xor rax,rsp
                    0x48, 0x89, 0x84, 0x24, 0x20, 0x01, 0x00, 0x00, // mov [rsp+120h],rax
                    0x4C, 0x8B, 0x5A, 0x08, // mov r11,[rdx+8]
                ],
            },
            // the root signature
            Thunk {
                at: 0xA_640B,
                jump: [0xE9, 0x70, 0x21, 0xFE, 0x01],
                function: 0x208_8580,
                bytes: &[
                    0x48, 0x8B, 0x49, 0x08, // mov rcx,[rcx+8]
                    0x48, 0x8B, 0x12, // mov rdx,[rdx]
                    0x48, 0x8B, 0x01, // mov rax,[rcx]
                    0x48, 0xFF, 0xA0, 0xF0, 0x00, 0x00, 0x00, // jmp [rax+0F0h]
                ],
            },
            // a buffer of values
            Thunk {
                at: 0x18_5E21,
                jump: [0xE9, 0xBA, 0x26, 0xF0, 0x01],
                function: 0x208_84E0,
                bytes: &[
                    0x48, 0x8B, 0x49, 0x08, // mov rcx,[rcx+8]
                    0x48, 0x8B, 0x01, // mov rax,[rcx]
                    0x48, 0xFF, 0xA0, 0x30, 0x01, 0x00, 0x00, // jmp [rax+130h]
                ],
            },
            // a table
            Thunk {
                at: 0x14_0236,
                jump: [0xE9, 0xC5, 0x82, 0xF4, 0x01],
                function: 0x208_8500,
                bytes: &[
                    0x48, 0x8B, 0x49, 0x08, // mov rcx,[rcx+8]
                    0x48, 0x8B, 0x01, // mov rax,[rcx]
                    0x48, 0xFF, 0xA0, 0x00, 0x01, 0x00, 0x00, // jmp [rax+100h]
                ],
            },
            // the pipeline
            Thunk {
                at: 0x3_93EC,
                jump: [0xE9, 0xEF, 0xF1, 0x04, 0x02],
                function: 0x208_85E0,
                bytes: &[
                    0x48, 0x8B, 0x49, 0x08, // mov rcx,[rcx+8]
                    0x48, 0x8B, 0x12, // mov rdx,[rdx]
                    0x48, 0x8B, 0x01, // mov rax,[rcx]
                    0x48, 0xFF, 0xA0, 0xC8, 0x00, 0x00, 0x00, // jmp [rax+0C8h]
                ],
            },
            // the topology
            Thunk {
                at: 0x19_E827,
                jump: [0xE9, 0xD4, 0x9D, 0xEE, 0x01],
                function: 0x208_8600,
                bytes: &[
                    0x48, 0x89, 0x5C, 0x24, 0x08, // mov [rsp+8],rbx
                    0x57, // push rdi
                    0x48, 0x83, 0xEC, 0x20, // sub rsp,20h
                    0x48, 0x8B, 0x79, 0x08, // mov rdi,[rcx+8]
                    0x8B, 0xCA, // mov ecx,edx
                    0x48, 0x8B, 0x07, // mov rax,[rdi]
                    0x48, 0x8B, 0x98, 0xA0, 0x00, 0x00, 0x00, // mov rbx,[rax+0A0h]
                ],
            },
            // a few constants
            Thunk {
                at: 0x4_52B9,
                jump: [0xE9, 0x62, 0x32, 0x04, 0x02],
                function: 0x208_8520,
                bytes: &[
                    0x48, 0x83, 0xEC, 0x38, // sub rsp,38h
                    0x48, 0x8B, 0x49, 0x08, // mov rcx,[rcx+8]
                    0x4D, 0x8B, 0xD1, // mov r10,r9
                    0x49, 0xC1, 0xEA, 0x02, // shr r10,2
                    0x4D, 0x8B, 0xC8, // mov r9,r8
                    0x45, 0x8B, 0xC2, // mov r8d,r10d
                    0xC7, 0x44, 0x24, 0x20, 0x00, 0x00, 0x00,
                    0x00, // mov dword ptr [rsp+20h],0
                    0x48, 0x8B, 0x01, // mov rax,[rcx]
                    0xFF, 0x90, 0x20, 0x01, 0x00, 0x00, // call [rax+120h]
                ],
            },
            // the shading rate of a pipeline
            Thunk {
                at: 0xA_50F1,
                jump: [0xE9, 0x4A, 0x38, 0xFE, 0x01],
                function: 0x208_8940,
                bytes: &[
                    0x48, 0x83, 0xEC, 0x28, // sub rsp,28h
                    0x83, 0xBA, 0xC0, 0x07, 0x00, 0x00, 0x00, // cmp dword ptr [rdx+7C0h],0
                    0x74, 0x50, // je
                    0x80, 0x79, 0x10, 0x00, // cmp byte ptr [rcx+10h],0
                    0x0F, 0xB6, 0x92, 0xC4, 0x07, 0x00, 0x00, // movzx edx,byte ptr [rdx+7C4h]
                    0x48, 0x89, 0x5C, 0x24, 0x20, // mov [rsp+20h],rbx
                    0x48, 0x8B, 0x59, 0x08, // mov rbx,[rcx+8]
                ],
            },
            // the picture of shading rates
            Thunk {
                at: 0x1_A74E,
                jump: [0xE9, 0x6D, 0xE2, 0x06, 0x02],
                function: 0x208_89C0,
                bytes: &[
                    0x48, 0x89, 0x74, 0x24, 0x10, // mov [rsp+10h],rsi
                    0x57, // push rdi
                    0x48, 0x83, 0xEC, 0x20, // sub rsp,20h
                    0x48, 0x8B, 0xF1, // mov rsi,rcx
                    0x49, 0x8B, 0xF8, // mov rdi,r8
                    0x48, 0x8B, 0xCA, // mov rcx,rdx
                    0xE8, 0x18, 0xFF, 0xF7, 0xFD, // call
                    0x84, 0xC0, // test al,al
                    0x74, 0x55, // je
                    0x48, 0x8B, 0x4E, 0x08, // mov rcx,[rsi+8]
                ],
            },
        ],
        opens: 0x1FE_EBFB,
        opens_bytes: [0x80, 0xBD, 0xE0, 0x02, 0x00, 0x00, 0x00],
        depth: 0x1FE_EC93,
        depth_bytes: [0x48, 0x8B, 0x4E, 0x58],
        view: 0x1E8_F2DA,
        view_bytes: [0x4C, 0x8B, 0x4F, 0x20],
        texture: 0x207_9A26,
        texture_bytes: [0x48, 0x8B, 0x57, 0x10],
        start: 0x1FB_FA04,
        start_bytes: [0x89, 0x9D, 0x10, 0x12, 0x00, 0x00],
        number: 0x1FB_FAD4,
        number_bytes: [0x89, 0xB5, 0xDC, 0x1C, 0x00, 0x00],
        both_eyes: 0x1FE_ED1B,
        both_eyes_bytes: [0x80, 0xBE, 0x25, 0x0B, 0x00, 0x00, 0x00],
        key: 0x1FC_92E2,
        key_bytes: [0x48, 0x3B, 0x78, 0x10],
        keyed: 0x1FC_9307,
        keyed_bytes: [0x48, 0x83, 0xC0, 0x18],
        each_eye: 0x213_1673,
        each_eye_bytes: [
            0x48, 0xB8, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, // mov rax,..
            0x48, 0x0B, 0xF8, // or rdi,rax
        ],
        cut: 0x1FA_BAA8,
        cut_bytes: [0x41, 0x8B, 0xC0, 0x83, 0xE0, 0x07, 0x89, 0x44, 0x24, 0x68],
        pass_of: 0x1FA_D021,
        pass_of_bytes: [0x49, 0x8B, 0xC7, 0x48, 0xC1, 0xE8, 0x15, 0x83, 0xE0, 0x7F],
        numbered: 0x1FA_D0E0,
        numbered_bytes: [
            0x83, 0xF8, 0x07, 0x75, 0x2E, // cmp eax,7 and jne
            0x48, 0x8B, 0xCB, // mov rcx,rbx
            0x83, 0x7C, 0x24, 0x68, 0x02, 0x75, 0x12, // cmp dword ptr [rsp+68h],2 and jne
        ],
        corners: 0x1FA_BF09,
        corners_bytes: [
            0x4D, 0x8B, 0xE7, // mov r12,r15
            0x49, 0xC1, 0xEC, 0x0D, // shr r12,0Dh
            0x41, 0x83, 0xE4, 0x07, // and r12d,7
        ],
        program: 0x1FA_CF3F,
        program_bytes: [
            0x41, 0x83, 0xFC, 0x07, 0x75, 0x2C, // cmp r12d,7 and jne
            0x49, 0x8B, 0xCF, // mov rcx,r15
            0x48, 0xC1, 0xE9, 0x10, // shr rcx,10h
            0x83, 0xE1, 0x1F, // and ecx,1Fh
        ],
        material: 0x1FE_F5F6,
        material_bytes: [
            0x48, 0x8B, 0x44, 0x24, 0x78, // mov rax,[rsp+78h]
            0x8B, 0x90, 0xA4, 0x21, 0x00, 0x00, // mov edx,[rax+21A4h]
        ],
        one: Thunk {
            at: 0x14_E354,
            jump: [0xE9, 0xA7, 0xE4, 0xF2, 0x01],
            function: 0x207_C800,
            bytes: &[
                0x48, 0x8B, 0x49, 0x08, // mov rcx,[rcx+8]
                0x48, 0x8B, 0x01, // mov rax,[rcx]
                0x4C, 0x8B, 0x50, 0x68, // mov r10,[rax+68h]
                0x49, 0xFF, 0xE2, // jmp r10
            ],
        },
        own_values: 0x1FF_017F,
        own_values_bytes: [0x41, 0x8B, 0x91, 0x9C, 0x21, 0x00, 0x00],
        kinds: [
            (0x1FA_CF71, [0x41, 0x83, 0xFC, 0x01]),
            (0x1FA_CFA0, [0x41, 0x83, 0xFC, 0x02]),
            (0x1FA_CFCC, [0x41, 0x83, 0xFC, 0x03]),
        ],
        plain: 0x1FA_CFF8,
        plain_bytes: [0x48, 0x85, 0xC9, 0x74, 0x0F],
        pieces: PassPieces {
            run: 0x1FE_E07C,
            bytes: &[
                0xBF, 0x01, 0x00, 0x00, 0x00, // mov edi,1
                0x45, 0x38, 0xAE, 0xD8, 0x0A, 0x00, 0x00, // cmp [r14+0AD8h],r13b
                0x0F, 0x84, 0x06, 0x01, 0x00, 0x00, // je
                0x41, 0x8B, 0x0E, // mov ecx,[r14]
                0xC5, 0xF8, 0x77, // vzeroupper
                0xE8, 0xC7, 0x6A, 0x00, 0x00, // call
                0x4C, 0x8B, 0x6D, 0xC8, // mov r13,[rbp-38h]
                0x84, 0xC0, // test al,al
                0x0F, 0x84, 0xF3, 0x00, 0x00, 0x00, // je
                0x41, 0x81, 0xFD, 0x00, 0x02, 0x00, 0x00, // cmp r13d,200h
                0x0F, 0x8C, 0xE6, 0x00, 0x00, 0x00, // jl
                0x41, 0x8B, 0xC5, // mov eax,r13d
                0x99, // cdq
                0x0F, 0xB6, 0xD2, // movzx edx,dl
                0x03, 0xC2, // add eax,edx
                0xC1, 0xF8, 0x08, // sar eax,8
                0xBF, 0x04, 0x00, 0x00, 0x00, // mov edi,4
                0x3B, 0xC7, // cmp eax,edi
                0x0F, 0x4C, 0xF8, // cmovl edi,eax
                0x89, 0x7D, 0xA8, // mov [rbp-58h],edi
            ],
            asks_at: 0x29,
            asks_len: 13,
            uncut: 0x1FE_E198,
            taken_at: 0x4C,
            lists: [
                (0x1FD_64F3, &[0x48, 0x83, 0xF9, 0x30], 3),
                (0x1FD_6550, &[0xBA, 0x30, 0x00, 0x00, 0x00], 1),
                (0x1FD_692E, &[0x83, 0xFF, 0x30], 2),
            ],
        },
    }),
    skeletons: Some(Skeletons {
        ask: CallSpot {
            run: 0x20E_CC04,
            bytes: &[
                0x41, 0xB9, 0x40, 0x00, 0x00, 0x00, // mov r9d,40h
                0x41, 0xB8, 0x00, 0x01, 0x00, 0x00, // mov r8d,100h
                0x48, 0x8B, 0x17, // mov rdx,[rdi]
                0x49, 0x8B, 0xCC, // mov rcx,r12
                0xC5, 0xF8, 0x77, // vzeroupper
                0xE8, 0x7C, 0x7F, 0xFD, 0xFD, // call
            ],
            call_at: 21,
            thunk: 0xC_4B9A,
        },
        kind: 0x20E_CBE0,
        kind_bytes: [0xC7, 0x45, 0xEF, 0x2F, 0x00, 0x00, 0x00],
        make: CallSpot {
            run: 0x1E9_42B8,
            bytes: &[
                0x89, 0x44, 0x24, 0x30, // mov [rsp+30h],eax
                0xC7, 0x44, 0x24, 0x28, 0x04, 0x00, 0x00, 0x00, // mov dword ptr [rsp+28h],4
                0x48, 0x8D, 0x44, 0x24, 0x68, // lea rax,[rsp+68h]
                0x48, 0x89, 0x44, 0x24, 0x20, // mov [rsp+20h],rax
                0xE8, 0x8C, 0xD0, 0x27, 0xFE, // call
            ],
            call_at: 22,
            thunk: 0x11_135F,
        },
        read_view: CodeSpot {
            run: 0x207_A360,
            bytes: &[
                0x48, 0x89, 0x5C, 0x24, 0x08, // mov [rsp+8],rbx
                0x57, // push rdi
                0x48, 0x83, 0xEC, 0x50, // sub rsp,50h
                0x48, 0x8B, 0xDA, // mov rbx,rdx
                0x49, 0x8B, 0xF9, // mov rdi,r9
                0x48, 0x8D, 0x54, 0x24, 0x68, // lea rdx,[rsp+68h]
                0xE8, 0xF7, 0xAD, 0x0E, 0xFE, // call
                0x8B, 0x8C, 0x24, 0x80, 0x00, 0x00, 0x00, // mov ecx,[rsp+80h]
                0x33, 0xC0, // xor eax,eax
                0xC5, 0xF9, 0xEF, 0xC0, // vpxor xmm0,xmm0,xmm0
                0xC5, 0xFC, 0x11, 0x44, 0x24, 0x20, // vmovups [rsp+20h],ymm0
                0xC7, 0x44, 0x24, 0x24, 0x01, 0x00, 0x00, 0x00, // mov dword ptr [rsp+24h],1
                0x48, 0x89, 0x44, 0x24, 0x40, // mov [rsp+40h],rax
                0xC5, 0xF8, 0x77, // vzeroupper
                0xE8, 0xA9, 0xAA, 0x14, 0xFE, // call
                0x4C, 0x8B, 0x4C, 0x24, 0x68, // mov r9,[rsp+68h]
                0x4C, 0x8D, 0x44, 0x24, 0x20, // lea r8,[rsp+20h]
                0x48, 0x8B, 0x57, 0x10, // mov rdx,[rdi+10h]
                0x33, 0xC9, // xor ecx,ecx
                0x39, 0x8C, 0x24, 0x98, 0x00, 0x00, 0x00, // cmp [rsp+98h],ecx
                0x48, 0x89, 0x4C, 0x24, 0x30, // mov [rsp+30h],rcx
                0x89, 0x44, 0x24, 0x20, // mov [rsp+20h],eax
                0x0F, 0x95, 0xC1, // setne cl
                0x8B, 0x84, 0x24, 0x90, 0x00, 0x00, 0x00, // mov eax,[rsp+90h]
                0x89, 0x4C, 0x24, 0x40, // mov [rsp+40h],ecx
                0x48, 0x8B, 0x4B, 0x18, // mov rcx,[rbx+18h]
                0x89, 0x44, 0x24, 0x3C, // mov [rsp+3Ch],eax
            ],
            at: 112,
            len: 8,
        },
        write_view: CodeSpot {
            run: 0x207_B3A0,
            bytes: &[
                0x48, 0x89, 0x5C, 0x24, 0x08, // mov [rsp+8],rbx
                0x57, // push rdi
                0x48, 0x83, 0xEC, 0x60, // sub rsp,60h
                0x48, 0x8B, 0xDA, // mov rbx,rdx
                0x49, 0x8B, 0xF9, // mov rdi,r9
                0x48, 0x8D, 0x54, 0x24, 0x78, // lea rdx,[rsp+78h]
                0xE8, 0xB7, 0x9D, 0x0E, 0xFE, // call
                0x8B, 0x8C, 0x24, 0x90, 0x00, 0x00, 0x00, // mov ecx,[rsp+90h]
                0x33, 0xC0, // xor eax,eax
                0xC5, 0xF9, 0xEF, 0xC0, // vpxor xmm0,xmm0,xmm0
                0xC5, 0xFC, 0x11, 0x44, 0x24, 0x30, // vmovups [rsp+30h],ymm0
                0xC7, 0x44, 0x24, 0x34, 0x01, 0x00, 0x00, 0x00, // mov dword ptr [rsp+34h],1
                0x48, 0x89, 0x44, 0x24, 0x50, // mov [rsp+50h],rax
                0xC5, 0xF8, 0x77, // vzeroupper
                0xE8, 0x69, 0x9A, 0x14, 0xFE, // call
                0x48, 0x8B, 0x4B, 0x18, // mov rcx,[rbx+18h]
                0x4C, 0x8D, 0x4C, 0x24, 0x30, // lea r9,[rsp+30h]
                0x48, 0x8B, 0x57, 0x10, // mov rdx,[rdi+10h]
                0x89, 0x44, 0x24, 0x30, // mov [rsp+30h],eax
                0x8B, 0x84, 0x24, 0x98, 0x00, 0x00, 0x00, // mov eax,[rsp+98h]
                0x89, 0x44, 0x24, 0x40, // mov [rsp+40h],eax
                0x8B, 0x84, 0x24, 0xA0, 0x00, 0x00, 0x00, // mov eax,[rsp+0A0h]
                0x89, 0x44, 0x24, 0x44, // mov [rsp+44h],eax
            ],
            at: 94,
            len: 11,
        },
        copy: CodeSpot {
            run: 0x207_8260,
            bytes: &[
                0x48, 0x83, 0xEC, 0x38, // sub rsp,38h
                0x48, 0x8B, 0x49, 0x08, // mov rcx,[rcx+8]
                0x4D, 0x8B, 0xD9, // mov r11,r9
                0x4C, 0x8B, 0x4A, 0x10, // mov r9,[rdx+10h]
                0x48, 0x8B, 0x01, // mov rax,[rcx]
                0x49, 0x8B, 0x53, 0x10, // mov rdx,[r11+10h]
                0x4C, 0x8B, 0x50, 0x78, // mov r10,[rax+78h]
                0x48, 0x8B, 0x44, 0x24, 0x68, // mov rax,[rsp+68h]
                0x48, 0x89, 0x44, 0x24, 0x28, // mov [rsp+28h],rax
                0x4C, 0x89, 0x44, 0x24, 0x20, // mov [rsp+20h],r8
                0x4C, 0x8B, 0x44, 0x24, 0x60, // mov r8,[rsp+60h]
            ],
            at: 41,
            len: 5,
        },
    }),
    view_switches: Some(ViewSwitches {
        run: 0x1F1_52C7,
        bytes: &[
            0x0F, 0xB6, 0x05, 0xF2, 0x57, 0x31, 0x05, // movzx eax,byte ptr [..]
            0x88, 0x86, 0x88, 0x02, 0x00, 0x00, // mov [rsi+288h],al
            0x0F, 0xB6, 0x05, 0xE7, 0x57, 0x31, 0x05, // movzx eax,byte ptr [..]
            0x88, 0x86, 0x89, 0x02, 0x00, 0x00, // mov [rsi+289h],al
            0x0F, 0xB6, 0x05, 0xDC, 0x57, 0x31, 0x05, // movzx eax,byte ptr [..]
            0x88, 0x86, 0x8A, 0x02, 0x00, 0x00, // mov [rsi+28Ah],al
        ],
        window: 0x1F7_E7FE,
        window_bytes: [0x48, 0x89, 0x11, 0x48, 0x8B, 0x02],
        holder: 0x1F7_E84E,
        holder_bytes: [0x48, 0x8D, 0x7B, 0x68],
        alone: 0x1F7_4487,
        alone_bytes: [0x80, 0xB8, 0x50, 0x07, 0x00, 0x00, 0x00],
        mode: 0x1F7_44F6,
        mode_bytes: [
            0x41, 0x89, 0x9F, 0x04, 0x61, 0x1D, 0x00, // mov [r15+1D6104h],ebx
            0x41, 0x89, 0x9F, 0x00, 0x61, 0x1D, 0x00, // mov [r15+1D6100h],ebx
        ],
    }),
    draw_threads: Some(DrawThreads {
        ask: CallSpot {
            run: 0x79_EC12,
            bytes: &[
                0x49, 0x8B, 0x8E, 0x88, 0x12, 0x00, 0x00, // mov rcx,[r14+1288h]
                0x48, 0x8B, 0x89, 0x20, 0x04, 0x00, 0x00, // mov rcx,[rcx+420h]
                0xE8, 0xC5, 0x14, 0xA1, 0xFF, // call
                0x48, 0x8B, 0xD8, // mov rbx,rax
            ],
            call_at: 14,
            thunk: 0x1B_00EA,
        },
        ask_thunk_bytes: [0xE9, 0xB1, 0x89, 0xE1, 0x01],
        ask_function: 0x1FC_8AA0,
        ask_function_bytes: [
            0x48, 0x8B, 0x41, 0x68, // mov rax,[rcx+68h]
            0x48, 0x05, 0x20, 0x10, 0x00, 0x00, // add rax,1020h
            0xC3, // ret
        ],
        again: Thunk {
            at: 0xB_A168,
            jump: [0xE9, 0xE3, 0xAC, 0x9D, 0x02],
            function: 0x2A9_4E50,
            bytes: &[
                0x48, 0x89, 0x5C, 0x24, 0x08, // mov [rsp+8],rbx
                0x57, // push rdi
                0x48, 0x83, 0xEC, 0x20, // sub rsp,20h
                0x48, 0x8B, 0xDA, // mov rbx,rdx
                0x48, 0x8B, 0xF9, // mov rdi,rcx
                0xE8, 0x77, 0xDC, 0x6E, 0xFD, // call, the ending
                0x48, 0x8B, 0xD3, // mov rdx,rbx
                0x48, 0x8B, 0xCF, // mov rcx,rdi
                0x48, 0x8B, 0x5C, 0x24, 0x30, // mov rbx,[rsp+30h]
                0x48, 0x83, 0xC4, 0x20, // add rsp,20h
                0x5F, // pop rdi
                0xE9, 0x98, 0x87, 0x60, 0xFD, // jmp, the starting
            ],
        },
        threads: 0x2A9_56BD,
        threads_bytes: [
            0x4C, 0x8D, 0xA9, 0x48, 0x01, 0x00, 0x00, // lea r13,[rcx+148h]
            0x48, 0x8B, 0x5A, 0x08, // mov rbx,[rdx+8]
            0x48, 0x2B, 0x1A, // sub rbx,[rdx]
            0x48, 0xC1, 0xFB, 0x03, // sar rbx,3
        ],
    }),
    physics_rest: Some(PhysicsRest {
        ask: CallSpot {
            run: 0x158_F5A0,
            bytes: &[
                0xC5, 0xF8, 0x77, // vzeroupper
                0xE8, 0x6E, 0xC7, 0xC0, 0xFE, // call
                0xC5, 0xF8, 0x28, 0xF8, // vmovaps xmm7,xmm0
                0x33, 0xED, // xor ebp,ebp
                0xC5, 0xF9, 0x2F, 0x86, 0x90, 0x01, 0x00, 0x00, // vcomisd xmm0,[rsi+190h]
                0x0F, 0x86, 0x70, 0x03, 0x00, 0x00, // jbe
            ],
            call_at: 3,
            thunk: 0x19_BD16,
        },
        clock_thunk_bytes: [0xE9, 0xC5, 0x9E, 0x96, 0x02],
        clock: 0x2B0_5BE0,
        clock_bytes: [
            0x48, 0x83, 0xEC, 0x28, // sub rsp,28h
            0x80, 0x3D, 0x9B, 0x44, 0xC7, 0x03, 0x00, // cmp byte ptr [..],0
            0x74, 0x09, // je
            0x48, 0x83, 0xC4, 0x28, // add rsp,28h
            0xE9, 0x21, 0x4C, 0x50, 0xFD, // jmp
        ],
        over: 0x158_F92C,
        over_bytes: [
            0x80, 0xBE, 0x36, 0x2E, 0x00, 0x00, 0x00, // cmp byte ptr [rsi+2E36h],0
            0x0F, 0x84, 0x67, 0xFC, 0xFF, 0xFF, // je
        ],
    }),
    frame_calls: frame_calls::BUILD_0_10_2,
    jobs: Some(Jobs {
        run: 0x2A9_4440,
        run_bytes: [
            0x48, 0x8B, 0x4A, 0x38, // mov rcx,[rdx+38h]
            0x48, 0x8D, 0x54, 0x24, 0x40, // lea rdx,[rsp+40h]
            0x48, 0x8B, 0x01, // mov rax,[rcx]
            0xFF, 0x50, 0x10, // call [rax+10h]
            0x33, 0xD2, // xor edx,edx
        ],
        call_at: 9,
        ground: 0xF_22A7,
        ground_calls: frame_calls::GROUND_0_10_2,
    }),
    pipelines: Some(pipelines::BUILD_0_10_2),
    world_pause: Some(world_pause::BUILD_0_10_2),
    texture_making: Some(texture_making::BUILD_0_10_2),
    load_threads: Some(load_threads::BUILD_0_10_2),
    ground_pieces: Some(ground_pieces::BUILD_0_10_2),
    mirrors: Some(Mirrors {
        round: CallSpot {
            run: 0x202_8375,
            bytes: &[
                0xC5, 0xF8, 0x28, 0xCE, // vmovaps xmm1,xmm6
                0x48, 0x8B, 0xCF, // mov rcx,rdi
                0xE8, 0x20, 0xE4, 0x04, 0xFE, // call
            ],
            call_at: 7,
            thunk: 0x7_67A1,
        },
        round_thunk_bytes: [0xE9, 0x8A, 0x28, 0xFB, 0x01],
        rounds: 0x202_9030,
        rounds_bytes: [
            0x48, 0x89, 0x5C, 0x24, 0x10, // mov [rsp+10h],rbx
            0x48, 0x89, 0x6C, 0x24, 0x18, // mov [rsp+18h],rbp
            0x56, 0x57, // push rsi, push rdi
            0x41, 0x54, 0x41, 0x56, 0x41, 0x57, // push r12, push r14, push r15
            0x48, 0x83, 0xEC, 0x30, // sub rsp,30h
        ],
        taking: 0x202_8355,
        taking_bytes: [
            0x4D, 0x8B, 0xE9, // mov r13,r9
            0x4D, 0x8B, 0xF8, // mov r15,r8
            0x48, 0x8B, 0xF9, // mov rdi,rcx
            0xC5, 0xF8, 0x28, 0xF1, // vmovaps xmm6,xmm1
        ],
        plan: CallSpot {
            run: 0x202_9190,
            bytes: &[
                0xC5, 0xF8, 0x28, 0xD6, // vmovaps xmm2,xmm6
                0xE8, 0x3C, 0xAD, 0x03, 0xFE, // call
                0x8B, 0xE8, // mov ebp,eax
            ],
            call_at: 4,
            thunk: 0x6_3ED5,
        },
        plan_thunk_bytes: [0xE9, 0xC6, 0x59, 0xF4, 0x01],
        planner: 0x1FA_98A0,
        planner_bytes: [
            0xC5, 0xFA, 0x11, 0x54, 0x24, 0x18, // vmovss [rsp+18h],xmm2
            0x48, 0x83, 0xEC, 0x18, // sub rsp,18h
            0x44, 0x8B, 0x42, 0x08, // mov r8d,[rdx+8]
            0x33, 0xC0, // xor eax,eax
            0x45, 0x85, 0xC0, // test r8d,r8d
            0xC5, 0xF8, 0x28, 0xCA, // vmovaps xmm1,xmm2
            0x44, 0x0F, 0x48, 0xC0, // cmovs r8d,eax
            0x38, 0x01, // cmp [rcx],al
            0x75, 0x0C, // jne
            0x44, 0x89, 0x42, 0x10, // mov [rdx+10h],r8d
            0x41, 0x8B, 0xC0, // mov eax,r8d
            0x48, 0x83, 0xC4, 0x18, // add rsp,18h
            0xC3, // ret
        ],
        slot: 0x202_913A,
        slot_bytes: [
            0x80, 0x78, 0x01, 0x00, // cmp byte ptr [rax+1],0
            0x48, 0x8D, 0x50, 0x30, // lea rdx,[rax+30h]
            0x75, 0x22, // jne
            0xC5, 0xFA, 0x10, 0x05, 0x34, 0x5F, 0x48, 0x01, // vmovss xmm0,[..], 60
            0x3B, 0xF5, // cmp esi,ebp
            0x89, 0x6A, 0x08, // mov [rdx+8],ebp
            0x8B, 0xC6, // mov eax,esi
            0x0F, 0x4C, 0xC5, // cmovl eax,ebp
            0xC5, 0xF0, 0x57, 0xC9, // vxorps xmm1,xmm1,xmm1
            0xC5, 0xF2, 0x2A, 0xC8, // vcvtsi2ss xmm1,xmm1,eax
            0xC5, 0xFA, 0x5E, 0xC1, // vdivss xmm0,xmm0,xmm1
            0xC5, 0xFA, 0x11, 0x02, // vmovss [rdx],xmm0
        ],
        view: 0x202_88A7,
        view_bytes: [0x49, 0x8D, 0x55, 0x2C],
        place: 0x2B6_2BA0,
        place_bytes: [
            0x8B, 0x42, 0x30, // mov eax,[rdx+30h]
            0x89, 0x01, // mov [rcx],eax
            0x8B, 0x42, 0x34, // mov eax,[rdx+34h]
            0x89, 0x41, 0x04, // mov [rcx+4],eax
            0x8B, 0x42, 0x38, // mov eax,[rdx+38h]
            0x89, // mov [rcx+8],eax
        ],
        shift: 0x202_88B8,
        shift_bytes: [
            0xC5, 0xFA, 0x10, 0x87, 0xF8, 0x00, 0x00, 0x00, // vmovss xmm0,[rdi+0F8h]
            0xC5, 0xFA, 0x10, 0x8F, 0xFC, 0x00, 0x00, 0x00, // vmovss xmm1,[rdi+0FCh]
            0x48, 0x8B, 0x8B, 0x58, 0x02, 0x00, 0x00, // mov rcx,[rbx+258h]
            0x4C, 0x8D, 0x44, 0x24, 0x30, // lea r8,[rsp+30h]
            0xC5, 0x7A, 0x58, 0x10, // vaddss xmm10,xmm0,[rax]
            0xC5, 0x72, 0x58, 0x58, 0x04, // vaddss xmm11,xmm1,[rax+4]
            0xC5, 0xFA, 0x10, 0x87, 0x00, 0x01, 0x00, 0x00, // vmovss xmm0,[rdi+100h]
            0xC5, 0x7A, 0x58, 0x60, 0x08, // vaddss xmm12,xmm0,[rax+8]
        ],
        list: 0x202_8381,
        list_bytes: [
            0x4C, 0x8B, 0x87, 0xB0, 0x00, 0x00, 0x00, // mov r8,[rdi+0B0h]
            0x49, 0xBC, 0x67, 0xBF, 0x10, 0x2B, 0x4A, 0xE3, 0x23, 0x13, // mov r12,..
            0x48, 0x8B, 0x8F, 0xB8, 0x00, 0x00, 0x00, // mov rcx,[rdi+0B8h]
        ],
        step: 0x202_9116,
        step_bytes: [
            0xFF, 0xC6, // inc esi
            0xFF, 0xC7, // inc edi
            0x48, 0x81, 0xC5, 0x58, 0x03, 0x00, 0x00, // add rbp,358h
        ],
        in_use: 0x202_8428,
        in_use_bytes: [0x80, 0xBB, 0xF0, 0x02, 0x00, 0x00, 0x00],
        on_car: 0x202_846D,
        on_car_bytes: [
            0x4C, 0x8D, 0x83, 0x60, 0x02, 0x00, 0x00, // lea r8,[rbx+260h]
            0x49, 0x8B, 0xD7, // mov rdx,r15
        ],
    }),
};

/// Every build the mod holds patch spots for.
pub const BUILDS: [&Build; 2] = [&V0_10_1, &V0_10_2];

/// The patch spots of the build with `stamp`, where the mod holds them.
pub fn build(stamp: u32) -> Option<&'static Build> {
    BUILDS.into_iter().find(|build| build.stamp == stamp)
}

/// Where the game's structures keep what the mod reads, the same on every
/// build above, since 0.10.2's code reads them through the same
/// instructions as 0.10.1's.
pub mod layout {
    /// In the streaming object, the pointer to the renderer's frame counter,
    /// which picks the list a freed slot waits in until its frame comes round.
    pub const FRAME_COUNTER_POINTER: usize = 0xC0_D6A8;

    /// In the renderer, the pointer to the streaming object.
    pub const RENDERER_STREAMING: usize = 0x10;

    /// In the streaming object, the pointer to the texture tile pool, whose
    /// size in tiles, tiles in use and peak follow from `+0x08`.
    pub const STREAMING_TILE_POOL: usize = 0xD3C0;
    pub const TILE_POOL_COUNTS: usize = 0x08;

    /// In the streaming object, the pointer to the object that holds the
    /// texture pool's memory, and in that the pointer to the memory, an
    /// `ID3D12Heap`. Read on 0.10.2.
    pub const STREAMING_TILES_HEAP: usize = 0xD3B8;
    pub const HEAP_MEMORY: usize = 0x08;

    /// In the streaming object, the tiles its loads still wait for.
    pub const STREAMING_TILES_PENDING: usize = 0xD3C8;

    /// The object behind each of the renderer's buffers, how long it is and
    /// where it has the card's own buffer, an `ID3D12Resource`. Read on
    /// 0.10.2, as the two below.
    pub const BUFFER_BYTES: usize = 0x38;
    pub const BUFFER_RESOURCE: usize = 0x10;

    /// In a level of a model's detail, the pointer to the one that has its
    /// corners, null where it has them itself, and whether they are the ones
    /// with bones, a byte. In the one that has them, the start and the end of
    /// the corners without bones, of the ones with, and of the outlines a
    /// shadow is drawn by, then how many bytes one of each has. Read on
    /// 0.10.2, as the one below.
    pub const LEVEL_SOURCE: usize = 0x158;
    pub const LEVEL_HAS_BONES: usize = 0x120;
    pub const LEVEL_CORNERS: usize = 0xF0;
    pub const LEVEL_CORNERS_WITH_BONES: usize = 0x108;
    pub const LEVEL_OUTLINES: usize = 0x128;
    pub const CORNER_BYTES: usize = 44;
    pub const CORNER_WITH_BONES_BYTES: usize = 60;
    pub const OUTLINE_BYTES: usize = 16;

    /// The pointer to the holder of its corners on the card, which each level
    /// has of its own, and in there the view a draw is handed, whose first
    /// eight bytes are the card's address.
    pub const LEVEL_ON_CARD: usize = 0xD0;
    pub const CORNERS_VIEW: usize = 0x28;

    /// In the holder of a model's list of corners, its bytes, a `u64`, and
    /// the view a draw is handed.
    pub const LIST_BYTES: usize = 0x00;
    pub const LIST_VIEW: usize = 0x20;

    /// In a load that fills a buffer, the pointer to that object and where in
    /// the buffer the data goes.
    pub const LOAD_BUFFER: usize = 0x68;
    pub const LOAD_PLACE: usize = 0x80;

    /// In the mesh streamer's budget block, the budget in bytes the sizing
    /// stores.
    pub const MESH_BUDGET: usize = 0x98;

    /// In the mesh streamer's budget block, how many models it looks after,
    /// then the start and the end of the list its last pass made of them, 32
    /// bytes each, and the loads and the drops it began since the start, the
    /// drops that wait for their two seconds and the loads the budget held
    /// back in that pass. Read on 0.10.2, as the places in a model below.
    pub const MODELS_TRACKED: usize = 0x28;
    pub const MODELS_LIST: usize = 0x58;
    pub const MODELS_LOADS: usize = 0xB0;
    pub const MODELS_DROPS: usize = 0xB8;
    pub const MODELS_DROPS_WAITING: usize = 0xC0;
    pub const MODELS_HELD_BACK: usize = 0xC4;

    /// In an entry of that list, the model, the step of its detail the last
    /// frame asked for, counted from the coarsest, and its distance.
    pub const LISTED_BYTES: usize = 0x20;
    pub const LISTED_WANTED: usize = 0x10;
    pub const LISTED_METRES: usize = 0x14;

    /// In a streamed model, its path, a `std::wstring`, the pointer to the
    /// step that is loaded, and the start and the end of its steps, 8 bytes
    /// each.
    pub const MODEL_PATH: usize = 0x10;
    pub const MODEL_LOADED: usize = 0x128;
    pub const MODEL_STEPS: usize = 0x130;
    pub const MODEL_STEP_BYTES: usize = 0x08;
    pub const MODEL_BYTES: usize = 0x140;

    /// The texture streamer lies this far before the mesh streamer's budget
    /// block, both parts of one object. It starts with the pointer to the
    /// streaming object. Read on 0.10.2, as all of its places below.
    pub const MESH_BLOCK_AFTER_STREAMER: usize = 0x228;

    /// In the texture streamer, the pointer to the loading threads' jobs, and
    /// in those how many are unfinished. A pass that starts while any is only
    /// drops textures and loads none.
    pub const STREAMER_JOBS: usize = 0x08;
    pub const JOBS_UNFINISHED: usize = 0x170;

    /// In the texture streamer, 0 between two passes, 1 where one is due and
    /// 2 while one runs.
    pub const STREAMER_STATE: usize = 0x20;

    /// In the texture streamer, how many milliseconds after the end of a pass
    /// the next one comes due. The thread that draws the game's frames alone
    /// reads it.
    pub const STREAMER_EVERY: usize = 0xE0;

    /// In the texture streamer, for how many milliseconds a texture that is
    /// no longer granted its place keeps it. Each pass reads it once.
    pub const STREAMER_KEEP: usize = 0xF0;

    /// In the texture streamer, how many textures it looks after.
    pub const STREAMER_TEXTURES: usize = 0x48;

    /// In the texture streamer, six counts its last pass left. The pool's
    /// tiles, the ones it keeps out of its share, what is left to share out,
    /// the levels asked for, the ones granted and their tiles. Kept out are
    /// 1,024 tiles and all that textures it does not look after hold.
    pub const STREAMER_BUDGET: usize = 0x154;

    /// In the texture streamer, the head of the tree with a record for every
    /// texture it looks after, a `std::map`. In a record lie its two
    /// branches at `+0x00` and `+0x10`, whether it is the head, the hash of
    /// the texture's path, the texture and the class its best ask was ranked
    /// in. The head's `+0x08` leads to the first record.
    pub const STREAMER_RECORDS: usize = 0x40;
    pub const RECORD_IS_HEAD: usize = 0x19;
    pub const RECORD_KEY: usize = 0x20;
    pub const RECORD_TEXTURE: usize = 0x28;
    pub const RECORD_CLASS: usize = 0x5A;
    pub const RECORD_BYTES: usize = 0x60;

    /// In the texture streamer, the start and the end of the asks its last
    /// pass granted, the highest rank first, 16 bytes each. The ones it
    /// turned down follow behind the end. In an ask lie the texture's key,
    /// the rank at `+0x08`, the tiles at `+0x0C` and the level at `+0x0E`.
    pub const STREAMER_ASKS: usize = 0x50;

    /// In the texture streamer, the pointer to what the card saw of each
    /// texture. In that lie the frames after which a sight no longer counts,
    /// how many textures it has room for, and three lists by a texture's
    /// number, the detail wanted, the pixels that showed it and the frames
    /// since.
    pub const STREAMER_FEEDBACK: usize = 0xD0;
    pub const FEEDBACK_OLDEST: usize = 0x00;
    pub const FEEDBACK_SIZE: usize = 0x10;
    pub const FEEDBACK_DETAILS: usize = 0x40;
    pub const FEEDBACK_PIXELS: usize = 0x58;
    pub const FEEDBACK_AGES: usize = 0x70;

    /// In a streamed texture, its path, a `std::wstring`, its width and its
    /// height, and its number counted from the first place of the game's
    /// whole list, where the textures start at `STREAMING_ENTRIES`.
    pub const TEXTURE_PATH: usize = 0x08;
    pub const TEXTURE_SIZE: usize = 0x30;
    pub const TEXTURE_NUMBER: usize = 0x88;

    /// In a streamed texture, the pointer to the streaming object.
    pub const TEXTURE_STREAMING: usize = 0x50;

    /// In a streamed texture, the pointer to its memory, and in that the
    /// pointer to the card's own texture, an `ID3D12Resource`.
    pub const TEXTURE_MEMORY: usize = 0x60;
    pub const MEMORY_RESOURCE: usize = 0x10;

    /// In a streamed texture, the start and the end of its levels, coarsest
    /// first, `0x30` bytes each. In a level, the tiles it and all coarser
    /// ones take together.
    pub const TEXTURE_LEVELS: usize = 0x160;
    pub const LEVEL_BYTES: usize = 0x30;
    pub const LEVEL_TILES_SO_FAR: usize = 0x0C;

    /// In a streamed texture, the finest level loaded, -1 before the first,
    /// the tiles its load under way still waits for, read on 0.10.2, and the
    /// tiles it holds.
    pub const TEXTURE_LEVEL: usize = 0x180;
    pub const TEXTURE_TILES_PENDING: usize = 0x184;
    pub const TEXTURE_TILES: usize = 0x188;

    /// A streamed texture up to the last of the places above.
    pub const TEXTURE_BYTES: usize = 0x18C;

    /// In the platform object, whether it was asked to save a replay, a byte,
    /// and the pointer to the loaded world. Read on 0.10.2, as the three
    /// below.
    pub const PLATFORM_SAVE_ASKED: usize = 0x10B8;
    pub const PLATFORM_WORLD: usize = 0x11C8;

    /// In the world, the pointer to its replay recorder.
    pub const WORLD_RECORDER: usize = 0x3C8;

    /// In the recorder, the first and the last moment it holds, in seconds as
    /// an `f64`.
    pub const RECORDER_FIRST: usize = 0x600;
    pub const RECORDER_LAST: usize = 0x18;

    /// In the platform object, the pointer to the replay it plays, and in
    /// that whether it plays, a byte.
    pub const PLATFORM_REPLAY: usize = 0x1C8;
    pub const REPLAY_PLAYING: usize = 0x19A0;

    /// In a replay, the moment it stands at, its start, its end and what is
    /// added to a moment the player asks for, all in seconds as an `f64`.
    pub const REPLAY_AT: usize = 0x18B0;
    pub const REPLAY_OFFSET: usize = 0x18B8;
    pub const REPLAY_END: usize = 0x18C0;
    pub const REPLAY_START: usize = 0x18C8;

    /// In a replay, the pace it plays at, an `f32`, 1 for its own.
    pub const REPLAY_PACE: usize = 0x19B0;

    /// In the object the frame of a step starts with a pointer to, the
    /// pointer to how long the frame took, three `f32` in a row. The first is
    /// in seconds, the second by the game's own measure of time and the third
    /// at the pace of the replay that plays. Everything the frame does after
    /// the step reads them, the camera and the world too.
    pub const FRAME_SECONDS: usize = 0x08;
    pub const FRAME_LENGTHS: usize = 3;

    /// In the platform object's surroundings, counted from the platform
    /// object, the pointer to the scene, in that the pointer to its camera,
    /// and in the camera its field of view, an `f32`, and its place in the
    /// world, a matrix of 16 `f32` whose rows are its right, its up, the way
    /// it looks and where it is.
    pub const PLATFORM_SCENE: usize = 0x11E0;
    pub const SCENE_CAMERA: usize = 0x910;
    pub const CAMERA_ANGLE: usize = 0x28;
    pub const CAMERA_MATRIX: usize = 0x2C;

    /// In the renderer, the holders of the queue it draws on and of the swap
    /// chain. A holder has two pointers, and the second is the one to use
    /// where it is not null.
    pub const RENDERER_QUEUE: usize = 0x150;
    pub const RENDERER_CHAIN: usize = 0x1B8;
    pub const QUEUE_HOLDER: [usize; 2] = [0x00, 0x08];
    pub const CHAIN_HOLDER: [usize; 2] = [0x20, 0x28];

    /// In the renderer, the pointer to the streaming object, as the start and
    /// the end of a frame take it.
    pub const FRAMES_STREAMING: usize = 0x160;

    /// In the streaming object, the two buffers a frame's own values reach
    /// the card in, by turns, and the pointer to the count of frames, an
    /// `i32` that picks one by its last bit. In a buffer lies how many bytes
    /// of it are taken, a `u64`.
    pub const UPLOAD_BUFFERS: usize = 0x148;
    pub const UPLOAD_COUNT: usize = 0x158;
    pub const UPLOAD_TAKEN: usize = 0x20;

    /// In a pass, its kind, a `u32`, and the part of the picture it draws
    /// into, left, top, right and bottom, an `i32` each.
    pub const PASS_KIND: usize = 0x00;
    pub const PASS_PICTURE: usize = 0xA6C;

    /// In a pass, the number of the view it draws, a `u32`, and whether it
    /// draws two of them at once, a byte.
    pub const PASS_VIEW: usize = 0xACC;
    pub const PASS_BOTH_EYES: usize = 0xB25;

    /// In the window, whether it draws for a headset, for three screens and
    /// for a headset with four views, a byte each.
    pub const WINDOW_VIEWS: [usize; 3] = [0x288, 0x289, 0x28A];

    /// In the app, whether it wants one view whatever the window says, a
    /// byte. In what holds the renderer, the pointer to it, and in there which
    /// views it was made for, an `i32`, 0 for one, then 1 to 3 as above.
    pub const APP_ONE_VIEW: usize = 0x750;
    pub const HOLDER_RENDERER: usize = 0x68;
    pub const RENDERER_VIEW_MODE: usize = 0x1D_6100;

    /// How far before a pipeline of the renderer's the key it was made for
    /// lies, a `u64`, and the bit of one that draws each thing twice, once
    /// for each eye.
    pub const PIPELINE_KEY_BEFORE: usize = 0x08;
    pub const KEY_EACH_EYE: u64 = 1 << 40;

    /// What of a key tells how a pipeline cuts a leaf out, and the one that
    /// does it by the samples of a pixel. Then the kind of pass it is for.
    pub const KEY_CUT: u64 = 7;
    pub const KEY_CUT_BY_SAMPLES: u64 = 2;
    pub const KEY_PASS_FROM: u32 = 21;
    pub const KEY_PASS: u64 = 0x7F;

    /// The passes whose pixels spread those samples by the number of the
    /// triangle in its draw, so a leaf looks another way once that changes.
    pub const PASSES_BY_NUMBER: [u64; 4] = [7, 8, 9, 10];

    /// What of a key tells the kind of program a pipeline's corners go
    /// through, the kind that is one of the game's table of programs, and the
    /// number it has there.
    pub const KEY_CORNERS_FROM: u32 = 13;
    pub const KEY_CORNERS: u64 = 7;
    pub const KEY_CORNERS_BY_PROGRAM: u64 = 7;
    pub const KEY_PROGRAM_FROM: u32 = 16;
    pub const KEY_PROGRAM: u64 = 0x1F;

    /// The kinds whose program looks at bones or at a list of things. All
    /// that are neither one of these nor out of the table have the plain one,
    /// which puts a corner where the first matrix of the thing's own values
    /// says, three rows of four numbers, told from the camera's place.
    pub const KEY_CORNERS_WITH_MORE: [u64; 3] = [1, 2, 3];

    /// The programs of that table that bend a plant in the wind, grass and
    /// all else. Both work the wind out the same way, and no other one of the
    /// game's knows it.
    pub const PROGRAMS_IN_THE_WIND: [u64; 2] = [11, 13];

    /// The one that places a corner by its tangent and by its number, a flat
    /// stand in for something far away. In every other vertex program of the
    /// exe, in the table or not, the tangent goes to the pixels alone.
    pub const PROGRAM_BY_TANGENT: u64 = 2;

    /// The kinds of pass that draw depth alone, of what stands still, of what
    /// moves and of the sun's shadows, near and far.
    pub const PASSES_OF_DEPTH: [u32; 4] = [0, 1, 6, 7];

    /// In a renderer, the number the table with a material's own values has
    /// in the root signature of a pass's draws, a `u32`.
    pub const RENDERER_MATERIAL: usize = 0x21A4;

    /// The one a thing's own values have there, a `u32`.
    pub const RENDERER_OWN_VALUES: usize = 0x219C;

    /// Which entry of that table has the values of the programs above. It
    /// starts with `b3` in the shaders and they stand in `b5`.
    pub const MATERIAL_WIND: u32 = 2;

    /// In a pass, the pointer to the view of the depth it draws into, in a
    /// view the one to its texture, and in there the one to Direct3D's.
    pub const PASS_DEPTH: usize = 0x58;
    pub const VIEW_TEXTURE: usize = 0x20;
    pub const TEXTURE_DIRECT: usize = 0x10;

    /// In the renderer's own command list, the pointer to Direct3D's, and in
    /// its own buffer the pointer to Direct3D's.
    pub const LIST_DIRECT: usize = 0x08;
    pub const BUFFER_DIRECT: usize = 0x10;

    /// In what the ninth value of a pass's recording points to, the card's
    /// addresses of the frame's values and of the pass's.
    pub const VALUES_FRAME: usize = 0x00;
    pub const VALUES_PASS: usize = 0x08;

    /// In the renderer, the pointer to what its passes share, and in there
    /// the heap of all tables and the pointer to the buffer with the places
    /// of the things.
    pub const RENDERER_SHARED: usize = 0x28;
    pub const SHARED_HEAP: usize = 0x2D8;
    pub const SHARED_THINGS: usize = 0xD3B0;

    /// In that buffer, the pointer back to what the passes share, and the
    /// number of its entry in the heap, an `i32`, -1 where it has none.
    pub const THINGS_SHARED: usize = 0x20;
    pub const THINGS_ENTRY: usize = 0x40;

    /// In that heap, the bytes from one entry to the next, the card's address
    /// of the first, and the pointer to Direct3D's heap.
    pub const HEAP_STEP: usize = 0x08;
    pub const HEAP_START: usize = 0x18;
    pub const HEAP_DIRECT: usize = 0x20;

    /// In a list of things drawn one by one, the start and the end of the
    /// things and of their places.
    pub const LIST_THINGS: usize = 0x00;
    pub const LIST_PLACES: usize = 0x18;

    /// In such a thing, the pointer to its mesh, the number of its place in
    /// the list, an `i32`, and the step of its detail.
    pub const THING_BYTES: usize = 0x78;
    pub const THING_MESH: usize = 0x08;
    pub const THING_PLACE: usize = 0x30;
    pub const THING_DETAIL: usize = 0x58;

    /// In a place, two matrices of 16 `f32` whose last rows are where the
    /// thing is, the one of this frame and the one of the last.
    pub const PLACE_BYTES: usize = 0x84;
    pub const PLACE_LAST: usize = 0x40;
    pub const PLACE_ROW: usize = 0x30;

    /// In a mesh, the lowest and the highest corner of its box, three `f32`
    /// each.
    pub const MESH_BOX: usize = 0x60;

    /// The bytes of one instance on the card, which starts with where it is,
    /// three `f32`.
    pub const INSTANCE_BYTES: usize = 0x20;

    /// In the frame loop's clock, the time it was last read at, an `f64` in
    /// milliseconds, and how long the last frame took, an `f32` in seconds.
    pub const FRAME_CLOCK_NOW: usize = 0x08;
    pub const FRAME_CLOCK_TOOK: usize = 0x10;

    /// In the physics' controller, the start and the end of its cars, the
    /// time at which the step they are from ends, the physics' own time, the
    /// end of the step under way and the lock over the cars. The times are
    /// `f64` in milliseconds, and the ends go by the same clock as a frame's.
    pub const PHYSICS_CARS: usize = 0x108;
    pub const PHYSICS_CARS_TIME: usize = 0x120;
    pub const PHYSICS_TIME: usize = 0x170;
    pub const PHYSICS_STEP_END: usize = 0x190;
    pub const PHYSICS_LOCK: usize = 0x2BE8;

    /// How much of the physics' time goes by in as much of the clock's, an
    /// `f64`, and how long a step is, an `f32` in milliseconds.
    pub const PHYSICS_RATE: usize = 0x198;
    pub const PHYSICS_STEP_LENGTH: usize = 0xF0;

    /// Whether the physics may be paused and whether it is, a `u8` each. It
    /// makes no step while both are set.
    pub const PHYSICS_MAY_PAUSE: usize = 0xF4;
    pub const PHYSICS_PAUSED: usize = 0x2E34;

    /// Whether the physics is over, a `u8`, after which its thread ends.
    pub const PHYSICS_OVER: usize = 0x2E36;

    /// In the renderer, the group of threads that draws. In a group, the
    /// start and the end of its threads, a handle and a number of 16 bytes
    /// each.
    pub const RENDERER_DRAW_GROUP: usize = 0x1020;
    pub const GROUP_THREADS: usize = 0x148;
    pub const GROUP_THREAD_LEN: usize = 0x10;

    /// In the frame loop, its clock, and in that whether the game evens out
    /// how long frames take, a `u8`.
    pub const LOOP_CLOCK: usize = 0x13C8;
    pub const FRAME_CLOCK_EVENED: usize = 0x34;

    /// On the frame loop's stack, how long the last frame took, as it is, in
    /// the world's time and in a replay's, three `f32` in seconds.
    pub const LOOP_TOOK: usize = 0x58;

    /// The bytes of one car as the physics hands it on.
    pub const CAR_BYTES: usize = 0xB28;

    /// In such a car, nine matrices of 16 `f32` whose last rows are where
    /// each stands in the world, its body, what its four wheels hang on and
    /// the wheels. Then its speed, its body's place once more, its
    /// turning, all in the world, in metres and radians a second, and where
    /// its four tyres touch the ground, each three `f32`.
    pub const CAR_MATRICES: usize = 0x14;
    pub const CAR_SPEED: usize = 0x2C8;
    pub const CAR_PLACE: usize = 0x2D4;
    pub const CAR_TURNING: usize = 0x2F8;
    pub const CAR_GROUND: usize = 0x5D0;

    /// In the world the traffic drives in, the answers about the ground below
    /// its cars, found by a car's number, a `u64`.
    pub const TRAFFIC_ANSWERS: usize = 0x1FA0;

    /// In the game's note of a texture or a buffer, how many bytes of the
    /// card's it takes, a `u64`.
    pub const CARD_MEMORY_SIZE: usize = 0x28;

    /// In the game's object with the car's mirrors, where its list of them
    /// starts and ends, two `u64`, and what goes on top of the view's place
    /// for the camera's, three `f32`, mostly nothing.
    pub const MIRRORS_LIST: usize = 0xB0;
    pub const MIRRORS_SHIFT: usize = 0xF8;

    /// In a view the game draws from, its matrix, sixteen `f32`, and where
    /// it stands in the world, the first three of that matrix' last row.
    pub const VIEW_MATRIX: usize = 0x2C;
    pub const VIEW_PLACE: usize = VIEW_MATRIX + 0x30;

    /// How long a mirror in that list is, and in it whether it is in use, a
    /// byte, its matrix on the car, sixteen `f32`, and where it is on the
    /// car, the first three of that matrix' last row.
    pub const MIRROR_LEN: usize = 0x358;
    pub const MIRROR_IN_USE: usize = 0x2F0;
    pub const MIRROR_MATRIX: usize = 0x260;
    pub const MIRROR_ON_CAR: usize = MIRROR_MATRIX + 0x30;

    /// In what a square of the ground holds, its share of the file it was
    /// loaded from, a shared count of Microsoft's C++ library or nothing. In
    /// such a count, how many shares there are and how many hold on to the
    /// count itself, a `u32` each.
    pub const SQUARE_FILE: usize = 0xA0;
    pub const COUNT_SHARES: usize = 0x08;
    pub const COUNT_ITSELF: usize = 0x0C;

    /// In a group of solid shapes, whether it is in the physics' world, a
    /// byte.
    pub const SHAPE_IN_WORLD: usize = 0x40;

    /// The bytes of a stretch of the texture pool as tiles are placed, and
    /// where in it how many tiles it has, a `u32`. The same of a region of
    /// the texture they go to.
    pub const STRETCH_BYTES: usize = 0x18;
    pub const STRETCH_TILES: usize = 0x10;
    /// What such a stretch starts with, a `u32`, where the driver is to leave
    /// as many of the texture's tiles as they are.
    pub const STRETCH_SKIPPED: u32 = 2;
    pub const REGION_BYTES: usize = 0x20;
    pub const REGION_TILES: usize = 0x10;

    /// In the streaming object, the pointer to the card, the game's copy of
    /// the list of entries, and the numbers of textures and buffers. Those
    /// start with the first number, a `u32`, and how many there are lies at
    /// `ENTRIES_COUNT`, a `u64`. Read on 0.10.2, as all below.
    pub const STREAMING_CARD: usize = 0x00;
    pub const STREAMING_ENTRIES_COPY: usize = 0x300;
    pub const STREAMING_ENTRIES: usize = 0xA9C8;
    pub const ENTRIES_COUNT: usize = 0x08;

    /// In the ground, its own values, and the start and the end of its list
    /// of materials, two pointers each, the first to the material.
    pub const GROUND_VALUES: usize = 0xF8;
    pub const GROUND_MATERIALS: usize = 0x540;

    /// In a material, the start and the end of its values, one object for
    /// each place in the shader and two pointers each, the first to it.
    pub const MATERIAL_VALUES: usize = 0x60;

    /// In such an object, its length in bytes and its place in the shader,
    /// both an `i32`, the pointer to the game's own copy of the values and
    /// the one to what they are on the card.
    pub const VALUES_LENGTH: usize = 0x08;
    pub const VALUES_PLACE: usize = 0x0C;
    pub const VALUES_COPY: usize = 0x10;
    pub const VALUES_ON_CARD: usize = 0x18;

    /// In what they are on the card, where they lie in the memory all
    /// materials share, a `u64`, all ones where they have no room there.
    pub const ON_CARD_AT: usize = 0x10;

    /// The place in the shader of the values a ground material is drawn
    /// with, and among them the eight numbers of its textures, an `i32` each,
    /// from the ground's pixel shader.
    pub const GROUND_MATERIAL_PLACE: u32 = 4;
    pub const GROUND_MATERIAL_TEXTURES: usize = 168;

    /// In the interface object, the pointers to the handler that answers what
    /// the menu's pages ask for and to the engine that shows them.
    pub const MENU_HANDLER: usize = 0xE8;
    pub const MENU_ENGINE: usize = 0xF8;

    /// In the handler, the list of the pictures handed to the engine and not
    /// given back yet and the two lists of those that still load. Each is a
    /// `std::list`, the pointer to its head and right behind it its length.
    pub const HANDLER_HANDED: usize = 0xA0;
    pub const HANDLER_WAITING: [usize; 2] = [0x168, 0x178];

    /// In a place of the list of the handed ones, the pointer to the texture.
    pub const HANDED_TEXTURE: usize = 0x10;

    /// In the engine, its store of pictures, read from the one stamped
    /// `0x675439C7`. In the store lie how many it knows by their number and
    /// by their address, its four limits for unused ones, which are
    /// `UNUSED_LIMITS` in the game, how many are unused and their bytes.
    pub const ENGINE_PICTURES: usize = 0x2B0;
    pub const PICTURES_NUMBERED: usize = 0x20;
    pub const PICTURES_NAMED: usize = 0x68;
    pub const PICTURES_LIMITS: usize = 0x38;
    pub const PICTURES_UNUSED: usize = 0xE8;
    pub const PICTURES_UNUSED_BYTES: usize = 0x100;

    /// The most unused pictures and bytes before the engine drops some, 1,024
    /// and 32 MB, and what it goes down to, 256 and 8 MB, as the game sets
    /// them from `0xE7A52E` on.
    pub const UNUSED_LIMITS: [u32; 4] = [0x400, 0x200_0000, 0x100, 0x80_0000];

    /// The way from the client to the interface object, the client's pointer
    /// to its parts, in those the one to the menu's object, and in that the
    /// one to a holder that starts with the interface object's.
    pub const CLIENT_PARTS: usize = 0xA8;
    pub const PARTS_MENU: usize = 0x100;
    pub const MENU_HOLDER: usize = 0xA8;

    /// In the state the menu tells of itself, the pointer to the name of the
    /// page it shows, a string of Microsoft's C++ library.
    pub const STATE_MENU: usize = 0x98;

    /// In such a string, its length, one `u64`, with the room it has behind.
    /// Up to fifteen bytes stand in the string itself, and it starts with the
    /// pointer to them where the room is larger.
    pub const STRING_LENGTH: usize = 0x10;
    pub const STRING_OWN_ROOM: u64 = 15;

    /// In the interface object, how many pictures the game's store has, one
    /// for each car model since the car selection was opened.
    pub const CAR_PICTURES: usize = 0x588;

    /// What a skeleton is made as, room for 256 bones of 64 bytes, and the
    /// kind the game counts it as. Its state as it is made is 0.
    pub const SKELETON_BYTES: u64 = 0x4000;
    pub const SKELETON_KIND: u32 = 0x2F;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_build_is_found_by_its_stamp() {
        assert_eq!(
            build(0x6B22_C5E3).map(|build| build.name),
            Some("0.10.2+release.122")
        );
        assert_eq!(
            build(0x6B1B_DFE2).map(|build| build.slot_wait_yield),
            Some(0x1E8_2BC5)
        );
    }

    /// Where the call in a spot's own bytes goes.
    pub(super) fn call_goes_to(spot: &CallSpot) -> usize {
        assert_eq!(spot.bytes[spot.call_at], 0xE8, "at {:#X}", spot.run);
        let displacement = &spot.bytes[spot.call_at + 1..spot.call_at + 5];
        let displacement = i32::from_le_bytes(displacement.try_into().unwrap());
        (spot.run + spot.call_at + 5)
            .checked_add_signed(isize::try_from(displacement).unwrap())
            .unwrap()
    }

    #[test]
    fn every_call_of_the_renderer_s_remaking_goes_to_its_thunk() {
        let remakes: Vec<_> = BUILDS
            .iter()
            .filter_map(|build| build.renderer_remake.as_ref())
            .collect();
        assert_eq!(remakes.len(), 1);
        for remake in remakes {
            let [meshes, textures] = &remake.remainder;
            for spot in [&remake.build, meshes, textures] {
                assert_eq!(call_goes_to(spot), spot.thunk, "at {:#X}", spot.run);
            }
            assert_eq!(meshes.thunk, textures.thunk);
        }
    }

    #[test]
    fn the_culling_shader_s_place_and_length_are_the_ones_its_call_loads() {
        let handovers: Vec<_> = BUILDS
            .iter()
            .filter_map(|build| build.culling_shader.as_ref())
            .collect();
        assert_eq!(handovers.len(), 1);
        for handover in handovers {
            let take = &handover.take;
            assert_eq!(call_goes_to(take), take.thunk);
            assert_eq!(take.bytes[2..6], handover.shader_start[24..28]);
            let displacement = i32::from_le_bytes(take.bytes[9..13].try_into().unwrap());
            let loaded = (take.run + 13).checked_add_signed(isize::try_from(displacement).unwrap());
            assert_eq!(loaded, Some(handover.shader));
            assert_eq!(handover.shader_start[..4], *b"DXBC");
        }
    }

    #[test]
    fn the_ground_s_call_goes_to_its_thunk_and_its_box_is_1000_m_high() {
        let grounds: Vec<_> = BUILDS
            .iter()
            .filter_map(|build| build.ground.as_ref())
            .collect();
        assert_eq!(grounds.len(), 1);
        for ground in grounds {
            assert_eq!(call_goes_to(&ground.hand_over), ground.hand_over.thunk);
            assert_eq!(ground.exemption_bytes[3..5], [5, 0x74]);
            assert_eq!(ground.box_height_bytes[2..], 1000_i32.to_le_bytes());
        }
    }

    #[test]
    fn the_ground_s_loads_go_to_one_thunk_and_the_margin_is_1024_tiles() {
        let loads: Vec<_> = BUILDS
            .iter()
            .filter_map(|build| build.ground_loads.as_ref())
            .collect();
        assert_eq!(loads.len(), 1);
        for ground in loads {
            let [heights, picture] = &ground.loads;
            assert_eq!(call_goes_to(heights), heights.thunk);
            assert_eq!(call_goes_to(picture), picture.thunk);
            assert_eq!(heights.thunk, picture.thunk);
            let load = &ground.margin_bytes[ground.margin_load_at..ground.margin_load_at + 5];
            assert_eq!(load[0], 0xB9);
            assert_eq!(load[1..], 1024_i32.to_le_bytes());
        }
    }

    #[test]
    fn the_asks_are_sorted_by_the_rule_the_mod_hands_on() {
        let orders: Vec<_> = BUILDS
            .iter()
            .filter_map(|build| build.texture_order.as_ref())
            .collect();
        assert_eq!(orders.len(), 1);
        for order in orders {
            let sort = &order.sort;
            assert_eq!(call_goes_to(sort), sort.thunk);
            // the start and the end of the asks
            assert_eq!(usize::from(sort.bytes[7]), layout::STREAMER_ASKS);
            assert_eq!(usize::from(sort.bytes[3]), layout::STREAMER_ASKS + 8);
            // the rule's address is loaded right before the call
            let from_there = |at: usize, displacement: &[u8]| {
                let displacement = i32::from_le_bytes(displacement.try_into().unwrap());
                at.checked_add_signed(isize::try_from(displacement).unwrap())
            };
            let load = sort.call_at - 7;
            assert_eq!(sort.bytes[load..load + 3], [0x4C, 0x8D, 0x0D]);
            let rule = from_there(sort.run + sort.call_at, &sort.bytes[load + 3..load + 7]);
            assert_eq!(rule, Some(order.rule));
            assert_eq!(order.rule_bytes[0], 0xE9);
            let before = from_there(order.rule + 5, &order.rule_bytes[1..]);
            assert_eq!(before, Some(order.before));
            // the room goes third into the streamer's six counts
            let note = &order.room_bytes[order.room_note_at..order.room_note_at + 7];
            assert_eq!(note[..3], [0x41, 0x89, 0xBD]);
            let place = u32::from_le_bytes(note[3..].try_into().unwrap());
            assert_eq!(usize::try_from(place), Ok(layout::STREAMER_BUDGET + 8));
        }
    }

    #[test]
    fn the_bytes_of_the_ground_s_detail_name_the_places_the_mod_reads() {
        let details: Vec<_> = BUILDS
            .iter()
            .filter_map(|build| build.ground_detail.as_ref())
            .collect();
        assert_eq!(details.len(), 1);
        for detail in details {
            assert_eq!(call_goes_to(&detail.ask), detail.ask.thunk);
            // the tile's z, 0x70 bytes before rbp
            assert_eq!(detail.place_bytes[7..10], [0x8B, 0x45, 0x90]);
            assert_eq!(0x90_u8.cast_signed(), -0x70);
            // the place and the level are taken just before the asking
            assert!(detail.place < detail.level && detail.level < detail.ask.run);
            assert_eq!(usize::from(detail.memory_bytes[3]), layout::TEXTURE_MEMORY);
            let resource = detail.card_texture_bytes[7];
            assert_eq!(usize::from(resource), layout::MEMORY_RESOURCE);
        }
    }

    /// A displacement of four bytes in an instruction.
    fn displacement(bytes: &[u8], at: usize) -> usize {
        usize::try_from(u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())).unwrap()
    }

    #[test]
    fn the_replays_bytes_name_the_places_the_mod_reads() {
        let replays: Vec<_> = BUILDS
            .iter()
            .filter_map(|build| build.replays.as_ref())
            .collect();
        assert_eq!(replays.len(), 1);
        for replays in replays {
            assert_eq!(call_goes_to(&replays.step), replays.step.thunk);
            // the thunk jumps to the start of the asking, and the look at the mark follows 0x4B bytes into it
            assert_eq!(replays.save_bytes[0], 0xE9);
            let asking = replays.save + 5 + displacement(&replays.save_bytes, 1);
            assert_eq!(asking, 0x13B_0190);
            assert_eq!(replays.asking - asking, 0x4B);
            let asked = &replays.asking_bytes;
            assert_eq!(displacement(asked, 2), layout::PLATFORM_SAVE_ASKED);
            assert_eq!(displacement(asked, 15), layout::PLATFORM_SAVE_ASKED);
            let length = &replays.length_bytes;
            assert_eq!(displacement(length, 3), layout::PLATFORM_WORLD);
            assert_eq!(displacement(length, 10), layout::WORLD_RECORDER);
            assert_eq!(usize::from(length[18]), layout::RECORDER_LAST);
            assert_eq!(displacement(length, 23), layout::RECORDER_FIRST);
            for answer in [&replays.no, &replays.yes] {
                assert_eq!(answer.thunk_bytes[0], 0xE9);
                let code = answer.thunk + 5 + displacement(&answer.thunk_bytes, 1);
                assert_eq!(code, answer.code);
            }
            assert_eq!(replays.no.code_bytes, [0x32, 0xC0, 0xC3]);
            assert_eq!(replays.yes.code_bytes, [0xB0, 0x01, 0xC3]);
        }
    }

    #[test]
    fn the_bytes_of_the_jump_in_a_replay_name_the_places_the_mod_reads() {
        for replays in BUILDS.iter().filter_map(|build| build.replays.as_ref()) {
            // the thunk jumps to the start of the jump, and the setting of the moment follows 0x103 bytes into it
            assert_eq!(replays.jump_bytes[0], 0xE9);
            let jump = replays.jump + 5 + displacement(&replays.jump_bytes, 1);
            assert_eq!(jump, 0x134_6EF0);
            assert_eq!(replays.moment - jump, 0x103);
            let bar = &replays.bar_bytes;
            assert_eq!(
                displacement(bar, 3),
                PLATFORM_IN_CLIENT + layout::PLATFORM_REPLAY
            );
            assert_eq!(displacement(bar, 14), layout::REPLAY_PLAYING);
            let moment = &replays.moment_bytes;
            assert_eq!(displacement(moment, 4), layout::REPLAY_START);
            assert_eq!(displacement(moment, 16), layout::REPLAY_OFFSET);
            assert_eq!(displacement(moment, 28), layout::REPLAY_AT);
            assert_eq!(displacement(&replays.over_bytes, 4), layout::REPLAY_END);
        }
    }

    #[test]
    fn the_bytes_of_a_replay_s_pace_name_the_places_the_mod_reads() {
        for replays in BUILDS.iter().filter_map(|build| build.replays.as_ref()) {
            // the thunk jumps to the start of the setting, and its question follows 8 bytes into it
            assert_eq!(replays.pace_bytes[0], 0xE9);
            let pace = replays.pace + 5 + displacement(&replays.pace_bytes, 1);
            assert_eq!(pace, 0x134_70D0);
            assert_eq!(replays.pacing - pace, 8);
            let pacing = &replays.pacing_bytes;
            // with r8b at 0 the jump leads to the noting of the pace at both its places
            assert_eq!(pacing[..4], [0x45, 0x84, 0xC0, 0x74]);
            let noting = 5 + usize::from(pacing[4]);
            assert_eq!(displacement(pacing, noting + 4), layout::REPLAY_PACE + 4);
            assert_eq!(displacement(pacing, noting + 12), layout::REPLAY_PACE);
            assert_eq!(pacing[noting + 16..], [0xB0, 0x01, 0xC3]);
            let walk = &replays.walk_bytes;
            assert_eq!(displacement(walk, 4), layout::REPLAY_PACE);
            assert_eq!(displacement(walk, 12), layout::REPLAY_AT);
            let frame = &replays.frame_bytes;
            assert_eq!(frame[..3], [0x48, 0x8B, 0x17]);
            assert_eq!(usize::from(frame[24]), layout::FRAME_SECONDS);
            assert_eq!(
                displacement(&replays.seconds_bytes, 14),
                layout::PLATFORM_REPLAY
            );
        }
    }

    #[test]
    fn the_bytes_of_a_model_s_pieces_name_the_places_the_mod_uses() {
        let pieces: Vec<_> = BUILDS
            .iter()
            .filter_map(|build| build.model_pieces.as_ref())
            .collect();
        assert_eq!(pieces.len(), 1);
        for pieces in pieces {
            let [vertices, indices] = &pieces.make;
            for spot in [vertices, indices, &pieces.new] {
                assert_eq!(call_goes_to(spot), spot.thunk, "at {:#X}", spot.run);
            }
            assert_eq!(vertices.thunk, indices.thunk);
            // an object is made and given back at the size the mod makes it
            let size = u32::try_from(layout::BUFFER_BYTES).unwrap().to_le_bytes();
            assert_eq!(pieces.new.bytes[1..5], size);
            assert_eq!(pieces.delete_bytes[1..5], size);
            assert_eq!(pieces.delete_bytes[13], 0xE9);
            let next = pieces.delete + pieces.delete_bytes.len();
            let jump = i32::from_le_bytes(pieces.delete_bytes[14..].try_into().unwrap());
            let thunk = next.checked_add_signed(isize::try_from(jump).unwrap());
            assert_eq!(thunk, Some(pieces.delete_thunk));
            // the card's buffer is taken from the same place everywhere
            let resource = u8::try_from(layout::BUFFER_RESOURCE).unwrap();
            assert_eq!(pieces.address_bytes[3], resource);
            assert_eq!(pieces.free_bytes[23], resource);
            for (filled, fill) in pieces.filled_bytes.iter().zip(&pieces.fill_bytes) {
                assert_eq!(filled[7], resource);
                assert_eq!(usize::from(filled[3]), layout::LOAD_BUFFER);
                assert_eq!(displacement(fill, 3), layout::LOAD_PLACE);
            }
        }
    }

    #[test]
    fn a_frame_s_three_lengths_lie_in_a_row_behind_the_pointer() {
        for replays in BUILDS.iter().filter_map(|build| build.replays.as_ref()) {
            let first = replays.handed_lengths_bytes[4];
            // the pointer goes into the object right behind its start
            assert_eq!(replays.handed_lengths_bytes[..4], [0x48, 0x8D, 0x44, 0x24]);
            let lengths = &replays.lengths_bytes;
            let replay = &replays.replay_length_bytes;
            assert_eq!(displacement(replay, 4), layout::REPLAY_PACE);
            let places = [lengths[5], lengths[28], replay[13]];
            assert_eq!(places, [first, first + 4, first + 8]);
            assert_eq!(places.len(), layout::FRAME_LENGTHS);
        }
    }

    #[test]
    fn the_bytes_of_the_scene_name_the_way_to_its_camera() {
        for replays in BUILDS.iter().filter_map(|build| build.replays.as_ref()) {
            assert_eq!(
                displacement(&replays.scene_bytes, 3),
                PLATFORM_IN_CLIENT + layout::PLATFORM_SCENE
            );
            let camera = &replays.camera_bytes;
            assert_eq!(displacement(camera, 3), layout::SCENE_CAMERA);
            assert_eq!(usize::from(camera[10]), layout::CAMERA_MATRIX);
        }
    }

    #[test]
    fn the_bytes_of_a_frame_s_end_name_the_places_the_mod_reads() {
        let ends: Vec<_> = BUILDS
            .iter()
            .filter_map(|build| build.frame_end.as_ref())
            .collect();
        assert_eq!(ends.len(), 1);
        for end in ends {
            assert_eq!(call_goes_to(&end.done), end.done.thunk);
            assert_eq!(displacement(end.done.bytes, 17), layout::RENDERER_CHAIN);
            assert_eq!(displacement(&end.queue_bytes, 3), layout::RENDERER_QUEUE);
            let queue = &end.queue_of_bytes;
            // `mov rcx,[rbx]` names no distance, so the first pointer starts the holder
            assert_eq!(queue[9..], [0x48, 0x8B, 0x0B]);
            assert_eq!(layout::QUEUE_HOLDER, [0, usize::from(queue[3])]);
            let chain = &end.chain_of_bytes;
            let holder = [usize::from(chain[12]), usize::from(chain[3])];
            assert_eq!(layout::CHAIN_HOLDER, holder);
            assert_eq!(
                displacement(chain, 19),
                crate::dxgi::CURRENT_PICTURE_SLOT * 8
            );
        }
    }

    #[test]
    fn the_bytes_of_the_texture_entries_name_the_places_the_mod_uses() {
        let entries: Vec<_> = BUILDS
            .iter()
            .filter_map(|build| build.texture_entries.as_ref())
            .collect();
        assert_eq!(entries.len(), 1);
        for entries in entries {
            for spot in [&entries.give_back, &entries.empty, &entries.hand_on] {
                assert_eq!(call_goes_to(spot), spot.thunk, "at {:#X}", spot.run);
            }
            let numbers = layout::STREAMING_ENTRIES;
            assert_eq!(displacement(entries.give_back.bytes, 6), numbers);
            let empty = entries.empty.bytes;
            assert_eq!(displacement(empty, 3), numbers);
            assert_eq!(empty[12..16], EMPTY_ENTRY_KIND.to_le_bytes());
            assert_eq!(displacement(empty, 22), layout::STREAMING_ENTRIES_COPY);
            assert_eq!(displacement(empty, 36), numbers + layout::ENTRIES_COUNT);
            assert_eq!(displacement(entries.hand_on.bytes, 5), numbers);
        }
    }

    #[test]
    fn the_bytes_of_the_ground_s_materials_name_the_places_the_mod_reads() {
        let grounds: Vec<_> = BUILDS
            .iter()
            .filter_map(|build| build.ground_materials.as_ref())
            .collect();
        assert_eq!(grounds.len(), 1);
        for ground in grounds {
            for spot in [&ground.set, &ground.upload] {
                assert_eq!(call_goes_to(spot), spot.thunk, "at {:#X}", spot.run);
            }
            assert_eq!(displacement(ground.set.bytes, 4), layout::GROUND_VALUES);
            assert_eq!(
                displacement(&ground.list_bytes, 4),
                layout::GROUND_MATERIALS
            );
            assert_eq!(
                displacement(&ground.list_bytes, 12),
                layout::GROUND_MATERIALS + 8
            );
            let find = &ground.find_bytes;
            assert_eq!(usize::from(find[3]), layout::MATERIAL_VALUES);
            assert_eq!(usize::from(find[7]), layout::MATERIAL_VALUES + 8);
            assert_eq!(usize::from(find[21]), layout::VALUES_PLACE);
            let upload = ground.upload.bytes;
            assert_eq!(usize::from(upload[3]), layout::VALUES_ON_CARD);
            assert_eq!(usize::from(upload[12]), layout::VALUES_LENGTH);
            assert_eq!(usize::from(upload[16]), layout::ON_CARD_AT);
            assert_eq!(usize::from(upload[20]), layout::VALUES_COPY);
        }
    }

    #[test]
    fn the_bytes_of_the_pool_s_remaking_name_what_the_mod_uses() {
        let remakes: Vec<_> = BUILDS
            .iter()
            .filter_map(|build| build.pool_remake.as_ref())
            .collect();
        assert_eq!(remakes.len(), 1);
        for remake in remakes {
            assert_eq!(call_goes_to(&remake.make), remake.make.thunk);
            let old = &remake.old_bytes;
            assert_eq!(displacement(old, 3), layout::STREAMING_TILES_HEAP);
            assert_eq!(displacement(old, 10), layout::STREAMING_TILES_HEAP);
            let memory = &remake.memory_bytes;
            assert_eq!(usize::from(memory[3]), layout::HEAP_MEMORY);
        }
    }

    #[test]
    fn the_bytes_of_the_menu_s_pictures_name_the_places_the_mod_reads() {
        let menus: Vec<_> = BUILDS
            .iter()
            .filter_map(|build| build.menu_pictures.as_ref())
            .collect();
        assert_eq!(menus.len(), 1);
        for menu in menus {
            for step in &menu.steps {
                assert_eq!(call_goes_to(step), step.thunk);
            }
            assert_eq!(displacement(&menu.handler_bytes, 3), layout::MENU_HANDLER);
            assert_eq!(displacement(&menu.engine_bytes, 3), layout::MENU_ENGINE);
            for (bytes, list) in menu.waiting_bytes.iter().zip(layout::HANDLER_WAITING) {
                assert_eq!(displacement(bytes, 4), list);
            }
            assert_eq!(
                displacement(&menu.handed_bytes, 4),
                layout::HANDLER_HANDED + 8
            );
        }
    }

    #[test]
    fn the_bytes_of_the_car_pictures_name_the_way_to_their_store() {
        let stores: Vec<_> = BUILDS
            .iter()
            .filter_map(|build| build.car_pictures.as_ref())
            .collect();
        assert_eq!(stores.len(), 1);
        for store in stores {
            assert_eq!(call_goes_to(&store.load), store.load.thunk);
            assert_eq!(displacement(store.load.bytes, 3), PLATFORM_IN_CLIENT);
            assert_eq!(store.empty_bytes[0], 0xE9);
            let code = store.empty + 5 + displacement(&store.empty_bytes, 1);
            assert_eq!(code, store.code);
            assert_eq!(displacement(&store.parts_bytes, 3), layout::CLIENT_PARTS);
            assert_eq!(displacement(&store.menu_bytes, 3), layout::PARTS_MENU);
            assert_eq!(displacement(&store.entry_bytes, 3), layout::MENU_HOLDER);
            assert_eq!(displacement(&store.count_bytes, 3), layout::CAR_PICTURES);
            for spot in [&store.page, &store.frame, &store.picture] {
                assert_eq!(call_goes_to(spot), spot.thunk, "at {:#X}", spot.run);
            }
            // the state's jump goes to its thunk, which stands before it
            let jump = CarPictures::STATE_JUMP;
            assert_eq!(store.state_bytes[jump], 0xE9);
            let behind = store.state + store.state_bytes.len();
            let to = behind + displacement(&store.state_bytes, jump + 1);
            assert_eq!(to - (1 << 32), store.state_thunk);
            assert_eq!(displacement(&store.menu_name_bytes, 3), layout::STATE_MENU);
            assert_eq!(
                usize::from(store.menu_name_bytes[10]),
                layout::STRING_LENGTH
            );
            // the game looks for the name in the address it just kept
            assert!(store.page.run + store.page.bytes.len() < store.name);
            assert_eq!(displacement(&store.name_bytes, 2), DRIVING_PAGE.len());
        }
    }

    #[test]
    fn the_bytes_of_the_drawn_things_name_the_places_the_mod_reads() {
        let places: Vec<_> = BUILDS
            .iter()
            .filter_map(|build| build.drawn_things.as_ref())
            .collect();
        assert_eq!(places.len(), 1);
        for drawn in places {
            let [write_first, write_second] = &drawn.instances;
            for spot in [&drawn.empty, write_first, write_second] {
                assert_eq!(call_goes_to(spot), spot.thunk, "at {:#X}", spot.run);
            }
            assert_eq!(drawn.list_thunk_bytes[0], 0xE9);
            let list = drawn.list_thunk + 5 + displacement(&drawn.list_thunk_bytes, 1);
            assert_eq!(list, drawn.list);
            for (byte, at) in [
                (drawn.step_bytes[3], layout::THING_BYTES),
                (drawn.mesh_bytes[4], layout::THING_MESH),
                (drawn.detail_bytes[4], layout::THING_DETAIL),
                (drawn.place_bytes[4], layout::THING_PLACE),
                (drawn.places_bytes[3], layout::LIST_PLACES),
                (drawn.last_bytes[3], layout::PLACE_LAST),
            ] {
                assert_eq!(usize::from(byte), at);
            }
            assert_eq!(usize::from(drawn.place_bytes[8]), layout::PLACE_BYTES);
            assert_eq!(displacement(drawn.empty.bytes, 3), layout::FRAMES_STREAMING);
            assert_eq!(displacement(&drawn.count_bytes, 3), layout::UPLOAD_COUNT);
            assert_eq!(displacement(&drawn.buffer_bytes, 4), layout::UPLOAD_BUFFERS);
            let taken = usize::from(drawn.buffer_bytes[11]) + usize::from(drawn.taken_bytes[7]);
            assert_eq!(taken, layout::UPLOAD_TAKEN);
        }
    }

    #[test]
    fn the_bytes_of_the_texture_loads_name_the_count_the_mod_answers_for() {
        let places: Vec<_> = BUILDS
            .iter()
            .filter_map(|build| build.texture_loads.as_ref())
            .collect();
        assert_eq!(places.len(), 1);
        for loads in places {
            let ask = &loads.ask;
            assert_eq!(call_goes_to(ask), ask.thunk);
            assert_eq!(usize::from(ask.bytes[2]), layout::STREAMER_STATE);
            assert_eq!(usize::from(ask.bytes[13]), layout::STREAMER_JOBS);
            assert_eq!(loads.thunk_bytes[0], 0xE9);
            let count = ask.thunk + 5 + displacement(&loads.thunk_bytes, 1);
            assert_eq!(count, loads.count);
            assert_eq!(displacement(&loads.count_bytes, 7), layout::JOBS_UNFINISHED);
        }
    }

    #[test]
    fn the_bytes_of_the_texture_loads_name_the_time_between_two_passes() {
        for loads in BUILDS
            .iter()
            .filter_map(|build| build.texture_loads.as_ref())
        {
            // where the game sets it, and the two places that read it
            assert_eq!(displacement(&loads.set_bytes, 2), layout::STREAMER_EVERY);
            let own = u32::try_from(displacement(&loads.set_bytes, 6)).unwrap();
            assert_eq!(own, loads.every);
            for (_, bytes) in loads.reads {
                assert_eq!(displacement(bytes, 3), layout::STREAMER_EVERY);
                // it counts in milliseconds, since a million of its clock's steps make one
                assert_eq!(displacement(bytes, 20), 1_000_000);
            }
        }
    }

    #[test]
    fn the_bytes_of_the_texture_loads_name_the_time_a_texture_keeps_its_place() {
        for loads in BUILDS
            .iter()
            .filter_map(|build| build.texture_loads.as_ref())
        {
            assert_eq!(
                displacement(&loads.keep_set_bytes, 2),
                layout::STREAMER_KEEP
            );
            let own = u32::try_from(displacement(&loads.keep_set_bytes, 6)).unwrap();
            assert_eq!(own, loads.keep);
            assert_eq!(displacement(loads.keep_read.1, 3), layout::STREAMER_KEEP);
        }
    }

    #[test]
    fn the_bytes_of_the_physics_steps_name_the_places_the_mod_reads() {
        let places: Vec<_> = BUILDS
            .iter()
            .filter_map(|build| build.physics_steps.as_ref())
            .collect();
        assert_eq!(places.len(), 1);
        for steps in places {
            for spot in [&steps.frame, &steps.ask, &steps.step] {
                assert_eq!(call_goes_to(spot), spot.thunk, "at {:#X}", spot.run);
            }
            assert_eq!(steps.clock_thunk_bytes[0], 0xE9);
            let clock = steps.frame.thunk + 5 + displacement(&steps.clock_thunk_bytes, 1);
            assert_eq!(clock, steps.clock);
            assert_eq!(usize::from(steps.clock_bytes[13]), layout::FRAME_CLOCK_NOW);
            let took = displacement(steps.frame.bytes, 17) - displacement(steps.frame.bytes, 3);
            assert_eq!(took, layout::FRAME_CLOCK_TOOK);
            assert_eq!(displacement(steps.ask.bytes, 3), layout::PHYSICS_LOCK);
            assert_eq!(displacement(steps.step.bytes, 3), layout::PHYSICS_CARS);
            assert_eq!(displacement(&steps.end_bytes, 3), layout::PHYSICS_STEP_END);
            assert_eq!(
                displacement(&steps.end_bytes, 10),
                layout::PHYSICS_CARS_TIME
            );
            assert_eq!(
                displacement(&steps.copy_bytes, 3),
                layout::PHYSICS_CARS_TIME
            );
            assert_eq!(displacement(&steps.time_bytes, 5), layout::PHYSICS_TIME);
            assert_eq!(displacement(&steps.car_bytes, 3), layout::CAR_BYTES);
        }
    }

    #[test]
    fn the_bytes_of_the_frame_s_moment_name_the_places_the_mod_reads_and_writes() {
        let places: Vec<_> = BUILDS
            .iter()
            .filter_map(|build| build.frame_moment.as_ref())
            .collect();
        assert_eq!(places.len(), 1);
        for moment in places {
            for spot in [&moment.waited, &moment.copy] {
                assert_eq!(call_goes_to(spot), spot.thunk, "at {:#X}", spot.run);
            }
            assert_eq!(moment.clock_thunk_bytes[0], 0xE9);
            let clock = moment.waited.thunk + 5 + displacement(&moment.clock_thunk_bytes, 1);
            assert_eq!(clock, moment.clock);
            assert_eq!(
                displacement(&moment.took_bytes, 5),
                layout::LOOP_CLOCK + layout::FRAME_CLOCK_TOOK
            );
            // the three times one behind the other, the first read again right before the wait
            for (byte, at) in [
                (moment.waited.bytes[5], 0),
                (moment.took_bytes[14], 0),
                (moment.took_bytes[37], 4),
                (moment.own_bytes[5], 8),
                (moment.same_bytes[5], 8),
            ] {
                assert_eq!(usize::from(byte), layout::LOOP_TOOK + at);
            }
            assert_eq!(
                usize::from(moment.evened_bytes[2]),
                layout::FRAME_CLOCK_EVENED
            );
            assert_eq!(displacement(&moment.rate_bytes, 4), layout::PHYSICS_RATE);
            // both times grow by the same step, the one on the clock by as much of it as the rate says
            for (at, field) in [
                (8, layout::PHYSICS_TIME),
                (16, layout::PHYSICS_TIME),
                (24, layout::PHYSICS_RATE),
                (47, layout::PHYSICS_STEP_END),
            ] {
                assert_eq!(displacement(&moment.passes_bytes, at), field, "at {at}");
            }
            assert_eq!(
                displacement(&moment.length_bytes, 3),
                layout::PHYSICS_STEP_LENGTH
            );
            assert_eq!(
                displacement(&moment.paused_bytes, 6),
                layout::PHYSICS_MAY_PAUSE
            );
            assert_eq!(
                displacement(&moment.paused_bytes, 16),
                layout::PHYSICS_PAUSED
            );
            let car = &moment.car;
            assert_eq!(usize::from(car.body_bytes[2]), layout::CAR_MATRICES);
            for (bytes, at) in [
                (&car.speed_bytes, layout::CAR_SPEED),
                (&car.place_bytes, layout::CAR_PLACE),
                (&car.turning_bytes, layout::CAR_TURNING),
            ] {
                assert_eq!(displacement(bytes, 2), at);
            }
            // wheels and hubs are written from the one address that moves on by a matrix each round
            let wheels = displacement(&car.wheels_bytes, 3);
            let matrix = usize::from(car.next_bytes[3]);
            assert_eq!(matrix, 64);
            assert_eq!(usize::from(256 - u16::from(car.hub_bytes[4])), 8);
            assert_eq!(wheels - 8, layout::CAR_MATRICES + 5 * matrix);
            assert_eq!(usize::from(256 - u16::from(car.wheel_bytes[4])), 8);
            // what the first wheel hangs on lies four matrices before it
            let back = u32::from_le_bytes(car.hub_bytes[4..8].try_into().unwrap()).wrapping_neg();
            let wheel = wheels - usize::try_from(back).unwrap();
            assert_eq!(wheel, layout::CAR_MATRICES + matrix);
            assert_eq!(layout::CAR_MATRICES + 9 * matrix, wheels - 8 + 4 * matrix);
            let ground = displacement(&car.ground_bytes, 3);
            assert_eq!(usize::from(256 - u16::from(car.ground_x_bytes[2])), 4);
            assert_eq!(ground - 4, layout::CAR_GROUND);
        }
    }

    #[test]
    fn the_bytes_of_the_traffic_s_ground_name_one_list_of_answers() {
        let places: Vec<_> = BUILDS
            .iter()
            .filter_map(|build| build.traffic_ground.as_ref())
            .collect();
        assert_eq!(places.len(), 1);
        for ground in places {
            let [remote, own] = &ground.passes;
            for spot in [remote, own, &ground.look, &ground.answer] {
                assert_eq!(call_goes_to(spot), spot.thunk, "at {:#X}", spot.run);
            }
            assert_eq!(remote.thunk, own.thunk);
            assert_eq!(ground.number_thunk_bytes[0], 0xE9);
            let number = ground.look.thunk + 5 + displacement(&ground.number_thunk_bytes, 1);
            assert_eq!(number, ground.number);
            // the look up takes the list's mask, and the answer the list itself
            let list = displacement(ground.answer.bytes, 10);
            assert_eq!(list, layout::TRAFFIC_ANSWERS);
            assert_eq!(displacement(ground.look.bytes, 12), list + 0x30);
        }
    }

    #[test]
    fn the_bytes_of_the_old_memory_s_giving_back_belong_together() {
        let places: Vec<_> = BUILDS
            .iter()
            .filter_map(|build| build.old_memory.as_ref())
            .collect();
        assert_eq!(places.len(), 1);
        for old in places {
            for spot in [&old.frame, &old.all, &old.give_back, &old.free] {
                assert_eq!(call_goes_to(spot), spot.thunk, "at {:#X}", spot.run);
            }
            assert_eq!(old.frame.thunk, old.all.thunk);
            // the freeing comes right behind the giving back, of the same note
            assert_eq!(old.free.run, old.give_back.run + old.give_back.bytes.len());
            assert_eq!(old.give_back_thunk_bytes[0], 0xE9);
            let given = old.give_back.thunk + 5 + displacement(&old.give_back_thunk_bytes, 1);
            assert_eq!(given, old.given_back);
            assert_eq!(usize::from(old.size_bytes[3]), layout::CARD_MEMORY_SIZE);
        }
    }

    #[test]
    fn the_old_memory_is_known_by_no_byte_that_the_pieces_of_models_change() {
        for build in BUILDS {
            let (Some(old), Some(pieces)) = (&build.old_memory, &build.model_pieces) else {
                continue;
            };
            // both stand at the same function, one at its start and one at its calls
            assert_eq!(old.given_back, pieces.free);
            let changed = pieces.free..pieces.free + pieces.free_first;
            for (at, bytes) in [
                (old.frame.run, old.frame.bytes),
                (old.all.run, old.all.bytes),
                (old.give_back.run, old.give_back.bytes),
                (old.free.run, old.free.bytes),
                (old.give_back.thunk, &old.give_back_thunk_bytes),
                (old.size, &old.size_bytes),
            ] {
                let looked_at = at..at + bytes.len();
                assert!(
                    looked_at.end <= changed.start || changed.end <= looked_at.start,
                    "at {at:#X}"
                );
            }
        }
    }

    #[test]
    fn the_bytes_of_the_drawing_threads_name_the_places_the_mod_reads() {
        let places: Vec<_> = BUILDS
            .iter()
            .filter_map(|build| build.draw_threads.as_ref())
            .collect();
        assert_eq!(places.len(), 1);
        for draw in places {
            assert_eq!(call_goes_to(&draw.ask), draw.ask.thunk);
            for (at, jump, function) in [
                (draw.ask.thunk, &draw.ask_thunk_bytes, draw.ask_function),
                (draw.again.at, &draw.again.jump, draw.again.function),
            ] {
                assert_eq!(jump[0], 0xE9);
                // a jump may go beyond the end of the numbers and round to its place
                let to = u32::try_from(at + 5 + displacement(jump, 1)).unwrap();
                assert_eq!(usize::try_from(to).unwrap(), function);
            }
            let group = displacement(&draw.ask_function_bytes, 6);
            assert_eq!(group, layout::RENDERER_DRAW_GROUP);
            assert_eq!(displacement(&draw.threads_bytes, 3), layout::GROUP_THREADS);
        }
    }

    #[test]
    fn the_bytes_of_the_physics_loop_name_what_it_waits_for() {
        let places: Vec<_> = BUILDS
            .iter()
            .filter_map(|build| build.physics_rest.as_ref())
            .collect();
        assert_eq!(places.len(), 1);
        for rest in places {
            let ask = &rest.ask;
            assert_eq!(call_goes_to(ask), ask.thunk);
            let clock = ask.thunk + 5 + displacement(&rest.clock_thunk_bytes, 1);
            assert_eq!(clock, rest.clock);
            assert_eq!(displacement(ask.bytes, 18), layout::PHYSICS_STEP_END);
            // past the step it goes to the end of the loop, and from there back to its top
            let end = ask.run + ask.bytes.len();
            assert_eq!(end + displacement(ask.bytes, 24), rest.over);
            assert_eq!(displacement(&rest.over_bytes, 2), layout::PHYSICS_OVER);
            let behind = rest.over + rest.over_bytes.len();
            let back = displacement(&rest.over_bytes, 9);
            assert_eq!(behind + back - (1 << 32), ask.run);
        }
    }

    #[test]
    fn the_calls_of_a_frame_are_pairs_with_no_place_twice() {
        for build in BUILDS {
            let ground = build
                .jobs
                .as_ref()
                .map_or(&[][..], |jobs| jobs.ground_calls);
            for calls in [build.frame_calls, ground] {
                let (pairs, rest) = calls.as_chunks::<2>();
                assert_eq!(rest, [0_usize; 0]);
                let mut sites: Vec<_> = pairs.iter().map(|[site, _]| *site).collect();
                sites.sort_unstable();
                assert!(sites.windows(2).all(|two| two[0] + 5 <= two[1]));
                // the thunks stand before all code, and the calls with a hook of their own are left out
                assert!(pairs.iter().all(|[site, thunk]| thunk < site));
                let asks = build.draw_threads.as_ref().map(|draw| &draw.ask);
                let frames = build.car_pictures.as_ref().map(|store| &store.frame);
                for spot in [asks, frames].into_iter().flatten() {
                    assert!(!sites.contains(&(spot.run + spot.call_at)));
                }
            }
        }
        assert_eq!(V0_10_2.frame_calls.len(), 2 * 330);
    }

    #[test]
    fn the_bytes_of_the_mirrors_plan_name_what_the_mod_reads() {
        let places: Vec<_> = BUILDS
            .iter()
            .filter_map(|build| build.mirrors.as_ref())
            .collect();
        assert_eq!(places.len(), 1);
        for mirrors in places {
            // each call goes to its thunk and the thunk to the function
            for (spot, thunk_bytes, function) in [
                (&mirrors.round, &mirrors.round_thunk_bytes, mirrors.rounds),
                (&mirrors.plan, &mirrors.plan_thunk_bytes, mirrors.planner),
            ] {
                let call = spot.call_at;
                assert_eq!(spot.bytes[call], 0xE8);
                let behind = spot.run + call + 5;
                let to = behind + displacement(spot.bytes, call + 1);
                assert_eq!(to - (1 << 32), spot.thunk);
                assert_eq!(thunk_bytes[0], 0xE9);
                let to = spot.thunk + 5 + displacement(thunk_bytes, 1);
                assert_eq!(to, function);
            }
            // the planner is asked within the going over the mirrors, after the slot's number is written
            assert!(mirrors.taking + mirrors.taking_bytes.len() <= mirrors.round.run);
            assert!(mirrors.rounds < mirrors.slot);
            assert!(mirrors.slot + mirrors.slot_bytes.len() <= mirrors.plan.run);
            // the camera's place is the view's with the shift on top
            assert_eq!(usize::from(mirrors.view_bytes[3]), layout::VIEW_MATRIX);
            for (step, at) in [2, 7, 13].into_iter().enumerate() {
                assert_eq!(
                    layout::VIEW_MATRIX + usize::from(mirrors.place_bytes[at]),
                    layout::VIEW_PLACE + 4 * step
                );
            }
            for (step, at) in [4, 12, 41].into_iter().enumerate() {
                assert_eq!(
                    displacement(&mirrors.shift_bytes, at),
                    layout::MIRRORS_SHIFT + 4 * step
                );
            }
            assert_eq!(displacement(&mirrors.list_bytes, 3), layout::MIRRORS_LIST);
            assert_eq!(
                displacement(&mirrors.list_bytes, 20),
                layout::MIRRORS_LIST + 8
            );
            assert_eq!(displacement(&mirrors.step_bytes, 7), layout::MIRROR_LEN);
            assert_eq!(
                displacement(&mirrors.in_use_bytes, 2),
                layout::MIRROR_IN_USE
            );
            assert_eq!(
                displacement(&mirrors.on_car_bytes, 3),
                layout::MIRROR_MATRIX
            );
            // a mirror's place stands in its matrix where a view's does
            assert_eq!(
                layout::MIRROR_MATRIX + usize::from(mirrors.place_bytes[2]),
                layout::MIRROR_ON_CAR
            );
        }
    }

    #[test]
    fn the_bytes_of_the_running_of_a_job_name_what_is_replaced() {
        let places: Vec<_> = BUILDS
            .iter()
            .filter_map(|build| build.jobs.as_ref())
            .collect();
        assert_eq!(places.len(), 1);
        for jobs in places {
            let own = &jobs.run_bytes[jobs.call_at..jobs.call_at + Jobs::CALL_LEN];
            assert_eq!(own, [0x48, 0x8B, 0x01, 0xFF, 0x50, 0x10]);
            assert_eq!(jobs.ground_calls.len(), 2 * 183);
            // all of them stand in the one function
            let (pairs, _) = jobs.ground_calls.as_chunks::<2>();
            let own = 0xC9_E900..0xCA_3200;
            assert!(pairs.iter().all(|[site, _]| own.contains(site)));
        }
    }

    #[test]
    fn the_bytes_of_the_old_ground_s_deleting_name_its_file_and_the_count() {
        let places: Vec<_> = BUILDS
            .iter()
            .filter_map(|build| build.old_ground.as_ref())
            .collect();
        assert_eq!(places.len(), 1);
        for old in places {
            // the call goes to the thunk and the thunk to the deleting
            let call = old.drop.call_at;
            assert_eq!(old.drop.bytes[call], 0xE8);
            let behind = old.drop.run + call + 5;
            let to = behind + displacement(old.drop.bytes, call + 1);
            assert_eq!(to - (1 << 32), old.drop.thunk);
            assert_eq!(old.thunk_bytes[0], 0xE9);
            let to = old.drop.thunk + 5 + displacement(&old.thunk_bytes, 1);
            assert_eq!(to, old.delete);
            assert_eq!(displacement(&old.delete_bytes, 18), layout::SQUARE_FILE);
            assert_eq!(usize::from(old.delete_bytes[41]), layout::COUNT_SHARES);
            assert_eq!(usize::from(old.delete_bytes[61]), layout::COUNT_ITSELF);
            // a square with no file goes on right behind these bytes, as one whose file others hold does
            let end = old.delete_bytes.len();
            for (jump, over) in [(33, 0x74), (45, 0x75), (65, 0x75)] {
                assert_eq!(old.delete_bytes[jump], over);
                assert_eq!(jump + 2 + usize::from(old.delete_bytes[jump + 1]), end);
            }
        }
    }

    #[test]
    fn the_bytes_of_the_old_shapes_deleting_name_what_is_replaced() {
        let places: Vec<_> = BUILDS
            .iter()
            .filter_map(|build| build.old_shapes.as_ref())
            .collect();
        assert_eq!(places.len(), 1);
        for old in places {
            let own = &old.group_bytes[old.delete_at..old.delete_at + OldShapes::DELETE_LEN];
            assert_eq!(own, [0x48, 0x8B, 0x01, 0xBA, 1, 0, 0, 0, 0xFF, 0x10]);
            // both ways past it land right behind it, and the way back at the next shape
            let behind = old.delete_at + OldShapes::DELETE_LEN;
            assert_eq!(old.delete_at + usize::from(old.group_bytes[20]), behind);
            let end = old.group_bytes.len();
            assert_eq!(end - usize::from(256 - u16::from(old.group_bytes[39])), 13);
            assert_eq!(usize::from(old.in_world_bytes[2]), layout::SHAPE_IN_WORLD);
        }
    }

    #[test]
    fn the_bytes_of_the_tiles_placing_name_the_lists_the_mod_cuts() {
        let places: Vec<_> = BUILDS
            .iter()
            .filter_map(|build| build.tile_placing.as_ref())
            .collect();
        assert_eq!(places.len(), 1);
        for placing in places {
            let load = &placing.load;
            assert_eq!(call_goes_to(load), load.thunk, "at {:#X}", load.run);
            assert_eq!(placing.thunk_bytes[0], 0xE9);
            let place = load.thunk + 5 + displacement(&placing.thunk_bytes, 1);
            assert_eq!(place, placing.place);
            for (byte, own) in [
                (placing.stretch_bytes[2], layout::STRETCH_TILES),
                (placing.next_stretch_bytes[3], layout::STRETCH_BYTES),
                (placing.region_bytes[3], layout::REGION_TILES),
                (placing.next_region_bytes[3], layout::REGION_BYTES),
            ] {
                assert_eq!(usize::from(byte), own);
            }
            assert_eq!(u32::from(placing.skipped_bytes[2]), layout::STRETCH_SKIPPED);
        }
    }

    #[test]
    fn the_bytes_of_a_pass_s_draws_name_the_places_the_mod_reads() {
        let places: Vec<_> = BUILDS
            .iter()
            .filter_map(|build| build.pass_draws.as_ref())
            .collect();
        assert_eq!(places.len(), 1);
        for draws in places {
            for thunk in [&draws.record, &draws.draw, &draws.indices, &draws.vertices] {
                assert_eq!(thunk.jump[0], 0xE9, "at {:#X}", thunk.at);
                let function = thunk.at + 5 + displacement(&thunk.jump, 1);
                assert_eq!(function, thunk.function, "at {:#X}", thunk.at);
            }
            assert_eq!(draws.kind_bytes, [0x8B, 0x0E]);
            assert_eq!(layout::PASS_KIND, 0);
            assert_eq!(displacement(&draws.picture_bytes, 4), layout::PASS_PICTURE);
            for list in [draws.draw.bytes[7], draws.indices.bytes[3]] {
                assert_eq!(usize::from(list), layout::LIST_DIRECT);
            }
            let buffer = usize::from(draws.draw.bytes[35]);
            assert_eq!(buffer, layout::BUFFER_DIRECT);
        }
    }

    #[test]
    fn the_bytes_of_a_pass_s_values_name_the_places_the_mod_reads() {
        let places = BUILDS.iter().filter_map(|build| build.pass_draws.as_ref());
        for draws in places {
            let submit = &draws.submit;
            assert_eq!(submit.jump[0], 0xE9);
            let function = submit.at + 5 + displacement(&submit.jump, 1);
            assert_eq!(function, submit.function);
            let list = usize::from(draws.submitted_bytes[6]);
            assert_eq!(list, layout::LIST_DIRECT);
            // `mov rcx,[r12]` names no distance, so the first pointer starts the holder
            assert_eq!(draws.queue_bytes[10..], [0x49, 0x8B, 0x0C, 0x24]);
            let second = usize::from(draws.queue_bytes[4]);
            assert_eq!(layout::QUEUE_HOLDER, [0, second]);

            // seven pushes and the frame lie below what the caller left on the stack
            let frame = 0x250 + 7 * 8;
            let [ninth, kept, taken] = draws.ninth;
            assert_eq!(displacement(ninth.1, 3), frame + 9 * 8);
            assert_eq!(kept.1[3], taken.1[3]);
            // `mov r8,[r14]` names no distance either
            let [values, pass] = draws.values;
            assert_eq!(values.1, [0x4D, 0x8B, 0x06]);
            assert_eq!(layout::VALUES_FRAME, 0);
            assert_eq!(usize::from(pass.1[3]), layout::VALUES_PASS);

            let things = &draws.things_bytes;
            assert_eq!(usize::from(things[3]), layout::RENDERER_SHARED);
            assert_eq!(displacement(things, 11), layout::SHARED_THINGS);
            let table = &draws.things_table_bytes;
            assert_eq!(usize::from(table[3]), layout::THINGS_ENTRY);
            assert_eq!(usize::from(table[13]), layout::THINGS_SHARED);
            assert_eq!(displacement(table, 17), layout::SHARED_HEAP);

            assert_eq!(usize::from(draws.table_bytes[7]), layout::HEAP_STEP);
            assert_eq!(usize::from(draws.table_bytes[11]), layout::HEAP_START);
            assert_eq!(usize::from(draws.heap_bytes[3]), layout::HEAP_DIRECT);
        }
    }

    #[test]
    fn the_bytes_of_a_pass_s_list_and_depth_name_the_places_the_mod_reads() {
        let places = BUILDS.iter().filter_map(|build| build.pass_draws.as_ref());
        for draws in places {
            for (number, thunk) in draws.states.iter().enumerate() {
                assert_eq!(thunk.jump[0], 0xE9, "at {:#X}", thunk.at);
                let function = thunk.at + 5 + displacement(&thunk.jump, 1);
                assert_eq!(function, thunk.function, "at {:#X}", thunk.at);
                // each is a function of its own
                let same = |other: &Thunk| other.function == thunk.function;
                assert_eq!(draws.states.iter().position(same), Some(number));
            }
            // the frame of the recording as above, and two values behind the ninth
            let frame = 0x250 + 7 * 8;
            assert_eq!(displacement(&draws.opens_bytes, 2), frame + 11 * 8);
            for (byte, own) in [
                (draws.depth_bytes[3], layout::PASS_DEPTH),
                (draws.view_bytes[3], layout::VIEW_TEXTURE),
                (draws.texture_bytes[3], layout::TEXTURE_DIRECT),
            ] {
                assert_eq!(usize::from(byte), own);
            }
        }
    }

    #[test]
    fn the_bytes_of_a_pass_s_view_name_the_places_the_mod_reads() {
        let places = BUILDS.iter().filter_map(|build| build.pass_draws.as_ref());
        for draws in places {
            let start = displacement(&draws.start_bytes, 2) - layout::PASS_KIND;
            let number = displacement(&draws.number_bytes, 2) - start;
            assert_eq!(number, layout::PASS_VIEW);
            let both_eyes = displacement(&draws.both_eyes_bytes, 2);
            assert_eq!(both_eyes, layout::PASS_BOTH_EYES);
            let [key, pipeline] = [draws.key_bytes[3], draws.keyed_bytes[3]];
            assert_eq!(usize::from(pipeline - key), layout::PIPELINE_KEY_BEFORE);
            let bit = u64::from_le_bytes(draws.each_eye_bytes[2..10].try_into().unwrap());
            assert_eq!(bit, layout::KEY_EACH_EYE);
            let [cut, pass] = [draws.cut_bytes[5], draws.pass_of_bytes[9]].map(u64::from);
            assert_eq!([cut, pass], [layout::KEY_CUT, layout::KEY_PASS]);
            let from = u32::from(draws.pass_of_bytes[6]);
            assert_eq!(from, layout::KEY_PASS_FROM);
            let [first, by_samples] = [2, 12].map(|at| u64::from(draws.numbered_bytes[at]));
            assert_eq!(first, layout::PASSES_BY_NUMBER[0]);
            assert_eq!(by_samples, layout::KEY_CUT_BY_SAMPLES);
        }
    }

    #[test]
    fn the_bytes_of_a_plant_s_program_name_the_places_the_mod_reads() {
        let places = BUILDS.iter().filter_map(|build| build.pass_draws.as_ref());
        for draws in places {
            let (corners, program) = (&draws.corners_bytes, &draws.program_bytes);
            assert_eq!(u32::from(corners[6]), layout::KEY_CORNERS_FROM);
            assert_eq!(u64::from(corners[10]), layout::KEY_CORNERS);
            assert_eq!(u64::from(program[3]), layout::KEY_CORNERS_BY_PROGRAM);
            assert_eq!(u32::from(program[12]), layout::KEY_PROGRAM_FROM);
            assert_eq!(u64::from(program[15]), layout::KEY_PROGRAM);
            let material = displacement(&draws.material_bytes, 7);
            assert_eq!(material, layout::RENDERER_MATERIAL);
        }
    }

    #[test]
    fn the_bytes_of_a_draw_of_one_thing_name_the_places_the_mod_reads() {
        let places = BUILDS.iter().filter_map(|build| build.pass_draws.as_ref());
        for draws in places {
            let one = &draws.one;
            assert_eq!(one.jump[0], 0xE9);
            let function = one.at + 5 + displacement(&one.jump, 1);
            assert_eq!(function, one.function);
            assert_eq!(usize::from(one.bytes[3]), layout::LIST_DIRECT);
            // Direct3D's own function for it is the 13th of a list's
            assert_eq!(usize::from(one.bytes[10]), 13 * size_of::<usize>());
            let values = displacement(&draws.own_values_bytes, 3);
            assert_eq!(values, layout::RENDERER_OWN_VALUES);
            let kinds = draws.kinds.map(|(_, bytes)| u64::from(bytes[3]));
            assert_eq!(kinds, layout::KEY_CORNERS_WITH_MORE);
        }
    }

    #[test]
    fn the_bytes_of_a_model_s_list_name_the_places_the_mod_reads() {
        let places: Vec<_> = BUILDS
            .iter()
            .filter_map(|build| build.model_lists.as_ref())
            .collect();
        assert_eq!(places.len(), 1);
        for lists in places {
            for thunk in [&lists.made, &lists.gone] {
                assert_eq!(thunk.jump[0], 0xE9);
                let function = thunk.at + 5 + displacement(&thunk.jump, 1);
                assert_eq!(function, thunk.function);
            }
            for make in &lists.make {
                assert_eq!(make.thunk, lists.made.at);
                assert_eq!(make.bytes[make.call_at], 0xE8);
                assert_eq!(make.call_at + 5, make.bytes.len());
                let next = make.run + make.bytes.len();
                // the thunk lies before the call, so the way there is a negative one
                let way = i32::from_le_bytes(make.bytes[make.call_at + 1..].try_into().unwrap());
                let to = i64::try_from(next).unwrap() + i64::from(way);
                assert_eq!(usize::try_from(to).unwrap(), make.thunk);
            }
            for (_, bytes) in &lists.on_card {
                assert_eq!(displacement(bytes, 3), layout::LEVEL_ON_CARD);
                assert_eq!(displacement(bytes, 10), layout::LEVEL_ON_CARD);
            }
            let view = usize::from(lists.corners_view_bytes[3]);
            assert_eq!(view, layout::CORNERS_VIEW);
            // `mov [rcx],rdx` names no distance, so the address starts the view
            assert_eq!(lists.corners_fill_bytes[..3], [0x48, 0x89, 0x11]);

            // `mov [rcx],rdx` names no distance, so the bytes start the holder
            assert_eq!(lists.bytes_bytes, [0x48, 0x89, 0x11]);
            assert_eq!(layout::LIST_BYTES, 0);
            assert_eq!(usize::from(lists.view_bytes[3]), layout::LIST_VIEW);

            let source = displacement(&lists.source_bytes, 6);
            assert_eq!(source, layout::LEVEL_SOURCE);
            let bones = displacement(&lists.bones_bytes, 2);
            assert_eq!(bones, layout::LEVEL_HAS_BONES);
            for ((_, bytes), own) in lists.corners.iter().zip([
                layout::LEVEL_CORNERS,
                layout::LEVEL_CORNERS_WITH_BONES,
                layout::LEVEL_OUTLINES,
            ]) {
                assert_eq!(displacement(bytes, 10), own);
                assert_eq!(displacement(bytes, 3), own + 8);
            }
            let [plain, with_bones, outline] = lists.steps.map(|(_, bytes)| usize::from(bytes[3]));
            assert_eq!(plain, layout::CORNER_BYTES);
            assert_eq!(with_bones, layout::CORNER_WITH_BONES_BYTES);
            assert_eq!(1 << outline, layout::OUTLINE_BYTES);
        }
    }

    #[test]
    fn the_bytes_at_the_window_name_the_switches_for_more_views() {
        let places = BUILDS
            .iter()
            .filter_map(|build| build.view_switches.as_ref());
        for switches in places {
            for (number, own) in layout::WINDOW_VIEWS.into_iter().enumerate() {
                let taken = &switches.bytes[number * 13..][..13];
                assert_eq!(taken[..3], [0x0F, 0xB6, 0x05]);
                assert_eq!(taken[7..9], [0x88, 0x86]);
                assert_eq!(displacement(taken, 9), own);
            }
            let holder = usize::from(switches.holder_bytes[3]);
            assert_eq!(holder, layout::HOLDER_RENDERER);
            let alone = displacement(&switches.alone_bytes, 2);
            assert_eq!(alone, layout::APP_ONE_VIEW);
            let mode = displacement(&switches.mode_bytes, 10);
            assert_eq!(mode, layout::RENDERER_VIEW_MODE);
        }
    }

    #[test]
    fn the_bytes_of_a_pass_s_pieces_name_where_the_question_leads() {
        let places = BUILDS.iter().filter_map(|build| build.pass_draws.as_ref());
        for draws in places {
            let pieces = &draws.pieces;
            let end = pieces.asks_at + pieces.asks_len;
            let asks = &pieces.bytes[pieces.asks_at..end];
            assert_eq!(asks[..7], [0x41, 0x81, 0xFD, 0x00, 0x02, 0x00, 0x00]);
            assert_eq!(asks[7..9], [0x0F, 0x8C]);
            let uncut = pieces.run + end + displacement(asks, 9);
            assert_eq!(uncut, pieces.uncut);
            assert_eq!(pieces.bytes[pieces.taken_at..], [0x89, 0x7D, 0xA8]);
            // the pass is still in `r14` where its kind is taken
            assert_eq!(pieces.bytes[18..21], [0x41, 0x8B, 0x0E]);
            // all three name the same number of lists
            for (_, bytes, number) in pieces.lists {
                assert_eq!(bytes[number], 48);
            }
        }
    }

    #[test]
    fn the_bytes_around_the_skeletons_name_their_size_and_what_is_replaced() {
        let skeletons: Vec<_> = BUILDS
            .iter()
            .filter_map(|build| build.skeletons.as_ref())
            .collect();
        assert_eq!(skeletons.len(), 1);
        for skeletons in skeletons {
            for spot in [&skeletons.ask, &skeletons.make] {
                assert_eq!(call_goes_to(spot), spot.thunk, "at {:#X}", spot.run);
            }
            let ask = skeletons.ask.bytes;
            let bytes = displacement(ask, 2) * displacement(ask, 8);
            assert_eq!(u64::try_from(bytes).unwrap(), layout::SKELETON_BYTES);
            let kind = displacement(&skeletons.kind_bytes, 3);
            assert_eq!(u32::try_from(kind).unwrap(), layout::SKELETON_KIND);
            // the instructions that give way are the last ones of each run
            for (spot, own) in [
                (
                    &skeletons.read_view,
                    &[0x48, 0x8B, 0x4B, 0x18, 0x89, 0x44, 0x24, 0x3C][..],
                ),
                (
                    &skeletons.write_view,
                    &[
                        0x8B, 0x84, 0x24, 0xA0, 0x00, 0x00, 0x00, 0x89, 0x44, 0x24, 0x44,
                    ],
                ),
                (&skeletons.copy, &[0x4C, 0x8B, 0x44, 0x24, 0x60]),
            ] {
                assert_eq!(&spot.bytes[spot.at..], own, "at {:#X}", spot.run);
                assert_eq!(spot.len, own.len(), "at {:#X}", spot.run);
            }
        }
    }

    #[test]
    fn a_stamp_with_no_table_finds_none() {
        assert!(build(0x6A9E_C72A).is_none());
        assert!(build(0).is_none());
    }
}
