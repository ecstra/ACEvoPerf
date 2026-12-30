//! The same model with a real script in V8, the game's own copy of it, which
//! is what the scripts of its pages run in. Run by hand.

use std::ffi::CStr;
use std::sync::atomic::AtomicI64;

use engine::sys::win32::LoadLibraryExW;

use super::*;

/// The script, which builds many small objects, texts and lists as a page
/// does, and answers with a number that hangs on all of them.
const SCRIPT: &CStr = c"(function () {
  let sum = 0;
  const rows = [];
  for (let i = 0; i < 24000; i++) {
    const row = { id: i, name: 'driver ' + i, laps: [], style: {} };
    for (let j = 0; j < 12; j++) {
      row.laps.push({ at: (i * 7919 + j * 104729) % 65521, text: String(j) + ':' + i });
    }
    row.laps.sort((a, b) => a.at - b.at);
    row.best = row.laps.map(l => l.at).filter(x => x % 2).reduce((a, b) => (a + b) % 1000003, 0);
    row.style['k' + (i % 97)] = row.best;
    rows.push(row);
  }
  for (const r of JSON.parse(JSON.stringify(rows.slice(0, 500)))) sum = (sum + r.best) % 1000003;
  for (const r of rows) sum = (sum * 31 + r.best + r.name.length) % 1000003;
  return sum | 0;
})()";

/// A script's isolate, its context and itself, once a job has made them. All
/// of it belongs to the one thread that runs the jobs.
static ISOLATE: AtomicUsize = AtomicUsize::new(0);
static CONTEXT: AtomicUsize = AtomicUsize::new(0);
static COMPILED: AtomicUsize = AtomicUsize::new(0);

/// V8's own way to interrupt a script, once it is loaded.
static INTERRUPT: OnceLock<Interrupt> = OnceLock::new();

/// What the script answered, and how long it took from start to end.
static ANSWER: AtomicI64 = AtomicI64::new(0);
static TOOK: AtomicU64 = AtomicU64::new(0);

type Thing = *mut c_void;

/// A function with one, two or three things, and one that answers by way of
/// the first.
type One = unsafe extern "C" fn(usize) -> usize;
type Two = unsafe extern "C" fn(usize, usize) -> usize;
type Three = unsafe extern "C" fn(usize, usize, usize) -> usize;

pub(super) fn interrupt() -> Option<Interrupt> {
    INTERRUPT.get().copied()
}

pub(super) fn isolate() -> usize {
    ISOLATE.load(Ordering::Acquire)
}

fn found<F: Copy>(library: &str, name: &CStr) -> F {
    let at: Thing = exported(library, name).unwrap_or_else(|| panic!("no {name:?}"));
    assert_eq!(size_of::<F>(), size_of::<Thing>());
    // SAFETY: a function of the type its name in the library says.
    unsafe { std::mem::transmute_copy(&at) }
}

fn v8<F: Copy>(name: &CStr) -> F {
    found(SCRIPTS, name)
}

fn load(name: &str) {
    /// `LOAD_WITH_ALTERED_SEARCH_PATH`, which looks for what the library
    /// needs beside it.
    const BESIDE_IT: u32 = 8;
    let game = std::env::var_os("ACEVO_GAME_DIR").expect("ACEVO_GAME_DIR names the game folder");
    let path = std::path::Path::new(&game).join(name);
    let path = path.to_str().unwrap().encode_utf16().chain(Some(0));
    let wide: Vec<u16> = path.collect();
    // SAFETY: the path is a NUL terminated wide string that outlives the call.
    let module = unsafe { LoadLibraryExW(wide.as_ptr(), ptr::null_mut(), BESIDE_IT) };
    assert!(!module.is_null(), "{name} loads");
}

