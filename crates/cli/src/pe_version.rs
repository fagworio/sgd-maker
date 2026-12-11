const PE_SIGNATURE: &[u8; 4] = b"PE\0\0";
const VERSION_RESOURCE_TYPE: u32 = 16;
const FIXED_FILE_INFO_SIGNATURE: u32 = 0xFEEF_04BD;

pub fn file_version(data: &[u8]) -> Option<String> {
    if data.get(..2)? != b"MZ" {
        return None;
    }

    let pe_offset = usize::try_from(read_u32(data, 0x3c)?).ok()?;
    if data.get(pe_offset..pe_offset.checked_add(4)?)? != PE_SIGNATURE {
        return None;
    }

    let coff_offset = pe_offset.checked_add(4)?;
    let section_count = usize::from(read_u16(data, coff_offset.checked_add(2)?)?);
    let optional_size = usize::from(read_u16(data, coff_offset.checked_add(16)?)?);
    let optional_offset = coff_offset.checked_add(20)?;
    let magic = read_u16(data, optional_offset)?;
    let (number_of_directories_offset, directories_offset) = match magic {
        0x10b => (92usize, 96usize),
        0x20b => (108usize, 112usize),
        _ => return None,
    };
    if optional_size < directories_offset.checked_add(3 * 8)?
        || optional_offset.checked_add(optional_size)? > data.len()
    {
        return None;
    }
    if read_u32(
        data,
        optional_offset.checked_add(number_of_directories_offset)?,
    )? < 3
    {
        return None;
    }
    let resource_entry_offset = optional_offset
        .checked_add(directories_offset)?
        .checked_add(2 * 8)?;
    let resource_rva = read_u32(data, resource_entry_offset)?;
    let resource_size =
        usize::try_from(read_u32(data, resource_entry_offset.checked_add(4)?)?).ok()?;
    if resource_rva == 0 || resource_size < 16 {
        return None;
    }

    let section_table = optional_offset.checked_add(optional_size)?;
    let resource_file_offset =
        rva_to_file_offset(data, section_table, section_count, resource_rva)?;
    let resource_end = resource_file_offset.checked_add(resource_size)?;
    data.get(resource_file_offset..resource_end)?;

    let root_entries = directory_entries(data, resource_file_offset, resource_end, 0)?;
    let version_entry = root_entries
        .into_iter()
        .find(|(name, _)| name & 0x8000_0000 == 0 && name & 0xffff == VERSION_RESOURCE_TYPE)?;
    let (_, child) = version_entry;
    if child & 0x8000_0000 == 0 {
        return None;
    }

    let payload = find_resource_payload(
        data,
        section_table,
        section_count,
        resource_file_offset,
        resource_end,
        (child & 0x7fff_ffff) as usize,
        0,
    )?;
    parse_fixed_file_version(payload)
}

fn directory_entries(
    data: &[u8],
    resource_base: usize,
    resource_end: usize,
    relative_offset: usize,
) -> Option<Vec<(u32, u32)>> {
    let directory = resource_base.checked_add(relative_offset)?;
    let header = data.get(directory..directory.checked_add(16)?)?;
    if directory.checked_add(header.len())? > resource_end {
        return None;
    }
    let named_count = usize::from(read_u16(data, directory.checked_add(12)?)?);
    let id_count = usize::from(read_u16(data, directory.checked_add(14)?)?);
    let entry_count = named_count.checked_add(id_count)?;
    let entry_start = directory.checked_add(16)?;
    let entry_bytes = entry_count.checked_mul(8)?;
    let entry_end = entry_start.checked_add(entry_bytes)?;
    if entry_end > resource_end {
        return None;
    }
    let mut entries = Vec::with_capacity(entry_count);
    for index in 0..entry_count {
        let offset = entry_start.checked_add(index.checked_mul(8)?)?;
        entries.push((
            read_u32(data, offset)?,
            read_u32(data, offset.checked_add(4)?)?,
        ));
    }
    Some(entries)
}

