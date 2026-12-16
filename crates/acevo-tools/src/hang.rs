//! The parsing behind the hang reader: the resource manager workers in
//! cdb's thread list, the cdb script that dumps their frames, how many of
//! the frames cdb printed sit in the tile pool's slot loop, and a short
//! summary of every named thread's stack.

use std::ops::RangeInclusive;

/// The export cdb names the exe's code after, as the exe carries no symbols.
const EXPORT: &str = "tm_sdk_installer_get_error_str+0x";

/// The export's RVA on 0.10.1.
const EXPORT_RVA: u64 = 0x1C_A90E;

/// The slot loop that allocates from the texture tile pool, from its first
/// to its last byte, as offsets from the export.
const SLOT_LOOP: RangeInclusive<u64> = (0x1E8_2A10 - EXPORT_RVA)..=(0x1E8_2CEB - EXPORT_RVA);

/// How a frame in the exe reads in cdb's stacks, and its short form.
const EXPORT_FRAME: &str = "AssettoCorsaEVO!tm_sdk_installer_get_error_str+";
const SHORT_FRAME: &str = "E+";

/// The frames a stack summary keeps for each thread, the same as the
/// worker script's `k 8`.
const TOP_FRAMES: usize = 8;

/// A thread line of cdb's `~` output.
struct Thread<'a> {
    id: &'a str,
    name: Option<&'a str>,
}

/// The thread ids of the resource manager workers in cdb's `~` output, the
/// threads named `Resource Manager Worker N`.
pub fn workers(thread_list: &str) -> Vec<String> {
    thread_list
        .lines()
        .filter_map(thread)
        .filter(|thread| thread.name.is_some_and(is_worker))
        .map(|thread| thread.id.to_owned())
        .collect()
}

/// The cdb script that switches to each worker, prints its top 8 frames,
/// then at each of its frames 0 to 7 dumps the registers, the tile pool
/// and the frame counter, and at the end detaches without stopping the game.
pub fn worker_script(workers: &[String]) -> String {
    let frames: Vec<String> = (0..=7)
        .map(|frame| {
            format!(
                ".echo ### frame {frame}; .frame /c {frame}; r r14, rdi, rsi, r12, r13; !address @rdi; ln @rdi; db @rdi L1; \
                 dq @r14+d3b8 L4; r @$t0 = poi(@r14+d3c0); .echo ## pool; dq @$t0 L6; \
                 dq @$t0+28 L8; dq @$t0+28+298 L8; dq @$t0+28+530 L8; dq @$t0+28+7c8 L8; \
                 .echo ## frame counter; dd poi(@r14+c0d6a8) L1"
            )
        })
        .collect();
    let frames = frames.join("; ");
    let per_worker: Vec<String> = workers
        .iter()
        .map(|worker| format!(".echo ##### worker {worker}; ~~[{worker}]s; k 8; {frames}"))
        .collect();
    let mut script = per_worker.join("\n");
    script.push_str("\nqd\n");
    script
}

/// How many frames in cdb's output sit in the slot loop, each mention of
/// the export whose offset lies in the loop counting once.
pub fn frames_in_slot_loop(output: &str) -> usize {
    output
        .split(EXPORT)
        .skip(1)
        .filter_map(offset)
        .filter(|offset| SLOT_LOOP.contains(offset))
        .count()
}

/// One line for each named thread in cdb's `~*k` output, its top frames
/// innermost first, with the exe's export shortened to `E+`.
pub fn summarise_stacks(all_stacks: &str) -> String {
    let mut summary = Vec::new();
    let mut current: Option<(Thread<'_>, Vec<String>)> = None;
    for line in all_stacks.lines() {
        if let Some(next) = thread(line) {
            if let Some((done, frames)) = current.replace((next, Vec::new())) {
                summary.extend(thread_line(&done, &frames));
            }
        } else if let (Some((_, frames)), Some(site)) = (current.as_mut(), call_site(line))
            && frames.len() < TOP_FRAMES
        {
            frames.push(site.replace(EXPORT_FRAME, SHORT_FRAME));
        }
    }
    if let Some((done, frames)) = current {
        summary.extend(thread_line(&done, &frames));
    }
    summary.concat()
}

/// A named thread's line of the summary, none for a thread without a name.
fn thread_line(thread: &Thread<'_>, frames: &[String]) -> Option<String> {
    let name = thread.name?;
    let frames = if frames.is_empty() {
        "no frames".to_owned()
    } else {
        frames.join(" <- ")
    };
    Some(format!("{name} ({}): {frames}\n", thread.id))
}

/// The thread a line of cdb's `~` output names, as in
/// `  68  Id: 1bad0.2044c Suspend: 0 Teb: ... Unfrozen "Resource Manager Worker 0"`.
fn thread(line: &str) -> Option<Thread<'_>> {
    let (_, after) = line.split_once("Id: ")?;
    let (ids, rest) = after.split_once(' ')?;
    let (process, id) = ids.split_once('.')?;
    if !is_hex(process) || !is_hex(id) {
        return None;
    }
    let name = rest
        .split_once('"')
        .and_then(|(_, quoted)| quoted.rsplit_once('"'))
        .map(|(name, _)| name);
    Some(Thread { id, name })
}

