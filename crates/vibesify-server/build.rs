fn main() {
    println!("cargo:rerun-if-changed=../../frontend");
    println!("cargo:rerun-if-changed=templates");
}
