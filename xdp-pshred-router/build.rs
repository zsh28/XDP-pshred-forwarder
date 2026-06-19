fn main() -> anyhow::Result<()> {
    aya_build::build_ebpf(
        [aya_build::Package {
            name: "xdp-pshred-router-ebpf",
            root_dir: "../xdp-pshred-router-ebpf",
            ..Default::default()
        }],
        aya_build::Toolchain::default(),
    )?;
    println!("cargo:rerun-if-changed=../xdp-pshred-router-ebpf/src/main.rs");
    Ok(())
}
