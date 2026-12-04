//! Reads the running totals for `crate::load`: bytes sent and received, CPU time, GPU use and
//! memory use. Everything here only reads; nothing is sent over the network.
//!
//! Windows (Microsoft's documentation):
//! - network: `GetIfTable2`, `OutOctets` and `InOctets` of the hardware interfaces that are up
//!   and have IP bound (`GetIpInterfaceTable`)
//!   https://learn.microsoft.com/windows/win32/api/netioapi/ns-netioapi-mib_if_row2
//!   https://learn.microsoft.com/windows/win32/api/netioapi/nf-netioapi-getipinterfacetable
//! - CPU: `GetSystemTimes` (kernel time includes idle time). Not shown on a PC with more than one
//!   processor group, where it covers one group only
//!   https://learn.microsoft.com/windows/win32/api/processthreadsapi/nf-processthreadsapi-getsystemtimes
//!   https://learn.microsoft.com/windows/win32/api/winbase/nf-winbase-getactiveprocessorgroupcount
//! - memory: `GlobalMemoryStatusEx`, `dwMemoryLoad`
//!   https://learn.microsoft.com/windows/win32/api/sysinfoapi/ns-sysinfoapi-memorystatusex
//! - GPU: the "GPU Engine" performance counters, busiest engine, as Task Manager shows it
//!   https://devblogs.microsoft.com/directx/gpus-in-the-task-manager/
//!
//! macOS (Apple documents this layer only in its headers and kernel sources):
//! - network: `sysctl` `NET_RT_IFLIST2`, `if_data64` (64-bit totals) of Ethernet and Wi-Fi
//!   interfaces (`IFT_ETHER`) that are up
//! - CPU: `host_statistics` with `HOST_CPU_LOAD_INFO`
//! - memory: `host_statistics64` with `HOST_VM_INFO64`; in use = total minus "available non
//!   compressed memory" (active + inactive + free + speculative), as the kernel's own notes
//!   define it: https://github.com/apple-oss-distributions/xnu/blob/main/doc/vm/memorystatus_notify.md
//!   The `free_count` it gives already holds the speculative pages (`free_count =
//!   vm_page_free_count + speculative_count` in osfmk/kern/host.c), so they are not added again:
//!   https://github.com/apple-oss-distributions/xnu/blob/main/osfmk/kern/host.c
//! - GPU: no documented way; always "could not be read"

use crate::load::Reading;
use std::time::Instant;

pub struct LoadReader {
    start: Instant,
    #[cfg(windows)]
    gpu: Option<windows_gpu::GpuQuery>,
    #[cfg(windows)]
    gpu_error: Option<String>,
    #[cfg(target_os = "macos")]
    host: libc::mach_port_t,
}

// The handles inside are only used by the one thread that holds the lock around the reader.
unsafe impl Send for LoadReader {}

/// Whether the memory value is worked out by Livecanary from parts (macOS), not given by the OS.
pub const MEMORY_APPROXIMATE: bool = cfg!(target_os = "macos");

/// The share of memory in use on macOS, in percent, from the page counts of `HOST_VM_INFO64`.
/// `free` is the kernel's `free_count`, which already holds the speculative pages, so they are
/// not counted a second time. Counts that add up to more than the whole are not a reading.
pub fn mac_memory_in_use(active: u64, inactive: u64, free: u64, page: u64, total: u64) -> Result<f64, String> {
    if total == 0 || page == 0 {
        return Err("the total memory or the page size was zero".into());
    }
    let available = active.saturating_add(inactive).saturating_add(free).saturating_mul(page);
    if available > total {
        return Err("the memory counts did not add up".into());
    }
    Ok((1.0 - available as f64 / total as f64) * 100.0)
}

impl Default for LoadReader {
    fn default() -> Self {
        Self::new()
    }
}

impl LoadReader {
    pub fn new() -> Self {
        #[cfg(windows)]
        {
            let (gpu, gpu_error) = match windows_gpu::GpuQuery::open() {
                Ok(q) => (Some(q), None),
                Err(e) => (None, Some(e)),
            };
            LoadReader { start: Instant::now(), gpu, gpu_error }
        }
        #[cfg(target_os = "macos")]
        {
            #[allow(deprecated)]
            let host = unsafe { libc::mach_host_self() };
            LoadReader { start: Instant::now(), host }
        }
        #[cfg(not(any(windows, target_os = "macos")))]
        {
            LoadReader { start: Instant::now() }
        }
    }

