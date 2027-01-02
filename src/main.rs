mod cli;

fn main() {
    if let Err(error) = cli::run() {
        eprintln!("waveycord-mod: {error}");
        std::process::exit(1);
    }
}
