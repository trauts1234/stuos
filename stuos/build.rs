// build.rs

use bindgen::MacroTypeVariation;

fn main() {
    //uapi conversion
    for x in ["syscalls", "errno"] {
        
        bindgen::Builder::default()
            .use_core()
            .header(format!("../abi/uapi/{}.h", x))
            .default_macro_constant_type(MacroTypeVariation::Signed)
            .generate()
            .expect("Unable to generate bindings")
            .write_to_file(format!("src/rs_uapi/{}.rs", x))
            .expect("Couldn't write bindings");
    }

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