//! Windows' own ping (`IcmpSendEcho`, no admin rights and no raw sockets),
//! and the name of the network this PC is on.

use std::ffi::c_void;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, ToSocketAddrs};

use windows::Networking::Connectivity::NetworkInformation;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::NetworkManagement::IpHelper::{
    ICMP_ECHO_REPLY, ICMPV6_ECHO_REPLY_LH, Icmp6CreateFile, Icmp6SendEcho2, IcmpCloseHandle,
    IcmpCreateFile, IcmpSendEcho,
};
use windows::Win32::Networking::WinSock::{AF_INET6, IN6_ADDR, IN6_ADDR_0, SOCKADDR_IN6};

use super::ping::{Pinged, Pinger};

/// How long an answer may take, ms.
const PATIENCE: u32 = 2_000;
/// What is sent: the 32 bytes Windows' own ping sends.
const LOAD: [u8; 32] = *b"abcdefghijklmnopqrstuvwabcdefghi";
/// Room for a reply, what was sent and an error, on 8 byte bounds.
type Room = [u64; 32];

pub struct WindowsPinger;

impl Pinger for WindowsPinger {
    fn ping(&self, host: &str) -> Pinged {
        let Ok(found) = (host, 0).to_socket_addrs() else {
            return if online() {
                Pinged::NotFound
            } else {
                Pinged::Offline
            };
        };
        let addresses: Vec<IpAddr> = found.map(|address| address.ip()).collect();
        // Over the older protocol first: every network has it.
        let first = addresses
            .iter()
            .find(|address| address.is_ipv4())
            .or(addresses.first());
        let ms = match first {
            Some(IpAddr::V4(address)) => ping_v4(*address),
            Some(IpAddr::V6(address)) => ping_v6(*address),
            None => return Pinged::NotFound,
        };
        match ms {
            Some(ms) => Pinged::Back(ms),
            None if online() => Pinged::Lost,
            None => Pinged::Offline,
        }
    }

    fn network(&self) -> Option<String> {
        let name = NetworkInformation::GetInternetConnectionProfile()
            .ok()?
            .ProfileName()
            .ok()?
            .to_string();
        (!name.is_empty()).then_some(name)
    }
}

fn online() -> bool {
    NetworkInformation::GetInternetConnectionProfile().is_ok()
}

/// Closes the handle whichever way the ping ends.
struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: opened by IcmpCreateFile or Icmp6CreateFile, closed once.
        let _ = unsafe { IcmpCloseHandle(self.0) };
    }
}

const SENT: u16 = 32;
const ROOM: u32 = 256;

fn ping_v4(address: Ipv4Addr) -> Option<u32> {
    // SAFETY: no arguments; the handle is closed by its owner.
    let handle = Handle(unsafe { IcmpCreateFile() }.ok()?);
    let mut room: Room = [0; 32];
    // SAFETY: the load and the room outlive the call, which waits for the
    // answer, and both are as long as it is told.
    let replies = unsafe {
        IcmpSendEcho(
            handle.0,
            u32::from_ne_bytes(address.octets()),
            LOAD.as_ptr().cast::<c_void>(),
            SENT,
            None,
            room.as_mut_ptr().cast::<c_void>(),
            ROOM,
            PATIENCE,
        )
    };
    if replies == 0 {
        return None;
    }
    // SAFETY: at least one reply was written at the start of the room,
    // which is long enough and on 8 byte bounds.
    let reply = unsafe { room.as_ptr().cast::<ICMP_ECHO_REPLY>().read() };
    (reply.Status == 0).then_some(reply.RoundTripTime)
}

fn ping_v6(address: Ipv6Addr) -> Option<u32> {
    // SAFETY: no arguments; the handle is closed by its owner.
    let handle = Handle(unsafe { Icmp6CreateFile() }.ok()?);
    let any = SOCKADDR_IN6 {
        sin6_family: AF_INET6,
        ..Default::default()
    };
    let to = SOCKADDR_IN6 {
        sin6_addr: IN6_ADDR {
            u: IN6_ADDR_0 {
                Byte: address.octets(),
            },
        },
        ..any
    };
    let mut room: Room = [0; 32];
    // SAFETY: the addresses, the load and the room outlive the call, which
    // waits for the answer as it is given no event and no routine.
    let replies = unsafe {
        Icmp6SendEcho2(
            handle.0,
            None,
            None,
            None,
            &raw const any,
            &raw const to,
            LOAD.as_ptr().cast::<c_void>(),
            SENT,
            None,
            room.as_mut_ptr().cast::<c_void>(),
            ROOM,
            PATIENCE,
        )
    };
    if replies == 0 {
        return None;
    }
    // SAFETY: as in `ping_v4`; the struct is packed, so it is read whole.
    let reply = unsafe {
        room.as_ptr()
            .cast::<ICMPV6_ECHO_REPLY_LH>()
            .read_unaligned()
    };
    (reply.Status == 0).then_some(reply.RoundTripTime)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_pc_answers_itself() {
        assert!(matches!(WindowsPinger.ping("127.0.0.1"), Pinged::Back(_)));
        assert!(ping_v4(Ipv4Addr::LOCALHOST).is_some());
    }
}
