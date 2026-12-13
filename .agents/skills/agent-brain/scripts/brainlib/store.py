"""Finding the brain, reading what is in it, and naming what goes in next.

Every command starts here. Ids come from the files themselves, so the
next one is the highest that exists plus one. A gap left by a file that
moved or was deleted stays a gap, because the id it held is written into
commits, ledgers and links that nobody can rewrite.
"""

import os
import re
from dataclasses import dataclass, replace
from pathlib import Path, PurePosixPath, PureWindowsPath
from typing import Callable, Iterable, Optional

from . import frontmatter, schema

# The exit codes past 0, kept here once so the command line and the
# gates, which the command line imports, return the same names. 1 is a
# refusal or a red gate, 2 a run that left findings.
REFUSED = 1
FINDINGS_REMAIN = 2

# what the store notes for a folder it could not list, beside the files it could not read
UNLISTED = "cannot be listed"

# the hosts Windows serves a WSL distro's files under, casefolded
WSL_HOSTS = ("wsl.localhost", "wsl$")
# the long spelling of a local drive or volume, \\?\C: or \\?\Volume{...}, the one device path that reaches no other host
LOCAL_DEVICE = re.compile(r"\\\\[?.]\\(?:[A-Za-z]:|Volume\{[^}\\]*\})(?:\\|$)", re.IGNORECASE)
WINDOWS = os.name == "nt"

# where WSL mounts each Windows drive, one folder per letter
WSL_DRIVES = PurePosixPath("/mnt")


class StoreError(Exception):
    """The brain is missing, or something in it cannot be read."""


class Ambiguous(StoreError):
    """A key that names more than one file, with the paths to choose from in the message."""


@dataclass
class Entry:
    """One file in the brain, with its frontmatter already parsed."""

    path: Path
    root: Path
    kind: schema.Kind
    document: frontmatter.Document

    @property
    def relative(self) -> str:
        return self.path.relative_to(self.root).as_posix()

    @property
    def name(self) -> str:
        return self.document.get("name") or self.path.stem

    @property
    def identifier(self) -> Optional[str]:
        match = schema.FILENAME_WITH_ID.match(self.path.name)
        if match is None:
            return None

        return f"{match.group(1)}-{match.group(2)}"

    @property
    def slug(self) -> str:
        """The filename with its id taken off, which is what a title becomes."""
        match = schema.FILENAME_WITH_ID.match(self.path.name)
        if match is not None:
            return match.group(3)

        if self.kind.name == "review":
            return self.path.parent.name

        return self.path.stem

    @property
    def number(self) -> Optional[int]:
        match = schema.FILENAME_WITH_ID.match(self.path.name)
        if match is None:
            return None

        return int(match.group(2))

    def field(
        self,
        key: str,
    ) -> Optional[str]:
        return self.document.get(key)


