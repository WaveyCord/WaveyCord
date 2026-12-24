use std::{env, io};
use waveycord_mod::{elf::Image, plugins};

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
                println!("{} ({state}), by {}", plugin.name, plugin.author_names());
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
            let image = Image::parse(&bytes)?;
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
mod install;
mod platform;
mod updates;
