//! Where phones can find this computer: its name, its IPv4 addresses (local ones first, then any
//! for away from home through Tailscale or another VPN), Tailscale's name for it, and whether
//! Windows treats the current network as public (when its firewall blocks phones).
use std::net::Ipv4Addr;
use windows::Win32::NetworkManagement::IpHelper::{
    GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST, GetAdaptersAddresses,
    IF_TYPE_PROP_VIRTUAL, IF_TYPE_SOFTWARE_LOOPBACK, IF_TYPE_TUNNEL, IP_ADAPTER_ADDRESSES_LH,
};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN};
use windows::Win32::System::SystemInformation::{
    ComputerNamePhysicalDnsHostname, GetComputerNameExW,
};
use windows::core::PWSTR;

/// One IPv4 address and what kind of adapter carries it.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Address {
    pub address: String,
    /// The adapter's name, such as "Wi-Fi" or "Tailscale".
    pub adapter: String,
    /// A tunnel or virtual adapter: a VPN, which may reach this computer away from home.
    pub tunnel: bool,
}

/// An address phones can use away from home: Tailscale's, or another VPN's.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Remote {
    pub address: String,
    pub tailscale: bool,
}

/// This computer's name, such as "DESKTOP-4F2K9". Phones and other computers show it.
pub fn computer_name() -> String {
    let mut size = 0u32;
    // SAFETY: the first call asks for the size; the second fills a buffer of that size.
    unsafe {
        let _ = GetComputerNameExW(ComputerNamePhysicalDnsHostname, None, &mut size);
        let mut buffer = vec![0u16; size as usize + 1];
        if GetComputerNameExW(
            ComputerNamePhysicalDnsHostname,
            Some(PWSTR(buffer.as_mut_ptr())),
            &mut size,
        )
        .is_ok()
        {
            let name = String::from_utf16_lossy(&buffer[..size as usize]);
            if !name.is_empty() {
                return name;
            }
        }
    }
    std::env::var("COMPUTERNAME").unwrap_or_else(|_| "PC".into())
}

/// IPv4 addresses on adapters that are up, without loopback, link-local (169.254) addresses or
/// Hyper-V's and WSL's internal switches.
pub fn interfaces() -> Vec<Address> {
    let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
    let mut size = 16 * 1024u32;
    let mut buffer: Vec<u64>;
    loop {
        // u64s keep the buffer aligned for the structures Windows writes into it.
        buffer = vec![0u64; size as usize / 8 + 1];
        // SAFETY: the buffer is `size` bytes; Windows says when it needs more.
        let status = unsafe {
            GetAdaptersAddresses(
                u32::from(AF_INET.0),
                flags,
                None,
                Some(buffer.as_mut_ptr().cast()),
                &mut size,
            )
        };
        match status {
            0 => break,
            111 => continue, // ERROR_BUFFER_OVERFLOW: `size` now holds what's needed.
            _ => return Vec::new(),
        }
    }
    let mut result: Vec<Address> = Vec::new();
    let mut adapter = buffer.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
    // SAFETY: Windows filled the buffer with a linked list of adapters and their addresses.
    unsafe {
        while let Some(a) = adapter.as_ref() {
            adapter = a.Next;
            if a.OperStatus != IfOperStatusUp || a.IfType == IF_TYPE_SOFTWARE_LOOPBACK {
                continue;
            }
            let name = a.FriendlyName.to_string().unwrap_or_default();
            if name.starts_with("vEthernet") {
                continue;
            }
            let tunnel = a.IfType == IF_TYPE_TUNNEL
                || a.IfType == IF_TYPE_PROP_VIRTUAL
                || name.contains("Tailscale");
            let mut unicast = a.FirstUnicastAddress;
            while let Some(u) = unicast.as_ref() {
                unicast = u.Next;
                let sockaddr = u.Address.lpSockaddr;
                if sockaddr.is_null() || (*sockaddr).sa_family != AF_INET {
                    continue;
                }
                let v4 = &*(sockaddr as *const SOCKADDR_IN);
                let ip = Ipv4Addr::from(u32::from_be(v4.sin_addr.S_un.S_addr));
                if ip.is_loopback() || ip.is_link_local() || ip.is_unspecified() {
                    continue;
                }
                let address = ip.to_string();
                if !result.iter().any(|r| r.address == address) {
                    result.push(Address {
                        address,
                        adapter: name.clone(),
                        tunnel,
                    });
                }
            }
        }
    }
    // Local addresses first, as phones try them first.
    result.sort_by_key(|a| a.tunnel);
    result
}