fn is_worker(name: &str) -> bool {
    name.strip_prefix("Resource Manager Worker ")
        .is_some_and(|number| {
            !number.is_empty() && number.chars().all(|digit| digit.is_ascii_digit())
        })
}

fn is_hex(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|digit| digit.is_ascii_hexdigit())
}

/// The call site of a frame line of `k`, the rest of the line after the
/// frame's stack pointer and return address, since a C++ name may hold
/// spaces.
fn call_site(line: &str) -> Option<&str> {
    let (stack, rest) = line.trim().split_once(char::is_whitespace)?;
    let (back, site) = rest.trim_start().split_once(char::is_whitespace)?;
    (is_address(stack) && is_address(back)).then(|| site.trim_start())
}

/// A 64 bit address as cdb writes it, ``000000fd`8c71a660``.
fn is_address(word: &str) -> bool {
    word.split_once('`')
        .is_some_and(|(high, low)| is_hex(high) && is_hex(low))
}

/// The hex offset at the start of the text after the export's name.
fn offset(after: &str) -> Option<u64> {
    let digits = after
        .find(|digit: char| !digit.is_ascii_hexdigit())
        .unwrap_or(after.len());
    u64::from_str_radix(after.get(..digits)?, 16).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const THREADS: &str = "\
0:000> cdb: Reading initial command '~; qd'
.  0  Id: 1bad0.1ffa0 Suspend: 1 Teb: 000000fd`8c8f0000 Unfrozen \"GameThread\"
   1  Id: 1bad0.1e920 Suspend: 1 Teb: 000000fd`8c8fc000 Unfrozen
  68  Id: 1bad0.2044c Suspend: 0 Teb: 000000fd`8c9aa000 Unfrozen \"Resource Manager Worker 0\"
  69  Id: 1bad0.20450 Suspend: 0 Teb: 000000fd`8c9ac000 Unfrozen \"Resource Manager Worker 1\"
  70  Id: 1bad0.20454 Suspend: 0 Teb: 000000fd`8c9ae000 Unfrozen \"Resource Manager Worker 12\"
  71  Id: 1bad0.20458 Suspend: 0 Teb: 000000fd`8c9b0000 Unfrozen \"Resource Manager Worker \"
  72  Id: 1bad0.2045c Suspend: 0 Teb: 000000fd`8c9b2000 Unfrozen \"Resource Manager Worker 3x\"
  73  Id: 1bad0.20460 Suspend: 0 Teb: 000000fd`8c9b4000 Unfrozen \"Physics Worker 0\"
  74  Id: xyz.20464 Suspend: 0 Teb: 000000fd`8c9b6000 Unfrozen \"Resource Manager Worker 5\"
  75  Id: 1bad0. Suspend: 0 Teb: 000000fd`8c9b8000 Unfrozen \"Resource Manager Worker 6\"
  76  Id: .20468 Suspend: 0 Teb: 000000fd`8c9ba000 Unfrozen \"Resource Manager Worker 7\"
  77  Id: 1bad0.2046g Suspend: 0 Teb: 000000fd`8c9bc000 Unfrozen \"Resource Manager Worker 8\"
  78  Unfrozen \"Resource Manager Worker 9\"
quit:
";

    #[test]
    fn the_workers_are_the_threads_named_resource_manager_worker_n() {
        assert_eq!(workers(THREADS), ["2044c", "20450", "20454"]);
    }

    #[test]
    #[expect(
        clippy::assert_is_empty,
        reason = "an assertion already written changes only on the owner's word"
    )]
    fn a_list_without_workers_gives_none() {
        assert!(
            workers("   1  Id: 1bad0.1e920 Suspend: 1 Teb: 000000fd`8c8fc000 Unfrozen\n")
                .is_empty()
        );
    }

    /// The commands the PowerShell reader ran at each of a worker's frames 0 to 7.
    fn frame_commands(frame: u32) -> String {
        format!(
            ".echo ### frame {frame}; .frame /c {frame}; r r14, rdi, rsi, r12, r13; !address @rdi; ln @rdi; db @rdi L1; \
             dq @r14+d3b8 L4; r @$t0 = poi(@r14+d3c0); .echo ## pool; dq @$t0 L6; \
             dq @$t0+28 L8; dq @$t0+28+298 L8; dq @$t0+28+530 L8; dq @$t0+28+7c8 L8; \
             .echo ## frame counter; dd poi(@r14+c0d6a8) L1"
        )
    }

    #[test]
    fn the_script_switches_to_each_worker_and_dumps_its_frames_0_to_7_then_detaches() {
        let all_frames: Vec<String> = (0..=7).map(frame_commands).collect();
        let all_frames = all_frames.join("; ");
        let expected = format!(
            ".echo ##### worker 2044c; ~~[2044c]s; k 8; {all_frames}\n\
             .echo ##### worker 20450; ~~[20450]s; k 8; {all_frames}\n\
             qd\n"
        );
        let script = worker_script(&["2044c".to_owned(), "20450".to_owned()]);
        assert_eq!(script, expected);
        assert_eq!(script.matches(".frame /c ").count(), 16);
        assert!(!script.contains(".frame /c 8"));
    }

    #[test]
    fn a_script_for_no_workers_only_detaches() {
        assert_eq!(worker_script(&[]), "\nqd\n");
    }

    #[test]
    fn the_slot_loop_runs_from_its_first_to_its_last_byte() {
        assert_eq!(SLOT_LOOP, 0x1CB_8102..=0x1CB_83DD);
    }

    #[test]
    fn frames_count_where_their_offset_lies_in_the_slot_loop() {
        let output = "\
### frame 0
00 000000fd`8cbffa40 00007ff7`448c683d     AssettoCorsaEVO!tm_sdk_installer_get_error_str+0x1cb8102
01 000000fd`8cbffa70 00007ff7`448c86eb     AssettoCorsaEVO!tm_sdk_installer_get_error_str+0x1cb8101
02 000000fd`8cbffb60 00007ff7`448c2cb8     AssettoCorsaEVO!tm_sdk_installer_get_error_str+0x1cb83dd
03 000000fd`8cbffbc0 00007ff7`448c16de     AssettoCorsaEVO!tm_sdk_installer_get_error_str+0x1cb83de
04 000000fd`8cbffbf0 00007ffc`c059cd30     AssettoCorsaEVO!tm_sdk_installer_get_error_str+0x1CB8200
(00007ff7`448c6f50)   AssettoCorsaEVO!tm_sdk_installer_get_error_str+0x1cb8150   |  (00007ff7`448c6f60)   AssettoCorsaEVO!tm_sdk_installer_get_error_str+0x1cb8160
05 000000fd`8cbffc20 00007ffc`c1badda7     AssettoCorsaEVO!tm_sdk_installer_get_error_str+0x
06 000000fd`8cbffc20 00007ffc`c1badda7     AssettoCorsaEVO!tm_sdk_installer_get_error_str+0x1cb82000000000000000000
07 000000fd`8cbffc50 00007ffc`c33f9c6c     ntdll!RtlUserThreadStart+0x1cb8200
";
        assert_eq!(frames_in_slot_loop(output), 5);
    }

    #[test]
    fn output_without_the_export_has_no_frames_in_the_loop() {
        assert_eq!(
            frames_in_slot_loop("ntdll!ZwWaitForAlertByThreadId+0x14\n"),
            0
        );
    }

    const ALL_STACKS: &str = "\
0:000> cdb: Reading initial command '~*k 14; qd'

