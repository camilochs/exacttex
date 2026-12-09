//! Command-line front end for the ExactTeX compiler.
//!
//! Every host assumption lives here: filesystem paths, the current directory,
//! and process exit codes. `xtex-core` has none of them, which is what lets
//! the same core compile to WebAssembly.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, ExitCode};

use xtex_core::bibliography::Bibliography;
use xtex_core::check::{Diagnostic, Severity, check_documents, to_json};
use xtex_core::diagnostics::map_emitted_diagnostic;
use xtex_core::document::Node;
use xtex_core::io::{IoError, OutputSink, SourceLoader};
use xtex_core::review::{
    Resolution, parse_sidecar, prune_sidecar, resolve, resolve_sidecar, validate,
};
use xtex_core::scanner::EntryToken;
use xtex_core::source::{SourceId, Sources};
use xtex_core::sourcemap::emit_with_map;
use xtex_core::symbols::{EntityClass, PrefixMap, SymbolTable};
use xtex_core::{RevisionView, emit_view, parse};

/// Largest source the CLI will read, in bytes.
///
/// A bound rather than a judgement: a runaway input should be refused with a
/// diagnostic rather than exhaust memory.
const MAX_SOURCE_BYTES: u64 = 64 * 1024 * 1024;

/// Reads sources from the filesystem, relative to a project root.
struct FileSystem {
    root: PathBuf,
}

impl FileSystem {
    fn resolve(&self, name: &str, base: Option<&str>) -> PathBuf {
        match base.and_then(|b| Path::new(b).parent().map(Path::to_path_buf)) {
            Some(dir) => self.root.join(dir).join(name),
            None => self.root.join(name),
        }
    }

    /// The name the core sees for `name` loaded beside `base`. It stays
    /// root-relative so that a diagnostic never leaks an absolute host path.
    fn logical(name: &str, base: Option<&str>) -> String {
        base.and_then(|b| Path::new(b).parent().map(|d| d.join(name)))
            .unwrap_or_else(|| PathBuf::from(name))
            .to_string_lossy()
            .into_owned()
    }
}

impl SourceLoader for FileSystem {
    fn load(
        &self,
        name: &str,
        relative_to: Option<SourceId>,
        sources: &mut Sources,
    ) -> Result<SourceId, IoError> {
        let base = relative_to.and_then(|id| sources.get(id).map(|s| s.name().to_owned()));
        let path = self.resolve(name, base.as_deref());

        let metadata = fs::metadata(&path).map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => IoError::NotFound {
                name: path.display().to_string(),
            },
            _ => IoError::Unreadable {
                name: path.display().to_string(),
                detail: e.to_string(),
            },
        })?;
        if metadata.len() > MAX_SOURCE_BYTES {
            return Err(IoError::TooLarge {
                name: path.display().to_string(),
                len: usize::try_from(metadata.len()).unwrap_or(usize::MAX),
            });
        }

        let bytes = fs::read(&path).map_err(|e| IoError::Unreadable {
            name: path.display().to_string(),
            detail: e.to_string(),
        })?;

        Ok(sources.add(Self::logical(name, base.as_deref()), bytes))
    }

    fn canonical(&self, name: &str) -> String {
        fs::canonicalize(name).map_or_else(|_| name.to_owned(), |p| p.display().to_string())
    }

    fn read_aux(&self, beside: &str, name: &str) -> Option<Vec<u8>> {
        let base = Path::new(beside).parent().unwrap_or_else(|| Path::new("."));
        fs::read(self.root.join(base).join(name)).ok()
    }

    fn file_exists(&self, relative_to: &str, name: &str) -> bool {
        let base = Path::new(relative_to)
            .parent()
            .unwrap_or_else(|| Path::new("."));
        self.root.join(base).join(name).is_file()
    }
}

/// The filesystem with one file replaced by the bytes a decision would leave
/// in it, so that the state after a decision is checked before anything is
/// written (#301).
struct Decided<'a> {
    files: FileSystem,
    revised: PathBuf,
    bytes: &'a [u8],
}

impl SourceLoader for Decided<'_> {
    fn load(
        &self,
        name: &str,
        relative_to: Option<SourceId>,
        sources: &mut Sources,
    ) -> Result<SourceId, IoError> {
        let base = relative_to.and_then(|id| sources.get(id).map(|s| s.name().to_owned()));
        let path = self.files.resolve(name, base.as_deref());
        if fs::canonicalize(path).is_ok_and(|path| path == self.revised) {
            let logical = FileSystem::logical(name, base.as_deref());
            return Ok(sources.add(logical, self.bytes.to_vec()));
        }
        self.files.load(name, relative_to, sources)
    }

    fn canonical(&self, name: &str) -> String {
        self.files.canonical(name)
    }

    fn read_aux(&self, beside: &str, name: &str) -> Option<Vec<u8>> {
        self.files.read_aux(beside, name)
    }

    fn file_exists(&self, relative_to: &str, name: &str) -> bool {
        self.files.file_exists(relative_to, name)
    }
}

/// Writes emitted bytes under a build directory.
struct BuildDirectory {
    root: PathBuf,
}

type ResolutionEvent = (String, Resolution, Vec<u8>);

impl OutputSink for BuildDirectory {
    fn write(&mut self, name: &str, bytes: &[u8]) -> Result<(), IoError> {
        let path = self.root.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| IoError::WriteFailed {
                name: path.display().to_string(),
                detail: e.to_string(),
            })?;
        }
        fs::write(&path, bytes).map_err(|e| IoError::WriteFailed {
            name: path.display().to_string(),
            detail: e.to_string(),
        })
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(first) = args.first() else {
        print_usage();
        return ExitCode::from(2);
    };

    if args.first().is_some_and(|arg| arg == "revise") {
        let mut revision_args = args[1..].to_vec();
        if revision_args
            .first()
            .is_some_and(|arg| arg.starts_with("--"))
        {
            let input = match sole_document() {
                Ok(input) => input,
                Err(error) => {
                    eprintln!("error: {error}");
                    return ExitCode::from(2);
                }
            };
            revision_args.insert(0, input);
        }
        return revise(&revision_args);
    }

    if first == "adopt" {
        return adopt_command(&args[1..]);
    }
    if first == "check" {
        return check_command(&args[1..]);
    }
    if first == "claims" {
        return claims_command(&args[1..]);
    }
    if first == "compile" {
        return compile_command(&args[1..]);
    }
    if first == "confidence" {
        return confidence_command(&args[1..]);
    }
    if first == "inventory" {
        return inventory_command(&args[1..]);
    }
    if first == "rename" {
        return rename_command(&args[1..]);
    }
    if first == "blame" {
        return blame(args[1..].iter().cloned());
    }
    let (input, options) = if first == "build" {
        let Some(input) = args.get(1) else {
            print_usage();
            return ExitCode::from(2);
        };
        (input, &args[2..])
    } else {
        (first, &args[1..])
    };
    let loader = FileSystem {
        root: PathBuf::from("."),
    };
    let mut sink = BuildDirectory {
        root: PathBuf::from("build"),
    };

    let mut view = RevisionView::Final;
    for option in options {
        view = match option.as_str() {
            "--original" => RevisionView::Original,
            "--final" => RevisionView::Final,
            "--marked" => RevisionView::Marked,
            _ => {
                eprintln!("error: unknown option {option}");
                return ExitCode::from(2);
            }
        };
    }
    if let Some(refusal) = refused_by_the_check(input, view) {
        return refusal;
    }
    match build(input, view, &loader, &mut sink) {
        Ok(()) => {
            let mut output = PathBuf::from(&input);
            output.set_extension("tex");
            if view == RevisionView::Marked {
                let stem = output.file_stem().unwrap_or_default().to_string_lossy();
                println!("build/{stem}.marked.tex");
            } else {
                println!("build/{}", output.display());
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn print_usage() {
    eprintln!("usage: xtex <file.xtex> [--original|--final|--marked]");
    eprintln!("       xtex build <file.xtex> [--original|--final|--marked]");
    eprintln!(
        "       xtex check [--json] [--strict-tex] [--original] [--verified[=record]] <file.xtex>"
    );
    eprintln!("       xtex adopt [--in-place] [--json] <file.tex>");
    eprintln!("       xtex claims <file.xtex>");
    eprintln!("       xtex inventory [--json] <file.xtex>");
    eprintln!("       xtex blame <file.xtex> <line>:<column> [message]");
    eprintln!("       xtex revise <file.xtex> (--accept ID|--reject ID|--accept-all|--prune)");
    eprintln!();
    eprintln!("Emits the file and its imports as LaTeX under build/.");
}

fn sole_document() -> Result<String, String> {
    let mut documents = fs::read_dir(".")
        .map_err(|error| error.to_string())?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "ntex")
        });
    let document = documents.next().ok_or("no .xtex document was found")?;
    if documents.next().is_some() {
        return Err("more than one .xtex document was found; name the file explicitly".to_owned());
    }
    Ok(document.to_string_lossy().into_owned())
}

