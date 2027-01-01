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
    // build date (UTC, YYYY-MM-DD) for the title screen; no date crate: civil-from-days (H. Hinnant)
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
    let z = secs / 86400 + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    println!("cargo:rustc-env=FOURTRIS_BUILD_DATE={:04}-{:02}-{:02}", y, m, d);
    println!("cargo:rerun-if-changed=src");
}
