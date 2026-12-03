//! Which EGL vendors libglvnd loads. It loads every vendor it finds, each
//! with its libraries, though only the one of the GPU the compositor runs
//! on draws: on a machine whose GPUs all run NVIDIA's driver, Mesa's vendor
//! brings LLVM and its own drivers, about 95 MB of a process's memory that
//! nothing uses. libglvnd reads `__EGL_VENDOR_LIBRARY_FILENAMES` as it
//! loads its vendors, the first time EGL is used, and loads only those.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// The variables a user names the vendors with, which are theirs to set.
const NAMED: [&str; 2] = [
    "__EGL_VENDOR_LIBRARY_FILENAMES",
    "__EGL_VENDOR_LIBRARY_DIRS",
];
/// Whether this process named the vendors, rather than the user.
static OURS: AtomicBool = AtomicBool::new(false);

/// Where libglvnd finds the vendors' files without them.
const DIRS: [&str; 2] = ["/etc/glvnd/egl_vendor.d", "/usr/share/glvnd/egl_vendor.d"];

/// What a vendor's file names as its library.
const NVIDIA: &str = "libEGL_nvidia";
const MESA: &str = "libEGL_mesa";

/// Has libglvnd load only the EGL vendor of the machine's GPUs: NVIDIA's
/// where every GPU runs NVIDIA's driver, Mesa's where none does. Leaves it
/// to load all on a machine with both, and where the user named the
/// vendors. Returns the vendors' files it named.
///
/// # Safety
///
/// It sets an environment variable, which no other thread may read or
/// write meanwhile: call it before the process starts a thread.
pub unsafe fn choose_vendor() -> Option<String> {
    if NAMED.iter().any(|v| std::env::var_os(v).is_some()) {
        return None;
    }
    let files = DIRS
        .iter()
        .flat_map(|d| vendor_files(Path::new(d)))
        .collect::<Vec<_>>();
    let chosen = chosen(&drivers(), &files)?;
    let joined = (chosen.iter())
        .map(|p| p.to_string_lossy())
        .collect::<Vec<_>>()
        .join(":");
    // SAFETY: the caller has started no thread yet.
    unsafe { std::env::set_var(NAMED[0], &joined) };
    OURS.store(true, Ordering::Relaxed);
    Some(joined)
}

/// The variable [`choose_vendor`] set, if it set one, which a program
/// tonish starts goes without: its GPU is its own to find, and tonish
/// started again in its place would take it for the user's.
pub fn chosen_vendor() -> Option<&'static str> {
    OURS.load(Ordering::Relaxed).then_some(NAMED[0])
}

/// The kernel drivers of the machine's GPUs, one for each `card` DRM has,
/// without its connectors, which share its driver.
fn drivers() -> Vec<String> {
    let Ok(dir) = fs::read_dir("/sys/class/drm") else {
        return Vec::new();
    };
    let mut drivers: Vec<String> = (dir.flatten())
        .filter(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.strip_prefix("card")
                .is_some_and(|n| n.chars().all(|c| c.is_ascii_digit()))
        })
        .filter_map(|e| fs::read_link(e.path().join("device/driver")).ok())
        .filter_map(|p| Some(p.file_name()?.to_string_lossy().into_owned()))
        .collect();
    drivers.sort();
    drivers.dedup();
    drivers
}

/// The vendors' files in `dir`, each with what it says.
fn vendor_files(dir: &Path) -> Vec<(PathBuf, String)> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    (entries.flatten())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .filter_map(|p| Some((p.clone(), fs::read_to_string(&p).ok()?)))
        .collect()
}

/// The vendors' files of `files` that `drivers` need, or none for all of
/// them: for drivers of both, of neither, or where the files have no other
/// vendor to leave out.
fn chosen(drivers: &[String], files: &[(PathBuf, String)]) -> Option<Vec<PathBuf>> {
    if drivers.is_empty() {
        return None;
    }
    let nvidia = drivers.iter().filter(|d| *d == "nvidia").count();
    let wanted = if nvidia == drivers.len() {
        NVIDIA
    } else if nvidia == 0 {
        MESA
    } else {
        return None;
    };
    let (keep, leave): (Vec<_>, Vec<_>) = files.iter().partition(|(_, text)| text.contains(wanted));
    (!keep.is_empty() && !leave.is_empty())
        .then(|| keep.into_iter().map(|(p, _)| p.clone()).collect())
}

/// Hands the memory freed since back to the system. glibc keeps what a
/// thread frees in that thread's arena for the thread to take again, which
/// what compiling the shaders took, and a frame as large as the monitor,
/// freed as a card closes, never are; nor is what a GPU's driver or NVML
/// held, once they are let go.
pub fn trim() {
    #[cfg(target_env = "gnu")]
    {
        unsafe extern "C" {
            fn malloc_trim(pad: usize) -> i32;
        }
        // SAFETY: glibc's, which takes any size to keep and touches only
        // memory it manages.
        unsafe { malloc_trim(0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files() -> Vec<(PathBuf, String)> {
        let file = |name: &str, library: &str| {
            let text = format!(r#"{{ "ICD": {{ "library_path": "{library}.so.0" }} }}"#);
            (
                PathBuf::from(format!("/usr/share/glvnd/egl_vendor.d/{name}")),
                text,
            )
        };
        vec![file("10_nvidia.json", NVIDIA), file("50_mesa.json", MESA)]
    }

    fn drivers(list: &[&str]) -> Vec<String> {
        list.iter().map(|d| (*d).to_owned()).collect()
    }

    #[test]
    fn a_machine_of_nvidia_s_gpus_alone_loads_nvidia_s_vendor_alone() {
        let chosen = chosen(&drivers(&["nvidia"]), &files()).unwrap();
        assert_eq!(
            chosen,
            [PathBuf::from(
                "/usr/share/glvnd/egl_vendor.d/10_nvidia.json"
            )]
        );
    }

    #[test]
    fn a_machine_without_nvidia_s_gpus_loads_mesa_s_vendor_alone() {
        let chosen = chosen(&drivers(&["amdgpu", "i915"]), &files()).unwrap();
        assert_eq!(
            chosen,
            [PathBuf::from("/usr/share/glvnd/egl_vendor.d/50_mesa.json")]
        );
    }

    #[test]
    fn a_machine_of_both_or_with_one_vendor_or_no_gpu_loads_what_it_finds() {
        assert_eq!(chosen(&drivers(&["i915", "nvidia"]), &files()), None);
        assert_eq!(chosen(&drivers(&["nvidia"]), &files()[..1]), None);
        assert_eq!(chosen(&drivers(&[]), &files()), None);
    }
}
