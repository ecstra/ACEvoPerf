//! Puts the bench's player into the C++ program PIX exports a capture as.
//! The program is PIX's to write, so each line the player needs is looked
//! for by its shape, and one that is gone is named.

/// The player's own files, written beside the export's.
pub const PLAYER: [(&str, &str); 3] = [
    ("BenchNames.h", include_str!("BenchNames.h")),
    ("BenchPlayer.h", include_str!("BenchPlayer.h")),
    ("BenchPlayer.cpp", include_str!("BenchPlayer.cpp")),
];

/// The lines of the export the player hangs on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spot {
    Header,
    Barrier,
    Opened,
    Closing,
    Constants,
    Present,
    Play,
    Window,
    Reader,
    Sources,
}

/// Each spot with what a search for it by hand would look for.
const SPOTS: [(Spot, &str); 10] = [
    (Spot::Header, "pch.h"),
    (Spot::Barrier, "->ResourceBarrier("),
    (Spot::Opened, "GetCommandList(N)->Reset( in CommandLists"),
    (Spot::Closing, "GetCommandList(N)->Close() in CommandLists"),
    (
        Spot::Constants,
        "SetComputeRoot32BitConstants( of srcData in CommandLists",
    ),
    (Spot::Present, "->Present( in RenderFrameWorker"),
    (Spot::Play, "RenderFrame(); in Win32Application.cpp"),
    (Spot::Window, "ShowWindow( in Win32Application.cpp"),
    (Spot::Reader, "void Read( in ResourceReader.h"),
    (Spot::Sources, "Main.cpp in CMakeLists.txt"),
];

/// The first header of the export, which Direct3D's own need.
const WINDOWS: &str = "#include <windows.h>";

/// PIX marks a buffer the processor writes with this while it captures, and
/// writes the mark into the program, where Direct3D refuses the buffer for it.
const PIX_ALONE: &str = "D3D12_HEAP_FLAG_TOOLS_USE_MANUAL_WRITE_TRACKING";

