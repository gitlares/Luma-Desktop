fn main() {
    #[cfg(feature = "vulkan-lab")]
    compile_shader();
}

#[cfg(feature = "vulkan-lab")]
fn compile_shader() {
    use naga::{back::spv, valid::*};
    println!("cargo:rerun-if-changed=src/vulkan.wgsl");
    let source = include_str!("src/vulkan.wgsl");
    let module = naga::front::wgsl::parse_str(source)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
    let info = Validator::new(ValidationFlags::all(), Capabilities::all())
        .validate(&module)
        .expect("validate Vulkan shader");
    let words = spv::write_vec(&module, &info, &Default::default(), None).expect("emit SPIR-V");
    let bytes: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    std::fs::write(out.join("luma.spv"), bytes).unwrap();
}