fn find_resource_payload(
    data: &[u8],
    section_table: usize,
    section_count: usize,
    resource_base: usize,
    resource_end: usize,
    relative_offset: usize,
    depth: usize,
) -> Option<&[u8]> {
    if depth > 4 {
        return None;
    }
    for (_, target) in directory_entries(data, resource_base, resource_end, relative_offset)? {
        let target_offset = (target & 0x7fff_ffff) as usize;
        if target & 0x8000_0000 != 0 {
            if let Some(payload) = find_resource_payload(
                data,
                section_table,
                section_count,
                resource_base,
                resource_end,
                target_offset,
                depth + 1,
            ) {
                return Some(payload);
            }
            continue;
        }

        let data_entry = resource_base.checked_add(target_offset)?;
        if data_entry.checked_add(16)? > resource_end {
            continue;
        }
        let data_rva = read_u32(data, data_entry)?;
        let data_size = usize::try_from(read_u32(data, data_entry.checked_add(4)?)?).ok()?;
        let payload_offset = rva_to_file_offset(data, section_table, section_count, data_rva)?;
        let payload_end = payload_offset.checked_add(data_size)?;
        if let Some(payload) = data.get(payload_offset..payload_end) {
            return Some(payload);
        }
    }
    None
}

fn rva_to_file_offset(
    data: &[u8],
    section_table: usize,
    section_count: usize,
    rva: u32,
) -> Option<usize> {
    if section_count == 0 {
        return None;
    }
    for index in 0..section_count {
        let section = section_table.checked_add(index.checked_mul(40)?)?;
        let virtual_address = read_u32(data, section.checked_add(12)?)?;
        let raw_size = read_u32(data, section.checked_add(16)?)?;
        let raw_pointer = read_u32(data, section.checked_add(20)?)?;
        let Some(relative) = rva.checked_sub(virtual_address) else {
            continue;
        };
        if relative < raw_size {
            let file_offset = raw_pointer.checked_add(relative)?;
            let file_offset = usize::try_from(file_offset).ok()?;
            return data.get(file_offset..).map(|_| file_offset);
        }
    }
    None
}

fn parse_fixed_file_version(data: &[u8]) -> Option<String> {
    let block_length = usize::from(read_u16(data, 0)?);
    let value_length = usize::from(read_u16(data, 2)?);
    let value_type = read_u16(data, 4)?;
    if block_length < 6 || block_length > data.len() || value_type != 0 {
        return None;
    }
    let block = data.get(..block_length)?;

    let mut cursor = 6usize;
    let mut key = Vec::new();
    loop {
        let code_unit = read_u16(block, cursor)?;
        cursor = cursor.checked_add(2)?;
        if code_unit == 0 {
            break;
        }
        key.push(code_unit);
    }
    if key != "VS_VERSION_INFO".encode_utf16().collect::<Vec<_>>() {
        return None;
    }

    let value_offset = align_to_four(cursor)?;
    if value_length < 16 || value_offset.checked_add(value_length)? > block.len() {
        return None;
    }
    if read_u32(block, value_offset)? != FIXED_FILE_INFO_SIGNATURE {
        return None;
    }
    let version_ms = read_u32(block, value_offset.checked_add(8)?)?;
    let version_ls = read_u32(block, value_offset.checked_add(12)?)?;
    Some(format!(
        "{}.{}.{}.{}",
        version_ms >> 16,
        version_ms & 0xffff,
        version_ls >> 16,
        version_ls & 0xffff
    ))
}

fn align_to_four(value: usize) -> Option<usize> {
    value.checked_add(3).map(|aligned| aligned & !3)
}

fn read_u16(data: &[u8], offset: usize) -> Option<u16> {
    Some(u16::from_le_bytes(
        data.get(offset..offset.checked_add(2)?)?.try_into().ok()?,
    ))
}

