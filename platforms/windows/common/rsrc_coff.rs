// Shared pure-Rust x86_64 COFF `.rsrc` object generator for TypePilot Windows binaries.
// Embeds:
//   - `RT_ICON` (3) + `RT_GROUP_ICON` (14, ID 1): multi-size `TypePilot.ico`
//   - `RT_VERSION` (16, ID 1): Win32 `VS_VERSIONINFO` (`FileDescription`, `ProductName`, etc.)
//   - `RT_MANIFEST` (24, ID 1): `asInvoker` UAC level (prevents heuristic admin elevation on
//     `*-Setup.exe` and `\\wsl.localhost` UNC launches) + `PerMonitorV2` DPI + Common Controls v6.

struct ExeResourceMeta<'a> {
    ico_rel_path: &'a str,
    file_description: &'a str,
    internal_name: &'a str,
    original_filename: &'a str,
}

// Windows file and assembly versions require four numeric components.
const FILE_VERSION: &str = concat!(
    env!("CARGO_PKG_VERSION_MAJOR"),
    ".",
    env!("CARGO_PKG_VERSION_MINOR"),
    ".",
    env!("CARGO_PKG_VERSION_PATCH"),
    ".0"
);

fn align4(buf: &mut Vec<u8>) {
    while !buf.len().is_multiple_of(4) {
        buf.push(0);
    }
}

fn push_utf16_z(buf: &mut Vec<u8>, text: &str) {
    for unit in text.encode_utf16() {
        buf.extend_from_slice(&unit.to_le_bytes());
    }
    buf.extend_from_slice(&0u16.to_le_bytes());
}

fn begin_ver_node(buf: &mut Vec<u8>, value_len: u16, wtype: u16, key: &str) -> usize {
    align4(buf);
    let start = buf.len();
    buf.extend_from_slice(&0u16.to_le_bytes()); // patched by end_ver_node
    buf.extend_from_slice(&value_len.to_le_bytes());
    buf.extend_from_slice(&wtype.to_le_bytes());
    push_utf16_z(buf, key);
    align4(buf);
    start
}

fn end_ver_node(buf: &mut [u8], start: usize) {
    let len = (buf.len() - start) as u16;
    buf[start..start + 2].copy_from_slice(&len.to_le_bytes());
}

fn build_version_info(meta: &ExeResourceMeta<'_>) -> Vec<u8> {
    let mut buf = Vec::with_capacity(768);
    let root = begin_ver_node(&mut buf, 52, 0, "VS_VERSION_INFO");

    let [major, minor, patch] = [
        env!("CARGO_PKG_VERSION_MAJOR"),
        env!("CARGO_PKG_VERSION_MINOR"),
        env!("CARGO_PKG_VERSION_PATCH"),
    ]
    .map(|s| u32::from(s.parse::<u16>().expect("Windows version exceeds 16 bits")));
    let ms = major << 16 | minor;
    let ls = patch << 16;
    // VS_FIXEDFILEINFO stores each version as two pairs of 16-bit integers.
    for word in [
        0xFEEF_04BDu32,
        0x0001_0000,
        ms,
        ls,
        ms,
        ls,
        0x0000_003F, // FileFlagsMask
        0x0000_0000, // FileFlags
        0x0004_0004, // VOS_NT_WINDOWS32
        0x0000_0001, // VFT_APP
        0x0000_0000, // VFT2_UNKNOWN
        0x0000_0000,
        0x0000_0000,
    ] {
        buf.extend_from_slice(&word.to_le_bytes());
    }

    let sfi = begin_ver_node(&mut buf, 0, 1, "StringFileInfo");
    let st = begin_ver_node(&mut buf, 0, 1, "040904B0");
    for (k, v) in [
        ("CompanyName", "TypePilot"),
        ("FileDescription", meta.file_description),
        ("FileVersion", FILE_VERSION),
        ("InternalName", meta.internal_name),
        ("LegalCopyright", "Copyright (C) 2026 TypePilot (GPL-3.0)"),
        ("OriginalFilename", meta.original_filename),
        ("ProductName", "TypePilot"),
        ("ProductVersion", env!("CARGO_PKG_VERSION")),
    ] {
        let val_u16_len = (v.encode_utf16().count() + 1) as u16;
        let entry = begin_ver_node(&mut buf, val_u16_len, 1, k);
        push_utf16_z(&mut buf, v);
        end_ver_node(&mut buf, entry);
    }
    end_ver_node(&mut buf, st);
    end_ver_node(&mut buf, sfi);

    let vfi = begin_ver_node(&mut buf, 0, 1, "VarFileInfo");
    let var = begin_ver_node(&mut buf, 4, 0, "Translation");
    buf.extend_from_slice(&0x0409u16.to_le_bytes());
    buf.extend_from_slice(&0x04B0u16.to_le_bytes());
    end_ver_node(&mut buf, var);
    end_ver_node(&mut buf, vfi);

    end_ver_node(&mut buf, root);
    buf
}

