//! DNS Service Discovery with Windows' own mDNS (`DnsServiceRegister`, `DnsServiceBrowse`): the
//! counterpart of the Mac's Bonjour. Phones find this computer as `_editr._tcp`, with the first 16
//! characters of its key's fingerprint in the TXT record, and this computer finds others.
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Win32::NetworkManagement::Dns::{
    DNS_QUERY_REQUEST_VERSION1, DNS_RECORDW, DNS_SERVICE_BROWSE_REQUEST,
    DNS_SERVICE_BROWSE_REQUEST_0, DNS_SERVICE_CANCEL, DNS_SERVICE_INSTANCE,
    DNS_SERVICE_REGISTER_REQUEST, DNS_SERVICE_RESOLVE_REQUEST, DNS_TYPE_PTR, DnsFree,
    DnsFreeRecordList, DnsServiceBrowse, DnsServiceBrowseCancel, DnsServiceConstructInstance,
    DnsServiceDeRegister, DnsServiceFreeInstance, DnsServiceRegister, DnsServiceResolve,
};
use windows::core::{HSTRING, PCWSTR, PWSTR};

const SERVICE: &str = "_editr._tcp.local";

/// The advertisement; dropping it stops advertising.
pub struct Registration {
    request: Box<DNS_SERVICE_REGISTER_REQUEST>,
    instance: *mut DNS_SERVICE_INSTANCE,
}

// SAFETY: the request and instance are only touched by Windows and by Drop.
unsafe impl Send for Registration {}
unsafe impl Sync for Registration {}

unsafe extern "system" fn registered(
    _status: u32,
    _context: *const core::ffi::c_void,
    instance: *const DNS_SERVICE_INSTANCE,
) {
    // Windows hands back a copy of the instance, to be freed here.
    if !instance.is_null() {
        // SAFETY: the instance is Windows' copy, owned by this callback.
        unsafe { DnsServiceFreeInstance(instance) };
    }
}

/// Advertise EditR on `port` as `name`, on `host` (such as "desktop-1.local").
pub fn register(name: &str, host: &str, port: u16, fingerprint: &str) -> Option<Registration> {
    let instance_name = HSTRING::from(format!("{}.{SERVICE}", clean(name)));
    let host = HSTRING::from(host);
    // `os` tells phones this is a PC, so they call it one rather than a Mac.
    let keys = [HSTRING::from("v"), HSTRING::from("fp"), HSTRING::from("os")];
    let values = [
        HSTRING::from("1"),
        HSTRING::from(&fingerprint[..fingerprint.len().min(16)]),
        HSTRING::from("windows"),
    ];
    let key_ptrs: Vec<PCWSTR> = keys.iter().map(|k| PCWSTR(k.as_ptr())).collect();
    let value_ptrs: Vec<PCWSTR> = values.iter().map(|v| PCWSTR(v.as_ptr())).collect();
    // SAFETY: Windows copies the strings into the instance it returns.
    let instance = unsafe {
        DnsServiceConstructInstance(
            &instance_name,
            &host,
            None,
            None,
            port,
            0,
            0,
            2,
            key_ptrs.as_ptr(),
            value_ptrs.as_ptr(),
        )
    };
    if instance.is_null() {
        return None;
    }
    let request = Box::new(DNS_SERVICE_REGISTER_REQUEST {
        Version: DNS_QUERY_REQUEST_VERSION1.0,
        InterfaceIndex: 0,
        pServiceInstance: instance,
        pRegisterCompletionCallback: Some(registered),
        pQueryContext: std::ptr::null_mut(),
        hCredentials: Default::default(),
        unicastEnabled: false.into(),
    });
    // SAFETY: the request and the instance stay alive in the Registration until it's dropped.
    let status = unsafe { DnsServiceRegister(&*request, None) };
    // DNS_REQUEST_PENDING: Windows registers in the background.
    if status != 9506 {
        // SAFETY: the instance came from DnsServiceConstructInstance and wasn't handed over.
        unsafe { DnsServiceFreeInstance(instance) };
        return None;
    }
    Some(Registration { request, instance })
}

impl Drop for Registration {
    fn drop(&mut self) {
        // SAFETY: the same request that registered the service, then the instance it pointed to.
        unsafe {
            let _ = DnsServiceDeRegister(&*self.request, None);
            DnsServiceFreeInstance(self.instance);
        }
    }
}

/// Bonjour-style instance names can't hold dots, which separate the labels.
fn clean(name: &str) -> String {
    name.replace('.', " ")
}

/// Another computer advertising EditR.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Found {
    pub name: String,
    pub host: String,
    pub port: u16,
    /// The first 16 characters of its key's fingerprint.
    pub fingerprint: String,
    #[serde(skip)]
    seen: Option<Instant>,
}

/// What browsing found, by service name. Callbacks from Windows land here.
static FOUND: Mutex<BTreeMap<String, Found>> = Mutex::new(BTreeMap::new());
/// When each name was last resolved, so repeated announcements don't resolve it again.
static RESOLVING: Mutex<BTreeMap<String, Instant>> = Mutex::new(BTreeMap::new());

