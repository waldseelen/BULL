fn main() {
    for name in ["resources", "assets"] {
        println!("cargo:rerun-if-changed={name}");
    }
    // WinLibs includes a second executable manifest by default. Preserve its other linker inputs.
    let output = std::process::Command::new("gcc")
        .arg("-dumpspecs")
        .output()
        .expect("GNU gcc required");
    let specs = String::from_utf8_lossy(&output.stdout);
    let mut lines = specs.lines();
    if lines.any(|l| l == "*endfile:")
        && let Some(line) = lines.next()
        && line.contains("default-manifest.o")
    {
        let path = format!("{}/bull.specs", std::env::var("OUT_DIR").unwrap());
        let body = line.replace("%{!shared:%:if-exists(default-manifest.o%s)}", "");
        std::fs::write(&path, format!("*endfile:\n{body}\n\n"))
            .expect("write local resource link settings");
        println!("cargo:rustc-link-arg-bin=bull-native=-specs={path}");
    }
    let file = format!("{}/bull.o", std::env::var("OUT_DIR").unwrap());
    let status = std::process::Command::new("windres")
        .args(["-I.", "-i", "resources/bull.rc", "-O", "coff", "-o", &file])
        .status()
        .expect("windres required");
    assert!(status.success(), "resource compilation failed");
    println!("cargo:rustc-link-arg-bin=bull-native={file}");
}