/// Tailscale gives each device an address in 100.64.0.0/10; any other address on a tunnel or
/// virtual adapter belongs to some other VPN.
pub fn remote(list: &[Address]) -> Vec<Remote> {
    list.iter()
        .filter(|a| a.tunnel || is_tailscale(&a.address))
        .map(|a| Remote {
            address: a.address.clone(),
            tailscale: is_tailscale(&a.address),
        })
        .collect()
}

fn is_tailscale(address: &str) -> bool {
    match address.parse::<Ipv4Addr>() {
        Ok(ip) => {
            let o = ip.octets();
            o[0] == 100 && (64..=127).contains(&o[1])
        }
        Err(_) => false,
    }
}

/// Every address a phone may use: the computer's `.local` name, its local addresses, then the
/// ones for away from home, then Tailscale's name for it.
pub fn addresses(name: &str, list: &[Address], tailscale: Option<&str>) -> Vec<String> {
    let mut result = vec![format!("{}.local", name.to_lowercase())];
    for a in list {
        if !result.contains(&a.address) {
            result.push(a.address.clone());
        }
    }
    if let Some(t) = tailscale.filter(|t| !t.is_empty())
        && !result.iter().any(|r| r == t)
    {
        result.push(t.to_string());
    }
    result
}

/// This computer's Tailscale name (MagicDNS), such as "studio.tail1234.ts.net", from Tailscale's
/// command-line tool when it's installed.
pub fn tailscale_name() -> Option<String> {
    let program = std::env::var_os("ProgramFiles")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| r"C:\Program Files".into())
        .join("Tailscale")
        .join("tailscale.exe");
    if !program.is_file() {
        return None;
    }
    let mut command = std::process::Command::new(program);
    command
        .args(["status", "--json", "--peers=false"])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let output = command.output().ok()?;
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).ok()?;
    let name = json["Self"]["DNSName"].as_str()?.trim_end_matches('.');
    (!name.is_empty()).then(|| name.to_string())
}

/// The name of a connected network Windows treats as public, where its firewall blocks phones
/// from reaching EditR. None when every connected network is private or a domain network.
pub fn public_network() -> Option<String> {
    use windows::Win32::Networking::NetworkListManager::{
        INetwork, INetworkListManager, NLM_ENUM_NETWORK_CONNECTED, NLM_NETWORK_CATEGORY_PUBLIC,
        NetworkListManager,
    };
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
    };
    // SAFETY: COM is set up and torn down on this thread around the calls.
    unsafe {
        let initialized = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let result = (|| -> Option<String> {
            let manager: INetworkListManager =
                CoCreateInstance(&NetworkListManager, None, CLSCTX_ALL).ok()?;
            let networks = manager.GetNetworks(NLM_ENUM_NETWORK_CONNECTED).ok()?;
            loop {
                let mut item: [Option<INetwork>; 1] = [None];
                let mut fetched = 0u32;
                if networks.Next(&mut item, Some(&mut fetched)).is_err() || fetched == 0 {
                    return None;
                }
                let network = item[0].take()?;
                if network.GetCategory().ok() == Some(NLM_NETWORK_CATEGORY_PUBLIC) {
                    let name = network.GetName().map(|n| n.to_string()).unwrap_or_default();
                    return Some(if name.is_empty() {
                        "This network".into()
                    } else {
                        name
                    });
                }
            }
        })();
        if initialized {
            CoUninitialize();
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(address: &str, tunnel: bool) -> Address {
        Address {
            address: address.into(),
            adapter: if tunnel { "Tailscale" } else { "Wi-Fi" }.into(),
            tunnel,
        }
    }

    #[test]
    fn tailscale_and_other_vpns_are_told_apart() {
        let list = [
            at("192.168.1.20", false),
            at("100.101.102.103", true),
            at("10.8.0.2", true),
        ];
        assert_eq!(
            remote(&list),
            vec![
                Remote {
                    address: "100.101.102.103".into(),
                    tailscale: true
                },
                Remote {
                    address: "10.8.0.2".into(),
                    tailscale: false
                },
            ]
        );
        assert!(!is_tailscale("100.128.0.1"));
        assert!(is_tailscale("100.64.0.1"));
    }

    #[test]
    fn addresses_put_the_local_name_first_and_tailscale_last() {
        let list = [at("192.168.1.20", false), at("100.101.102.103", true)];
        assert_eq!(
            addresses("DESKTOP-1", &list, Some("desk.tail1.ts.net")),
            [
                "desktop-1.local",
                "192.168.1.20",
                "100.101.102.103",
                "desk.tail1.ts.net"
            ]
        );
    }

    #[test]
    fn this_computer_has_a_name_and_no_loopback_addresses() {
        assert!(!computer_name().is_empty());
        assert!(interfaces().iter().all(|a| !a.address.starts_with("127.")));
    }
}