/// Has V8 begin, with threads of its own as in the game.
fn begin() {
    const PLATFORM: &str = "v8_libplatform.dll";
    /// The platform's threads, whether it does work while idle and whether it
    /// writes a stack at a crash, and something that traces.
    type NewPlatform = unsafe extern "C" fn(usize, i32, i32, i32, usize) -> usize;
    load(SCRIPTS);
    load(PLATFORM);
    let new: NewPlatform = found(
        PLATFORM,
        c"?NewDefaultPlatform@platform@v8@@YA?AV?$unique_ptr@VPlatform@v8@@U?$default_delete@VPlatform@v8@@@std@@@std@@HW4IdleTaskSupport@12@W4InProcessStackDumping@12@V?$unique_ptr@VTracingController@v8@@U?$default_delete@VTracingController@v8@@@std@@@4@@Z",
    );
    let (platform, nothing) = (AtomicUsize::new(0), AtomicUsize::new(0));
    // SAFETY: the library's own function, with room for its answer and an empty pointer it takes.
    unsafe { new(address(&platform), 0, 0, 0, address(&nothing)) };
    let takes: One = v8(c"?InitializePlatform@V8@v8@@SAXPEAVPlatform@2@@Z");
    // SAFETY: the platform made above, which lives for good.
    unsafe { takes(platform.load(Ordering::Relaxed)) };
    let begins: unsafe extern "C" fn() -> bool = v8(c"?Initialize@V8@v8@@SA_NXZ");
    // SAFETY: it takes nothing, and the platform is there.
    assert!(unsafe { begins() });
    let interrupt = v8::<Interrupt>(c"?RequestInterrupt@Isolate@v8@@QEAAXP6AXPEAV12@PEAX@Z1@Z");
    assert!(INTERRUPT.set(interrupt).is_ok());
}

/// An isolate, a context in it and the script, on the thread of the jobs.
fn compile() {
    /// In what an isolate is made with, what makes its buffers.
    const BUFFERS: usize = 0x60 / 8;
    type NewContext =
        unsafe extern "C" fn(usize, usize, usize, usize, usize, *const [usize; 2], usize) -> usize;
    type NewText = unsafe extern "C" fn(usize, usize, *const i8, i32, i32) -> usize;
    type Compile = unsafe extern "C" fn(usize, usize, usize, usize) -> usize;
    let room = || AtomicUsize::new(0);
    let made_with = [const { AtomicUsize::new(0) }; 64];
    let at = address(&made_with);
    let defaults: One = v8(c"??0CreateParams@Isolate@v8@@QEAA@XZ");
    // SAFETY: V8's own function, with more room than it fills.
    unsafe { defaults(at) };
    let buffers: unsafe extern "C" fn() -> usize =
        v8(c"?NewDefaultAllocator@Allocator@ArrayBuffer@v8@@SAPEAV123@XZ");
    // SAFETY: V8's own function takes nothing.
    let buffers = unsafe { buffers() };
    made_with[BUFFERS].store(buffers, Ordering::Relaxed);
    let new: One = v8(c"?New@Isolate@v8@@SAPEAV12@AEBUCreateParams@12@@Z");
    // SAFETY: V8's own function with what it filled in itself.
    let isolate = unsafe { new(at) };
    let enter: One = v8(c"?Enter@Isolate@v8@@QEAAXXZ");
    // SAFETY: the isolate made above, on the only thread that uses it.
    unsafe { enter(isolate) };
    // what it is for lives as long as the thread, so the scope is never left
    let scope: &'static [AtomicUsize; 8] = Box::leak(Box::new([const { AtomicUsize::new(0) }; 8]));
    let begin: Two = v8(c"??0HandleScope@v8@@QEAA@PEAVIsolate@1@@Z");
    // SAFETY: room for a scope, and the isolate entered above.
    unsafe { begin(address(scope), isolate) };
    let (context, text, script) = (room(), room(), room());
    let new: NewContext = v8(
        c"?New@Context@v8@@SA?AV?$Local@VContext@v8@@@2@PEAVIsolate@2@PEAVExtensionConfiguration@2@V?$MaybeLocal@VObjectTemplate@v8@@@2@V?$MaybeLocal@VValue@v8@@@2@UDeserializeInternalFieldsCallback@2@PEAVMicrotaskQueue@2@@Z",
    );
    // SAFETY: room for its answer, the isolate and nothing of what may be left out.
    unsafe { new(address(&context), isolate, 0, 0, 0, &[0; 2], 0) };
    let context = context.load(Ordering::Relaxed);
    let enter: One = v8(c"?Enter@Context@v8@@QEAAXXZ");
    // SAFETY: the context made above.
    unsafe { enter(context) };
    let new: NewText = v8(
        c"?NewFromUtf8@String@v8@@SA?AV?$MaybeLocal@VString@v8@@@2@PEAVIsolate@2@PEBDW4NewStringType@2@H@Z",
    );
    // SAFETY: room for its answer and a text that ends with a NUL, which a length of -1 says.
    unsafe { new(address(&text), isolate, SCRIPT.as_ptr(), 0, -1) };
    let compile: Compile = v8(
        c"?Compile@Script@v8@@SA?AV?$MaybeLocal@VScript@v8@@@2@V?$Local@VContext@v8@@@2@V?$Local@VString@v8@@@2@PEAVScriptOrigin@2@@Z",
    );
    // SAFETY: room for its answer, and the context and the text made above.
    unsafe { compile(address(&script), context, text.load(Ordering::Relaxed), 0) };
    let script = script.load(Ordering::Relaxed);
    assert_ne!(script, 0, "the script compiles");
    CONTEXT.store(context, Ordering::Relaxed);
    COMPILED.store(script, Ordering::Relaxed);
    ISOLATE.store(isolate, Ordering::Release);
}

