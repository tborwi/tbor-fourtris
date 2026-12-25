//! Photo-face player icons. The real table (family photos) is private: `private/faces.rs`, git-ignored, made by
//! tools/faces_build.py. build.rs copies it in when present; without it (a public checkout) only TREVOR (faces_public.rs).
include!(concat!(env!("OUT_DIR"), "/faces.rs"));
