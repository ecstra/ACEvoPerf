//! Runs the loader against small DLLs that stand in for the mod and for the
//! game's core, built here, so each says by its answer who was called.

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::OnceLock;
use std::time::Duration;

use super::*;

/// What both stand ins need to be built without the standard library.
const HEAD: &str = "#![no_std]\n#![crate_type = \"cdylib\"]\nuse core::ffi::c_void;\n\
    #[panic_handler] fn panic(_: &core::panic::PanicInfo) -> ! { loop {} }\n";

/// The game's core, which looks at what it is told and answers 1 to 3.
const CORE: &str = r#"
#[unsafe(no_mangle)] pub unsafe extern "system" fn DStorageGetFactoryCore(_: *const c_void, made: *mut *mut c_void) -> i32 {
    unsafe { made.write(0x51 as *mut c_void) };
    1
}
#[unsafe(no_mangle)] pub unsafe extern "system" fn DStorageSetConfigurationCore(all: *const [u32; 8]) -> i32 {
    if all.is_null() { return 20; }
    match unsafe { all.read() } { [1, 2, 3, 4, 5, 6, 7, 0] => 2, [1, 2, 3, 4, 5, 6, 7, 8] => 21, _ => -1 }
}
#[unsafe(no_mangle)] pub unsafe extern "system" fn DStorageCreateCompressionCodecCore(format: u8, threads: u32, _: *const c_void, _: *mut *mut c_void) -> i32 {
    if format == 9 && threads == 4 { 3 } else { -1 }
}
"#;

/// The mod, whose answers are 101 to 104.
const MOD: &str = r#"
#[unsafe(no_mangle)] pub unsafe extern "system" fn DStorageGetFactory(_: *const c_void, _: *mut *mut c_void) -> i32 { 101 }
#[unsafe(no_mangle)] pub unsafe extern "system" fn DStorageSetConfiguration(_: *const [u32; 7]) -> i32 { 102 }
#[unsafe(no_mangle)] pub unsafe extern "system" fn DStorageSetConfiguration1(_: *const [u32; 8]) -> i32 { 103 }
#[unsafe(no_mangle)] pub unsafe extern "system" fn DStorageCreateCompressionCodec(_: u8, _: u32, _: *const c_void, _: *mut *mut c_void) -> i32 { 104 }
"#;

/// A mod with one of the four missing.
const TORN: &str = r#"
#[unsafe(no_mangle)] pub unsafe extern "system" fn DStorageGetFactory(_: *const c_void, _: *mut *mut c_void) -> i32 { 101 }
#[unsafe(no_mangle)] pub unsafe extern "system" fn DStorageSetConfiguration(_: *const [u32; 7]) -> i32 { 102 }
#[unsafe(no_mangle)] pub unsafe extern "system" fn DStorageSetConfiguration1(_: *const [u32; 8]) -> i32 { 103 }
"#;

/// The start of the name of the folder a run builds them in.
const FOLDERS: &str = "acevoperf-loader-";

/// Takes the folders of runs long over away, since a run cannot delete the
/// DLLs it has loaded itself.
fn clear_up() {
    for entry in fs::read_dir(std::env::temp_dir()).unwrap().flatten() {
        let is_ours = entry.file_name().to_string_lossy().starts_with(FOLDERS);
        let age = entry.metadata().and_then(|about| about.modified());
        let is_old =
            age.is_ok_and(|age| age.elapsed().unwrap_or_default() > Duration::from_secs(3_600));
        if is_ours && is_old {
            // another run may be at the same folder
            fs::remove_dir_all(entry.path()).unwrap_or_default();
        }
    }
}

/// The three stand ins, built once for all tests.
fn built() -> &'static PathBuf {
    static BUILT: OnceLock<PathBuf> = OnceLock::new();
    BUILT.get_or_init(|| {
        clear_up();
        let folder = std::env::temp_dir().join(format!("{FOLDERS}{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        for (name, body) in [("core", CORE), ("mod", MOD), ("torn", TORN)] {
            let source = folder.join(format!("{name}.rs"));
            fs::write(&source, format!("{HEAD}{body}")).unwrap();
            let done = Command::new("rustc")
                .args(["--edition=2024", "-Cpanic=abort", "-Clink-arg=/NOENTRY"])
                .args(["-Clink-arg=/NODEFAULTLIB", "-Copt-level=1", "-o"])
                .arg(folder.join(format!("{name}.dll")))
                .arg(&source)
                .output()
                .unwrap();
            assert!(
                done.status.success(),
                "{}",
                String::from_utf8_lossy(&done.stderr)
            );
        }
        folder
    })
}

