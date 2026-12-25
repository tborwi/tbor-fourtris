// Copies the private photo-face table (private/faces.rs, git-ignored) into the build, or the public one (src/faces_public.rs) if absent.
use std::{env, fs, path::Path};

fn main() {
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("faces.rs");
    let private = Path::new("private/faces.rs");
    println!("cargo:rerun-if-changed=private/faces.rs");
    println!("cargo:rerun-if-changed=src/faces_public.rs");
    let src = fs::read_to_string(private)
        .unwrap_or_else(|_| fs::read_to_string("src/faces_public.rs").unwrap());
    fs::write(out, src).unwrap();
}