/// A plain check, for tests that only need the recordless answer.
#[cfg(test)]
fn run_check(root: &str) -> Result<(Sources, Vec<Diagnostic>, f64, Bibliography), IoError> {
    run_check_of_view(root, RevisionView::Final, None, "", 0)
}

/// The check of one view, with the verification record's findings when one
/// rides. The original view is checked as itself (#294); the final and the
/// marked view are checked as the source is, every proposal accepted.
fn run_check_of_view(
    root: &str,
    view: RevisionView,
    record: Option<&[u8]>,
    now: &str,
    max_age_days: i64,
) -> Result<(Sources, Vec<Diagnostic>, f64, Bibliography), IoError> {
    let loader = FileSystem {
        root: PathBuf::from("."),
    };
    let record = record.map(|bytes| xtex_core::project::RecordInput {
        record: bytes,
        now,
        max_age_days,
    });
    let prefixes = read_prefixes(Path::new(root));
    if view == RevisionView::Original {
        xtex_core::project::check_original_view(&loader, root, prefixes, record)
    } else {
        xtex_core::project::check_project_with_record(&loader, root, prefixes, record)
    }
}

/// The exit code of an emission the check refuses, and `None` when the
/// document may be emitted (#247).
///
/// `xtex build` and `xtex compile` used to emit whatever the document said:
/// a `@ref` to a name declared nowhere came out as `\\ref`, and the PDF
/// printed "??". Both now run the check first, the one `xtex check` runs
/// with no flags, and write nothing when it reports a hard error. The exit
/// codes are `xtex check`'s. An advisory refuses nothing, and the
/// verification record is not read: an emission never depends on the network.
///
/// `xtex build --original` runs the check of the original view, the view it
/// writes (#294); every other emission runs the check of the source.
fn refused_by_the_check(root: &str, view: RevisionView) -> Option<ExitCode> {
    let (sources, diagnostics, ..) = match run_check_of_view(root, view, None, "", 0) {
        Ok(checked) => checked,
        Err(error) => {
            eprintln!("fatal: {error}");
            return Some(ExitCode::from(2));
        }
    };
    let errors: Vec<&Diagnostic> = diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.severity == Severity::Error)
        .collect();
    if errors.is_empty() {
        return None;
    }
    for diagnostic in &errors {
        print_human(&sources, diagnostic);
    }
    eprintln!(
        "error: {root}{} does not pass the check ({} above); nothing was written",
        if view == RevisionView::Original {
            " (original view)"
        } else {
            ""
        },
        if errors.len() == 1 {
            "1 error".to_owned()
        } else {
            format!("{} errors", errors.len())
        }
    );
    Some(ExitCode::from(1))
}

/// `xtex claims <file>` — the document's external claims, inventoried as
/// JSON: every declared bibliography entry with its fields, every url,
/// doi and repository address, each with the span it was written at.
/// Deterministic and offline; the verifier consumes this, the network
/// never enters here.
fn claims_command(args: &[String]) -> ExitCode {
    let inputs: Vec<&str> = args
        .iter()
        .filter(|arg| !arg.starts_with("--"))
        .map(String::as_str)
        .collect();
    if inputs.len() != 1 {
        eprintln!("usage: xtex claims <file.xtex>");
        return ExitCode::from(2);
    }
    let loader = FileSystem {
        root: PathBuf::from("."),
    };
    match xtex_core::project::analyse(&loader, inputs[0]) {
        Ok(analysed) => {
            let xtex_core::project::Analysed {
                mut sources, names, ..
            } = analysed;
            let ids: Vec<_> = names.iter().map(|(id, _)| *id).collect();
            let root = ids.first().copied();
            let Some(root) = root else {
                eprintln!("error: nothing loaded");
                return ExitCode::from(2);
            };
            let claims = xtex_core::claims::collect(&mut sources, &loader, root, &ids);
            println!("{}", xtex_core::claims::to_json(&sources, &claims));
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::from(2)
        }
    }
}

/// `xtex inventory [--json] <root.xtex>` — what the document declares.
///
/// The same core call the WebAssembly export makes — `analyse` over the root
/// and its imports, then the shared renderer for `--json` — so the terminal
/// and the browser cannot disagree about one project. The plain form is the
/// same rows laid out for a person to read.
///
/// Listing is not checking, so a document whose references do not resolve
/// still exits zero here; `xtex check` is what owns the exit code.
fn inventory_command(args: &[String]) -> ExitCode {
    let json = args.iter().any(|arg| arg == "--json");
    if let Some(option) = args
        .iter()
        .find(|arg| arg.starts_with("--") && *arg != "--json")
    {
        eprintln!("error: unknown option {option}");
        return ExitCode::from(2);
    }
    let inputs: Vec<&str> = args
        .iter()
        .filter(|arg| !arg.starts_with("--"))
        .map(String::as_str)
        .collect();
    let [input] = inputs[..] else {
        eprintln!("usage: xtex inventory [--json] <file.xtex>");
        return ExitCode::from(2);
    };
    let loader = FileSystem {
        root: PathBuf::from("."),
    };
    let analysed = match xtex_core::project::analyse(&loader, input) {
        Ok(analysed) => analysed,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::from(2);
        }
    };
    if json {
        // One renderer, shared with the WebAssembly build, so the two
        // cannot drift.
        let mut rendered = String::new();
        xtex_core::editor::inventory_to_json(&analysed.sources, &analysed.table, &mut rendered);
        println!("{rendered}");
        return ExitCode::SUCCESS;
    }
    print_inventory(&analysed);
    ExitCode::SUCCESS
}

