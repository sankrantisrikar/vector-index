mod bench;
mod datasets;
mod measure;
mod report;
mod serve;

use std::error::Error;
use std::process::ExitCode;

const HELP: &str = "\
vindex serve [PORT] [--open]   show the demo page
vindex bench NAME...           recall, filter, tune, dimensions, selection or threads
vindex report [--check]        copy the numbers in results/ into the documents
vindex fingerprint             one number for the demo's graphs, to compare with a browser";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match run(&arguments) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run(arguments: &[&str]) -> Result<(), Box<dyn Error>> {
    match arguments {
        ["serve", rest @ ..] => {
            let port = rest.iter().find(|word| !word.starts_with("--")).map_or(Ok(0), |port| port.parse())?;
            serve::run(port, rest.contains(&"--open"))
        }
        ["bench", names @ ..] if !names.is_empty() => names.iter().try_for_each(|name| bench::run(name)),
        ["report"] => report::run(false),
        ["report", "--check"] => report::run(true),
        ["fingerprint"] => {
            println!("{}", fingerprint());
            Ok(())
        }
        _ => Err(HELP.into()),
    }
}

fn fingerprint() -> u32 {
    let mut demo = wasm::Demo::new(vector_index::data::Shape::Uniform);
    demo.grow(usize::MAX / 2);
    demo.fingerprint()
}
