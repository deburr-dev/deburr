use std::{env, error::Error, fs, path::PathBuf};

// This list is the distribution's admission boundary, not a runtime pack search.
const BUILTINS: [&str; 7] = [
    "atuin", "helix", "herdr", "starship", "strop", "tuicr", "tuios",
];

fn main() {
    if let Err(error) = compile_packs() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

fn compile_packs() -> Result<(), Box<dyn Error>> {
    let out = PathBuf::from(env::var_os("OUT_DIR").ok_or("missing Cargo output directory")?);
    let mut includes = String::from("&[\n");
    for id in BUILTINS {
        let path = format!("../../packs/{id}/pack.toml");
        println!("cargo:rerun-if-changed={path}");
        let source = fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?;
        let pack = deburr_model::compile(&source)
            .map_err(|e| deburr_cli::pack_error(&path, &source, &e))?;
        let name = format!("{id}.pack");
        fs::write(out.join(&name), pack.bytes())?;
        includes.push_str(&format!("    (\"{id}\", include_bytes!(\"{name}\")),\n"));
    }
    includes.push(']');
    fs::write(out.join("builtins.rs"), includes)?;
    Ok(())
}