fn build_as_invoker_manifest() -> Vec<u8> {
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0" xmlns:asmv3="urn:schemas-microsoft-com:asm.v3">
  <assemblyIdentity type="win32" name="app.typepilot.desktop" version="$FILE_VERSION" processorArchitecture="amd64"/>
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
    </application>
  </compatibility>
  <asmv3:application>
    <asmv3:windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2,PerMonitor</dpiAwareness>
    </asmv3:windowsSettings>
  </asmv3:application>
</assembly>"#
        .replace("$FILE_VERSION", FILE_VERSION)
        .into_bytes()
}

fn emit_windows_exe_resources(meta: ExeResourceMeta<'_>) {
    println!("cargo:rerun-if-changed={}", meta.ico_rel_path);
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let manifest_dir =
        std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let ico_path = manifest_dir.join(meta.ico_rel_path);
    let ico = std::fs::read(&ico_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", ico_path.display()));
    assert!(ico.len() >= 6, "invalid ICO header");
    let reserved = u16::from_le_bytes([ico[0], ico[1]]);
    let ico_type = u16::from_le_bytes([ico[2], ico[3]]);
    let icon_count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    assert!(
        reserved == 0 && ico_type == 1 && icon_count > 0 && ico.len() >= 6 + icon_count * 16,
        "malformed ICO directory"
    );

    // Payloads order: [0..icon_count] = RT_ICON frames, [icon_count] = RT_GROUP_ICON,
    // [icon_count + 1] = RT_VERSION, [icon_count + 2] = RT_MANIFEST.
    let mut payloads: Vec<Vec<u8>> = Vec::with_capacity(icon_count + 3);
    let mut grp_dir = Vec::with_capacity(6 + icon_count * 14);
    grp_dir.extend_from_slice(&0u16.to_le_bytes());
    grp_dir.extend_from_slice(&1u16.to_le_bytes());
    grp_dir.extend_from_slice(&(icon_count as u16).to_le_bytes());

    for i in 0..icon_count {
        let e = &ico[6 + i * 16..6 + (i + 1) * 16];
        let size = u32::from_le_bytes([e[8], e[9], e[10], e[11]]) as usize;
        let offset = u32::from_le_bytes([e[12], e[13], e[14], e[15]]) as usize;
        assert!(offset + size <= ico.len(), "ICO frame out of bounds");
        payloads.push(ico[offset..offset + size].to_vec());
        grp_dir.extend_from_slice(&e[0..12]);
        grp_dir.extend_from_slice(&((i + 1) as u16).to_le_bytes());
    }
    payloads.push(grp_dir);
    payloads.push(build_version_info(&meta));
    payloads.push(build_as_invoker_manifest());

    let total_items = payloads.len(); // icon_count + 3
    let mut rsrc = Vec::<u8>::new();

    let push_dir_hdr = |buf: &mut Vec<u8>, id_entries: u16| {
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&id_entries.to_le_bytes());
    };
    let push_dir_entry = |buf: &mut Vec<u8>, id: u32, target_off: u32, is_subdir: bool| {
        buf.extend_from_slice(&id.to_le_bytes());
        let off = if is_subdir {
            0x8000_0000 | target_off
        } else {
            target_off
        };
        buf.extend_from_slice(&off.to_le_bytes());
    };

    let off_root = 0u32;
    let size_root = 16 + 4 * 8; // 4 resource types: 3, 14, 16, 24
    let off_icons_dir = off_root + size_root as u32;
    let size_icons_dir = 16 + icon_count * 8;
    let off_group_dir = off_icons_dir + size_icons_dir as u32;
    let size_single_id_dir = 16 + 8;
    let off_version_dir = off_group_dir + size_single_id_dir as u32;
    let off_manifest_dir = off_version_dir + size_single_id_dir as u32;
    let off_langs_base = off_manifest_dir + size_single_id_dir as u32;
    let size_one_lang = 16 + 8;
    let off_data_entries_base = off_langs_base + (total_items * size_one_lang) as u32;
    let off_payloads_base = off_data_entries_base + (total_items * 16) as u32;

    // 1. Root Type Directory (sorted ascending: 3, 14, 16, 24).
    push_dir_hdr(&mut rsrc, 4);
    push_dir_entry(&mut rsrc, 3, off_icons_dir, true); // RT_ICON
    push_dir_entry(&mut rsrc, 14, off_group_dir, true); // RT_GROUP_ICON
    push_dir_entry(&mut rsrc, 16, off_version_dir, true); // RT_VERSION
    push_dir_entry(&mut rsrc, 24, off_manifest_dir, true); // RT_MANIFEST

    // 2A. RT_ICON IDs (1..=icon_count)
    push_dir_hdr(&mut rsrc, icon_count as u16);
    for i in 0..icon_count {
        push_dir_entry(
            &mut rsrc,
            (i + 1) as u32,
            off_langs_base + (i * size_one_lang) as u32,
            true,
        );
    }

    // 2B. RT_GROUP_ICON ID 1
    push_dir_hdr(&mut rsrc, 1);
    push_dir_entry(
        &mut rsrc,
        1,
        off_langs_base + (icon_count * size_one_lang) as u32,
        true,
    );

    // 2C. RT_VERSION ID 1
    push_dir_hdr(&mut rsrc, 1);
    push_dir_entry(
        &mut rsrc,
        1,
        off_langs_base + ((icon_count + 1) * size_one_lang) as u32,
        true,
    );

    // 2D. RT_MANIFEST ID 1 (CREATEPROCESS_MANIFEST_RESOURCE_ID)
    push_dir_hdr(&mut rsrc, 1);
    push_dir_entry(
        &mut rsrc,
        1,
        off_langs_base + ((icon_count + 2) * size_one_lang) as u32,
        true,
    );

    // 3. Language directories (0x0409)
    for k in 0..total_items {
        push_dir_hdr(&mut rsrc, 1);
        push_dir_entry(
            &mut rsrc,
            0x0409,
            off_data_entries_base + (k * 16) as u32,
            false,
        );
    }
    assert_eq!(rsrc.len() as u32, off_data_entries_base);

    let mut cur_off = off_payloads_base as usize;
    let mut payload_offsets = Vec::with_capacity(total_items);
    for p in &payloads {
        cur_off = (cur_off + 7) & !7;
        payload_offsets.push(cur_off as u32);
        cur_off += p.len();
    }
    let total_rsrc_size = (cur_off + 7) & !7;

    // 4. IMAGE_RESOURCE_DATA_ENTRY array
    let mut reloc_vaddrs = Vec::with_capacity(total_items);
    for k in 0..total_items {
        reloc_vaddrs.push(rsrc.len() as u32);
        rsrc.extend_from_slice(&payload_offsets[k].to_le_bytes());
        rsrc.extend_from_slice(&(payloads[k].len() as u32).to_le_bytes());
        rsrc.extend_from_slice(&0u32.to_le_bytes());
        rsrc.extend_from_slice(&0u32.to_le_bytes());
    }
    assert_eq!(rsrc.len() as u32, off_payloads_base);

    // 5. Payloads
    for (k, p) in payloads.iter().enumerate() {
        rsrc.resize(payload_offsets[k] as usize, 0);
        rsrc.extend_from_slice(p);
    }
    rsrc.resize(total_rsrc_size, 0);

    // COFF x86_64 object wrapper
    let ptr_raw_data = 20u32 + 40u32;
    let ptr_relocs = ptr_raw_data + rsrc.len() as u32;
    let ptr_symtab = ptr_relocs + (total_items * 10) as u32;

    let mut coff = Vec::with_capacity((ptr_symtab + 22) as usize);
    coff.extend_from_slice(&0x8664u16.to_le_bytes()); // AMD64
    coff.extend_from_slice(&1u16.to_le_bytes()); // 1 section
    coff.extend_from_slice(&0u32.to_le_bytes());
    coff.extend_from_slice(&ptr_symtab.to_le_bytes());
    coff.extend_from_slice(&1u32.to_le_bytes()); // 1 symbol
    coff.extend_from_slice(&0u16.to_le_bytes());
    coff.extend_from_slice(&0u16.to_le_bytes());

    coff.extend_from_slice(b".rsrc\0\0\0");
    coff.extend_from_slice(&0u32.to_le_bytes());
    coff.extend_from_slice(&0u32.to_le_bytes());
    coff.extend_from_slice(&(rsrc.len() as u32).to_le_bytes());
    coff.extend_from_slice(&ptr_raw_data.to_le_bytes());
    coff.extend_from_slice(&ptr_relocs.to_le_bytes());
    coff.extend_from_slice(&0u32.to_le_bytes());
    coff.extend_from_slice(&(total_items as u16).to_le_bytes());
    coff.extend_from_slice(&0u16.to_le_bytes());
    coff.extend_from_slice(&0x4000_0040u32.to_le_bytes());

    coff.extend_from_slice(&rsrc);

    for va in reloc_vaddrs {
        coff.extend_from_slice(&va.to_le_bytes());
        coff.extend_from_slice(&0u32.to_le_bytes());
        coff.extend_from_slice(&0x0003u16.to_le_bytes()); // IMAGE_REL_AMD64_ADDR32NB
    }

    coff.extend_from_slice(b".rsrc\0\0\0");
    coff.extend_from_slice(&0u32.to_le_bytes());
    coff.extend_from_slice(&1i16.to_le_bytes());
    coff.extend_from_slice(&0u16.to_le_bytes());
    coff.push(3u8); // IMAGE_SYM_CLASS_STATIC
    coff.push(0u8);
    coff.extend_from_slice(&4u32.to_le_bytes());

    let out_dir = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let obj_path = out_dir.join("typepilot_win_rsrc.o");
    std::fs::write(&obj_path, &coff).expect("write typepilot_win_rsrc.o");
    println!("cargo:rustc-link-arg-bins={}", obj_path.display());
}
