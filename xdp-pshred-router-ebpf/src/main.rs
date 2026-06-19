#![no_std]
#![no_main]

use core::mem;

use aya_ebpf::{
    bindings::xdp_action,
    macros::{map, xdp},
    maps::{Array, DevMap, HashMap},
    programs::XdpContext,
};
use network_types::{
    eth::{EthHdr, EtherType},
    ip::{IpProto, Ipv4Hdr},
    udp::UdpHdr,
};
use xdp_pshred_router_common::{NUM_PROPOSERS, PShredPrefix};

#[cfg(not(test))]
#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[map]
static DST_PORT: Array<u32> = Array::<u32>::with_max_entries(1, 0);

#[map]
static REDIRECT_MAP: DevMap = DevMap::with_max_entries(NUM_PROPOSERS, 0);

#[map]
static COUNT: HashMap<u32, u64> = HashMap::<u32, u64>::with_max_entries(NUM_PROPOSERS, 0);

const IPV4_MIN_IHL: usize = 5;
const UDP_PROTO_OFFSET: usize = EthHdr::LEN + 9;

#[inline(always)]
fn ptr_at<T>(ctx: &XdpContext, offset: usize) -> Result<*const T, ()> {
    let start = ctx.data();
    let end = ctx.data_end();
    let len = mem::size_of::<T>();

    if start + offset + len > end {
        return Err(());
    }

    Ok((start + offset) as *const T)
}

#[inline(always)]
fn read_u8(ctx: &XdpContext, offset: usize) -> Result<u8, ()> {
    let ptr = ptr_at::<u8>(ctx, offset)?;
    Ok(unsafe { *ptr })
}

#[xdp]
pub fn xdp_pshred_router(ctx: XdpContext) -> u32 {
    match try_xdp_pshred_router(ctx) {
        Ok(action) => action,
        Err(_) => xdp_action::XDP_ABORTED,
    }
}

fn try_xdp_pshred_router(ctx: XdpContext) -> Result<u32, ()> {
    let ethhdr = match ptr_at::<EthHdr>(&ctx, 0) {
        Ok(ptr) => ptr,
        Err(_) => return Ok(xdp_action::XDP_DROP),
    };

    match unsafe { (*ethhdr).ether_type() } {
        Ok(EtherType::Ipv4) => {}
        _ => return Ok(xdp_action::XDP_PASS),
    }

    let ipv4hdr = match ptr_at::<Ipv4Hdr>(&ctx, EthHdr::LEN) {
        Ok(ptr) => ptr,
        Err(_) => return Ok(xdp_action::XDP_DROP),
    };

    let proto = match unsafe { (*ipv4hdr).proto() } {
        Ok(proto) => proto,
        Err(_) => return Ok(xdp_action::XDP_DROP),
    };
    if proto != IpProto::Udp {
        return Ok(xdp_action::XDP_PASS);
    }

    let version_ihl = read_u8(&ctx, EthHdr::LEN)?;
    let ihl = ((version_ihl & 0x0f) as usize) * 4;
    if ihl < IPV4_MIN_IHL * 4 {
        return Ok(xdp_action::XDP_DROP);
    }

    // Ensure any IPv4 options are inside the packet before calculating the UDP offset.
    let _ = ptr_at::<u8>(&ctx, EthHdr::LEN + ihl - 1)?;
    let udp_offset = EthHdr::LEN + ihl;

    // Keep the explicit protocol byte read close to the dynamic-header path so the verifier
    // sees both fixed and dynamic IPv4 handling as bounded packet accesses.
    let _ = read_u8(&ctx, UDP_PROTO_OFFSET)?;

    let udphdr = match ptr_at::<UdpHdr>(&ctx, udp_offset) {
        Ok(ptr) => ptr,
        Err(_) => return Ok(xdp_action::XDP_DROP),
    };

    let packet_port = unsafe { (*udphdr).dst_port() };
    let expected_port = match DST_PORT.get(0) {
        Some(port) => *port as u16,
        None => return Ok(xdp_action::XDP_PASS),
    };
    if packet_port != expected_port {
        return Ok(xdp_action::XDP_PASS);
    }

    let pshred_offset = udp_offset + UdpHdr::LEN;
    let pshred_ptr = match ptr_at::<PShredPrefix>(&ctx, pshred_offset) {
        Ok(ptr) => ptr,
        Err(_) => return Ok(xdp_action::XDP_DROP),
    };
    let pshred = unsafe { core::ptr::read_unaligned(pshred_ptr) };
    let proposer_index = pshred.proposer_index;

    if proposer_index >= NUM_PROPOSERS {
        return Ok(xdp_action::XDP_PASS);
    }

    match COUNT.get_ptr_mut(&proposer_index) {
        Some(count) => unsafe { *count += 1 },
        None => {
            let _ = COUNT.insert(&proposer_index, &1, 0);
        }
    }

    Ok(REDIRECT_MAP
        .redirect(proposer_index, xdp_action::XDP_PASS as u64)
        .unwrap_or(xdp_action::XDP_DROP))
}

#[unsafe(link_section = "license")]
#[unsafe(no_mangle)]
static LICENSE: [u8; 13] = *b"Dual MIT/GPL\0";
