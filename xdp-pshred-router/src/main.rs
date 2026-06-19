use std::{fs, path::PathBuf};

use anyhow::{Context as _, bail};
use aya::{
    maps::{Array, DevMap, HashMap},
    programs::{Xdp, XdpFlags},
};
use clap::Parser;
use log::debug;
use tokio::{signal, time};
use xdp_pshred_router_common::{DEFAULT_UDP_PORT, NUM_PROPOSERS};

#[derive(Debug, Parser)]
#[command(author, version, about = "XDP pshred router keyed by proposer_index")]
struct Opt {
    #[arg(long, default_value = "eth0")]
    iface: String,

    #[arg(long, default_value_t = DEFAULT_UDP_PORT)]
    port: u32,

    #[arg(
        long,
        value_delimiter = ',',
        default_value = "veth0,veth1,veth2,veth3,veth4,veth5,veth6,veth7,veth8,veth9,veth10,veth11,veth12,veth13,veth14,veth15"
    )]
    redirect_ifaces: Vec<String>,

    #[arg(long)]
    skb_mode: bool,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let opt = Opt::parse();
    env_logger::init();
    raise_memlock_rlimit();

    if opt.redirect_ifaces.len() != NUM_PROPOSERS as usize {
        bail!(
            "expected {} redirect interfaces, got {}",
            NUM_PROPOSERS,
            opt.redirect_ifaces.len()
        );
    }

    let mut ebpf = aya::Ebpf::load(aya::include_bytes_aligned!(concat!(
        env!("OUT_DIR"),
        "/xdp-pshred-router"
    )))?;

    let flags = if opt.skb_mode {
        XdpFlags::SKB_MODE
    } else {
        XdpFlags::default()
    };

    let program: &mut Xdp = ebpf
        .program_mut("xdp_pshred_router")
        .context("missing xdp_pshred_router program")?
        .try_into()?;
    program.load()?;
    program
        .attach(&opt.iface, flags)
        .with_context(|| format!("failed to attach XDP program to {}", opt.iface))?;

    configure_port(&mut ebpf, opt.port)?;
    configure_redirects(&mut ebpf, &opt.redirect_ifaces)?;

    let counts: HashMap<_, u32, u64> =
        HashMap::try_from(ebpf.map("COUNT").context("missing COUNT map")?)?;

    println!(
        "attached xdp_pshred_router to {} on UDP port {}",
        opt.iface, opt.port
    );
    println!("waiting for Ctrl-C...");
    print_counts(counts).await
}

fn raise_memlock_rlimit() {
    let limit = libc::rlimit {
        rlim_cur: libc::RLIM_INFINITY,
        rlim_max: libc::RLIM_INFINITY,
    };
    let ret = unsafe { libc::setrlimit(libc::RLIMIT_MEMLOCK, &limit) };
    if ret != 0 {
        debug!("failed to raise RLIMIT_MEMLOCK: {ret}");
    }
}

fn configure_port(ebpf: &mut aya::Ebpf, port: u32) -> anyhow::Result<()> {
    let mut dst_port: Array<_, u32> =
        Array::try_from(ebpf.map_mut("DST_PORT").context("missing DST_PORT map")?)?;
    dst_port.set(0, port, 0)?;
    Ok(())
}

fn configure_redirects(ebpf: &mut aya::Ebpf, redirect_ifaces: &[String]) -> anyhow::Result<()> {
    let mut redirect_map: DevMap<_> = DevMap::try_from(
        ebpf.map_mut("REDIRECT_MAP")
            .context("missing REDIRECT_MAP map")?,
    )?;

    for (slot, iface) in redirect_ifaces.iter().enumerate() {
        let ifindex = read_ifindex(iface)
            .with_context(|| format!("failed to read ifindex for redirect interface {iface}"))?;
        redirect_map.set(slot as u32, ifindex, None, 0)?;
    }

    Ok(())
}

fn read_ifindex(iface: &str) -> anyhow::Result<u32> {
    let path = PathBuf::from("/sys/class/net").join(iface).join("ifindex");
    let ifindex = fs::read_to_string(&path)?.trim().parse()?;
    Ok(ifindex)
}

async fn print_counts(mut counts: HashMap<aya::maps::MapData, u32, u64>) -> anyhow::Result<()> {
    let width = 9;

    print!("{:>10} |", "Proposer");
    for proposer in 0..NUM_PROPOSERS {
        print!(" {:width$} |", proposer);
    }
    println!();

    let start = time::Instant::now();
    let mut interval = time::interval(time::Duration::from_secs(10));

    loop {
        tokio::select! {
            _ = signal::ctrl_c() => {
                println!("exiting...");
                return Ok(());
            }
            _ = interval.tick() => {
                let elapsed = start.elapsed().as_secs();
                print!("{:>10} |", format!("{elapsed}s"));
                for proposer in 0..NUM_PROPOSERS {
                    match counts.get(&proposer, 0) {
                        Ok(count) => print!(" {:width$} |", count),
                        Err(_) => print!(" {:width$} |", 0),
                    }
                }
                println!();
            }
        }
    }
}
