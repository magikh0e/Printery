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

fn entry(name: &str, icon: Option<String>, location: Option<String>) -> Installed {
    Installed { name: name.into(), icon, location }
}

#[test]
fn reads_the_icon_entry_however_it_is_written() {
    assert_eq!(icon_path(r#""C:\Program Files\A\a.exe",0"#), Some(PathBuf::from(r"C:\Program Files\A\a.exe")));
    assert_eq!(icon_path(r"C:\Program Files\A\a.exe,-101"), Some(PathBuf::from(r"C:\Program Files\A\a.exe")));
    assert_eq!(icon_path(r"C:\Program Files\A\a.exe"), Some(PathBuf::from(r"C:\Program Files\A\a.exe")));
    // OrcaSlicer 2.4.2 writes its folder twice.
    assert_eq!(
        icon_path(r"C:\Program Files\OrcaSlicer\C:\Program Files\OrcaSlicer\orca-slicer.exe"),
        Some(PathBuf::from(r"C:\Program Files\OrcaSlicer\orca-slicer.exe"))
    );
    assert_eq!(icon_path(""), None);
}

#[test]
fn installed_list_finds_a_program_that_was_renamed_too() {
    // Cura 4 to 5: a new folder name and a new program name.
    let s = Scratch::new("cura-rename");
    let new = s.file("UltiMaker Cura 5.9.0/UltiMaker-Cura.exe");
    s.file("UltiMaker Cura 5.9.0/Uninstall.exe");
    let old = s.0.join("Ultimaker Cura 4.13.1/Cura.exe");
    assert_eq!(relocate_program(&old), None, "nothing on disk links the two");
    let list = vec![
        entry("Bambu Studio", Some(s.file("Bambu Studio/bambu-studio.exe").display().to_string()), None),
        entry("UltiMaker Cura 5.9.0", Some(format!("\"{}\",0", new.display())), None),
    ];
    assert_eq!(from_installed(&old, &list), Some(new));
}

#[test]
fn installed_list_skips_uninstallers_and_falls_back_to_the_folder() {
    let s = Scratch::new("uninst");
    let new = s.file("Creality Print 8.0/CrealityPrint.exe");
    let un = s.file("Creality Print 8.0/Uninstall.exe");
    let old = s.0.join("Elsewhere/Creality Print 7.0/CrealityPrint.exe");
    let list = vec![entry(
        "Creality Print 8.0",
        Some(un.display().to_string()),
        Some(s.0.join("Creality Print 8.0").display().to_string()),
    )];
    assert_eq!(from_installed(&old, &list), Some(new));
}

#[test]
fn installed_list_ignores_other_programs_and_short_names() {
    let s = Scratch::new("unrelated");
    let other = s.file("Bin Tool/bintool.exe");
    let old = s.0.join("bin/run.exe");
    let list = vec![
        entry("Bin", Some(other.display().to_string()), None),
        entry("Run", Some(other.display().to_string()), None),
        entry("OrcaSlicer", Some(s.file("OrcaSlicer/orca-slicer.exe").display().to_string()), None),
    ];
    assert_eq!(from_installed(&old, &list), None);
}

#[test]
fn installed_list_needs_the_program_to_exist() {
    let s = Scratch::new("missing");
    let old = s.0.join("Creality Print 7.0/CrealityPrint.exe");
    let list = vec![entry(
        "Creality Print 8.0",
        Some(s.0.join("Creality Print 8.0/CrealityPrint.exe").display().to_string()),
        None,
    )];
    assert_eq!(from_installed(&old, &list), None);
}

/// Reads this machine's real installed programs list. Not a pass or fail on
/// anyone else's machine, so it only prints what it would match for a
/// Creality Print 7.0 path. Run with --ignored --nocapture.
#[test]
#[ignore]
fn show_this_machines_match() {
    let old = PathBuf::from(r"C:\Program Files\Creality\Creality Print 7.0\CrealityPrint.exe");
    let list = installed_programs();
    println!("{} installed programs listed", list.len());
    println!("beside the old path: {:?}", relocate_program(&old));
    println!("from the installed list: {:?}", from_installed(&old, &list));
    let cura = PathBuf::from(r"C:\Program Files\Ultimaker Cura 4.13.1\Cura.exe");
    println!("an old Cura path: {:?}", from_installed(&cura, &list));
}