fn read_u32(data: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        data.get(offset..offset.checked_add(4)?)?.try_into().ok()?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic_pe_version(pe_plus: bool, version: [u16; 4]) -> Vec<u8> {
        let pe_offset = 0x80usize;
        let optional_size = if pe_plus { 0xf0usize } else { 0xe0usize };
        let optional_offset = pe_offset + 24;
        let section_table = optional_offset + optional_size;
        let raw_offset = 0x200usize;
        let resource_size = 0x400usize;
        let mut data = vec![0; raw_offset + resource_size];
        data[..2].copy_from_slice(b"MZ");
        write_u32(&mut data, 0x3c, pe_offset as u32);
        data[pe_offset..pe_offset + 4].copy_from_slice(PE_SIGNATURE);
        write_u16(
            &mut data,
            pe_offset + 4,
            if pe_plus { 0x8664 } else { 0x14c },
        );
        write_u16(&mut data, pe_offset + 6, 1);
        write_u16(&mut data, pe_offset + 20, optional_size as u16);
        write_u16(
            &mut data,
            optional_offset,
            if pe_plus { 0x20b } else { 0x10b },
        );
        let (number_of_directories_offset, directories_offset) = if pe_plus {
            (108usize, 112usize)
        } else {
            (92usize, 96usize)
        };
        write_u32(
            &mut data,
            optional_offset + number_of_directories_offset,
            16,
        );
        write_u32(&mut data, optional_offset + directories_offset + 16, 0x1000);
        write_u32(
            &mut data,
            optional_offset + directories_offset + 20,
            resource_size as u32,
        );

        write_u32(&mut data, section_table + 8, resource_size as u32);
        write_u32(&mut data, section_table + 12, 0x1000);
        write_u32(&mut data, section_table + 16, resource_size as u32);
        write_u32(&mut data, section_table + 20, raw_offset as u32);

        let resource_base = raw_offset;
        write_u16(&mut data, resource_base + 14, 1);
        write_u32(&mut data, resource_base + 16, VERSION_RESOURCE_TYPE);
        write_u32(&mut data, resource_base + 20, 0x8000_0020);
        write_u16(&mut data, resource_base + 0x20 + 14, 1);
        write_u32(&mut data, resource_base + 0x20 + 16, 1);
        write_u32(&mut data, resource_base + 0x20 + 20, 0x8000_0040);
        write_u16(&mut data, resource_base + 0x40 + 14, 1);
        write_u32(&mut data, resource_base + 0x40 + 16, 0x409);
        write_u32(&mut data, resource_base + 0x40 + 20, 0x60);
        write_u32(&mut data, resource_base + 0x60, 0x1080);

        let mut version_info = vec![0; 6];
        for code_unit in "VS_VERSION_INFO".encode_utf16().chain([0]) {
            version_info.extend_from_slice(&code_unit.to_le_bytes());
        }
        while !version_info.len().is_multiple_of(4) {
            version_info.push(0);
        }
        let value_start = version_info.len();
        version_info.resize(value_start + 52, 0);
        write_u32(&mut version_info, value_start, FIXED_FILE_INFO_SIGNATURE);
        write_u32(
            &mut version_info,
            value_start + 8,
            (u32::from(version[0]) << 16) | u32::from(version[1]),
        );
        write_u32(
            &mut version_info,
            value_start + 12,
            (u32::from(version[2]) << 16) | u32::from(version[3]),
        );
        let version_info_length = version_info.len() as u16;
        write_u16(&mut version_info, 0, version_info_length);
        write_u16(&mut version_info, 2, 52);
        write_u16(&mut version_info, 4, 0);
        write_u32(&mut data, resource_base + 0x64, version_info.len() as u32);
        let version_offset = resource_base + 0x80;
        data[version_offset..version_offset + version_info.len()].copy_from_slice(&version_info);
        data
    }

    fn write_u16(data: &mut [u8], offset: usize, value: u16) {
        data[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
    }

    fn write_u32(data: &mut [u8], offset: usize, value: u32) {
        data[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }

    #[test]
    fn reads_pe32_and_pe32_plus_versions() {
        assert_eq!(
            file_version(&synthetic_pe_version(false, [1, 1, 2, 1])),
            Some("1.1.2.1".to_string())
        );
        assert_eq!(
            file_version(&synthetic_pe_version(true, [2, 0, 24, 1028])),
            Some("2.0.24.1028".to_string())
        );
    }

    #[test]
    fn rejects_non_pe_and_malformed_resource_offsets() {
        assert_eq!(file_version(b"not a PE image"), None);
        let mut malformed = synthetic_pe_version(false, [1, 1, 2, 1]);
        write_u32(&mut malformed, 0x80 + 4 + 20 + 96 + 16, u32::MAX);
        assert_eq!(file_version(&malformed), None);

        let mut truncated_optional_header = synthetic_pe_version(false, [1, 1, 2, 1]);
        write_u16(&mut truncated_optional_header, 0x80 + 4 + 16, 0x20);
        assert_eq!(file_version(&truncated_optional_header), None);
    }
}
