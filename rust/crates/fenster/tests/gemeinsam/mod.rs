//! What the picture tests share: one renderer at a time, the harness of `egui_kittest` around the window, and the cut of the
//! picture to the size of the window.
//!
//! The pictures come from the renderer of egui itself (wgpu), not from the painter of `bild`. `egui_kittest` takes a software
//! adapter first (on Linux Mesa's llvmpipe, when `WGPU_BACKEND=gl LIBGL_ALWAYS_SOFTWARE=1` and the Mesa vendor file of the
//! EGL loader are set) and a GPU only when there is none (macOS: Metal). Which adapter drew a picture is printed by every
//! test (`ADAPTER ...` on stderr). Pictures of different adapters are not equal to the pixel (measured: Metal against
//! llvmpipe differs in the glyphs by up to 209 of 255 in one channel), so a snapshot has its reference per kind of adapter,
//! see [`referenzname`].
//!
//! On Linux a snapshot test does not trust the environment of its caller: it starts itself once more as a child process with
//! the software environment set (see [`auf_software`]). Without that a Linux machine with an NVIDIA card gave the GPU (Vulkan)
//! and found no reference, and `WGPU_BACKEND=gl` alone without the Mesa vendor file lost the device.

// Each test program takes what it needs of this file.
#![allow(dead_code)]

use std::path::Path;
use std::process::Command;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

use egui_kittest::Harness;
use fenster::attrappe::{Form, Griff};
use fenster::fenster::{Fenster, Szene};

/// The width of the window in points; the pictures of the tests have this size at 1 pixel to the point.
pub const BREITE: u32 = 1280;
/// The height of the window in points.
pub const HOEHE: u32 = 800;

/// The outer margin of 8 points that `egui_kittest` 0.37.0 puts around a `Ui` app (`app_kind.rs`); the harness is larger by it
/// on each side and the picture is cut back to the size of the window.
const RAND: u32 = 8;

/// Only one test of a program renders at a time. Several wgpu devices that came up side by side in one process blocked each
/// other and the program hung (measured on Linux with a discrete GPU: the whole `cargo test -p fenster` ran into its time
/// limit while the same tests, one after the other, took a second). The test holds this lock from the first harness to the
/// last pixel it reads.
static RENDERER: Mutex<()> = Mutex::new(());

/// Whether the adapter of the renderers in this program is a software adapter (a CPU adapter such as llvmpipe); set by the first
/// renderer.
static SOFTWARE: OnceLock<bool> = OnceLock::new();

/// Takes the lock of the renderer; a test that panicked while holding it does not block the others.
pub fn sperre() -> MutexGuard<'static, ()> {
    RENDERER.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The renderer of `egui_kittest` with its default adapter choice; the adapter is named on stderr.
fn renderer() -> egui_kittest::wgpu::WgpuTestRenderer {
    let rs = egui_kittest::wgpu::create_render_state(
        egui_kittest::wgpu::default_wgpu_setup(),
        egui_wgpu::RendererOptions::PREDICTABLE,
    );
    let i = rs.adapter.get_info();
    SOFTWARE.get_or_init(|| i.device_type == egui_wgpu::wgpu::DeviceType::Cpu);
    #[allow(clippy::print_stderr)]
    {
        eprintln!(
            "ADAPTER name={:?} backend={:?} device_type={:?} driver={:?}",
            i.name, i.backend, i.device_type, i.driver
        );
    }
    egui_kittest::wgpu::WgpuTestRenderer::from_render_state(rs)
}

/// The window on the mock-up at 1280 by 800 points and 1 pixel to the point: three frames, then the situation, eight frames
/// (the same steps as `kacheln.rs` took with the painter). The caller holds [`sperre`].
#[must_use]
pub fn harness(szene: &Szene, dunkel: bool) -> (Harness<'static, Fenster>, Griff) {
    let (mut f, griff) = fenster::mit_attrappe(Form::Ziel);
    f.system_dunkel = Some(dunkel);
    #[allow(clippy::cast_precision_loss)]
    let seite = egui::vec2((BREITE + 2 * RAND) as f32, (HOEHE + 2 * RAND) as f32);
    let mut h = Harness::builder()
        .with_size(seite)
        .with_pixels_per_point(1.0)
        .with_theme(if dunkel {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        })
        .with_accessibility_check(false)
        .allow_missing_glyphs()
        .with_context_setup(fenster::einrichten)
        .renderer(renderer())
        .build_ui_state(|ui, f: &mut Fenster| f.zeichnen(ui), f);
    h.run_steps(3);
    h.state_mut().szene(szene);
    h.run_steps(8);
    (h, griff)
}