/// Why an export cannot take the player.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("this PIX writes its program differently, with no {0}, so the player does not fit")]
pub struct Unfit(&'static str);

/// Changes an export's files one after the other.
#[derive(Debug, Default)]
pub struct Injection {
    found: Vec<Spot>,
}

impl Injection {
    /// The file's new text, or nothing where it stays as it is.
    pub fn file(&mut self, name: &str, text: &str) -> Option<String> {
        if name == "pch.h" {
            self.found.push(Spot::Header);
            let ending = if text.contains("\r\n") { "\r\n" } else { "\n" };
            let gap = if text.ends_with('\n') { "" } else { ending };
            // The names have to stand before the export's own headers use them.
            let names = format!("{WINDOWS}{ending}#include \"BenchNames.h\"{ending}");
            let text = text.replacen(&format!("{WINDOWS}{ending}"), &names, 1);
            return Some(format!("{text}{gap}#include \"BenchPlayer.h\"{ending}"));
        }
        let mut new = String::with_capacity(text.len());
        let mut changed = false;
        for line in text.split_inclusive('\n') {
            let body = line.trim_end_matches(['\r', '\n']);
            match self.line(name, body) {
                Some(lines) => {
                    changed = true;
                    for one in lines {
                        new.push_str(&one);
                        new.push_str(line.strip_prefix(body).unwrap_or("\n"));
                    }
                }
                None => new.push_str(line),
            }
        }
        changed.then_some(new)
    }

    /// The lines one line becomes, or nothing where it stays as it is.
    fn line(&mut self, file: &str, line: &str) -> Option<Vec<String>> {
        if line.contains(PIX_ALONE) {
            return Some(vec![line.replace(PIX_ALONE, "D3D12_HEAP_FLAG_NONE")]);
        }
        let (spot, lines) = change(file, line)?;
        self.found.push(spot);
        Some(lines)
    }

    /// Whether every spot was there.
    pub fn finish(self) -> Result<(), Unfit> {
        match SPOTS.iter().find(|(spot, _)| !self.found.contains(spot)) {
            Some(&(_, looked_for)) => Err(Unfit(looked_for)),
            None => Ok(()),
        }
    }
}

/// The spot a line is, and the lines that take its place.
fn change(file: &str, line: &str) -> Option<(Spot, Vec<String>)> {
    let code = line.trim_start();
    let indent = line.strip_suffix(code)?;
    // Direct3D's own helper headers come with the export.
    if file.starts_with("d3dx12") {
        return None;
    }
    if let Some((list, rest)) = code.split_once("->ResourceBarrier(") {
        let through = format!("{indent}Bench::Barriers({list}, {rest}");
        return Some((Spot::Barrier, vec![through]));
    }
    let same = line.to_owned();
    if file.starts_with("CommandLists_") {
        let list = |at: &str| {
            let (id, rest) = at.strip_prefix("GetCommandList(")?.split_once(")->")?;
            Some((format!("GetCommandList({id}).Get()"), rest.to_owned()))
        };
        if let Some((list, rest)) = code.strip_prefix("ThrowIfFailed(").and_then(list) {
            let opened = format!("{indent}Bench::Opened({list});");
            return rest
                .starts_with("Reset(")
                .then(|| (Spot::Opened, vec![same, opened]));
        }
        let (list, rest) = list(code)?;
        if rest.starts_with("SetComputeRoot32BitConstants(") && rest.contains("srcData.data()") {
            let constants = format!("{indent}Bench::Constants(srcData);");
            return Some((Spot::Constants, vec![constants, same]));
        }
        let closing = format!("{indent}Bench::Closing({list});");
        return rest
            .starts_with("Close()")
            .then(|| (Spot::Closing, vec![closing, same]));
    }
    if file.starts_with("RenderFrameWorker_") {
        let (swap_chain, _) = code.split_once("->Present(")?;
        let at_once = format!("{indent}{swap_chain}->Present(0, 0));");
        return Some((Spot::Present, vec![at_once]));
    }
    match (file, code) {
        ("Win32Application.cpp", "RenderFrame();") => {
            Some((Spot::Play, vec![format!("{indent}Bench::Play();")]))
        }
        ("Win32Application.cpp", _) if code.starts_with("ShowWindow(") => Some((
            Spot::Window,
            vec![format!("{indent}ShowWindow(hWnd, SW_HIDE);")],
        )),
        ("ResourceReader.h", _) if code.starts_with("void Read(") => Some((
            Spot::Reader,
            vec![format!("{indent}{TELL}"), format!("{indent}{SEEK}"), same],
        )),
        ("CMakeLists.txt", "Main.cpp") => Some((
            Spot::Sources,
            vec![same, format!("{indent}BenchPlayer.cpp")],
        )),
        _ => None,
    }
}

/// Where the reader stands in the export's file of resources, and a way
/// back there, so the frame can be played again.
const TELL: &str = "long long Tell() { LARGE_INTEGER none{}, at{}; SetFilePointerEx(m_resourcesFile, none, &at, FILE_CURRENT); return at.QuadPart; }";
const SEEK: &str = "void Seek(long long place) { LARGE_INTEGER at{}; at.QuadPart = place; SetFilePointerEx(m_resourcesFile, at, nullptr, FILE_BEGIN); }";

#[cfg(test)]
mod tests {
    use super::*;

    fn changed(name: &str, text: &str) -> String {
        Injection::default().file(name, text).unwrap()
    }

    #[test]
    fn a_barrier_goes_through_the_player_whoever_records_it() {
        for (line, expected) in [
            (
                "        GetCommandList(8)->ResourceBarrier(2, barriers.data());\r\n",
                "        Bench::Barriers(GetCommandList(8), 2, barriers.data());\r\n",
            ),
            (
                "    g_utilityCommandList->ResourceBarrier((UINT)barriers.size(), barriers.data());\n",
                "    Bench::Barriers(g_utilityCommandList, (UINT)barriers.size(), barriers.data());\n",
            ),
        ] {
            for file in [
                "CommandLists_001.cpp",
                "CreateAndInitResources_014.cpp",
                "Helpers.h",
            ] {
                assert_eq!(changed(file, line), expected, "{file}");
            }
        }
    }

    #[test]
    fn each_command_list_is_timed_from_its_reset_to_its_close() {
        let text = "    ThrowIfFailed(GetCommandList(13251)->Reset(GetCommandAllocator(13250).Get(), GetPipelineState(0)));\r\n\
                    \x20   GetCommandList(13251)->Dispatch(1142, 1, 1);\r\n\
                    \x20   GetCommandList(13251)->Close();\r\n";
        assert_eq!(
            changed("CommandLists_000.cpp", text),
            "    ThrowIfFailed(GetCommandList(13251)->Reset(GetCommandAllocator(13250).Get(), GetPipelineState(0)));\r\n\
             \x20   Bench::Opened(GetCommandList(13251).Get());\r\n\
             \x20   GetCommandList(13251)->Dispatch(1142, 1, 1);\r\n\
             \x20   Bench::Closing(GetCommandList(13251).Get());\r\n\
             \x20   GetCommandList(13251)->Close();\r\n"
        );
    }

    #[test]
    fn a_shader_s_constants_pass_the_player_first() {
        let line = "        GetCommandList(8)->SetComputeRoot32BitConstants(0, 54, srcData.data(), 0);\r\n";
        assert_eq!(
            changed("CommandLists_000.cpp", line),
            format!("        Bench::Constants(srcData);\r\n{line}")
        );
        for other in [
            "    GetCommandList(8)->SetComputeRoot32BitConstants(0, 1, &one, 0);\r\n",
            "    GetCommandList(8)->SetGraphicsRoot32BitConstants(0, 54, srcData.data(), 0);\r\n",
        ] {
            assert_eq!(
                Injection::default().file("CommandLists_000.cpp", other),
                None
            );
        }
    }

    #[test]
    fn a_list_outside_the_frame_is_not_timed() {
        let text =
            "    ThrowIfFailed(GetCommandList(5)->Reset(x, y));\n    GetCommandList(5)->Close();\n";
        assert_eq!(Injection::default().file("Helpers.h", text), None);
    }

    #[test]
    fn the_program_plays_the_bench_in_a_window_nobody_sees() {
        let text = "    ShowWindow(hWnd, SW_SHOWDEFAULT);\r\n    }\r\n    RenderFrame();\r\n    DestroyAppResources();\r\n";
        assert_eq!(
            changed("Win32Application.cpp", text),
            "    ShowWindow(hWnd, SW_HIDE);\r\n    }\r\n    Bench::Play();\r\n    DestroyAppResources();\r\n"
        );
    }

    #[test]
    fn the_frame_does_not_wait_for_the_monitor() {
        assert_eq!(
            changed(
                "RenderFrameWorker_000.cpp",
                "        ThrowIfFailed(GetSwapChain(1)->Present(1, 0));\r\n"
            ),
            "        ThrowIfFailed(GetSwapChain(1)->Present(0, 0));\r\n"
        );
    }

    #[test]
    #[expect(
        clippy::manual_assert_eq,
        reason = "an assertion already written stays as it is without the owner's word"
    )]
    fn the_reader_can_go_back_to_the_frame_s_start() {
        let text =
            "    ~ResourceReader();\r\n\r\n    void Read(std::vector<BYTE>& out, DWORD size);\r\n";
        let new = changed("ResourceReader.h", text);
        assert!(new.starts_with("    ~ResourceReader();\r\n\r\n    long long Tell()"));
        assert!(new.contains("    void Seek(long long place)"));
        assert!(new.ends_with("    void Read(std::vector<BYTE>& out, DWORD size);\r\n"));
        assert!(new.lines().count() == text.lines().count() + 2);
    }

    #[test]
    fn the_player_is_built_and_known_everywhere() {
        assert_eq!(
            changed(
                "CMakeLists.txt",
                "PRIVATE\r\n    Main.cpp\r\n    pch.cpp\r\n"
            ),
            "PRIVATE\r\n    Main.cpp\r\n    BenchPlayer.cpp\r\n    pch.cpp\r\n"
        );
        assert_eq!(
            changed("pch.h", "#pragma once\r\n#endif\r\n"),
            "#pragma once\r\n#endif\r\n#include \"BenchPlayer.h\"\r\n"
        );
        assert_eq!(
            changed("pch.h", "#pragma once\n#endif"),
            "#pragma once\n#endif\n#include \"BenchPlayer.h\"\n"
        );
    }

    #[test]
    fn newer_names_of_direct3d_come_before_the_headers_that_use_them() {
        for ending in ["\n", "\r\n"] {
            let lines = [
                "#define NOMINMAX",
                "#include <windows.h>",
                "#include \"d3dx12.h\"",
                "",
            ];
            let new = changed("pch.h", &lines.join(ending));
            assert_eq!(
                new.lines().collect::<Vec<_>>(),
                [
                    "#define NOMINMAX",
                    "#include <windows.h>",
                    "#include \"BenchNames.h\"",
                    "#include \"d3dx12.h\"",
                    "#include \"BenchPlayer.h\"",
                ]
            );
        }
    }

    #[test]
    fn a_buffer_marked_for_pix_alone_loses_the_mark() {
        let line = |flags: &str| {
            format!("    CreateAndTrackCommittedResource(14159, D3D12HeapFlags({flags}), x);\r\n")
        };
        for (flags, expected) in [
            (
                "D3D12_HEAP_FLAG_TOOLS_USE_MANUAL_WRITE_TRACKING",
                "D3D12_HEAP_FLAG_NONE",
            ),
            (
                "D3D12_HEAP_FLAG_SHARED | D3D12_HEAP_FLAG_TOOLS_USE_MANUAL_WRITE_TRACKING",
                "D3D12_HEAP_FLAG_SHARED | D3D12_HEAP_FLAG_NONE",
            ),
        ] {
            assert_eq!(
                changed("CreateAndInitResources_014.cpp", &line(flags)),
                line(expected)
            );
        }
    }

    #[test]
    fn files_without_a_spot_stay_as_they_are() {
        for (name, text) in [
            ("d3dx12_core.h", "list->ResourceBarrier(1, &barrier);\n"),
            ("FrameResources.cpp", "void CreateAppResources()\n{\n}\n"),
            ("Main.cpp", "    RenderFrame();\n"),
        ] {
            assert_eq!(Injection::default().file(name, text), None, "{name}");
        }
    }

    /// One small file for each spot.
    const EXPORT: [(&str, &str); 7] = [
        ("pch.h", "#pragma once\n"),
        (
            "CommandLists_000.cpp",
            "    ThrowIfFailed(GetCommandList(5)->Reset(a, b));\n    GetCommandList(5)->SetComputeRoot32BitConstants(0, 1, srcData.data(), 0);\n    GetCommandList(5)->Close();\n",
        ),
        ("Helpers.h", "    list->ResourceBarrier(1, &barrier);\n"),
        ("RenderFrameWorker_000.cpp", "    x->Present(1, 0);\n"),
        (
            "Win32Application.cpp",
            "    ShowWindow(hWnd, SW_SHOWDEFAULT);\n    RenderFrame();\n",
        ),
        ("ResourceReader.h", "    void Read(int);\n"),
        ("CMakeLists.txt", "    Main.cpp\n"),
    ];

    #[test]
    fn an_export_with_every_spot_fits() {
        let mut injection = Injection::default();
        for (name, text) in EXPORT {
            assert!(injection.file(name, text).is_some(), "{name}");
        }
        assert_eq!(injection.finish(), Ok(()));
    }

    #[test]
    fn a_spot_that_is_gone_is_named() {
        for (gone, spot) in [
            ("pch.h", "pch.h"),
            (
                "CommandLists_000.cpp",
                "GetCommandList(N)->Reset( in CommandLists",
            ),
            ("Helpers.h", "->ResourceBarrier("),
            (
                "RenderFrameWorker_000.cpp",
                "->Present( in RenderFrameWorker",
            ),
            (
                "Win32Application.cpp",
                "RenderFrame(); in Win32Application.cpp",
            ),
            ("ResourceReader.h", "void Read( in ResourceReader.h"),
            ("CMakeLists.txt", "Main.cpp in CMakeLists.txt"),
        ] {
            let mut injection = Injection::default();
            for (name, text) in EXPORT.iter().filter(|(name, _)| *name != gone) {
                injection.file(name, text);
            }
            assert_eq!(injection.finish(), Err(Unfit(spot)));
        }
        let mut injection = Injection::default();
        for (name, text) in EXPORT {
            injection.file(name, &text.replace("->Close()", "->End()"));
        }
        assert_eq!(
            injection.finish(),
            Err(Unfit("GetCommandList(N)->Close() in CommandLists"))
        );
        let mut injection = Injection::default();
        for (name, text) in EXPORT {
            injection.file(name, &text.replace("ShowWindow", "Show"));
        }
        assert_eq!(
            injection.finish(),
            Err(Unfit("ShowWindow( in Win32Application.cpp"))
        );
    }
}