/// Runs the script in the place of the model's own, where V8 is there.
pub(super) fn runs_a_script() -> bool {
    if INTERRUPT.get().is_none() {
        return false;
    }
    if ISOLATE.load(Ordering::Relaxed) == 0 {
        compile();
    }
    let run: Three =
        v8(c"?Run@Script@v8@@QEAA?AV?$MaybeLocal@VValue@v8@@@2@V?$Local@VContext@v8@@@2@@Z");
    let value: unsafe extern "C" fn(usize) -> i64 = v8(c"?Value@Integer@v8@@QEBA_JXZ");
    let answer = AtomicUsize::new(0);
    let start = Instant::now();
    // SAFETY: the script and the context made above, on the thread they were made on.
    unsafe {
        run(
            COMPILED.load(Ordering::Relaxed),
            address(&answer),
            CONTEXT.load(Ordering::Relaxed),
        )
    };
    let took = u64::try_from(start.elapsed().as_micros()).unwrap();
    TOOK.store(took, Ordering::Relaxed);
    let answer = answer.load(Ordering::Relaxed);
    assert_ne!(answer, 0, "the script answers");
    // SAFETY: a number, by the script above.
    ANSWER.store(unsafe { value(answer) }, Ordering::Relaxed);
    true
}

#[test]
#[ignore = "needs the game's own V8, run by hand alone with --ignored and ACEVO_GAME_DIR"]
#[expect(clippy::print_stdout, reason = "what a run by hand is for")]
fn a_real_script_stops_and_goes_on_beside_the_frames() {
    let _alone = game(0, true);
    begin();
    let ms = |time: Duration| time.as_secs_f64() * 1_000.0;
    // a world that stands waits for all of it
    let mut whole = Vec::new();
    for _ in 0..5 {
        whole.push(frame(false, || {}).0);
    }
    let answer = ANSWER.load(Ordering::Relaxed);
    whole.sort_unstable();
    println!(
        "a frame that waits for all of the script takes {:.1} ms in the middle",
        ms(whole[2])
    );
    let (mut frames, mut waits) = (Vec::new(), Vec::new());
    for round in 0..20_u64 {
        ANSWER.store(0, Ordering::Relaxed);
        let mut count = 0;
        loop {
            // the rest of a frame, in which the script stands
            let (waited, page) = frame(true, || spin(Duration::from_millis(4)));
            waits.push(waited);
            count += 1;
            if page.is_some() {
                break;
            }
            assert!(count < 1_000, "it never ends");
        }
        frames.push(count);
        assert_eq!(ANSWER.load(Ordering::Relaxed), answer, "round {round}");
    }
    waits.sort_unstable();
    frames.sort_unstable();
    println!(
        "beside the frames it takes {} of them, {} at most, which wait {:.2} ms in the middle, {:.2} one in a hundred and {:.2} at most, and always comes to {answer}",
        frames[10],
        frames[19],
        ms(waits[waits.len() / 2]),
        ms(waits[waits.len() * 99 / 100]),
        ms(waits[waits.len() - 1]),
    );
    assert_eq!(left(), 0);
    assert!(TOOK.load(Ordering::Relaxed) > 0);
}