/// One line per declared entity, in the order the JSON lists them.
///
/// Names and classes are padded so the reference counts and the sites line
/// up down the page: a census is read by scanning a column, not a row.
fn print_inventory(analysed: &xtex_core::project::Analysed) {
    let rows: Vec<(&str, &'static str, usize, String)> = analysed
        .table
        .declarations()
        .map(|(name, declaration)| {
            let (file, line, column) = location(
                &analysed.sources,
                declaration.payload.source,
                declaration.payload.span,
            );
            (
                name,
                declaration.class.name(),
                analysed.table.reference_count(name),
                format!("{file}:{line}:{column}"),
            )
        })
        .collect();
    if rows.is_empty() {
        println!("this document declares no entities");
        return;
    }
    let counted: Vec<String> = rows
        .iter()
        .map(|(_, _, references, _)| {
            if *references == 1 {
                "1 reference".to_owned()
            } else {
                format!("{references} references")
            }
        })
        .collect();
    let names = width(rows.iter().map(|row| row.0));
    let classes = width(rows.iter().map(|row| row.1));
    let uses = width(counted.iter().map(String::as_str));
    for ((name, class, _, at), count) in rows.iter().zip(&counted) {
        println!("{name:names$}  {class:classes$}  {count:uses$}  {at}");
    }
}

/// Characters, not bytes: a column padded by byte length is ragged wherever
/// a name is not ASCII.
fn width<'a>(cells: impl Iterator<Item = &'a str>) -> usize {
    cells.map(|cell| cell.chars().count()).max().unwrap_or(0)
}

/// Today as an RFC 3339 UTC timestamp, from the system clock — the CLI is
/// a host, and hosts own clocks; the core never does.
fn now_utc() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let days = i64::try_from(seconds / 86_400).unwrap_or(0);
    let rem = seconds % 86_400;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { year + 1 } else { year };
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

