use std::env;
use std::process;

fn print_help() {
    println!(
        "nordarch 0.1.0 — Lokalt, deterministiskt arkitekturverktyg\n\
         \n\
         Användning:\n\
           nordarch --version | -V    Visa version\n\
           nordarch --help    | -h    Visa hjälptext\n\
         \n\
         Kommande Fas 1-kommandon (Etapp 3–4):\n\
           check, overview, find, focus, impact, path, ui"
    );
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.as_slice() {
        [flag] if flag == "--version" || flag == "-V" => {
            println!("nordarch {}", env!("CARGO_PKG_VERSION"));
        }
        [flag] if flag == "--help" || flag == "-h" => {
            print_help();
        }
        [] => {
            print_help();
        }
        _ => {
            eprintln!(
                "Okänt kommando eller flagga: {}. Kör `nordarch --help`.",
                args.join(" ")
            );
            process::exit(2);
        }
    }
}