/// The picture of the harness without the margin of `egui_kittest`: 1280 by 800 pixels.
///
/// # Panics
/// When the renderer gives no picture.
#[must_use]
pub fn bild_ohne_rand(h: &mut Harness<'static, Fenster>) -> image::RgbaImage {
    let voll = h.render().expect("the renderer gives a picture");
    image::imageops::crop_imm(&voll, RAND, RAND, BREITE, HOEHE).to_image()
}

/// The name of the reference of a snapshot for the adapter that drew the picture. The references of the software adapter carry
/// the plain name; a picture of a GPU is compared with the reference of the same operating system (`<name>_macos_gpu`), because
/// GPUs round differently from the software adapter. Call it after [`harness`].
///
/// # Panics
/// When no renderer has been made yet.
#[must_use]
pub fn referenzname(name: &str) -> String {
    let software = *SOFTWARE.get().expect("a harness comes first");
    assert!(
        software || std::env::var_os(KIND).is_none(),
        "the child process of a snapshot test must draw on a software adapter (device_type=Cpu); see the ADAPTER line"
    );
    if software {
        name.to_owned()
    } else {
        format!("{name}_{}_gpu", std::env::consts::OS)
    }
}

/// The mark in the environment of the child process that [`auf_software`] starts; the child runs the test itself instead of
/// starting another child.
const KIND: &str = "FENSTER_SCHNAPPSCHUSS_KIND";

/// The vendor file of Mesa for the EGL loader of glvnd. With it the GL backend of wgpu reaches llvmpipe even where the EGL of a
/// GPU driver comes first.
const MESA_EGL: &str = "/usr/share/glvnd/egl_vendor.d/50_mesa.json";

/// Runs a snapshot test on the software renderer. On Linux the test program starts itself as a child process for this one
/// test (`--exact`) with `WGPU_BACKEND=gl`, `LIBGL_ALWAYS_SOFTWARE=1` and the Mesa vendor file, and demands that the child
/// succeeds and names only CPU adapters. In the child, and on other systems, `lauf` runs directly. Nothing is skipped: without
/// the Mesa vendor file the test fails.
///
/// # Panics
/// When the vendor file is missing, the child cannot start, fails, or drew on anything but a CPU adapter.
pub fn auf_software(test: &str, lauf: impl FnOnce()) {
    if cfg!(target_os = "linux") && std::env::var_os(KIND).is_none() {
        kind(test);
    } else {
        lauf();
    }
}

/// Starts the child of [`auf_software`] and checks what it did.
fn kind(test: &str) {
    assert!(
        Path::new(MESA_EGL).is_file(),
        "{MESA_EGL} is missing: the snapshot tests need Mesa (llvmpipe) through the EGL loader of glvnd on Linux"
    );
    let programm = std::env::current_exe().expect("the path of the test program");
    let aus = Command::new(programm)
        .args([test, "--exact", "--nocapture", "--test-threads=1"])
        .env(KIND, "1")
        .env("WGPU_BACKEND", "gl")
        .env("LIBGL_ALWAYS_SOFTWARE", "1")
        .env("__EGL_VENDOR_LIBRARY_FILENAMES", MESA_EGL)
        .output()
        .expect("the child process of the snapshot test starts");
    let stdout = String::from_utf8_lossy(&aus.stdout);
    let stderr = String::from_utf8_lossy(&aus.stderr);
    #[allow(clippy::print_stderr)]
    {
        eprintln!(
            "--- child {test}: stdout ---\n{stdout}--- child {test}: stderr ---\n{stderr}--- end of child ---"
        );
    }
    assert!(
        aus.status.success(),
        "the child process of {test} failed ({}), its output is above",
        aus.status
    );
    let adapter: Vec<&str> = stderr
        .lines()
        .filter(|z| z.starts_with("ADAPTER "))
        .collect();
    assert!(
        !adapter.is_empty(),
        "the child process of {test} named no adapter, so it rendered nothing (wrong test name?)"
    );
    assert!(
        adapter.iter().all(|z| z.contains("device_type=Cpu")),
        "the child process of {test} drew on a GPU, not on the software adapter: {adapter:?}"
    );
}