fn check_command(args: &[String]) -> ExitCode {
    let json = args.iter().any(|arg| arg == "--json");
    // --verified reads the .xtexverified record beside the root (or the
    // given path) and appends its dated findings; without the flag the
    // check is exactly what it always was. The record is produced by the
    // separate xtex-verify binary — the network's only door.
    let verified = args
        .iter()
        .any(|arg| arg == "--verified" || arg.starts_with("--verified="));
    let record_path = args
        .iter()
        .find_map(|arg| arg.strip_prefix("--verified="))
        .map(str::to_owned);
    let max_age_days: i64 = args
        .iter()
        .find_map(|arg| arg.strip_prefix("--verify-max-age="))
        .and_then(|v| v.strip_suffix('d'))
        .and_then(|v| v.parse().ok())
        .unwrap_or(30);
    let now = args
        .iter()
        .find_map(|arg| arg.strip_prefix("--now="))
        .map_or_else(now_utc, str::to_owned);
    let inputs: Vec<&str> = args
        .iter()
        .filter(|arg| !arg.starts_with("--"))
        .map(String::as_str)
        .collect();
    if inputs.len() != 1 {
        eprintln!(
            "usage: xtex check [--json] [--strict-tex] [--original] [--verified[=record]] [--verify-max-age=30d] [--now=2026-09-01] <file.xtex>"
        );
        return ExitCode::from(2);
    }
    // The date decides whether a verdict is inside the window. One that
    // cannot be read would put every verdict outside it, and a mistyped
    // `--now` would then stop nothing, so it is refused here (#329).
    if xtex_core::verification::civil_days(&now).is_none() {
        eprintln!("error: `--now` takes a date such as 2026-09-01, and `{now}` is not one");
        return ExitCode::from(2);
    }
    let record_bytes = if verified {
        let path = record_path.unwrap_or_else(|| {
            Path::new(inputs[0])
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .join(".xtexverified")
                .display()
                .to_string()
        });
        match fs::read(&path) {
            Ok(bytes) => Some(bytes),
            Err(error) => {
                eprintln!("error: the record at `{path}` is unreadable: {error}");
                return ExitCode::from(2);
            }
        }
    } else {
        None
    };

    let view = if args.iter().any(|arg| arg == "--original") {
        RevisionView::Original
    } else {
        RevisionView::Final
    };
    match run_check_of_view(inputs[0], view, record_bytes.as_deref(), &now, max_age_days) {
        Ok((sources, diagnostics, coverage, bibliography)) => {
            if json {
                {
                    // One renderer, shared with the WebAssembly build, so the two
                    // cannot drift.
                    let mut json = String::new();
                    to_json(&sources, &diagnostics, coverage, &bibliography, &mut json);
                    println!("{json}");
                }
            } else {
                for diagnostic in &diagnostics {
                    print_human(&sources, diagnostic);
                }
                println!("coverage: {:.1}%", coverage * 100.0);
                match &bibliography {
                    xtex_core::bibliography::Bibliography::Complete(keys) => {
                        println!("bibliography: complete ({} entries)", keys.len());
                    }
                    xtex_core::bibliography::Bibliography::Unavailable(unavailable) => {
                        println!("bibliography: unavailable — {}", unavailable.reason());
                    }
                }
            }
            if diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity == Severity::Advisory)
            {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        Err(error) => {
            eprintln!("fatal: {error}");
            ExitCode::from(2)
        }
    }
}

/// `xtex adopt <root.tex>` — the mechanical ramp, with its guarantee
/// checked before a byte is written.
///
/// The project root is the directory holding the file named, so the
/// emission the guarantee compares is the one `xtex build` writes from
/// there. Every output is checked for absence before any is written: the
/// command never overwrites a `.tex`, and never a `.xtex` either, because
/// an earlier run's output is somebody's edited file by now.
fn adopt_command(args: &[String]) -> ExitCode {
    let json = args.iter().any(|arg| arg == "--json");
    let in_place = args.iter().any(|arg| arg == "--in-place");
    if let Some(option) = args
        .iter()
        .find(|arg| arg.starts_with("--") && !matches!(arg.as_str(), "--json" | "--in-place"))
    {
        eprintln!("error: unknown option {option}");
        return ExitCode::from(2);
    }
    let inputs: Vec<&str> = args
        .iter()
        .filter(|arg| !arg.starts_with("--"))
        .map(String::as_str)
        .collect();
    let [input] = inputs[..] else {
        eprintln!("usage: xtex adopt [--in-place] [--json] <file.tex>");
        return ExitCode::from(2);
    };
    let input = Path::new(input);
    let Some(file_name) = input.file_name().and_then(|name| name.to_str()) else {
        eprintln!("error: {} has no file name", input.display());
        return ExitCode::from(2);
    };
    let dir = input
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let loader = FileSystem {
        root: dir.to_path_buf(),
    };
    let adopted = match xtex_core::adopt::adopt(&loader, file_name) {
        Ok(adopted) => adopted,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::from(2);
        }
    };

    let outputs: Vec<(PathBuf, &[u8], PathBuf)> = adopted
        .files
        .iter()
        .filter_map(|file| {
            file.converted
                .as_deref()
                .map(|bytes| (dir.join(&file.output), bytes, dir.join(&file.name)))
        })
        .collect();
    for (output, _, _) in &outputs {
        if output.exists() {
            eprintln!(
                "error: {} already exists, and adopt never overwrites a file",
                output.display()
            );
            return ExitCode::from(2);
        }
    }
    for (output, bytes, original) in &outputs {
        let written = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(output)
            .and_then(|mut file| {
                use std::io::Write;
                file.write_all(bytes)
            });
        if let Err(error) = written {
            eprintln!("error: {}: {error}", output.display());
            return ExitCode::from(2);
        }
        if in_place && let Err(error) = fs::remove_file(original) {
            eprintln!("error: {}: {error}", original.display());
            return ExitCode::from(2);
        }
    }

    let mut report = String::new();
    if json {
        xtex_core::adopt::to_json(&adopted, &mut report);
        println!("{report}");
    } else {
        xtex_core::adopt::render(&adopted, &mut report);
        print!("{report}");
    }
    if adopted.all_passed() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn read_prefixes(input: &Path) -> PrefixMap {
    let mut dir = input.parent().unwrap_or_else(|| Path::new("."));
    loop {
        let config = dir.join("xtex.toml");
        if let Ok(text) = fs::read_to_string(config) {
            return parse_prefixes(&text).unwrap_or_default();
        }
        let Some(parent) = dir.parent() else {
            return PrefixMap::default();
        };
        if parent == dir {
            return PrefixMap::default();
        }
        dir = parent;
    }
}

fn parse_prefixes(text: &str) -> Option<PrefixMap> {
    let mut in_table = false;
    let mut found = false;
    let mut map = PrefixMap::empty();
    for raw in text.lines() {
        let line = raw.split('#').next().unwrap_or_default().trim();
        if line.starts_with('[') {
            in_table = line == "[prefixes]";
            found |= in_table;
            continue;
        }
        if !in_table || line.is_empty() {
            continue;
        }
        let (class, values) = line.split_once('=')?;
        let class = match class.trim() {
            "figure" => EntityClass::Figure,
            "table" => EntityClass::Table,
            "section" => EntityClass::Section,
            "appendix" => EntityClass::Appendix,
            "algorithm" => EntityClass::Algorithm,
            "equation" => EntityClass::Equation,
            _ => continue,
        };
        let values = values.trim().strip_prefix('[')?.strip_suffix(']')?;
        for value in values.split(',') {
            let prefix = value.trim().strip_prefix('"')?.strip_suffix('"')?;
            map.insert(prefix, class);
        }
    }
    found.then_some(map)
}

fn build(
    root: &str,
    view: RevisionView,
    loader: &FileSystem,
    sink: &mut BuildDirectory,
) -> Result<(), String> {
    let mut pending = vec![root.to_owned()];
    let mut emitted = BTreeSet::new();

    while let Some(name) = pending.pop() {
        if !emitted.insert(name.clone()) {
            continue;
        }
        let mut sources = Sources::new();
        let id = loader
            .load(&name, None, &mut sources)
            .map_err(|error| error.to_string())?;
        let document = parse(&sources, id);
        let source = sources
            .get(id)
            .expect("the loader returned an absent source");

        for node in document.iter() {
            if let Node::Malformed { kind, .. } = node
                && matches!(
                    kind,
                    EntryToken::Add | EntryToken::Del | EntryToken::Sub | EntryToken::Note
                )
            {
                return Err(format!("{} is malformed", kind.name()));
            }
        }
        validate_sidecar(source.name(), source.bytes())?;

        for node in document.iter() {
            if let Node::Construct {
                kind: EntryToken::Import,
                span,
                ..
            } = node
            {
                let bytes = source.slice(*span).expect("a parsed span left its source");
                let first = bytes.iter().position(|byte| *byte == b'"').unwrap_or(0);
                let last = bytes
                    .iter()
                    .rposition(|byte| *byte == b'"')
                    .unwrap_or(first);
                let import = String::from_utf8_lossy(&bytes[first + 1..last]);
                let relative = Path::new(&name).parent().map_or_else(
                    || PathBuf::from(import.as_ref()),
                    |dir| dir.join(import.as_ref()),
                );
                pending.push(relative.to_string_lossy().into_owned());
            }
        }

        let mut output = PathBuf::from(source.name());
        if view == RevisionView::Marked {
            let stem = output.file_stem().unwrap_or_default().to_string_lossy();
            output.set_file_name(format!("{stem}.marked.tex"));
        } else {
            output.set_extension("tex");
        }
        if view == RevisionView::Final {
            let emission = emit_with_map(&sources, &document).map_err(|error| error.to_string())?;
            sink.write(&output.to_string_lossy(), &emission.bytes)
                .map_err(|error| error.to_string())?;
            output.set_extension("xtexmap");
            sink.write(&output.to_string_lossy(), &emission.map.to_json())
                .map_err(|error| error.to_string())?;
        } else {
            let mut bytes = Vec::new();
            emit_view(&sources, &document, view, &mut bytes).map_err(|error| error.to_string())?;
            sink.write(&output.to_string_lossy(), &bytes)
                .map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

fn validate_sidecar(name: &str, bytes: &[u8]) -> Result<(), String> {
    let path = Path::new(name);
    let mut sidecar_path = path.to_path_buf();
    sidecar_path.set_extension("xtexrev");
    let file_name = path.file_name().unwrap_or_default().to_string_lossy();
    let sidecar = match fs::read(&sidecar_path) {
        Ok(source) => {
            let sidecar = parse_sidecar(&source).map_err(|error| error.to_string())?;
            // A sidecar names the document it belongs to. One that names a
            // different file is paired with the wrong source, and every record
            // in it would be judged against constructs it was never about.
            //
            // Only a sidecar that exists can be mispaired. The synthesised one
            // below describes this file by construction, and comparing it
            // against itself once failed for every imported file: it was built
            // from the load path, `sections/part.xtex`, and compared against
            // the file name, `part.xtex`.
            if sidecar.document != file_name {
                return Err(format!(
                    "XT1013: {} names document '{}', not '{file_name}'",
                    sidecar_path.display(),
                    sidecar.document
                ));
            }
            sidecar
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => xtex_core::review::Sidecar {
            version: 1,
            document: file_name.into_owned(),
            revisions: Vec::new(),
        },
        Err(error) => return Err(format!("{}: {error}", sidecar_path.display())),
    };
    for advisory in validate(bytes, &sidecar).map_err(|error| error.to_string())? {
        eprintln!("advisory: {}", advisory.message);
    }
    Ok(())
}

fn revise(args: &[String]) -> ExitCode {
    let Some(input) = args.first() else {
        eprintln!("usage: xtex revise <file.xtex> (--accept ID|--reject ID|--accept-all|--prune)");
        return ExitCode::from(2);
    };
    let path = Path::new(input);
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::FAILURE;
        }
    };
    let mut sidecar_path = path.to_path_buf();
    sidecar_path.set_extension("xtexrev");
    let sidecar_bytes = fs::read(&sidecar_path).ok();
    if args.get(1).is_some_and(|option| option == "--prune") {
        return prune(&sidecar_path, sidecar_bytes.as_deref(), &bytes);
    }
    if args.get(1).is_some_and(|option| option == "--reject") && sidecar_bytes.is_none() {
        eprintln!(
            "error: rejecting requires {} so removed text remains recoverable",
            sidecar_path.display()
        );
        return ExitCode::FAILURE;
    }
    if let Some(sidecar_source) = &sidecar_bytes {
        match parse_sidecar(sidecar_source).and_then(|sidecar| validate(&bytes, &sidecar)) {
            Ok(advisories) => {
                for advisory in advisories {
                    eprintln!("advisory: {}", advisory.message);
                }
            }
            Err(error) => {
                eprintln!("error: {error}");
                return ExitCode::FAILURE;
            }
        }
    }
    let (decision, rewritten, events) = match decide(args, &bytes) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::from(2);
        }
    };
    let records = match sidecar_bytes.map(|records| resolve_records(records, events)) {
        Some(Err(error)) => {
            eprintln!("error: {error}");
            return ExitCode::FAILURE;
        }
        Some(Ok(records)) => Some(records),
        None => None,
    };
    if let Some(refusal) = refused_decision(input, &rewritten, &decision) {
        return refusal;
    }
    if let Some(records) = records
        && let Err(error) = atomic_replace(&sidecar_path, &records)
    {
        eprintln!("error: {error}");
        return ExitCode::FAILURE;
    }
    if let Err(error) = atomic_replace(path, &rewritten) {
        eprintln!("error: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

/// The decision `args` name, said as the refusal says it, with the source
/// it leaves and its resolution events.
fn decide(
    args: &[String],
    bytes: &[u8],
) -> Result<(String, Vec<u8>, Vec<ResolutionEvent>), String> {
    let one = |resolution: Resolution, verb: &str| {
        let id = args
            .get(2)
            .ok_or_else(|| format!("--{verb} requires an identifier"))?;
        let (source, removed) =
            resolve(bytes, id, resolution).map_err(|error| error.to_string())?;
        let doing = if resolution == Resolution::Accept {
            "accepting"
        } else {
            "rejecting"
        };
        Ok((
            format!("{doing} {id}"),
            source,
            vec![(id.clone(), resolution, removed)],
        ))
    };
    match args.get(1).map(String::as_str) {
        Some("--accept") => one(Resolution::Accept, "accept"),
        Some("--reject") => one(Resolution::Reject, "reject"),
        Some("--accept-all") => resolve_all(bytes)
            .map(|(source, events)| ("accepting every revision".to_owned(), source, events)),
        _ => Err("expected --accept, --reject, or --accept-all".to_owned()),
    }
}

/// The sidecar after `events`: each resolved record moved to the history.
fn resolve_records(mut records: Vec<u8>, events: Vec<ResolutionEvent>) -> Result<Vec<u8>, String> {
    let by = review_author();
    let at = review_timestamp();
    for (id, resolution, removed) in events {
        records = resolve_sidecar(&records, &id, resolution, &by, &at, &removed)
            .map_err(|error| error.to_string())?;
    }
    Ok(records)
}

/// The exit code of a decision whose result holds an error the document does
/// not hold now, and `None` when the decision may be written (#301).
///
/// `xtex revise` rewrote the source without checking what it left, so a
/// sequence of decisions, each harmless in its own state, could leave a
/// document the check rejects. The source the decision would leave is
/// checked as `xtex check` checks it, with the revised file as its root, and
/// its errors are compared by code and name with the errors of the source as
/// it is: a document that already has errors can still be repaired by
/// decisions that add none. The sidecar is not read by the check, so the
/// source is the whole of the state compared.
fn refused_decision(root: &str, after: &[u8], decision: &str) -> Option<ExitCode> {
    let files = || FileSystem {
        root: PathBuf::from("."),
    };
    let decided = Decided {
        revised: fs::canonicalize(files().resolve(root, None)).unwrap_or_default(),
        files: files(),
        bytes: after,
    };
    let prefixes = || read_prefixes(Path::new(root));
    let checked = xtex_core::project::check_project(&files(), root, prefixes()).and_then(
        |(_, before, ..)| {
            xtex_core::project::check_project(&decided, root, prefixes())
                .map(|(sources, after, ..)| (before, sources, after))
        },
    );
    let (before, sources, after) = match checked {
        Ok(checked) => checked,
        Err(error) => {
            eprintln!("fatal: {error}");
            return Some(ExitCode::from(2));
        }
    };
    let is_error = |diagnostic: &&Diagnostic| diagnostic.severity == Severity::Error;
    let key = |diagnostic: &Diagnostic| (diagnostic.code, diagnostic.name.clone());
    let known: BTreeSet<_> = before.iter().filter(is_error).map(key).collect();
    let added: Vec<&Diagnostic> = after
        .iter()
        .filter(is_error)
        .filter(|diagnostic| !known.contains(&key(diagnostic)))
        .collect();
    if added.is_empty() {
        return None;
    }
    for diagnostic in added.iter().copied() {
        print_human(&sources, diagnostic);
    }
    eprintln!(
        "error: {decision} would leave {root} with {} it does not have now (above); nothing was written",
        if added.len() == 1 {
            "1 error".to_owned()
        } else {
            format!("{} errors", added.len())
        }
    );
    Some(ExitCode::from(1))
}

fn prune(sidecar_path: &Path, records: Option<&[u8]>, source: &[u8]) -> ExitCode {
    let Some(records) = records else {
        eprintln!("error: {} does not exist", sidecar_path.display());
        return ExitCode::FAILURE;
    };
    let pruned = match prune_sidecar(records, source, &review_author(), &review_timestamp()) {
        Ok(pruned) => pruned,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::FAILURE;
        }
    };
    match atomic_replace(sidecar_path, &pruned) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn resolve_all(bytes: &[u8]) -> Result<(Vec<u8>, Vec<ResolutionEvent>), String> {
    let mut current = bytes.to_vec();
    let mut events = Vec::new();
    loop {
        let id = xtex_core::review::revision_ids(&current).into_iter().next();
        let Some(id) = id else {
            return Ok((current, events));
        };
        let (source, removed) =
            resolve(&current, &id, Resolution::Accept).map_err(|error| error.to_string())?;
        current = source;
        events.push((id, Resolution::Accept, removed));
    }
}

fn atomic_replace(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("the input has no filename")?;
    let temporary = path.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
    let result = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .and_then(|mut file| {
            use std::io::Write;
            file.write_all(bytes)?;
            file.sync_all()
        })
        .and_then(|()| fs::rename(&temporary, path));
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result.map_err(|error| error.to_string())
}

fn current_timestamp() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs());
    let days = i64::try_from(seconds / 86_400).unwrap_or(i64::MAX);
    let day_seconds = seconds % 86_400;
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_part = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_part + 2) / 5 + 1;
    let month = month_part + if month_part < 10 { 3 } else { -9 };
    year += i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        day_seconds / 3_600,
        day_seconds % 3_600 / 60,
        day_seconds % 60
    )
}