.  0  Id: 1bad0.1ffa0 Suspend: 1 Teb: 000000fd`8c8f0000 Unfrozen \"GameThread\"
Child-SP          RetAddr               Call Site
000000fd`8c71a660 00007ff7`448c663d     AssettoCorsaEVO!tm_sdk_installer_get_error_str+0x28ac66c
000000fd`8c71a690 00007ff7`448c8ae8     AssettoCorsaEVO!tm_sdk_installer_get_error_str+0x28abd2f
*** WARNING: Unable to verify checksum for AssettoCorsaEVO.exe
000000fd`8c71fec0 00007ffc`c33f9c6c     KERNEL32!BaseThreadInitThunk+0x17
000000fd`8c71fef0 00000000`00000000     ntdll!RtlUserThreadStart+0x2c

   1  Id: 1bad0.1e920 Suspend: 1 Teb: 000000fd`8c8fc000 Unfrozen
Child-SP          RetAddr               Call Site
000000fd`8cfff2b8 00007ffc`c0b2ab53     ntdll!ZwWaitForMultipleObjects+0x14

  68  Id: 1bad0.2044c Suspend: 1 Teb: 000000fd`8c9aa000 Unfrozen \"Resource Manager Worker 0\"
Child-SP          RetAddr               Call Site
000000fd`8cbffa40 00007ff7`448c683d     AssettoCorsaEVO!tm_sdk_installer_get_error_str+0x1
000000fd`8cbffa70 00007ff7`448c86eb     AssettoCorsaEVO!tm_sdk_installer_get_error_str+0x2
000000fd`8cbffb60 00007ff7`448c2cb8     AssettoCorsaEVO!tm_sdk_installer_get_error_str+0x3
000000fd`8cbffbc0 00007ff7`448c16de     AssettoCorsaEVO!tm_sdk_installer_get_error_str+0x4
000000fd`8cbffbf0 00007ffc`c059cd30     AssettoCorsaEVO!tm_sdk_installer_get_error_str+0x5
000000fd`8cbffc20 00007ffc`c1badda7     AssettoCorsaEVO!tm_sdk_installer_get_error_str+0x6
000000fd`8cbffc50 00007ffc`c33f9c6c     AssettoCorsaEVO!tm_sdk_installer_get_error_str+0x7
000000fd`8cbffc80 00000000`00000000     AssettoCorsaEVO!tm_sdk_installer_get_error_str+0x8
000000fd`8cbffcb0 00000000`00000000     AssettoCorsaEVO!tm_sdk_installer_get_error_str+0x9
000000fd`8cbffce0 00000000`00000000     ntdll!RtlUserThreadStart+0x2c

   3  Id: 1bad0.1e4a4 Suspend: 1 Teb: 000000fd`8c90c000 Unfrozen \"sl.log\"
