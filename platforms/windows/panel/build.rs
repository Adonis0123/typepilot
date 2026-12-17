include!("../common/rsrc_coff.rs");

fn main() {
    emit_windows_exe_resources(ExeResourceMeta {
        ico_rel_path: "../assets/TypePilot.ico",
        file_description: "TypePilot Settings Panel",
        internal_name: "typepilot-panel",
        original_filename: "typepilot-panel.exe",
    });
}