/// Browsing; dropping it stops.
pub struct Browser {
    cancel: Box<DNS_SERVICE_CANCEL>,
    _query: HSTRING,
}

// SAFETY: the cancel handle is only passed back to Windows.
unsafe impl Send for Browser {}
unsafe impl Sync for Browser {}

impl Drop for Browser {
    fn drop(&mut self) {
        // SAFETY: the handle DnsServiceBrowse filled in.
        unsafe { DnsServiceBrowseCancel(&*self.cancel) };
    }
}

unsafe extern "system" fn browsed(
    status: u32,
    _context: *const core::ffi::c_void,
    records: *const DNS_RECORDW,
) {
    if status != 0 || records.is_null() {
        return;
    }
    let mut names = Vec::new();
    // SAFETY: Windows passes a record list, freed below.
    unsafe {
        let mut record = records;
        while let Some(r) = record.as_ref() {
            if r.wType == DNS_TYPE_PTR.0
                && let Ok(name) = r.Data.PTR.pNameHost.to_string()
            {
                names.push(name);
            }
            record = r.pNext;
        }
        DnsFree(Some(records.cast()), DnsFreeRecordList);
    }
    for name in names {
        resolve(name);
    }
}

fn resolve(service: String) {
    {
        let mut resolving = RESOLVING.lock().unwrap();
        if resolving
            .get(&service)
            .is_some_and(|t| t.elapsed() < Duration::from_secs(30))
        {
            return;
        }
        resolving.insert(service.clone(), Instant::now());
    }
    // Windows reads the name while resolving; it's kept for the program's life (a few bytes per
    // computer found).
    let name: &'static mut [u16] = Box::leak(
        service
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect::<Vec<u16>>()
            .into_boxed_slice(),
    );
    let request = DNS_SERVICE_RESOLVE_REQUEST {
        Version: DNS_QUERY_REQUEST_VERSION1.0,
        InterfaceIndex: 0,
        QueryName: PWSTR(name.as_mut_ptr()),
        pResolveCompletionCallback: Some(resolved),
        pQueryContext: std::ptr::null_mut(),
    };
    let mut cancel = DNS_SERVICE_CANCEL::default();
    // SAFETY: the request is read during the call; the name outlives the resolve.
    unsafe { DnsServiceResolve(&request, &mut cancel) };
}

unsafe extern "system" fn resolved(
    status: u32,
    _context: *const core::ffi::c_void,
    instance: *const DNS_SERVICE_INSTANCE,
) {
    if instance.is_null() {
        return;
    }
    // SAFETY: Windows passes an instance owned by this callback.
    unsafe {
        if status == 0 {
            let i = &*instance;
            let service = i.pszInstanceName.to_string().unwrap_or_default();
            let name = service
                .strip_suffix(&format!(".{SERVICE}"))
                .unwrap_or(&service)
                .to_string();
            let host = if let Some(ip) = i.ip4Address.as_ref() {
                std::net::Ipv4Addr::from(u32::from_be(*ip)).to_string()
            } else {
                i.pszHostName
                    .to_string()
                    .unwrap_or_default()
                    .trim_end_matches('.')
                    .to_string()
            };
            let mut fingerprint = String::new();
            for n in 0..i.dwPropertyCount as usize {
                let key = (*i.keys.add(n)).to_string().unwrap_or_default();
                if key == "fp" {
                    fingerprint = (*i.values.add(n)).to_string().unwrap_or_default();
                }
            }
            if !host.is_empty() {
                FOUND.lock().unwrap().insert(
                    name.clone(),
                    Found {
                        name,
                        host,
                        port: i.wPort,
                        fingerprint,
                        seen: Some(Instant::now()),
                    },
                );
            }
        }
        DnsServiceFreeInstance(instance);
    }
}

/// Start looking for other computers running EditR.
pub fn browse() -> Option<Browser> {
    let query = HSTRING::from(SERVICE);
    let request = DNS_SERVICE_BROWSE_REQUEST {
        Version: DNS_QUERY_REQUEST_VERSION1.0,
        InterfaceIndex: 0,
        QueryName: PCWSTR(query.as_ptr()),
        Anonymous: DNS_SERVICE_BROWSE_REQUEST_0 {
            pBrowseCallback: Some(browsed),
        },
        pQueryContext: std::ptr::null_mut(),
    };
    let mut cancel = Box::new(DNS_SERVICE_CANCEL::default());
    // SAFETY: the query string lives in the Browser, which cancels the browse when dropped.
    let status = unsafe { DnsServiceBrowse(&request, &mut *cancel) };
    (status == 9506).then_some(Browser {
        cancel,
        _query: query,
    })
}

/// Computers found in the last ten minutes, other than `me`, by name.
pub fn found(me: &str) -> Vec<Found> {
    let me = clean(me);
    FOUND
        .lock()
        .unwrap()
        .values()
        .filter(|f| {
            f.name != me
                && f.seen
                    .is_some_and(|t| t.elapsed() < Duration::from_secs(600))
        })
        .cloned()
        .collect()
}