/// A game folder with this core and this mod in it, where they are given.
fn game_folder(name: &str, core: Option<&str>, the_mod: Option<&str>) -> PathBuf {
    let folder = built().join(name);
    let own = folder.join("acevoperf");
    fs::create_dir_all(&folder).unwrap();
    if let Some(core) = core {
        let from = built().join(format!("{core}.dll"));
        fs::copy(from, folder.join("dstoragecore.dll")).unwrap();
    }
    if let Some(the_mod) = the_mod {
        fs::create_dir_all(&own).unwrap();
        let from = built().join(format!("{the_mod}.dll"));
        fs::copy(from, own.join("acevoperf.dll")).unwrap();
    }
    folder
}

/// The answers of a target to the game's five kinds of call.
fn answers(target: &Target) -> [HRESULT; 5] {
    let plain = Configuration([1, 2, 3, 4, 5, 6, 7]);
    let wide = Configuration1([1, 2, 3, 4, 5, 6, 7, 8]);
    let mut made = ptr::null_mut();
    // the stand ins above read and write no more than these hold
    [
        // SAFETY: as said above.
        unsafe { target.get_factory(ptr::null(), &raw mut made) },
        // SAFETY: as said above.
        unsafe { target.set_configuration(&raw const plain) },
        // SAFETY: as said above.
        unsafe { target.set_configuration1(&raw const wide) },
        // SAFETY: as said above.
        unsafe { target.set_configuration(ptr::null()) },
        // SAFETY: as said above.
        unsafe { target.create_codec(9, 4, ptr::null(), ptr::null_mut()) },
    ]
}

const BY_THE_CORE: [HRESULT; 5] = [1, 2, 21, 20, 3];
const BY_THE_MOD: [HRESULT; 5] = [101, 102, 103, 102, 104];

#[test]
fn the_mod_gets_every_call_where_it_is_there() {
    let folder = game_folder("with the mod", Some("core"), Some("mod"));
    assert_eq!(answers(&Target::find(&folder).unwrap()), BY_THE_MOD);
    assert!(!folder.join("acevoperf").join("acevoperf.log").exists());
}

#[test]
fn without_the_mod_the_core_gets_them_as_from_the_game_s_own_file() {
    let folder = game_folder("without it", Some("core"), None);
    assert_eq!(answers(&Target::find(&folder).unwrap()), BY_THE_CORE);
    // nothing of the mod comes back
    let left = fs::read_dir(&folder).unwrap().count();
    assert_eq!(left, 1);
}

#[test]
fn an_empty_folder_of_the_mod_s_says_nothing_either() {
    let folder = game_folder("emptied", Some("core"), None);
    let own = folder.join("acevoperf");
    fs::create_dir_all(&own).unwrap();
    assert_eq!(answers(&Target::find(&folder).unwrap()), BY_THE_CORE);
    assert_eq!(fs::read_dir(&own).unwrap().count(), 0);
}

#[test]
fn a_mod_that_cannot_be_used_leaves_the_game_as_it_is_and_says_why() {
    let broken = game_folder("broken", Some("core"), Some("mod"));
    let own = broken.join("acevoperf");
    fs::write(own.join("acevoperf.dll"), "no DLL at all").unwrap();
    fs::write(own.join("acevoperf.log"), "the last launch\n").unwrap();
    let torn = game_folder("torn", Some("core"), Some("torn"));
    for (folder, why) in [
        (broken, "Windows error 193"),
        (torn, "DStorageCreateCompressionCodec"),
    ] {
        assert_eq!(answers(&Target::find(&folder).unwrap()), BY_THE_CORE);
        let log = fs::read_to_string(folder.join("acevoperf").join("acevoperf.log")).unwrap();
        let last = log.lines().last().unwrap();
        assert!(last.contains(why), "{last}");
        assert!(last.ends_with("so the game runs without the mod"), "{last}");
    }
}

#[test]
fn without_the_core_there_is_nobody_to_call() {
    let folder = game_folder("nobody", None, None);
    assert!(Target::find(&folder).is_none());
    // a core with other calls is no core
    let other = game_folder("another core", Some("mod"), None);
    assert!(Target::find(&other).is_none());
}
