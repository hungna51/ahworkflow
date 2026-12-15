//! Embeds `assets/logo/app-icon.ico` into the Windows executable resource section
//! so File Explorer, shortcuts, and pinned taskbar icons display the AHWorkflow logo.

use std::env;
use std::fs;
use std::path::PathBuf;

const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;
const MEM_FLAGS_ICON: u16 = 0x1030;

fn main() {
    let manifest_dir =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let ico_path = manifest_dir.join("../../assets/logo/app-icon.ico");
    println!("cargo:rerun-if-changed={}", ico_path.display());

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }

    let ico = fs::read(&ico_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", ico_path.display()));
    let res = ico_to_res(&ico)
        .unwrap_or_else(|e| panic!("invalid icon file {}: {e}", ico_path.display()));

    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR"));
    let res_path = out_dir.join("app-icon.res");
    fs::write(&res_path, res)
        .unwrap_or_else(|e| panic!("failed to write {}: {e}", res_path.display()));

    println!("cargo:rustc-link-arg-bin=ahw-app={}", res_path.display());
}

fn write_resource_header(
    out: &mut Vec<u8>,
    data_size: u32,
    res_type: u16,
    res_id: u16,
    memory_flags: u16,
) {
    out.extend_from_slice(&data_size.to_le_bytes());
    out.extend_from_slice(&32u32.to_le_bytes());
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&res_type.to_le_bytes());
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&res_id.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&memory_flags.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
}

fn write_resource(
    out: &mut Vec<u8>,
    res_type: u16,
    res_id: u16,
    data: &[u8],
) -> Result<(), String> {
    let data_size = u32::try_from(data.len()).map_err(|_| "resource exceeds u32".to_owned())?;
    write_resource_header(out, data_size, res_type, res_id, MEM_FLAGS_ICON);
    out.extend_from_slice(data);
    while !out.len().is_multiple_of(4) {
        out.push(0);
    }
    Ok(())
}

fn u16_at(bytes: &[u8], offset: usize) -> Result<u16, String> {
    let slice: [u8; 2] = bytes
        .get(offset..offset + 2)
        .ok_or_else(|| "unexpected EOF reading u16".to_owned())?
        .try_into()
        .map_err(|_| "unexpected slice length".to_owned())?;
    Ok(u16::from_le_bytes(slice))
}

fn u32_at(bytes: &[u8], offset: usize) -> Result<u32, String> {
    let slice: [u8; 4] = bytes
        .get(offset..offset + 4)
        .ok_or_else(|| "unexpected EOF reading u32".to_owned())?
        .try_into()
        .map_err(|_| "unexpected slice length".to_owned())?;
    Ok(u32::from_le_bytes(slice))
}

fn ico_to_res(ico: &[u8]) -> Result<Vec<u8>, String> {
    if ico.len() < 6 {
        return Err("ICO header too short".to_owned());
    }
    let reserved = u16_at(ico, 0)?;
    let kind = u16_at(ico, 2)?;
    let count = u16_at(ico, 4)?;
    if reserved != 0 || kind != 1 || count == 0 {
        return Err("not a valid ICO directory".to_owned());
    }

    let mut res = Vec::with_capacity(ico.len() + 256);
    // Win32 .res files start with an empty 32-byte dummy resource header.
    write_resource_header(&mut res, 0, 0, 0, 0);

    let mut group = Vec::with_capacity(6 + usize::from(count) * 14);
    group.extend_from_slice(&ico[0..6]);

    for idx in 0..usize::from(count) {
        let entry_off = 6 + idx * 16;
        let entry = ico
            .get(entry_off..entry_off + 16)
            .ok_or_else(|| "ICO directory entry out of bounds".to_owned())?;
        let bytes_in_res =
            usize::try_from(u32_at(entry, 8)?).map_err(|_| "icon size overflow".to_owned())?;
        let image_offset =
            usize::try_from(u32_at(entry, 12)?).map_err(|_| "icon offset overflow".to_owned())?;
        let end = image_offset
            .checked_add(bytes_in_res)
            .ok_or_else(|| "icon range overflow".to_owned())?;
        let img = ico
            .get(image_offset..end)
            .ok_or_else(|| "ICO image payload out of bounds".to_owned())?;

        let icon_id = u16::try_from(idx + 1).map_err(|_| "too many icons".to_owned())?;
        write_resource(&mut res, RT_ICON, icon_id, img)?;

        group.extend_from_slice(&entry[0..12]);
        group.extend_from_slice(&icon_id.to_le_bytes());
    }

    write_resource(&mut res, RT_GROUP_ICON, 1, &group)?;
    Ok(res)
}
