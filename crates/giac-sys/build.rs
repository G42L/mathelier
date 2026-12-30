//! Compiles Giac for whichever target Cargo is building,
//! then links the GMP/MPFR archives that ship in GeoGebra's Giac repository.

use std::{
    env, fs,
    path::{Path, PathBuf},
};

// Same list as GIAC_SOURCES in Giac's CMakeLists.txt.
const SOURCES: &[&str] = &[
    "alg_ext.cc", "cocoa.cc", "csturm.cc", "derive.cc", "desolve.cc", "ezgcd.cc", "gauss.cc",
    "gausspol.cc", "gen.cc", "global.cc", "help.cc", "identificateur.cc", "ifactor.cc", "index.cc",
    "input_lexer.cc", "input_parser.cc", "intg.cc", "intgab.cc", "isom.cc", "lin.cc", "maple.cc",
    "mathml.cc", "misc.cc", "modfactor.cc", "modpoly.cc", "moyal.cc", "opengl.cc", "pari.cc",
    "permu.cc", "plot.cc", "plot3d.cc", "prog.cc", "quater.cc", "risch.cc", "rpn.cc", "series.cc",
    "solve.cc", "sparse.cc", "subst.cc", "sym2poly.cc", "symbolic.cc", "tex.cc", "threaded.cc",
    "ti89.cc", "tinymt32.cc", "TmpFGLM.cpp", "TmpLESystemSolver.cpp", "unary.cc", "usual.cc",
    "vecteur.cc",
];

const DEFINES: &[(&str, Option<&str>)] = &[
    ("HAVE_NO_HOME_DIRECTORY", None),
    ("GIAC_GGB", None),
    ("IN_GIAC", None),
    ("HAVE_LIB_PTHREAD", None),
    ("GIAC_GENERIC_CONSTANTS", None),
    ("TIMEOUT", None),
    ("SIZEOF_VOID_P", Some("8")),
    ("HAVE_LIBMPFR", None),
    ("VERSION", Some("\"mathelier\"")),
    ("HAVE_SYS_TIMES_H", None),
    ("HAVE_UNISTD_H", None),
    ("HAVE_SYS_TIME_H", None),
    ("HAVE_SYSCONF", None),
];

/// Corrections to Giac: file, the text before which to insert, and what.
const FIXES: &[(&str, &str, &str)] = &[
    // Looks for the smallest and largest value of an expression and overlooks
    // the poles of a tangent, so that abs(tan(x+6)) became -tan(x+6).
    (
        "alg_ext.cc",
        "    if (range[0]==minus_inf || range[1]==plus_inf){\n      // periodic function?",
        r#"    {
      vecteur tans=lop(expr,at_tan);
      for (unsigned i=0;i<tans.size();++i){
	gen arg=tans[i]._SYMBptr->feuille,a,b;
	if (!contains(arg,var))
	  continue;
	if (is_inf(range[0]) || is_inf(range[1]) || !is_linear_wrt(arg,var,a,b,contextptr))
	  return undef;
	gen from=evalf_double(a*range[0]+b,1,contextptr),to=evalf_double(a*range[1]+b,1,contextptr);
	if (from.type!=_DOUBLE_ || to.type!=_DOUBLE_ || std::floor(from._DOUBLE_val/M_PI+0.5)!=std::floor(to._DOUBLE_val/M_PI+0.5))
	  return undef;
      }
    }
"#,
    ),
    // For z<0 it is the integral of the real power, whose sign depends on the
    // power: integrate(x*exp(x^3),x,-1,1) was -1.13 instead of 0.43.
    (
        "usual.cc",
        "      return regularize?std::exp(-lngamma(s))*zs:zs;",
        r#"      for (int q=1;q<100;q+=2){
	double p=std::floor(s*q+0.5);
	if (std::fabs(s*q-p)<1e-11*q){
	  if (std::fmod(p,2)==0)
	    zs=-zs;
	  break;
	}
      }
"#,
    ),
];