@dataclass
class Brain:
    """The `.agents/` directory and everything filed inside it.

    Each folder is scanned once per command and the result kept, since a
    doctor run asks about the same files hundreds of times. Anything that
    writes calls `refresh` so the next question reads what is on disk.
    """

    root: Path

    def __post_init__(self) -> None:
        self.loaded: dict[str, list[Entry]] = {}
        self.unreadable: dict[Path, str] = {}
        self.keyed: Optional[dict[str, list[Entry]]] = None
        self.kit_read: Optional[list[tuple[Path, frontmatter.Document]]] = None

    def refresh(self) -> None:
        self.loaded = {}
        self.unreadable = {}
        self.keyed = None
        self.kit_read = None

    def folder(
        self,
        kind: schema.Kind,
    ) -> Path:
        return self.root / kind.folder

    def entries(
        self,
        kind: Optional[schema.Kind] = None,
    ) -> list[Entry]:
        kinds = [kind] if kind is not None else list(schema.KINDS.values())
        found: list[Entry] = []

        for one in kinds:
            found.extend(self.entries_of(one))

        return found

    def entries_of(
        self,
        kind: schema.Kind,
    ) -> list[Entry]:
        if kind.name not in self.loaded:
            self.loaded[kind.name] = self.scan(kind)

        return list(self.loaded[kind.name])

    def scan(
        self,
        kind: schema.Kind,
    ) -> list[Entry]:
        """Read one folder. A file that cannot be read or parsed is noted, not fatal, and so is a folder that cannot be listed."""
        folder = self.folder(kind)
        if not folder.is_dir():
            return []

        found: list[Entry] = []

        for path in self.markdown_under(folder):
            if hidden(path.relative_to(folder)) or path.name == schema.INDEX:
                continue

            if kind.name == "review" and (path.name != schema.LEDGER or path.parent.parent != folder):
                continue

            try:
                found.append(self.read(path=path, kind=kind))
            except StoreError as error:
                self.unreadable[path] = str(error)

        return found

    def markdown_under(
        self,
        folder: Path,
    ) -> list[Path]:
        """Every path named like a markdown file under the folder, sorted, with a folder the walk could not list noted as unreadable rather than skipped without a word.

        A folder named like a file is listed too, so the read notes it
        the way it always has, and the suffix is `.md` in lower case on
        every system, so one brain reads the same on a Mac and a PC and
        the store and the doctor's own walk name the same files. A
        dotted folder is never entered, since the brain never lists
        what is under one, and a folder gone between the listing and
        the descent, a scratch folder another write just removed, is
        nothing to note.
        """
        trouble: list[OSError] = []

        def note(
            error: OSError,
        ) -> None:
            if not isinstance(error, FileNotFoundError):
                trouble.append(error)

        paths: list[Path] = []
        for root, folders, names in os.walk(folder, onerror=note):
            folders[:] = [name for name in folders if not schema.is_hidden(name)]
            paths += [Path(root) / name for name in folders + names if name.endswith(".md")]

        for error in trouble:
            self.unreadable[Path(error.filename)] = UNLISTED

        return in_order(paths)

    def read(
        self,
        path: Path,
        kind: schema.Kind,
    ) -> Entry:
        try:
            document = frontmatter.read(str(path))
        except frontmatter.FrontmatterError as error:
            raise StoreError(f"{near(str(path))}: {error}") from error

        return Entry(
            path=path,
            root=self.root,
            kind=kind,
            document=document,
        )

    def known(self) -> set[Path]:
        """Every path the store lists, the entries and the files it could not read."""
        listed = {entry.path for entry in self.entries()}

        return listed | set(self.unreadable)

    def kit_files(self) -> list[Path]:
        """Agent Setup's own files that exist here, the rulebook excepted."""
        candidates = [self.root / name for name in schema.KIT_FILES if name not in schema.NO_FRONTMATTER]
        candidates += [self.root / folder / schema.INDEX for folder in schema.INDEXED_FOLDERS]

        return [path for path in candidates if readable_file(path)]

    def next_number(
        self,
        kind: schema.Kind,
    ) -> int:
        if not kind.has_ids:
            raise StoreError(f"{kind.name} files carry no id")

        numbers = [entry.number for entry in self.entries_of(kind)]
        numbers += [number_in(filename=path.name, kind=kind) for path in self.unreadable if self.folder(kind) in path.parents]
        # every file under the folder holds the id in its name, one whose suffix the store reads as no entry, `.MD` for one, among them
        for _, folders, names in os.walk(self.folder(kind)):
            folders[:] = [name for name in folders if not schema.is_hidden(name)]
            numbers += [number_in(filename=name, kind=kind) for name in names]
        taken = [number for number in numbers if number is not None]
        if not taken:
            return 1

        return max(taken) + 1

    def next_id(
        self,
        kind: schema.Kind,
    ) -> str:
        return schema.format_id(
            prefix=kind.id_prefix,
            number=self.next_number(kind),
        )

    def find(
        self,
        key: str,
    ) -> Optional[Entry]:
        """Resolve a key to one entry, or to nothing when no file answers to it.

        A key is an id, a name, or a path to the file, looked up as
        `key_path` reads it, so a path into another project's brain is
        found nowhere.

        A key that fits more than one file, a stem two kinds share or
        the ledger.md every review is, is refused with the paths named,
        rather than answered with whichever came first.
        """
        path: Optional[str] = self.key_path(key=key)
        if path is None:
            return None

        found = self.by_key().get(
            path,
            [],
        )
        if len(found) > 1:
            paths = ", ".join(entry.relative for entry in found)
            raise Ambiguous(f"'{key}' names {len(found)} files, use the path: {paths}")

        return found[0] if found else None

    def key_path(
        self,
        key: str,
    ) -> Optional[str]:
        """The key as `find` looks it up, or None when it is a path into another project's brain.

        The one reading of a key's path, so a caller that asks where a
        key points reads it the way the lookup does. A path may be
        written with slashes or backslashes, and may start in the brain,
        in the project's folder, at the top of the git repository, at
        the root of the disk or at ~. Its backslashes become slashes,
        and everything up to the last brain folder in it is dropped once
        what stood in front of that folder is known to lead to this
        project. A key with no brain folder in it, an id, a name or a
        path from the brain, comes back with its backslashes turned and
        nothing else.
        """
        # a folder's path may end in a slash, a review's among them, which names the same folder
        parts: list[str] = (
            key.replace(
                "\\",
                "/",
            )
            .rstrip("/")
            .split(sep="/")
        )
        brain_folders: list[int] = [index for index, part in enumerate(parts[:-1]) if part == self.root.name]
        if not brain_folders:
            return "/".join(parts)

        brain_folder: int = brain_folders[-1]
        in_front: str = "".join(f"{part}/" for part in parts[:brain_folder])
        if in_front and not self.is_this_project(folder=in_front):
            return None

        return "/".join(parts[brain_folder + 1 :])

    def is_this_project(
        self,
        folder: str,
    ) -> bool:
        """Whether the folder a path names in front of a brain folder is this brain's project.

        A leading ~ is the home folder. It is this project when it is the
        same folder on disk, given absolute or read from the current
        folder. A path that is not absolute here is also taken when its
        folders are the last ones of the project's own path, which is
        how git prints a path from a top above the project.

        A Windows path, with a drive letter or a share in front, on a
        system that does not read it as one, names a folder inside WSL
        as `wsl_parts` reads it. When that folder is on disk it is this
        project when it is the same folder, so a drive mount that opens
        folders in any case is asked rather than second guessed. When it
        is not, it is this project only when it spells the project's
        whole path exactly. Outside WSL it is never a folder here, and on
        Windows a folder on a WSL share is read only where a WSL distro is
        installed.
        """
        project: Path = self.root.parent
        expanded: str = os.path.expanduser(folder)
        # a folder whose read would start WSL is never read, and is not this project, since a project there would have WSL installed
        if starts_wsl(expanded):
            return False

        # Windows sends the user's credentials to the host of a share it reads, which a cloned brain file could name, so only the spelling of one can say
        if WINDOWS and on_network_share(expanded):
            return PureWindowsPath(expanded) == PureWindowsPath(project) or PurePosixPath(expanded) == PurePosixPath(project.as_posix())

        try:
            # positional, since Python 3.15 takes samefile's arguments by position only
            same_folder: bool = os.path.samefile(
                Path.cwd() / expanded,
                project,
            )
        except (OSError, ValueError):
            # a folder that is not on disk, or cannot be read, is not this project
            same_folder = False

        if same_folder:
            return True

        windows = PureWindowsPath(expanded)
        # POSIX reads a share, //wsl.localhost/Ubuntu/..., as absolute, so a Windows path is settled before the refusal below
        if windows.drive and windows.root and not Path(expanded).drive:
            inside_wsl: Optional[tuple[str, ...]] = wsl_parts(windows)
            if inside_wsl is None:
                return False

            try:
                # positional, since Python 3.15 takes samefile's arguments by position only
                return os.path.samefile(
                    Path(*inside_wsl),
                    project,
                )
            except (OSError, ValueError):
                # the folder is not on disk, or cannot be read, so only its spelling can say
                return inside_wsl == project.parts

        if Path(expanded).is_absolute():
            return False

        folders: tuple[str, ...] = PurePosixPath(expanded).parts

        return folders == project.parts[-len(folders) :]

    def by_key(self) -> dict[str, list[Entry]]:
        """Every entry under each key it answers to, built once per scan.

        A link check asks `find` once per link, so the answer is a
        lookup rather than a walk of every entry each time.
        """
        if self.keyed is None:
            keyed: dict[str, list[Entry]] = {}
            for entry in self.entries():
                # `key_path` turns a key's backslashes to slashes, so on Windows only this spelling of the path can match it
                with_slashes: str = entry.path.relative_to(entry.root).as_posix()
                keys = {entry.identifier, entry.name, entry.relative, with_slashes, entry.path.stem} - {None}
                # a review's file is its folder's ledger, so the folder's name and path answer for it as a plan's stem does
                if entry.kind.name == "review":
                    keys.add(entry.path.parent.name)
                    keys.add(entry.path.parent.relative_to(entry.root).as_posix())

                for key in keys:
                    keyed.setdefault(key, []).append(entry)
            self.keyed = keyed

        return self.keyed

    def kit_documents(self) -> list[tuple[Path, frontmatter.Document]]:
        """Agent Setup's own files that carry a header the tool reads, read once per scan.

        Each caller gets its own copy of every document, so a change one
        makes in memory never shows up in another's read.
        """
        if self.kit_read is None:
            found: list[tuple[Path, frontmatter.Document]] = []
            for path in self.kit_files():
                try:
                    found.append((path, frontmatter.read(str(path))))
                except frontmatter.FrontmatterError:
                    continue
            self.kit_read = found

        return [(path, replace(document, lines=list(document.lines))) for path, document in self.kit_read]

    def with_slug(
        self,
        kind: schema.Kind,
        slug: str,
    ) -> Optional[Entry]:
        """The entry already filed under this title, whatever id it carries."""
        for entry in self.entries_of(kind):
            if entry.slug == slug:
                return entry

        return None

    def path_for(
        self,
        kind: schema.Kind,
        title: str,
        category: str = "",
    ) -> Path:
        slug = schema.slugify(title)
        if not slug:
            raise StoreError(f"'{title}' leaves nothing to name a file with")

        folder = self.folder(kind)
        if category:
            folder = folder / category_folder(category)

        if kind.name == "review":
            return folder / slug / schema.LEDGER

        if kind.has_ids:
            return folder / f"{self.next_id(kind)}-{slug}.md"

        return folder / f"{slug}.md"