fn review_author() -> String {
    std::env::var("XTEX_AUTHOR")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_else(|_| "unknown".to_owned())
}

fn review_timestamp() -> String {
    std::env::var("XTEX_AT").unwrap_or_else(|_| current_timestamp())
}

/// Reports where a location in the emitted `.tex` came from.
///
/// TeX names a line in a file the author never wrote. Without this the author
/// reads an error against bytes they have never seen, and ExactTeX carries the
/// blame for every LaTeX error in the document.
///
/// The map is rebuilt from the source rather than read back from the
/// `.xtexmap` beside the output: nothing here parses that file yet, and it
/// exists for editors and CI rather than for this path.
fn blame(mut args: impl Iterator<Item = String>) -> ExitCode {
    let (Some(input), Some(location)) = (args.next(), args.next()) else {
        eprintln!("usage: xtex blame <file.xtex> <line>:<column> [message]");
        return ExitCode::from(2);
    };
    let message = args
        .next()
        .unwrap_or_else(|| "TeX reported an error here".to_owned());

    let mut parts = location.split(':');
    let (Some(Ok(line)), Some(Ok(column))) = (
        parts.next().map(str::parse::<u32>),
        parts.next().map(str::parse::<u32>),
    ) else {
        eprintln!("error: expected a location such as 11:1, found `{location}`");
        return ExitCode::from(2);
    };

    let loader = FileSystem {
        root: PathBuf::from("."),
    };
    let mut sources = Sources::new();
    let Ok(id) = loader.load(&input, None, &mut sources) else {
        eprintln!("error: cannot read {input}");
        return ExitCode::from(2);
    };
    let document = parse(&sources, id);
    let Ok(emission) = emit_with_map(&sources, &document) else {
        eprintln!("error: {input} could not be emitted");
        return ExitCode::from(2);
    };

    let mapped = map_emitted_diagnostic(message, &emission.bytes, line, column, &emission.map);
    println!("error[TEX]: {}", mapped.message);
    let mut output = PathBuf::from(&input);
    output.set_extension("tex");
    println!("  emitted at build/{}:{line}:{column}", output.display());
    match &mapped.span {
        Some(span) => println!(
            "  corresponds to {}:{}:{}",
            span.file, span.line, span.column
        ),
        // No segment supports an answer. Saying so beats naming the nearest
        // one, which would blame the author for the emitter's own bytes.
        None => println!("  corresponds to an unmapped position"),
    }
    println!("  blame: {}", mapped.blame.as_str());
    ExitCode::SUCCESS
}