    pub fn read(&mut self) -> Reading {
        let at_ms = self.start.elapsed().as_millis() as u64;
        let time = chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
        #[cfg(windows)]
        {
            let gpu = match &mut self.gpu {
                Some(q) => q.read(),
                None => Err(self.gpu_error.clone().unwrap_or_else(|| "the GPU counters could not be opened".into())),
            };
            Reading {
                at_ms,
                time,
                network: windows_read::network(),
                cpu: windows_read::cpu(),
                gpu,
                memory: windows_read::memory(),
            }
        }
        #[cfg(target_os = "macos")]
        {
            Reading {
                at_ms,
                time,
                network: macos_read::network(),
                cpu: macos_read::cpu(self.host),
                gpu: Err("macOS has no documented way to read GPU use".into()),
                memory: macos_read::memory(self.host),
            }
        }
        #[cfg(not(any(windows, target_os = "macos")))]
        {
            let why = || "only read on Windows and macOS".to_string();
            Reading { at_ms, time, network: Err(why()), cpu: Err(why()), gpu: Err(why()), memory: Err(why()) }
        }
    }
}

#[cfg(windows)]
mod windows_read {
    use crate::load::{CpuTimes, Interface};
    use windows::Win32::Foundation::{FILETIME, WIN32_ERROR};
    use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, GetIpInterfaceTable, MIB_IF_TABLE2, MIB_IPINTERFACE_TABLE};
    use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    use windows::Win32::Networking::WinSock::AF_UNSPEC;
use windows::Win32::System::Threading::GetSystemTimes;

    /// The loopback interface type (IF_TYPE_SOFTWARE_LOOPBACK in ipifcons.h).
    const SOFTWARE_LOOPBACK: u32 = 24;

    /// The interfaces that IPv4 or IPv6 is bound to. A virtual machine's SR-IOV adapter counts
    /// the same traffic as the adapter above it, but only that upper adapter has IP bound
    /// (Microsoft: "No other protocol stacks in the guest operating system can bind to the VF
    /// miniport driver", https://learn.microsoft.com/windows-hardware/drivers/network/overview-of-sr-iov-data-paths).
    /// Seen on GitHub's Windows machines: both adapters counted a download in full.
    fn with_ip() -> Result<Vec<u32>, String> {
        let mut table: *mut MIB_IPINTERFACE_TABLE = std::ptr::null_mut();
        let status: WIN32_ERROR = unsafe { GetIpInterfaceTable(AF_UNSPEC, &mut table) };
        if status.0 != 0 || table.is_null() {
            return Err(format!("GetIpInterfaceTable failed with {}", status.0));
        }
        let mut out = Vec::new();
        unsafe {
            let count = (*table).NumEntries as usize;
            for row in std::slice::from_raw_parts((*table).Table.as_ptr(), count) {
                out.push(row.InterfaceIndex);
            }
            FreeMibTable(table as *const _);
        }
        Ok(out)
    }

    pub fn network() -> Result<Vec<Interface>, String> {
        let with_ip = with_ip()?;
        let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        let status: WIN32_ERROR = unsafe { GetIfTable2(&mut table) };
        if status.0 != 0 || table.is_null() {
            return Err(format!("GetIfTable2 failed with {}", status.0));
        }
        let mut out = Vec::new();
        unsafe {
            let count = (*table).NumEntries as usize;
            // The rows follow the count; the table type declares them as a one-element array.
            let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), count);
            for row in rows {
                // Bit 0 of the flags: HardwareInterface. Virtual adapters (VPN, filters) would
                // count the same traffic twice.
                let hardware = row.InterfaceAndOperStatusFlags._bitfield & 1 == 1;
                if !hardware || row.OperStatus != IfOperStatusUp || row.Type == SOFTWARE_LOOPBACK || !with_ip.contains(&row.InterfaceIndex) {
                    continue;
                }
                let len = row.Alias.iter().position(|c| *c == 0).unwrap_or(row.Alias.len());
                out.push(Interface {
                    name: format!("{}#{}", String::from_utf16_lossy(&row.Alias[..len]), row.InterfaceIndex),
                    sent: row.OutOctets,
                    received: row.InOctets,
                });
            }
            FreeMibTable(table as *const _);
        }
        if out.is_empty() {
            return Err("Windows listed no hardware network interface that is up and has IP bound".into());
        }
        Ok(out)
    }

    fn ticks(t: FILETIME) -> u64 {
        (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime)
    }

    pub fn cpu() -> Result<CpuTimes, String> {
        // With more than 64 processors, GetSystemTimes gives only the calling thread's processor
        // group, not the whole PC (Microsoft's note on GetSystemTimes). That share is not shown.
        let groups = unsafe { windows::Win32::System::Threading::GetActiveProcessorGroupCount() };
        if groups == 0 {
            return Err("GetActiveProcessorGroupCount failed, so it is not known whether GetSystemTimes covers the whole PC".into());
        }
        if groups > 1 {
            return Err(format!("this PC has {groups} processor groups (more than 64 processors); Windows gives the CPU time of one group only"));
        }
        let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
        unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.map_err(|e| format!("GetSystemTimes failed: {e}"))?;
        Ok(CpuTimes { idle: ticks(idle), total: ticks(kernel) + ticks(user) })
    }

    pub fn memory() -> Result<f64, String> {
        let mut status = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        unsafe { GlobalMemoryStatusEx(&mut status) }.map_err(|e| format!("GlobalMemoryStatusEx failed: {e}"))?;
        Ok(f64::from(status.dwMemoryLoad))
    }
}