def wsl_installed() -> bool:
    """Whether this Windows machine has a WSL distro registered, read from the registry, which starts nothing, and never elsewhere."""
    if not WINDOWS:
        return False

    # the module is Windows' alone, so it is imported here rather than at the top
    import winreg

    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, "Software\\Microsoft\\Windows\\CurrentVersion\\Lxss") as key:
            return winreg.QueryInfoKey(key)[0] > 0
    except OSError:
        return False


def starts_wsl(
    path: str,
) -> bool:
    """Whether reading the path would start WSL, which Windows does for a path on a WSL share and, with no distro installed, answers by offering to install it."""
    return WINDOWS and on_wsl_share(path) and not wsl_installed()


def on_wsl_share(
    path: str,
) -> bool:
    """Whether a path lies on a WSL share, \\\\wsl.localhost\\<distro> or \\\\wsl$\\<distro>, by its spelling alone, in any case and with either slash, the long \\\\?\\UNC\\ and \\\\.\\UNC\\ spellings among them."""
    drive: str = plain_unc(PureWindowsPath(path)).drive
    if not drive.startswith("\\\\"):
        return False

    host, _, _ = drive[2:].partition("\\")

    return host.casefold() in WSL_HOSTS


def on_network_share(
    path: str,
) -> bool:
    """Whether reading a path may reach a share of another host, by its spelling alone, the long \\\\?\\UNC\\ and \\\\.\\UNC\\ spellings among them.

    A WSL share is this machine's. A device path, \\\\?\\ or \\\\.\\, is
    this machine's only as the long spelling of a drive or a volume,
    since \\\\?\\GLOBALROOT\\Device\\Mup\\ and the like reach a share
    through the redirector. The spelling is read whole rather than its
    drive, since a Python before 3.12 reads a device path's drive
    otherwise.
    """
    spelled: str = str(plain_unc(PureWindowsPath(path)))
    if not spelled.startswith("\\\\"):
        return False

    # Windows folds a .. away before it reads the path, so one that climbs out of a drive or a share may land on another host
    if ".." in spelled.split("\\"):
        return True

    host, _, _ = spelled[2:].partition("\\")
    if host in ("?", "."):
        return LOCAL_DEVICE.match(spelled) is None

    return host.casefold() not in WSL_HOSTS