Child-SP          RetAddr               Call Site
000000fd`8d0ff7b8 00007ffc`c33918ee
zz`8d0ff7b8 00007ffc`c33918ee     ntdll!ZwWaitForAlertByThreadId+0x14
000000fd`8d0ff7b8 00007ffc`zz     ntdll!ZwWaitForAlertByThreadId+0x14
quit:
";

    #[test]
    fn each_named_thread_lists_its_top_eight_frames_with_the_export_shortened() {
        assert_eq!(
            summarise_stacks(ALL_STACKS),
            "GameThread (1ffa0): E+0x28ac66c <- E+0x28abd2f <- KERNEL32!BaseThreadInitThunk+0x17 <- ntdll!RtlUserThreadStart+0x2c\n\
             Resource Manager Worker 0 (2044c): E+0x1 <- E+0x2 <- E+0x3 <- E+0x4 <- E+0x5 <- E+0x6 <- E+0x7 <- E+0x8\n\
             sl.log (1e4a4): no frames\n"
        );
    }

    #[test]
    fn a_call_site_with_spaces_in_its_name_is_kept_whole() {
        let stacks = "\
   5  Id: 1bad0.1fa70 Suspend: 1 Teb: 000000fd`8c922000 Unfrozen \"D3D Background Thread 0\"
Child-SP          RetAddr               Call Site
000000fd`8e5ff730 00007ffc`c0f3f4a9     msvcp_win!std::time_put<char,std::ostreambuf_iterator<char,std::char_traits<char> > >::_Getcat+0xbbd
000000fd`8e5ff760  00007ffc`c0f3f4b0  msvcp_win!Cnd_wait+0x19  \r
000000fd`8e5ff790 00007ffc`c0f3f4c0   \r
";
        assert_eq!(
            summarise_stacks(stacks),
            "D3D Background Thread 0 (1fa70): \
             msvcp_win!std::time_put<char,std::ostreambuf_iterator<char,std::char_traits<char> > >::_Getcat+0xbbd \
             <- msvcp_win!Cnd_wait+0x19\n"
        );
    }

    #[test]
    fn frames_before_the_first_thread_belong_to_none() {
        let stacks = "000000fd`8c71a660 00007ff7`448c663d     ntdll!NtWaitForSingleObject+0x14\n";
        assert_eq!(summarise_stacks(stacks), "");
    }
}