#[cfg(test)]
mod cause_tests {
    use super::cause_at;

    #[test]
    fn a_control_word_is_named_and_an_environment_is_named_with_it() {
        // These are what a corpus groups by. `\\begin` alone would put
        // `lstlisting` and `verbatim` in one bucket, and they are not one
        // problem.
        assert_eq!(cause_at(b"\\verb+unterminated", 0), "\\verb");
        assert_eq!(cause_at(b"\\catcode`\\@=11", 0), "\\catcode");
        assert_eq!(
            cause_at(b"\\begin{lstlisting}\ncode", 0),
            "\\begin{lstlisting}"
        );
        assert_eq!(cause_at(b"\\begin{verbatim}\nx", 0), "\\begin{verbatim}");
    }

    #[test]
    fn without_a_control_word_the_bytes_are_shown_rather_than_a_cause_invented() {
        // Naming a cause we cannot see would be worse than showing the bytes,
        // because a corpus tally of invented causes reads exactly like a tally
        // of real ones.
        assert_eq!(cause_at(b"plain text here", 0), "bytes `plain text here`");
        assert_eq!(cause_at(b"\\  spaced", 0), "bytes `\\  spaced`");
    }

    #[test]
    fn an_offset_at_or_past_the_end_does_not_panic() {
        assert_eq!(cause_at(b"abc", 3), "bytes ``");
        assert_eq!(cause_at(b"", 99), "bytes ``");
    }
}

#[cfg(test)]
#[allow(clippy::items_after_test_module)]
mod tests {
    use super::*;

    fn case(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("xtex-issue-11-{}-{name}", std::process::id()));
        fs::create_dir_all(&dir).expect("create test project");
        for (name, contents) in files {
            fs::write(dir.join(name), contents).expect("write test input");
        }
        dir
    }

    #[test]
    fn absent_prefix_table_keeps_the_default() {
        assert_eq!(parse_prefixes("cite_commands = [\"cite\"]"), None);
    }

    #[test]
    fn configured_prefixes_replace_the_default() {
        let map = parse_prefixes("[prefixes]\nfigure = [\"image\"]\n").expect("table");
        let table = SymbolTable::with_prefixes(map);
        assert_eq!(table.demand_of("image:x"), EntityClass::Figure);
        assert_eq!(table.demand_of("fig:x"), EntityClass::UnknownOpen);
    }

    /// The exit criterion of #17, over a real multi-file project.
    #[test]
    fn renaming_a_root_leaves_no_broken_reference_and_no_rewritten_prose() {
        let dir = case(
            "rename",
            &[
                (
                    "main.xtex",
                    "@import(\"part.xtex\")\n\
                     As shown in @ref(fig:model), and again in @ref(fig:model).\n\
                     The author wrote \\ref{fig:model} by hand, and \\verb|fig:model| too.\n\
                     We discuss fig:model in this sentence.\n",
                ),
                (
                    "part.xtex",
                    "\\figure(fig:model) { src = \"p.pdf\" caption = {The fig:model itself} }\n\
                     See @ref(fig:model) from the imported file.\n",
                ),
            ],
        );
        fs::write(dir.join("p.pdf"), b"").expect("an image to resolve");
        let before = fs::read_to_string(dir.join("main.xtex")).expect("read");

        let root = dir.join("main.xtex").to_string_lossy().into_owned();
        let code = rename_command(&[root.clone(), "fig:model".to_owned(), "fig:arch".to_owned()]);
        assert_eq!(code, ExitCode::SUCCESS);

        let main = fs::read_to_string(dir.join("main.xtex")).expect("read");
        let part = fs::read_to_string(dir.join("part.xtex")).expect("read");

        // 1. No explicit reference is broken.
        let (_, diagnostics, _, _) = run_check(&root).expect("check the renamed project");
        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        // 2. No structurally resolved occurrence of the old name survives.
        assert!(!main.contains("@ref(fig:model)"), "{main}");
        assert!(!part.contains("@ref(fig:model)"), "{part}");
        assert!(!part.contains("\\figure(fig:model)"), "{part}");

        // 3. Every occurrence in opaque text is byte-identical.
        for opaque in [
            "\\ref{fig:model}",
            "\\verb|fig:model|",
            "We discuss fig:model in this sentence.",
        ] {
            assert!(main.contains(opaque), "opaque text was rewritten: {main}");
        }
        assert!(
            part.contains("caption = {The fig:arch itself}")
                || part.contains("{The fig:model itself}"),
            "the caption is content either way: {part}"
        );
        assert_ne!(before, main, "something changed");
    }

    #[test]
    fn imports_merge_transitively_and_a_repeated_file_merges_once() {
        let dir = case(
            "imports",
            &[
                (
                    "main.xtex",
                    "@import(\"part.xtex\") @import(\"part.xtex\") @ref(sec:there)",
                ),
                ("part.xtex", "\\section{There} @id(sec:there)"),
            ],
        );
        let (_, diagnostics, _, _) =
            run_check(&dir.join("main.xtex").to_string_lossy()).expect("check project");
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn an_absent_literal_import_is_nt1009() {
        let dir = case(
            "missing-import",
            &[("main.xtex", "@import(\"absent.xtex\")")],
        );
        let (_, diagnostics, _, _) =
            run_check(&dir.join("main.xtex").to_string_lossy()).expect("check project");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].code, "XT1009");
    }

    #[test]
    fn project_prefixes_replace_defaults_in_the_built_pipeline() {
        let dir = case(
            "prefixes",
            &[
                ("xtex.toml", "[prefixes]\nfigure = [\"image\"]\n"),
                (
                    "main.xtex",
                    "\\table(fig:old) { caption = {Old} } @ref(fig:old) \\table(image:new) { caption = {New} } @ref(image:new)",
                ),
            ],
        );
        let (_, diagnostics, _, _) =
            run_check(&dir.join("main.xtex").to_string_lossy()).expect("check project");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].code, "XT2007");
        assert_eq!(diagnostics[0].name.as_deref(), Some("image:new"));
    }
}

