//! Collects the Python files that are compiled into the library: the parts of
//! the standard library that make sense without files and network, and ours.

use std::path::Path;
use std::{env, fs};

const MODULES: &[&str] = &[
    "__future__", "_collections_abc", "_opcode_metadata", "_py_warnings", "_pydatetime", "_pydecimal",
    "_pylong", "_strptime", "_weakrefset", "abc", "annotationlib", "ast", "base64", "bisect", "calendar", "cmd",
    "codecs", "codeop", "colorsys", "contextlib", "contextvars", "copy", "copyreg", "csv", "dataclasses", "datetime", "decimal", "difflib",
    "dis", "enum", "fnmatch", "fractions", "functools", "genericpath", "graphlib", "hashlib", "heapq", "inspect",
    "io", "keyword", "linecache", "locale", "numbers", "opcode", "operator", "posixpath", "pprint", "random",
    "reprlib", "secrets", "hmac", "stat", "statistics", "struct", "textwrap", "timeit", "token", "tokenize",
    "traceback", "types", "typing", "warnings", "weakref", "_colorize", "_ast_unparse", "_sitebuiltins", "stringprep",
];
const PACKAGES: &[&str] = &["collections", "importlib", "json", "re", "string"];
const ENCODINGS: &[&str] = &["__init__", "aliases", "ascii", "latin_1", "utf_8", "utf_16", "raw_unicode_escape", "unicode_escape"];

fn main() {
    let library = Path::new(rustpython_pylib::LIB_PATH);
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("lib");
    let _ = fs::remove_dir_all(&out);
    fs::create_dir_all(out.join("encodings")).unwrap();
    let copy = |from: &Path, to: &Path| {
        fs::copy(from, to).unwrap_or_else(|e| panic!("{}: {e}", from.display()));
    };
    for m in MODULES {
        copy(&library.join(format!("{m}.py")), &out.join(format!("{m}.py")));
    }
    for m in ENCODINGS {
        copy(&library.join(format!("encodings/{m}.py")), &out.join(format!("encodings/{m}.py")));
    }
    for p in PACKAGES {
        copy_package(&library.join(p), &out.join(p));
    }
    for file in fs::read_dir("py").unwrap() {
        let file = file.unwrap().path();
        copy(&file, &out.join(file.file_name().unwrap()));
    }
    let code = format!(
        "rustpython_derive::py_freeze!(dir = {:?}, crate_name = \"rustpython_compiler_core\")",
        out.to_str().unwrap()
    );
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("frozen.rs"), code).unwrap();
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=py");
}

fn copy_package(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let target = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copy_package(&path, &target);
        } else if path.extension().is_some_and(|e| e == "py") {
            fs::copy(&path, &target).unwrap();
        }
    }
}
