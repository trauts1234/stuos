// build.rs

fn main() {

    //src conversion

    for x in ["memory", "limine", "limine_settings"] {
        bindgen::Builder::default()
        .use_core()
        .header(format!("src/{}.h", x))
        .clang_arg("-I../abi/")
        .generate()
        .expect("Unable to generate bindings")
        .write_to_file(format!("src/{}.rs", x))
        .expect("Couldn't write bindings");
    }
}