/// Renames an identifier across a document root.
///
/// The root, not the file: an identifier is scoped to the root file plus
/// everything it imports, so renaming one file at a time would leave the rest
/// pointing at a name that no longer exists.
///
/// What it will not rewrite, it reports. A `\label{fig:plot}` the author wrote
/// is transported LaTeX and is never touched — and an author who is not told
/// about it has a document that used to work.
fn rename_command(args: &[String]) -> ExitCode {
    let [input, from, to] = args else {
        eprintln!("usage: xtex rename <file.xtex> <old> <new>");
        return ExitCode::from(2);
    };

    let loader = FileSystem {
        root: PathBuf::from("."),
    };
    let (sources, documents, names) = match xtex_core::project::load_imports(&loader, input) {
        Ok(project) => project,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::from(2);
        }
    };

    let plan = xtex_core::rename::plan(&sources, &documents, from, to);
    if plan.is_empty() {
        eprintln!("nothing named `{from}` is declared or referenced in this root");
        return ExitCode::from(1);
    }

    for (id, name) in &names {
        let count = plan.edits.iter().filter(|edit| edit.source == *id).count();
        if count == 0 {
            continue;
        }
        let Some(bytes) = sources.get(*id).map(|source| source.bytes().to_vec()) else {
            continue;
        };
        let updated = xtex_core::rename::apply(&bytes, *id, &plan);
        if let Err(error) = atomic_replace(Path::new(name), &updated) {
            eprintln!("error: {name}: {error}");
            return ExitCode::from(2);
        }
        println!("{name}: {count} renamed");
    }

    for found in &plan.untouched {
        let Some(source) = sources.get(found.source) else {
            continue;
        };
        let (line, column) = offset_line_column(source.bytes(), found.span.start());
        println!(
            "  left alone: {}:{line}:{column} — transported LaTeX is never rewritten",
            source.name()
        );
    }
    ExitCode::SUCCESS
}

/// One-based line and column of a byte offset.
// Clippy suggests the `bytecount` crate. `docs/decisions/0005` is why we do not
// take it, and the counting here happens once per reported occurrence.
#[allow(clippy::naive_bytecount)]
fn offset_line_column(bytes: &[u8], offset: usize) -> (usize, usize) {
    let before = &bytes[..offset.min(bytes.len())];
    let line = before.iter().filter(|byte| **byte == b'\n').count() + 1;
    let start = before
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map_or(0, |at| at + 1);
    (line, offset - start + 1)
}

/// Prints one diagnostic the way a person reads it.
fn print_human(sources: &Sources, diagnostic: &Diagnostic) {
    let (file, line, column) = location(sources, diagnostic.source, diagnostic.span);
    match diagnostic.severity {
        Severity::Error => println!("error[{}]: {}", diagnostic.code, diagnostic.message),
        Severity::Advisory => println!("advisory: {}", diagnostic.message),
    }
    println!("  --> {file}:{line}:{column}");
    println!("  entity: {}", diagnostic.entity.name());
    if let Some(name) = &diagnostic.name {
        println!("  name: {name}");
    }
    println!(
        "  span: offset {}, length {}",
        diagnostic.span.start(),
        diagnostic.span.len()
    );
    for related in &diagnostic.related {
        let (file, line, column) = location(sources, related.source, related.span);
        println!("  --> {file}:{line}:{column}: {}", related.message);
    }
    println!("  blame: {}", diagnostic.blame.as_str());
}

/// File, one-based line and one-based column of a span.
fn location(
    sources: &Sources,
    source: SourceId,
    span: xtex_core::source::Span,
) -> (String, usize, usize) {
    let Some(source) = sources.get(source) else {
        return ("<unresolved>".to_owned(), 1, 1);
    };
    let bytes = source.bytes();
    let before = &bytes[..span.start().min(bytes.len())];
    // Clippy suggests `bytecount`; `docs/decisions/0005` is why we do not.
    #[allow(clippy::naive_bytecount)]
    let line = before.iter().filter(|byte| **byte == b'\n').count() + 1;
    let column = before
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map_or(before.len() + 1, |at| before.len() - at);
    (source.name().to_owned(), line, column)
}

/// Reports how much of a file the parser recognises before giving up.
///
/// One line, meant for `tests/corpus/measure.py` rather than for a person:
/// the fraction of the file available before `OpaqueToEof`, or `none` when
/// recognition never stops.
fn confidence_command(args: &[String]) -> ExitCode {
    let Some(input) = args.first() else {
        eprintln!("usage: xtex confidence <file.tex>");
        return ExitCode::from(2);
    };
    let loader = FileSystem {
        root: PathBuf::from("."),
    };
    let mut sources = Sources::new();
    let Ok(id) = loader.load(input, None, &mut sources) else {
        eprintln!("error: cannot read {input}");
        return ExitCode::from(2);
    };
    let document = parse(&sources, id);
    let Some(source) = sources.get(id) else {
        return ExitCode::from(2);
    };
    let total = source.bytes().len();

    match document.quarantine_position() {
        // A file with no bytes is available in full rather than not at all.
        Some(at) if total > 0 => {
            #[allow(clippy::cast_precision_loss)]
            let fraction = at as f64 / total as f64;
            println!("quarantine: {fraction:.6}");
            println!("cause: {}", cause_at(source.bytes(), at));
        }
        _ => println!("quarantine: none"),
    }
    println!("bytes: {total}");
    println!("coverage: {:.6}", document.coverage());
    ExitCode::SUCCESS
}

/// What is at the byte where recognition stopped.
///
/// A quarantine figure says how much of a file was reachable. It does not say
/// what to fix, and over a corpus that is the difference between a number and
/// a list of work. Reported as the control word where there is one, because
/// those group — a hundred files stopped by `\catcode` are one problem — and
/// as a short excerpt otherwise, because inventing a cause is worse than
/// showing the bytes.
fn cause_at(bytes: &[u8], at: usize) -> String {
    let rest = &bytes[at.min(bytes.len())..];
    if rest.first() == Some(&b'\\') {
        let name: Vec<u8> = rest[1..]
            .iter()
            .take_while(|byte| byte.is_ascii_alphabetic())
            .copied()
            .collect();
        if !name.is_empty() {
            let name = String::from_utf8_lossy(&name);
            // `\begin{lstlisting}` and `\begin{verbatim}` are different
            // problems and collapsing them into `\begin` would hide that.
            if name == "begin"
                && let Some(open) = rest.get(6)
                && *open == b'{'
            {
                let environment: Vec<u8> = rest[7..]
                    .iter()
                    .take_while(|byte| **byte != b'}')
                    .copied()
                    .collect();
                return format!("\\begin{{{}}}", String::from_utf8_lossy(&environment));
            }
            return format!("\\{name}");
        }
    }
    let excerpt: String = String::from_utf8_lossy(&rest[..rest.len().min(40)])
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .collect();
    format!("bytes `{}`", excerpt.trim())
}

