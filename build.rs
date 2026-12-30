fn main() {
    // look for libsteam_api.so next to the binary
    println!("cargo:rustc-link-arg=-Wl,-rpath,$ORIGIN");
}
