fn main() {
    let _ = aya_build::emit_bpf_target_arch_cfg();
    println!("cargo:rerun-if-changed=src/main.rs");
}