def plain_unc(
    windows: PureWindowsPath,
) -> PureWindowsPath:
    """A share given in the long \\\\?\\UNC\\ or \\\\.\\UNC\\ spelling, written the plain \\\\host\\share way, and any other path as it came.

    The whole path is rewritten rather than its drive read, since a
    Python before 3.12 takes `\\\\?\\UNC` itself for the drive.
    """
    spelled: str = str(windows)
    if spelled[:8].casefold() not in ("\\\\?\\unc\\", "\\\\.\\unc\\"):
        return windows

    return PureWindowsPath("\\\\" + spelled[8:])


def wsl_parts(
    windows: PureWindowsPath,
) -> Optional[tuple[str, ...]]:
    """The folders a Windows path names inside the WSL distro the tool runs in, or None when it names none.

    The distro is the one WSL_DISTRO_NAME names, and outside WSL the
    variable is unset, so no Windows path names a folder there. A drive
    letter path is that letter's folder under /mnt, the letter lowered.
    A share is the distro's root only when its host is wsl.localhost or
    wsl$ and the share is the distro, both in any case.
    """
    distro: str = os.environ.get(
        "WSL_DISTRO_NAME",
        "",
    )
    if distro == "":
        return None

    windows = plain_unc(windows)
    below_drive: tuple[str, ...] = windows.parts[1:]
    if not windows.drive.startswith("\\\\"):
        return (*WSL_DRIVES.parts, windows.drive[0].lower(), *below_drive)

    host, _, share = windows.drive[2:].partition("\\")
    if host.casefold() not in WSL_HOSTS or share.casefold() != distro.casefold():
        return None

    return ("/", *below_drive)