#[cfg(windows)]
mod windows_gpu {
    use crate::load::busiest_engine;
    use windows::core::{w, PCWSTR};
    use windows::Win32::System::Performance::{
        PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW,
        PDH_CSTATUS_NEW_DATA, PDH_CSTATUS_VALID_DATA, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY,
        PDH_MORE_DATA,
    };

    pub struct GpuQuery {
        query: PDH_HQUERY,
        counter: PDH_HCOUNTER,
        collected: bool,
    }

    impl GpuQuery {
        pub fn open() -> Result<Self, String> {
            let mut query = PDH_HQUERY::default();
            let status = unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut query) };
            if status != 0 {
                return Err(format!("PdhOpenQuery failed with 0x{status:08x}"));
            }
            let mut counter = PDH_HCOUNTER::default();
            let status = unsafe { PdhAddEnglishCounterW(query, w!("\\GPU Engine(*)\\Utilization Percentage"), 0, &mut counter) };
            if status != 0 {
                unsafe { PdhCloseQuery(query) };
                return Err(format!("this PC has no \"GPU Engine\" counters (0x{status:08x}); they need a WDDM 2.0 or later display driver"));
            }
            Ok(GpuQuery { query, counter, collected: false })
        }

        /// The busiest engine since the previous call. The first call only starts the counters.
        pub fn read(&mut self) -> Result<f64, String> {
            let status = unsafe { PdhCollectQueryData(self.query) };
            if status != 0 {
                return Err(format!("PdhCollectQueryData failed with 0x{status:08x}"));
            }
            if !self.collected {
                self.collected = true;
                return Err("the GPU counters need two readings; this was the first".into());
            }
            let mut size = 0u32;
            let mut count = 0u32;
            let status = unsafe { PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut count, None) };
            if status != PDH_MORE_DATA {
                return Err(format!("the GPU counters gave no values (0x{status:08x})"));
            }
            // Bytes, aligned for the items; the names are stored after the items.
            let item = std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            let mut buffer: Vec<PDH_FMT_COUNTERVALUE_ITEM_W> = Vec::with_capacity((size as usize).div_ceil(item));
            let status = unsafe {
                PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut count, Some(buffer.as_mut_ptr()))
            };
            if status != 0 {
                return Err(format!("the GPU counters could not be read (0x{status:08x})"));
            }
            let items = unsafe { std::slice::from_raw_parts(buffer.as_ptr(), count as usize) };
            let mut samples = Vec::with_capacity(items.len());
            for it in items {
                let state = it.FmtValue.CStatus;
                if state != PDH_CSTATUS_VALID_DATA && state != PDH_CSTATUS_NEW_DATA {
                    continue;
                }
                let name = unsafe { it.szName.to_string() }.unwrap_or_default();
                samples.push((name, unsafe { it.FmtValue.Anonymous.doubleValue }));
            }
            busiest_engine(&samples)
        }
    }

    impl Drop for GpuQuery {
        fn drop(&mut self) {
            unsafe { PdhCloseQuery(self.query) };
        }
    }
}

#[cfg(target_os = "macos")]
mod macos_read {
    use crate::load::{CpuTimes, Interface};

    /// Ethernet-like interfaces, which includes Wi-Fi (`IFT_ETHER` in net/if_types.h).
    const IFT_ETHER: u8 = 0x6;

