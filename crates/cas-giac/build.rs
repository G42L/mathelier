//! Compiles the C bridge with the same flags as Giac itself.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=cpp");
    let flags = std::env::var("DEP_GIAC_CXXFLAGS").expect("set by giac-sys");
    let mut bridge = cc::Build::new();
    bridge.cpp(true).cpp_link_stdlib(None).opt_level(2).debug(false).pic(true).warnings(false);
    for flag in flags.split('\x1f') {
        bridge.flag(flag);
    }
    bridge.file("cpp/giac_bridge.cc").compile("giacbridge");
}