def hidden(
    relative: Path,
) -> bool:
    """Whether any part of the path starts with a dot, per schema.is_hidden."""
    return schema.is_hidden("/".join(relative.parts))


def in_order(
    paths: Iterable[Path],
) -> list[Path]:
    """The paths sorted part by part and case by case, the order POSIX gives them, since a Windows path sorts with its case folded and would put `bugs/` ahead of `INDEX.md` there alone.

    A file named with an id goes by the id's number, since an id runs
    past three digits and TODO-1000 follows TODO-999, never TODO-100.
    Every other name keeps its place by its text.
    """
    return sorted(paths, key=lambda path: tuple(by_number(part) for part in path.parts))


def by_number(
    name: str,
) -> tuple[str, int, str]:
    """A name's place in a listing, an id's prefix and number for a file named with one, and the name alone, numbered -1, for any other."""
    match = schema.FILENAME_WITH_ID.match(name)
    if match is None:
        return (name, -1, "")

    return (f"{match.group(1)}-", int(match.group(2)), name)


def number_in(
    filename: str,
    kind: schema.Kind,
) -> Optional[int]:
    """The id number a filename of this kind carries, readable or not.

    An id is taken the moment a file holds it in its name, so a file the
    store could not read, or one whose `.md` is in another case, still
    keeps its number out of circulation.
    """
    if filename[-3:].casefold() == ".md":
        filename = filename[:-3] + ".md"

    match = schema.FILENAME_WITH_ID.match(filename)
    if match is None or match.group(1) != kind.id_prefix:
        return None

    return int(match.group(2))


def quietly(
    question: Callable[[], bool],
) -> bool:
    """A path question such as `path.is_file`, answered False instead of raised.

    On the 3.9 floor `is_file`, `is_dir`, `is_symlink` and `exists` raise
    when the folder above cannot be searched, where newer interpreters
    answer False. Every gate above a read or a decision asks here, so
    both floors degrade the same way.
    """
    try:
        return question()
    except OSError:
        return False


def readable_file(
    path: Path,
) -> bool:
    """True when `path` is a file the process can see."""
    return quietly(path.is_file)


def same_bytes(
    one: Path,
    other: Path,
) -> bool:
    """Whether the two files hold exactly the same bytes, false when either cannot be read.

    The one answer to "is this file Agent Setup's copy", asked by doctor of
    a skill folder and by the upgrade of a file it would replace.
    """
    try:
        return one.read_bytes() == other.read_bytes()
    except OSError:
        return False


