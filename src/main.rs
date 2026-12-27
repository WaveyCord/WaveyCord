use std::{env, io};
use waveycord_mod::{
    elf,
    engine::{
        image::Image,
        index::Index,
        patch::{self, Discord, Version},
    },
    plugins,
};

fn main() {
    if let Err(error) = run() {
        eprintln!("waveycord-mod: {error}");
        std::process::exit(1);
    }
}

fn run() -> io::Result<()> {
    let mut args = env::args_os().skip(1);
    match args.next().as_deref().and_then(|arg| arg.to_str()) {
        Some("plugins") => {
            for plugin in plugins::PLUGINS.iter() {
                let state = match plugin.start {
                    Some(_) => "works",
                    None => "still to come",
                };
                println!("{} ({state}), {}", plugin.name, plugins::CREDIT);
                println!("  {}", plugin.description);
            }
            Ok(())
        }
        Some("launch") => platform::launch(args),
        Some("libs") => {
            let binary = args
                .next()
                .ok_or_else(|| io::Error::other("libs requires a Phoenix executable path"))?;
            let bytes = std::fs::read(binary)?;
            let libraries = waveycord_mod::host::libraries(&bytes);
            println!("Rust library evidence (not a complete dependency list):");
            for library in &libraries {
                println!(
                    "{} {} [source path at {:#x}]",
                    library.name,
                    library.version.unwrap_or("version unknown"),
                    library.evidence_offset
                );
            }
            println!(
                "{} entries. Static Rust crates cannot be imported as Cargo dependencies from an executable.",
                libraries.len()
            );
            Ok(())
        }
        Some("prepare") => {
            let binary = args
                .next()
                .ok_or_else(|| io::Error::other("prepare requires a Phoenix executable path"))?;
            updates::prepare(std::path::Path::new(&binary))
        }
        Some("check") => {
            let binary = args
                .next()
                .ok_or_else(|| io::Error::other("check requires a Phoenix executable path"))?;
            let mut rest = args.collect::<Vec<_>>();
            let json = rest.iter().position(|arg| arg == "--json");
            let json = json.map(|at| rest.remove(at)).is_some();
            let version = rest.into_iter().next().map(|text| {
                let version = text.to_str().and_then(Version::parse);
                version.ok_or_else(|| io::Error::other("a version looks like 2.0.102227"))
            });
            check(std::path::Path::new(&binary), version.transpose()?, json)
        }
        Some("watch") => {
            if args.next().as_deref() == Some(std::ffi::OsStr::new("stop")) {
                updates::stop()
            } else {
                updates::watch()
            }
        }
        Some("inspect") => {
            let file = args
                .next()
                .ok_or_else(|| io::Error::other("inspect requires a Phoenix binary path"))?;
            let bytes = std::fs::read(file)?;
            let image = elf::Image::parse(&bytes)?;
            for (id, kind) in [
                ("$Root", 0),
                ("developer_section", 1),
                ("experiments_sidebar_item", 2),
                ("experiments_panel", 3),
                ("experiments_category", 6),
                ("data_usage_disclaimer_setting", 12),
            ] {
                println!("{id}: {:#x}", image.descriptor(id, kind)?);
            }
            Ok(())
        }
        // For `scripts/macos-test.sh`, as macOS comes with nothing that reads Brotli.
        #[cfg(target_os = "macos")]
        Some("unbrotli") => {
            let mut from = io::stdin().lock();
            brotli_decompressor::BrotliDecompress(&mut from, &mut io::stdout().lock())
        }
        Some("install") => install::install(false),
        Some("uninstall") => {
            install::install(true)?;
            updates::stop()
        }
        None | Some("--help") | Some("-h") => {
            println!(
                "waveycord-mod — native Phoenix mod\n\n\
                  plugins           List plugins and integration status\n\
                  libs <binary>     Report embedded Rust libraries and version evidence\n\
                 inspect <binary>  Locate native settings descriptors without modifying anything\n\
                  launch [args...]  Start Phoenix with the native settings adapter\n\n\
                  prepare <binary>  Validate hooks before a downloaded update starts\n\
                  check <binary> [version] [--json]  Tell which plugins a version of Discord would break\n\
                  watch [stop]      Run or stop background update preparation\n\n\
                 install           Add a separate Waveycord application shortcut\n\
                 uninstall         Remove only Waveycord's shortcuts\n\n\
                  Unsupported native layouts are left unmodified."
            );
            Ok(())
        }
        _ => Err(io::Error::other("unknown command; use --help")),
    }
}

/// Writes a table, or JSON, of what plugins need of Discord, and fails if any of it is missing.
fn check(binary: &std::path::Path, version: Option<Version>, json: bool) -> io::Result<()> {
    let index = Index::new(Image::open(binary)?).map_err(io::Error::other)?;
    let version = version.or_else(|| Version::of(binary));
    let parts = patch::check(&waveycord_mod::patches(), &Discord::new(&index, version));
    if json {
        println!("{:#}", waveycord_mod::report::json(&parts));
    } else {
        table(&parts);
    }
    let broken = parts.iter().filter(|part| part.problem.is_some()).count();
    if broken > 0 {
        return Err(io::Error::other(format!(
            "{broken} of {} parts would not work",
            parts.len()
        )));
    }
    Ok(())
}

fn table(parts: &[patch::Fit]) {
    println!("| Part of Discord | Works | Plugins that need it |\n| --- | --- | --- |");
    for part in parts {
        let works = part.problem.as_ref().map_or("yes".into(), |problem| {
            format!("**no**, {}", problem.replace('|', "/"))
        });
        println!(
            "| {} | {works} | {} |",
            part.name,
            waveycord_mod::needing(part).join(", ")
        );
    }
}

#[cfg_attr(target_os = "windows", path = "windows/install.rs")]
mod install;
#[cfg_attr(target_os = "windows", path = "windows/platform.rs")]
mod platform;
#[cfg(target_os = "linux")]
mod recovery;
#[cfg_attr(target_os = "windows", path = "windows/updates.rs")]
mod updates;

/// What Windows is told of a command that is still to be written for it.
#[cfg(target_os = "windows")]
fn unwritten(what: &str) -> io::Error {
    io::Error::other(format!(
        "{what} is not written for Windows yet, see docs/windows.md"
    ))
}