/// Emits, runs the TeX engine, and reports what it said against the source.
///
/// The engine reports against a file the author has never seen. Everything
/// here exists to close that gap: the message is the engine's, unchanged, and
/// the location beside it is the author's.
fn compile_command(args: &[String]) -> ExitCode {
    let Some(input) = args.first() else {
        eprintln!("usage: xtex compile <file.xtex>");
        return ExitCode::from(2);
    };

    if let Some(refusal) = refused_by_the_check(input, RevisionView::Final) {
        return refusal;
    }

    let loader = FileSystem {
        root: PathBuf::from("."),
    };
    let mut sources = Sources::new();
    let Ok(id) = loader.load(input, None, &mut sources) else {
        eprintln!("error: cannot read {input}");
        return ExitCode::from(2);
    };
    let document = parse(&sources, id);
    let mut table = SymbolTable::new();
    table.merge(&sources, &document);
    let Ok(emission) = emit_with_map(&sources, &document) else {
        eprintln!("error: {input} could not be emitted");
        return ExitCode::from(2);
    };

    let mut emitted = PathBuf::from("build").join(input);
    emitted.set_extension("tex");
    if let Some(dir) = emitted.parent()
        && let Err(error) = fs::create_dir_all(dir)
    {
        eprintln!("error: {}: {error}", dir.display());
        return ExitCode::from(2);
    }
    if let Err(error) = fs::write(&emitted, &emission.bytes) {
        eprintln!("error: {}: {error}", emitted.display());
        return ExitCode::from(2);
    }
    if let Err(error) = copy_figures(&sources, &document, &table, input, &emitted) {
        eprintln!("error: {error}");
        return ExitCode::from(2);
    }

    // The engine is named by the project rather than assumed. `AGENTS.md` §4
    // forbids proposing a dependency from memory, and an engine is one.
    let engine = tex_engine();
    let Ok(run) = Command::new(&engine)
        .args(["-X", "compile", "--keep-logs", "--outfmt", "pdf"])
        .arg(emitted.file_name().unwrap_or_default())
        .current_dir(emitted.parent().unwrap_or(Path::new(".")))
        .output()
    else {
        eprintln!("error: cannot run `{engine}`. Name another in xtex.toml under [tex] command.");
        return ExitCode::from(2);
    };

    let output = String::from_utf8_lossy(&run.stderr);
    let mut log = emitted.clone();
    log.set_extension("log");
    let log_text = fs::read_to_string(&log).ok();
    let name = emitted
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let records = xtex_core::blame::merge_records(Some(&output), log_text.as_deref(), &name);
    let translated = xtex_core::blame::translate(&records, &emission, &sources, &document, &table);
    let mut reported = 0usize;
    for record in &translated {
        reported += usize::from(report_record(record, &emitted));
    }

    if reported == 0 && run.status.success() {
        println!("{}: compiled with nothing to report", emitted.display());
    }
    if run.status.success() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Copies each figure a `\figure` block names to where the engine will look
/// for it (#200).
///
/// `xtex check` resolves a figure's `src` beside its own file or from the root
/// document's directory, as TeX does. The engine, though, runs beside the
/// emitted file in `build/`, and looks for the image there. So the paths are
/// taken from the check itself, the same ones XT1006 asks about, and each one
/// found is copied to the same relative path beside the emitted file: check
/// and compile then agree on what a figure is and where it lives.
///
/// A path whose copy would leave `build/` is not copied: one that is absolute
/// or climbs with `..`, and one whose destination passes through a symbolic
/// link already inside `build/`, which `fs::copy` would follow. `build/`
/// itself is where the emitted file was just written, so it is not
/// re-examined here.
fn copy_figures(
    sources: &Sources,
    document: &xtex_core::document::Document,
    table: &SymbolTable,
    input: &str,
    emitted: &Path,
) -> Result<(), String> {
    let mut named = Vec::new();
    check_documents(
        sources,
        std::slice::from_ref(document),
        table,
        |source, name| {
            named.push((source, name.to_owned()));
            true
        },
    );
    let root = Path::new(input).parent().unwrap_or(Path::new(""));
    let engine_dir = emitted.parent().unwrap_or(Path::new("."));
    for (source, name) in named {
        let relative = Path::new(&name);
        if !relative
            .components()
            .all(|part| matches!(part, Component::Normal(_) | Component::CurDir))
        {
            continue;
        }
        let beside = sources
            .get(source)
            .and_then(|s| Path::new(s.name()).parent().map(Path::to_path_buf))
            .unwrap_or_default();
        let Some(found) = [beside.join(relative), root.join(relative)]
            .into_iter()
            .find(|candidate| candidate.is_file())
        else {
            continue;
        };
        if passes_through_link(engine_dir, relative) {
            continue;
        }
        let target = engine_dir.join(relative);
        if let Some(dir) = target.parent() {
            fs::create_dir_all(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
        }
        fs::copy(&found, &target).map_err(|error| format!("{}: {error}", target.display()))?;
    }
    Ok(())
}

/// Whether any existing step below `dir` on the way to `dir/relative` is a
/// symbolic link. Checked just before the copy, so a link already inside
/// `build/` does not redirect it; one created in between by another process
/// is not covered.
fn passes_through_link(dir: &Path, relative: &Path) -> bool {
    let mut path = dir.to_path_buf();
    relative.components().any(|part| {
        path.push(part);
        fs::symlink_metadata(&path).is_ok_and(|meta| meta.file_type().is_symlink())
    })
}

/// The engine this project uses.
///
/// `tectonic` by default because it needs no installed distribution, and
/// replaceable in `xtex.toml` so the choice is the project's rather than ours.
fn tex_engine() -> String {
    fs::read_to_string("xtex.toml")
        .ok()
        .and_then(|text| {
            text.lines()
                .find_map(|line| line.trim().strip_prefix("command = ").map(str::to_owned))
        })
        .map_or_else(
            || "tectonic".to_owned(),
            |value| value.trim().trim_matches('"').to_owned(),
        )
}

/// Prints one translated record, and says whether it had a location to print.
fn report_record(record: &xtex_core::blame::Translated, emitted: &Path) -> bool {
    if record.kind == "unrecognised" {
        // Kept and printed unchanged. An engine's output is evidence, and a
        // line we cannot place is still a line it said.
        println!("{}", record.message);
        return false;
    }
    let label = if record.kind == "error" {
        "error[TEX]"
    } else {
        "warning[TEX]"
    };
    match &record.entity {
        Some((name, class, visual, amount)) => {
            // Decision 0018's sentences, in evidence order: the column when
            // the trace named exactly one cell, otherwise the entity.
            match (&record.column, amount) {
                (Some((index, content)), Some(amount)) => println!(
                    "{label}: {} `{name}` — column {index} does not fit; \"{content}\" runs {amount} past the declared width",
                    class.name(),
                ),
                (Some((index, content)), None) => println!(
                    "{label}: {} `{name}` — column {index} does not fit: \"{content}\"",
                    class.name(),
                ),
                (None, Some(amount)) => println!(
                    "{label}: {} `{name}` {} by {amount}",
                    class.name(),
                    visual.name()
                ),
                (None, None) => println!("{label}: {} `{name}` {}", class.name(), visual.name()),
            }
            println!("  TeX said: {}", record.message);
        }
        None => println!("{label}: {}", record.message),
    }
    if let Some(line) = record.emitted_line {
        println!("  emitted at {}:{line}", emitted.display());
    }
    match &record.span {
        Some(span) => println!(
            "  corresponds to {}:{}:{}",
            span.file, span.line, span.column
        ),
        None => println!("  corresponds to an unmapped position"),
    }
    if let Some(blame) = record.blame {
        println!("  blame: {}", blame.as_str());
    }
    true
}