def stamp_text(
    path: Path,
) -> str:
    """A version stamp's text, trimmed, a byte order mark dropped, the one reading every user of a stamp goes through.

    Raises OSError when the file cannot be read and UnicodeDecodeError
    when it is not UTF-8, for each caller to turn into its own answer.
    """
    return path.read_text(encoding="utf-8-sig").strip()


def stamp_of(
    brain: Path,
) -> Optional[tuple[int, ...]]:
    """The Agent Setup release the brain is stamped with, as numbers, or None when the stamp is missing or not a version."""
    stamp = brain / schema.VERSION_FILE
    if not readable_file(stamp):
        return None

    try:
        return schema.as_tuple(stamp_text(stamp))
    except (OSError, UnicodeDecodeError, ValueError):
        return None


def kit_skills_shipped(
    brain: Path,
) -> list[str]:
    """Agent Setup's skills a brain should carry by its stamp, those the stamped release shipped, with no stamp to read taken as the oldest release."""
    stamped = stamp_of(brain) or schema.as_tuple(schema.NO_VERSION)

    return [skill.name for skill in schema.KIT_SKILLS if schema.ships(skill=skill, stamp=stamped)]


def skill_folders(
    brain: Path,
) -> list[str]:
    """The folders under skills/ that carry a SKILL.md and a slug for a name, in name order.

    Claude Code loads a skill only under a slug, lowercase words joined
    by hyphens, so a folder named otherwise, a dotted scratch folder
    included, is nobody's skill and never gets a link or a spine line.
    Raises OSError when the folder is there but cannot be listed, so a
    caller that checks the skills can say so rather than see none.
    """
    folder = brain / schema.SKILLS
    if not quietly(folder.is_dir):
        return []

    return sorted(path.name for path in folder.iterdir() if schema.is_slug(path.name) and readable_file(path / schema.SKILL_FILE))


def project_skills(
    brain: Path,
    shipped: list[str],
) -> list[str]:
    """The skill folders the project keeps beside Agent Setup's shipped ones, in name order.

    The one split of skills/ into Agent Setup's and the project's, read by
    doctor for the stubs and by the spine for its lines, so the two
    never disagree. Raises OSError when the folder cannot be listed,
    the way `skill_folders` does.
    """
    return [name for name in skill_folders(brain) if name not in shipped]


def category_folder(
    category: str,
) -> Path:
    """The folder a category names, one or more slugs deep, never outside the kind's folder."""
    parts = category.split("/")
    if not all(schema.is_slug(part) for part in parts):
        raise StoreError(f"'{category}' is not a category, which is one or more slugs such as systems/auth")

    return Path(*parts)


def explain(
    error: BaseException,
) -> str:
    """The error as one plain line, an OS error without the machine's path.

    An OS error over two paths, a rename's or a link's, names both, the
    first to the second, since the one in the way may be either, a
    folder standing at the second or a first that is gone. A KeyError
    prints its key in quotes, which is the key that was looked up and
    not found, so it reads as that.
    """
    if isinstance(error, OSError) and error.filename:
        reason = error.strerror or type(error).__name__
        paths: str = near(os.fsdecode(error.filename))
        if error.filename2:
            paths += f" to {near(os.fsdecode(error.filename2))}"

        return f"{reason}: {paths}"

    if isinstance(error, KeyError):
        key = error.args[0] if error.args else "a key"

        return f"{key} is missing"

    return str(error)


# The folders a message may name a path from, so it reads the same on
# every machine: the brain and the three agents' own folders.
NEAR_ROOTS = (".agents", ".claude", ".codex", ".gemini")


def near(
    path: str,
) -> str:
    """A path from the brain or an agent folder down, or just the filename elsewhere.

    The last such folder on the path wins, since a checkout can itself
    live under a folder named .claude, as Claude Code's own projects do.
    """
    parts = Path(path).parts
    positions = [position for position, part in enumerate(parts) if part in NEAR_ROOTS]
    if positions:
        return Path(*parts[positions[-1] :]).as_posix()

    return Path(path).name


