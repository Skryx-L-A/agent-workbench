//! Snapshots of the window: two scenes of the mock-up (the six tiles in dark, one tile in light), rendered by egui through wgpu
//! and compared with the pictures in `tests/snapshots/` (`kittest.toml` of this crate names the folder and the limits).
//!
//! `UPDATE_SNAPSHOTS=1 cargo test -p fenster --locked --test schnappschuss` writes the references anew; a failed comparison
//! leaves `<name>.new.png` and `<name>.diff.png` beside the reference. The plain references are drawn by the software renderer
//! (llvmpipe through the GL backend of wgpu); a GPU has its own, `<name>_<os>_gpu.png` (see the module `gemeinsam`). On Linux
//! each test runs in a child process of its own on llvmpipe, whatever the caller set (`gemeinsam::auf_software`).

mod gemeinsam;

use egui_kittest::SnapshotOptions;
use fenster::fenster::Szene;

/// One scene as snapshot. The limits come from `kittest.toml`.
fn schnappschuss(name: &str, szene: &Szene, dunkel: bool) {
    let _sperre = gemeinsam::sperre();
    let (mut h, _griff) = gemeinsam::harness(szene, dunkel);
    let bild = gemeinsam::bild_ohne_rand(&mut h);
    let referenz = gemeinsam::referenzname(name);
    egui_kittest::image_snapshot_options(&bild, &referenz, &SnapshotOptions::new());
}

#[test]
fn snapshot_six_tiles_dark() {
    gemeinsam::auf_software("snapshot_six_tiles_dark", || {
        schnappschuss("kacheln_sechs_dunkel", &Szene::WorkerKacheln, true);
    });
}

#[test]
fn snapshot_single_tile_light() {
    gemeinsam::auf_software("snapshot_single_tile_light", || {
        schnappschuss("kacheln_einzeln_hell", &Szene::WorkerEinzeln, false);
    });
}