/// Writes corrected copies of Giac's files and returns their folder.
fn with_fixes(cpp: &Path) -> PathBuf {
    let folder = PathBuf::from(env::var("OUT_DIR").unwrap()).join("fixed");
    fs::create_dir_all(&folder).unwrap();
    for (file, before, addition) in FIXES {
        let copy = folder.join(file);
        let text = fs::read_to_string(cpp.join(file)).unwrap();
        assert_eq!(text.matches(before).count(), 1, "Giac's {file} changed; check the fix in build.rs");
        fs::write(copy, text.replace(before, &format!("{addition}{before}"))).unwrap();
    }
    folder
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=GIAC_DIR");

    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let giac = env::var("GIAC_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| manifest.join("../../third_party/giac"));
    assert!(
        giac.join("src/giac/cpp/gen.cc").exists(),
        "Giac sources not found in {}. Run scripts/fetch-giac.sh first.",
        giac.display()
    );

    let os = env::var("CARGO_CFG_TARGET_OS").unwrap();
    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    let android = os == "android";
    let prebuilt = match (os.as_str(), arch.as_str()) {
        ("android", "aarch64") => giac.join("src/jni/prebuilt/android/aarch64"),
        ("android", "x86_64") => manifest.join("../../third_party/gmp-android-x86_64/lib"),
        ("linux", "x86_64") => giac.join("src/jni/prebuilt/linux/x86-64"),
        _ => panic!("no GMP/MPFR for {os}/{arch}; supported: Android on aarch64 and x86_64, Linux on x86_64"),
    };
    assert!(
        prebuilt.join("libmpfr.a").exists(),
        "GMP and MPFR not found in {}. Run scripts/build-gmp-x86_64.sh first.",
        prebuilt.display()
    );
    let android_headers = match arch.as_str() {
        "aarch64" => giac.join("src/giac/headers/android/arm-v8"),
        _ => manifest.join("../../third_party/gmp-android-x86_64/include"),
    };

    let configure = |b: &mut cc::Build| {
        // The Android GMP/MPFR headers must win over the generic ones.
        if android {
            b.include(&android_headers).define("NO_BSD", None);
        }
        b.include(giac.join("src/giac/headers"))
            .opt_level(2)
            .debug(false)
            .warnings(false)
            .pic(true)
            .flag("-fno-strict-aliasing")
            .flag("-w");
        for (k, v) in DEFINES {
            b.define(k, *v);
        }
    };

    let cpp = giac.join("src/giac/cpp");

    // Tells cas-giac how to compile code that includes Giac's headers. The
    // flags must match, because they change the layout of Giac's classes.
    let mut flags = vec!["-std=c++11".to_string(), "-fpermissive".into(), "-w".into()];
    if android {
        flags.push(format!("-I{}", android_headers.display()));
        flags.push("-DNO_BSD".into());
    }
    flags.push(format!("-I{}", giac.join("src/giac/headers").display()));
    for (k, v) in DEFINES {
        flags.push(v.map_or(format!("-D{k}"), |v| format!("-D{k}={v}")));
    }
    println!("cargo:cxxflags={}", flags.join("\x1f"));

    // Linked in this order: giac -> font -> mpfr -> gmp.
    let mut lib = cc::Build::new();
    configure(&mut lib);
    lib.cpp(true).std("c++11").flag("-fpermissive");
    // Static C++ runtime on Android: a single .so to ship.
    if android {
        lib.cpp_link_stdlib("c++_static");
    }
    let fixed = with_fixes(&cpp);
    lib.files(SOURCES.iter().map(|f| match fixed.join(f) {
        path if path.exists() => path,
        _ => cpp.join(f),
    }));
    lib.compile("giac");

    let mut font = cc::Build::new();
    configure(&mut font);
    font.file(cpp.join("freeglut_stroke_roman.c")).compile("giacfont");

    println!("cargo:rustc-link-search=native={}", prebuilt.display());
    println!("cargo:rustc-link-lib=static=mpfr");
    println!("cargo:rustc-link-lib=static=gmp");
    if android {
        println!("cargo:rustc-link-lib=c++abi");
    }
}