def find_brain(
    start: Optional[Path] = None,
) -> Brain:
    """Walk up from `start`, or the folder the shell stands in, until the `.agents/` directory turns up.

    The walk goes up the path as written first, so a `.agents` that is a
    link to a folder elsewhere is found from inside it and stays the
    project's own, its folder above resolved. A start no brain sits
    above as written is walked again resolved.
    """
    try:
        written = Path(os.path.abspath(start or logical_cwd()))
        here = written.resolve()
    except (OSError, RuntimeError, ValueError) as error:
        raise StoreError(f"the working directory cannot be resolved: {error}") from error

    for candidate in [written, *written.parents]:
        for brain in (candidate, candidate / ".agents"):
            if brain.name == ".agents" and readable_file(brain / "INDEX.md"):
                try:
                    project = brain.parent.resolve()
                except (OSError, RuntimeError, ValueError):
                    project = brain.parent
                return Brain(root=project / ".agents")

    for candidate in [here, *here.parents]:
        if candidate.name == ".agents" and readable_file(candidate / "INDEX.md"):
            return Brain(root=candidate)

        inside = candidate / ".agents"
        if readable_file(inside / "INDEX.md"):
            return Brain(root=inside)

    raise StoreError(
        "no .agents/ directory here or above, so there is no brain to work on",
    )


# the control characters a terminal acts on, C0 but the tab and the line feed, DEL and C1, which a cloned repository can put in a file's name or a header
CONTROLS = re.compile(r"[\x00-\x08\x0b-\x1f\x7f-\x9f]")


def shown(
    text: str,
) -> str:
    """The text with each control character a terminal would act on spelled as \\xNN, so a line the tool prints quotes a brain file's text and never runs it."""
    return CONTROLS.sub(lambda match: f"\\x{ord(match.group()):02x}", text)


def counted(
    number: int,
    noun: str,
) -> str:
    """The number with its noun, one finding and two findings."""
    return f"{number} {noun}" if number == 1 else f"{number} {noun}s"


def logical_cwd() -> Path:
    """The folder the shell stands in as the shell names it, PWD where that is this process's own folder, so a folder reached through a link keeps the link's spelling, which the system's own answer has followed."""
    here = Path.cwd()
    named = os.environ.get("PWD")
    if named and os.path.isabs(named) and same_file(one=Path(named), other=here):
        return Path(named)

    return here


def below(
    path: Path,
    root: Path,
) -> Optional[Path]:
    """The path relative to the root, where the path or a folder above it is the root folder itself, else None.

    The root is matched lexically first, then by the disk's identity, so
    another spelling of its case on a disk that folds case, or a link
    that leads to it, still lies within it. Each folder on the way up is
    only stat'ed, never listed.
    """
    try:
        inside = path.relative_to(root)
    except ValueError:
        inside = None

    if inside is None:
        try:
            wanted = os.stat(root)
        except (OSError, ValueError):
            return None

        for ancestor in [path, *path.parents]:
            try:
                if os.path.samestat(os.stat(ancestor), wanted):
                    inside = path.relative_to(ancestor)
                    break
            except (OSError, ValueError):
                continue

    return inside


def as_on_disk(
    path: Path,
    root: Path,
) -> Path:
    """The path below the root with each part that names an entry there spelled as its folder lists it.

    On a disk that folds case, `.AGENTS` and `.agents` open one folder,
    so two spellings of one file compare equal as text once both are
    spelled this way. A part is respelled only where the folder holds no
    entry of that exact name and the two names open the same file, so a
    disk that keeps case apart, where another case is another file, and
    a part that names nothing yet keep the spelling they were given. The
    root is kept as given, so no folder above it is listed.
    """
    spelled = root
    for part in path.relative_to(root).parts:
        candidate = spelled / part
        if part not in (".", "..") and os.path.lexists(candidate):
            try:
                entries = os.listdir(spelled)
            except OSError:
                entries = []
            if part not in entries:
                for entry in entries:
                    if entry.casefold() == part.casefold() and same_file(one=candidate, other=spelled / entry):
                        candidate = spelled / entry
                        break

        spelled = candidate

    return spelled


def same_file(
    one: Path,
    other: Path,
) -> bool:
    """Whether the two paths open one file, and no where either cannot be asked."""
    try:
        return os.path.samefile(one, other)
    except (OSError, ValueError):
        return False
