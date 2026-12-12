#[derive(Debug)]
pub(crate) struct VarintError {
    pub(crate) code: &'static str,
    pub(crate) offset: usize,
    pub(crate) message: &'static str,
}

pub(crate) fn read_varint(
    bytes: &[u8],
    cursor: &mut usize,
    end: usize,
) -> Result<u32, VarintError> {
    let start = *cursor;
    let mut value = 0_u32;
    for byte_index in 0..5 {
        if *cursor >= end || *cursor >= bytes.len() {
            return Err(VarintError {
                code: "integer_truncated",
                offset: start,
                message: "A variable-length integer ended before its final byte.",
            });
        }
        let byte = bytes[*cursor];
        *cursor += 1;
        if value > (u32::MAX >> 7) {
            return Err(VarintError {
                code: "integer_overflow",
                offset: start,
                message: "A variable-length integer exceeds 32 bits.",
            });
        }
        value = (value << 7) | u32::from(byte & 0x7f);
        if byte & 0x80 == 0 {
            return Ok(value);
        }
        if byte_index == 4 {
            return Err(VarintError {
                code: "integer_too_long",
                offset: start,
                message: "A variable-length integer uses more than five bytes.",
            });
        }
    }
    Err(VarintError {
        code: "integer_too_long",
        offset: start,
        message: "A variable-length integer uses more than five bytes.",
    })
}

pub(crate) fn encode_varint(mut value: u32) -> Vec<u8> {
    let mut output = vec![(value & 0x7f) as u8];
    value >>= 7;
    while value > 0 {
        output.insert(0, ((value & 0x7f) as u8) | 0x80);
        value >>= 7;
    }
    output
}
