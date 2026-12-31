//! Tests for relocate_program, which follows a slicer to wherever an upgrade
//! moved it.
//!
//! Written for Creality Print 8.0, the first major version in a long while.
//! Creality names the install folder after the major version, so every 7.x
//! update landed in "Creality Print 7.0" and the saved path kept working, and
//! 8.0 went into a new folder and left the old path pointing at nothing.
//!
//! Each test builds its own folder tree under the system temp directory and
//! removes it afterwards.

use super::*;

struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        let p = std::env::temp_dir().join(format!(
            "printery-relocate-test-{}-{}-{}",
            tag,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&p).unwrap();
        Scratch(p)
    }
    fn file(&self, rel: &str) -> PathBuf {
        let p = self.0.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, b"x").unwrap();
        p
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn version_numbers_drop_out_of_names() {
    assert_eq!(unversioned("Creality Print 7.0"), unversioned("Creality Print 8.0"));
    assert_eq!(unversioned("UltiMaker Cura 5.8.1"), unversioned("UltiMaker Cura 5.9.0"));
    assert_eq!(
        unversioned("OrcaSlicer_Linux_V2.3.0.AppImage"),
        unversioned("OrcaSlicer_Linux_V2.4.2.AppImage")
    );
    // A v inside a word is a letter, not the start of a version.
    assert_ne!(unversioned("prusa-gcodeviewer.exe"), unversioned("prusa-slicer.exe"));
    assert_eq!(unversioned("prusa-gcodeviewer.exe"), "prusa-gcodeviewer.exe");
}

#[test]
fn a_path_that_still_exists_is_left_alone() {
    let s = Scratch::new("same");
    let exe = s.file("OrcaSlicer/orca-slicer.exe");
    assert_eq!(relocate_program(&exe), Some(exe));
}

#[test]
fn follows_a_new_major_version_folder() {
    let s = Scratch::new("creality");
    let new = s.file("Creality/Creality Print 8.0/CrealityPrint.exe");
    s.file("Creality/Creality Print 8.0/updater.exe");
    let old = s.0.join("Creality/Creality Print 7.0/CrealityPrint.exe");
    assert_eq!(relocate_program(&old), Some(new));
}

#[test]
fn takes_the_newest_when_the_old_folder_was_left_behind() {
    let s = Scratch::new("newest");
    s.file("Cura/UltiMaker Cura 5.8.1/UltiMaker-Cura.exe");
    std::thread::sleep(std::time::Duration::from_millis(50));
    let newer = s.file("Cura/UltiMaker Cura 5.9.0/UltiMaker-Cura.exe");
    let old = s.0.join("Cura/UltiMaker Cura 5.7.0/UltiMaker-Cura.exe");
    assert_eq!(relocate_program(&old), Some(newer));
}

#[test]
fn follows_a_renamed_appimage_in_the_same_folder() {
    let s = Scratch::new("appimage");
    let new = s.file("Apps/OrcaSlicer_Linux_V2.4.2.AppImage");
    s.file("Apps/PrusaSlicer-2.8.1.AppImage");
    let old = s.0.join("Apps/OrcaSlicer_Linux_V2.3.0.AppImage");
    assert_eq!(relocate_program(&old), Some(new));
}

#[test]
fn does_not_pick_some_other_program() {
    let s = Scratch::new("other");
    s.file("Creality/Creality Print 8.0/updater.exe");
    s.file("Creality/Creality Slicer 4.8/CrealityPrint.exe");
    s.file("Bambu Studio/bambu-studio.exe");
    let old = s.0.join("Creality/Creality Print 7.0/CrealityPrint.exe");
    assert_eq!(relocate_program(&old), None);
}

#[test]
fn nothing_found_is_none() {
    let s = Scratch::new("gone");
    let old = s.0.join("Gone 1.0/gone.exe");
    assert_eq!(relocate_program(&old), None);
}