    pub fn network() -> Result<Vec<Interface>, String> {
        let mut mib = [libc::CTL_NET, libc::PF_ROUTE, 0, 0, libc::NET_RT_IFLIST2, 0];
        let mut len: libc::size_t = 0;
        let ok = unsafe { libc::sysctl(mib.as_mut_ptr(), 6, std::ptr::null_mut(), &mut len, std::ptr::null_mut(), 0) };
        if ok != 0 {
            return Err(format!("sysctl NET_RT_IFLIST2 failed: {}", std::io::Error::last_os_error()));
        }
        let mut buf = vec![0u8; len];
        let ok = unsafe { libc::sysctl(mib.as_mut_ptr(), 6, buf.as_mut_ptr().cast(), &mut len, std::ptr::null_mut(), 0) };
        if ok != 0 {
            return Err(format!("sysctl NET_RT_IFLIST2 failed: {}", std::io::Error::last_os_error()));
        }
        let mut out = Vec::new();
        let mut at = 0usize;
        while at + std::mem::size_of::<libc::if_msghdr>() <= len {
            let header = unsafe { std::ptr::read_unaligned(buf.as_ptr().add(at).cast::<libc::if_msghdr>()) };
            let step = header.ifm_msglen as usize;
            if step == 0 {
                break;
            }
            if i32::from(header.ifm_type) == libc::RTM_IFINFO2 && at + std::mem::size_of::<libc::if_msghdr2>() <= len {
                let msg = unsafe { std::ptr::read_unaligned(buf.as_ptr().add(at).cast::<libc::if_msghdr2>()) };
                let flags = msg.ifm_flags;
                let data = msg.ifm_data;
                let up = flags & libc::IFF_UP != 0 && flags & libc::IFF_RUNNING != 0 && flags & libc::IFF_LOOPBACK == 0;
                if up && data.ifi_type == IFT_ETHER {
                    let mut name = [0 as libc::c_char; libc::IFNAMSIZ];
                    let got = unsafe { libc::if_indextoname(u32::from(msg.ifm_index), name.as_mut_ptr()) };
                    let name = if got.is_null() {
                        format!("index {}", msg.ifm_index)
                    } else {
                        unsafe { std::ffi::CStr::from_ptr(name.as_ptr()) }.to_string_lossy().into_owned()
                    };
                    out.push(Interface { name, sent: data.ifi_obytes, received: data.ifi_ibytes });
                }
            }
            at += step;
        }
        if out.is_empty() {
            return Err("macOS listed no Ethernet or Wi-Fi interface that is up".into());
        }
        Ok(out)
    }

    pub fn cpu(host: libc::mach_port_t) -> Result<CpuTimes, String> {
        let mut info = std::mem::MaybeUninit::<libc::host_cpu_load_info>::zeroed();
        let mut count = libc::HOST_CPU_LOAD_INFO_COUNT;
        let ok = unsafe { libc::host_statistics(host, libc::HOST_CPU_LOAD_INFO, info.as_mut_ptr().cast(), &mut count) };
        if ok != libc::KERN_SUCCESS {
            return Err(format!("host_statistics HOST_CPU_LOAD_INFO failed with {ok}"));
        }
        let ticks = unsafe { info.assume_init() }.cpu_ticks;
        let total: u64 = ticks.iter().map(|t| u64::from(*t)).sum();
        Ok(CpuTimes { idle: u64::from(ticks[libc::CPU_STATE_IDLE as usize]), total })
    }

    pub fn memory(host: libc::mach_port_t) -> Result<f64, String> {
        let mut total: u64 = 0;
        let mut size = std::mem::size_of::<u64>();
        let ok = unsafe { libc::sysctlbyname(c"hw.memsize".as_ptr(), (&mut total as *mut u64).cast(), &mut size, std::ptr::null_mut(), 0) };
        if ok != 0 || total == 0 {
            return Err("sysctl hw.memsize gave no total".into());
        }
        let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
        if page <= 0 {
            return Err("the page size could not be read".into());
        }
        let mut stat = std::mem::MaybeUninit::<libc::vm_statistics64>::zeroed();
        let mut count = libc::HOST_VM_INFO64_COUNT;
        let ok = unsafe { libc::host_statistics64(host, libc::HOST_VM_INFO64, stat.as_mut_ptr().cast(), &mut count) };
        if ok != libc::KERN_SUCCESS {
            return Err(format!("host_statistics64 HOST_VM_INFO64 failed with {ok}"));
        }
        let s = unsafe { stat.assume_init() };
        super::mac_memory_in_use(u64::from(s.active_count), u64::from(s.inactive_count), u64::from(s.free_count), page as u64, total)
    }
}

#[cfg(test)]
mod tests {
    use super::mac_memory_in_use;

    const PAGE: u64 = 16_384;

    #[test]
    fn speculative_pages_are_counted_once() {
        // 8 GiB is 524 288 pages of 16 KiB. The kernel's free_count (100 000 pages) already holds
        // 60 000 speculative pages. Counted once, 500 000 pages are available; adding the
        // speculative ones again gives 560 000, more than the whole, which is what a GitHub macOS
        // machine showed.
        let total = 8 * 1024 * 1024 * 1024;
        let used = mac_memory_in_use(250_000, 150_000, 100_000, PAGE, total).unwrap();
        assert!((used - 4.63).abs() < 0.01, "{used}");
        assert!(mac_memory_in_use(250_000, 150_000, 100_000 + 60_000, PAGE, total).is_err());
    }

    #[test]
    fn counts_past_the_whole_are_not_a_reading() {
        assert!(mac_memory_in_use(400_000, 100_000, 100_000, PAGE, 8 * 1024 * 1024 * 1024).is_err());
        assert!(mac_memory_in_use(1, 1, 1, PAGE, 0).is_err());
        assert!(mac_memory_in_use(1, 1, 1, 0, 1024).is_err());
    }
}
