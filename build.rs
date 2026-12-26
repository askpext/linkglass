fn main() {
    cc::Build::new()
        .cpp(true)
        .flag("/std:c++17")
        .file("src/network.cpp")
        .compile("network");
    println!("cargo:rerun-if-changed=src/network.cpp");
    for lib in ["iphlpapi", "wlanapi", "ws2_32", "ole32", "winhttp"] {
        println!("cargo:rustc-link-lib={lib}");
    }
}
