use std::{env, fs, process};

use potoo_glossa_interpreter::{ConsoleHost, run};

fn main() {
    let mut arguments = env::args_os();
    let executable = arguments.next().unwrap_or_default();
    let Some(path) = arguments.next() else {
        eprintln!("Usage: {} <program.glossa>", executable.to_string_lossy());
        process::exit(2);
    };
    if arguments.next().is_some() {
        eprintln!("Usage: {} <program.glossa>", executable.to_string_lossy());
        process::exit(2);
    }

    let source = match fs::read_to_string(&path) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("{}: {error}", path.to_string_lossy());
            process::exit(1);
        }
    };

    if let Err(error) = run(&source, &mut ConsoleHost) {
        eprintln!("{}: {error}", path.to_string_lossy());
        process::exit(1);
    }
}
