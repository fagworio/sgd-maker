use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

const SCHEMA: &str = include_str!("lcf_audit_schema.tsv");
const SCHEMA_VERSION: &str = "EasyRPG liblcf 0.8.1 (commit 92c4450a)";
const MAX_FILE_BYTES: u64 = 256 * 1024 * 1024;
const MAX_RECORDS: usize = 1_000_000;
const MAX_ARRAY_ITEMS: u32 = 1_000_000;
const MAX_NESTING_DEPTH: usize = 128;

#[derive(Default, Serialize)]
struct AuditReport {
    schema_version: String,
    status: String,
    format: Option<String>,
    schema_reference: String,
    file_bytes: usize,
    chunks: Vec<ChunkRecord>,
    unknown_chunks: usize,
    opaque_payloads: usize,
    termination: Option<String>,
    diagnostics: Vec<AuditDiagnostic>,
}

#[derive(Serialize)]
struct ChunkRecord {
    logical_path: String,
    structure: String,
    field_name: Option<String>,
    id: u32,
    offset: usize,
    payload_offset: usize,
    size: usize,
    payload_sha256: String,
    recognized: bool,
    payload_shape: String,
}

#[derive(Serialize)]
struct AuditDiagnostic {
    severity: &'static str,
    code: &'static str,
    offset: usize,
    message: String,
}

#[derive(Clone, Copy)]
enum FileKind {
    Ldb,
    Lmt,
    Lmu,
}

impl FileKind {
    fn root_structure(self) -> &'static str {
        match self {
            Self::Ldb => "Database",
            Self::Lmt => "TreeMap",
            Self::Lmu => "Map",
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Ldb => "ldb",
            Self::Lmt => "lmt",
            Self::Lmu => "lmu",
        }
    }
}

#[derive(Clone)]
enum FieldShape {
    Opaque,
    Object(String),
    ArrayObject(String),
}

#[derive(Clone)]
struct FieldDefinition {
    name: String,
    shape: FieldShape,
}

struct Failure {
    code: &'static str,
    offset: usize,
    message: String,
}

struct Parser<'a> {
    bytes: &'a [u8],
    cursor: usize,
    schema: HashMap<String, HashMap<u32, FieldDefinition>>,
    report: AuditReport,
}

impl<'a> Parser<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            cursor: 0,
            schema: parse_schema(),
            report: AuditReport {
                schema_version: "1.0".to_string(),
                status: "ok".to_string(),
                schema_reference: SCHEMA_VERSION.to_string(),
                file_bytes: bytes.len(),
                ..AuditReport::default()
            },
        }
    }

    fn fail(&self, code: &'static str, message: impl Into<String>) -> Failure {
        Failure {
            code,
            offset: self.cursor,
            message: message.into(),
        }
    }

    fn read_varint(&mut self, end: usize) -> Result<u32, Failure> {
        let start = self.cursor;
        let mut value = 0_u32;
        for byte_index in 0..5 {
            if self.cursor >= end {
                return Err(self.fail(
                    "integer_truncated",
                    "A variable-length integer ended before its final byte.",
                ));
            }
            let byte = self.bytes[self.cursor];
            self.cursor += 1;
            if value > (u32::MAX >> 7) {
                return Err(Failure {
                    code: "integer_overflow",
                    offset: start,
                    message: "A variable-length integer exceeds 32 bits.".to_string(),
                });
            }
            value = (value << 7) | u32::from(byte & 0x7f);
            if byte & 0x80 == 0 {
                return Ok(value);
            }
            if byte_index == 4 {
                return Err(Failure {
                    code: "integer_too_long",
                    offset: start,
                    message: "A variable-length integer uses more than five bytes.".to_string(),
                });
            }
        }
        Err(Failure {
            code: "integer_too_long",
            offset: start,
            message: "A variable-length integer uses more than five bytes.".to_string(),
        })
    }

    fn parse_object(
        &mut self,
        structure: &str,
        logical_path: &str,
        end: usize,
        allow_eof: bool,
        require_end_after_terminator: bool,
        depth: usize,
    ) -> Result<bool, Failure> {
        if depth > MAX_NESTING_DEPTH {
            return Err(self.fail(
                "nesting_limit_exceeded",
                "The object nesting depth exceeds the audit limit.",
            ));
        }

        loop {
            if self.cursor == end {
                if allow_eof {
                    return Ok(false);
                }
                return Err(self.fail(
                    "object_terminator_missing",
                    format!("The {structure} object has no zero-ID terminator."),
                ));
            }
            if self.cursor > end {
                return Err(self.fail(
                    "object_bounds_invalid",
                    format!("The {structure} object exceeded its containing payload."),
                ));
            }

            let chunk_offset = self.cursor;
            let id = self.read_varint(end)?;
            if id == 0 {
                if self.cursor != end && require_end_after_terminator {
                    return Err(self.fail(
                        "object_trailing_bytes",
                        format!("The {structure} object has bytes after its terminator."),
                    ));
                }
                return Ok(true);
            }
            let size = self.read_varint(end)? as usize;
            let payload_offset = self.cursor;
            let payload_end = payload_offset
                .checked_add(size)
                .ok_or_else(|| self.fail("chunk_size_overflow", "Chunk size overflowed."))?;
            if payload_end > end {
                return Err(Failure {
                    code: "chunk_size_out_of_bounds",
                    offset: chunk_offset,
                    message: format!(
                        "Chunk {id:#x} declares {size} bytes outside its containing object."
                    ),
                });
            }

            if self.report.chunks.len() >= MAX_RECORDS {
                return Err(Failure {
                    code: "chunk_limit_exceeded",
                    offset: chunk_offset,
                    message: "The file exceeds the audit chunk-record limit.".to_string(),
                });
            }

            let definition = self
                .schema
                .get(structure)
                .and_then(|fields| fields.get(&id))
                .cloned();
            let field_name = definition.as_ref().map(|field| field.name.clone());
            let recognized = definition.is_some();
            let payload_shape = match definition.as_ref().map(|field| &field.shape) {
                Some(FieldShape::Object(_)) => "object",
                Some(FieldShape::ArrayObject(_)) => "array_object",
                Some(FieldShape::Opaque) => "opaque",
                None => "unknown",
            };
            let field_path = match field_name.as_ref() {
                Some(name) => format!("{logical_path}.{name}"),
                None => format!("{logical_path}.unknown_0x{id:x}"),
            };
            self.report.chunks.push(ChunkRecord {
                logical_path: field_path.clone(),
                structure: structure.to_string(),
                field_name,
                id,
                offset: chunk_offset,
                payload_offset,
                size,
                payload_sha256: sha256_hex(&self.bytes[payload_offset..payload_end]),
                recognized,
                payload_shape: payload_shape.to_string(),
            });
            if !recognized {
                self.report.unknown_chunks += 1;
            }
            if recognized && payload_shape == "opaque" {
                self.report.opaque_payloads += 1;
            }

            match definition.map(|field| field.shape) {
                Some(FieldShape::Object(child_structure)) => {
                    self.cursor = payload_offset;
                    let terminated = self.parse_object(
                        &child_structure,
                        &format!("{field_path}.{child_structure}"),
                        payload_end,
                        false,
                        true,
                        depth + 1,
                    )?;
                    if !terminated || self.cursor != payload_end {
                        return Err(self.fail(
                            "nested_object_size_mismatch",
                            "A nested object did not consume its declared payload size.",
                        ));
                    }
                }
                Some(FieldShape::ArrayObject(child_structure)) => {
                    self.cursor = payload_offset;
                    let count = self.read_varint(payload_end)?;
                    if count > MAX_ARRAY_ITEMS {
                        return Err(self.fail(
                            "array_limit_exceeded",
                            "An object array exceeds the audit item limit.",
                        ));
                    }
                    for _ in 0..count {
                        let record_id = self.read_varint(payload_end)?;
                        let record_path = format!("{field_path}[id={record_id}].{child_structure}");
                        let terminated = self.parse_object(
                            &child_structure,
                            &record_path,
                            payload_end,
                            false,
                            false,
                            depth + 1,
                        )?;
                        if !terminated {
                            return Err(self.fail(
                                "array_record_terminator_missing",
                                "An object-array item has no terminator.",
                            ));
                        }
                    }
                    if self.cursor != payload_end {
                        return Err(self.fail(
                            "array_payload_size_mismatch",
                            "An object array did not consume its declared payload size.",
                        ));
                    }
                }
                Some(FieldShape::Opaque) | None => self.cursor = payload_end,
            }
        }
    }

    fn parse_lmt(&mut self) -> Result<(), Failure> {
        let count = self.read_varint(self.bytes.len())?;
        if count > MAX_ARRAY_ITEMS {
            return Err(self.fail(
                "array_limit_exceeded",
                "The map-info array exceeds the audit item limit.",
            ));
        }
        for _ in 0..count {
            let map_id = self.read_varint(self.bytes.len())?;
            let path = format!("TreeMap.maps[id={map_id}].MapInfo");
            if !self.parse_object("MapInfo", &path, self.bytes.len(), false, false, 1)? {
                return Err(self.fail(
                    "map_info_terminator_missing",
                    "A map-info item has no terminator.",
                ));
            }
        }

        let order_count = self.read_varint(self.bytes.len())?;
        if order_count > MAX_ARRAY_ITEMS {
            return Err(self.fail(
                "array_limit_exceeded",
                "The tree-order array exceeds the audit item limit.",
            ));
        }
        for _ in 0..order_count {
            self.read_varint(self.bytes.len())?;
        }
        self.read_varint(self.bytes.len())?;
        let terminated = self.parse_object(
            "Start",
            "TreeMap.start.Start",
            self.bytes.len(),
            false,
            true,
            1,
        )?;
        if !terminated || self.cursor != self.bytes.len() {
            return Err(self.fail(
                "tree_map_trailing_bytes",
                "The LMT start object did not consume the file exactly.",
            ));
        }
        self.report.termination = Some("tree_map_records".to_string());
        Ok(())
    }
}

pub fn run(path: &str, json: bool) -> ExitCode {
    let file = Path::new(path);
    let report = audit_path(file);
    let success = report.status == "ok";
    print_report(&report, json);
    if success {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

pub fn audit_value(file: &Path) -> serde_json::Value {
    serde_json::to_value(audit_path(file)).unwrap_or_else(|_| {
        serde_json::json!({
            "schema_version": "1.0",
            "status": "error",
            "diagnostics": [{
                "severity": "error",
                "code": "json_serialization_failed",
                "offset": 0,
                "message": "Não foi possível serializar a auditoria LCF."
            }]
        })
    })
}

fn audit_path(file: &Path) -> AuditReport {
    let metadata = match fs::metadata(file) {
        Ok(metadata) if metadata.len() <= MAX_FILE_BYTES => metadata,
        Ok(_) => {
            return failed_report(
                0,
                "file_too_large",
                "The LCF file exceeds the 256 MiB audit limit.",
            );
        }
        Err(_) => {
            return failed_report(0, "file_unreadable", "The LCF file could not be inspected.");
        }
    };
    let bytes = match fs::read(file) {
        Ok(bytes) => bytes,
        Err(_) => {
            return failed_report(0, "file_unreadable", "The LCF file could not be read.");
        }
    };
    if bytes.len() as u64 != metadata.len() {
        return failed_report(
            bytes.len(),
            "file_changed_during_read",
            "The file size changed while the audit was reading it.",
        );
    }

    audit_bytes(&bytes)
}

fn audit_bytes(bytes: &[u8]) -> AuditReport {
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return failed_report(
            bytes.len(),
            "file_too_large",
            "The LCF file exceeds the 256 MiB audit limit.",
        );
    }

    let mut parser = Parser::new(bytes);
    let result = parse_header(&mut parser).and_then(|kind| {
        parser.report.format = Some(kind.as_str().to_string());
        match kind {
            FileKind::Ldb => {
                let terminated = parser.parse_object(
                    kind.root_structure(),
                    kind.root_structure(),
                    bytes.len(),
                    true,
                    false,
                    0,
                )?;
                if parser.cursor != bytes.len() {
                    return Err(parser.fail(
                        "file_trailing_bytes",
                        "The LDB contains bytes after its database terminator.",
                    ));
                }
                parser.report.termination = Some(if terminated {
                    "zero_id".to_string()
                } else {
                    "eof".to_string()
                });
            }
            FileKind::Lmu => {
                let terminated = parser.parse_object(
                    kind.root_structure(),
                    kind.root_structure(),
                    bytes.len(),
                    true,
                    false,
                    0,
                )?;
                if parser.cursor != bytes.len() {
                    return Err(parser.fail(
                        "file_trailing_bytes",
                        "The LMU contains bytes after its map terminator.",
                    ));
                }
                parser.report.termination = Some(if terminated {
                    "zero_id".to_string()
                } else {
                    "eof".to_string()
                });
            }
            FileKind::Lmt => parser.parse_lmt()?,
        }
        Ok(())
    });
    if let Err(failure) = result {
        parser.report.status = "error".to_string();
        parser.report.diagnostics.push(AuditDiagnostic {
            severity: "error",
            code: failure.code,
            offset: failure.offset,
            message: failure.message,
        });
    }
    parser.report
}

fn parse_header(parser: &mut Parser<'_>) -> Result<FileKind, Failure> {
    let header_len = parser.read_varint(parser.bytes.len())? as usize;
    let end = parser
        .cursor
        .checked_add(header_len)
        .ok_or_else(|| parser.fail("header_size_overflow", "The LCF header length overflowed."))?;
    if end > parser.bytes.len() {
        return Err(parser.fail(
            "header_size_out_of_bounds",
            "The LCF header extends beyond the file.",
        ));
    }
    let header = std::str::from_utf8(&parser.bytes[parser.cursor..end]).map_err(|_| Failure {
        code: "header_invalid_encoding",
        offset: parser.cursor,
        message: "The LCF header is not valid ASCII/UTF-8.".to_string(),
    })?;
    parser.cursor = end;
    match header {
        "LcfDataBase" => Ok(FileKind::Ldb),
        "LcfMapTree" => Ok(FileKind::Lmt),
        "LcfMapUnit" => Ok(FileKind::Lmu),
        _ => Err(Failure {
            code: "lcf_header_unsupported",
            offset: 0,
            message: "The LCF header is not LDB, LMT, or LMU.".to_string(),
        }),
    }
}

fn parse_schema() -> HashMap<String, HashMap<u32, FieldDefinition>> {
    let mut schema: HashMap<String, HashMap<u32, FieldDefinition>> = HashMap::new();
    for line in SCHEMA
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
    {
        let mut columns = line.split('\t');
        let Some(structure) = columns.next() else {
            continue;
        };
        let Some(id) = columns
            .next()
            .and_then(|value| u32::from_str_radix(value.trim_start_matches("0x"), 16).ok())
        else {
            continue;
        };
        let Some(name) = columns.next() else {
            continue;
        };
        let Some(shape) = columns.next() else {
            continue;
        };
        let child = columns.next().unwrap_or_default();
        let shape = match (shape, child.is_empty()) {
            ("object", false) => FieldShape::Object(child.to_string()),
            ("array_object", false) => FieldShape::ArrayObject(child.to_string()),
            _ => FieldShape::Opaque,
        };
        schema.entry(structure.to_string()).or_default().insert(
            id,
            FieldDefinition {
                name: name.to_string(),
                shape,
            },
        );
    }
    schema
}

fn failed_report(file_bytes: usize, code: &'static str, message: &str) -> AuditReport {
    AuditReport {
        schema_version: "1.0".to_string(),
        status: "error".to_string(),
        schema_reference: SCHEMA_VERSION.to_string(),
        file_bytes,
        diagnostics: vec![AuditDiagnostic {
            severity: "error",
            code,
            offset: 0,
            message: message.to_string(),
        }],
        ..AuditReport::default()
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut text = String::with_capacity(digest.len() * 2);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(text, "{byte:02x}");
    }
    text
}

fn print_report(report: &AuditReport, json: bool) {
    if json {
        match serde_json::to_string_pretty(report) {
            Ok(output) => println!("{output}"),
            Err(_) => {
                println!("{{\"status\":\"error\",\"diagnostic\":\"json_serialization_failed\"}}")
            }
        }
        return;
    }

    println!(
        "status={} format={} bytes={} chunks={} unknown={} opaque={} termination={}",
        report.status,
        report.format.as_deref().unwrap_or("unknown"),
        report.file_bytes,
        report.chunks.len(),
        report.unknown_chunks,
        report.opaque_payloads,
        report.termination.as_deref().unwrap_or("unknown"),
    );
    for chunk in report.chunks.iter().filter(|chunk| !chunk.recognized) {
        println!(
            "unknown {} id={:#x} offset={} size={} sha256={}",
            chunk.logical_path, chunk.id, chunk.offset, chunk.size, chunk.payload_sha256
        );
    }
    for diagnostic in &report.diagnostics {
        println!(
            "{} {} offset={} {}",
            diagnostic.severity, diagnostic.code, diagnostic.offset, diagnostic.message
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn varint(mut value: u32) -> Vec<u8> {
        let mut bytes = vec![(value & 0x7f) as u8];
        value >>= 7;
        while value > 0 {
            bytes.insert(0, ((value & 0x7f) as u8) | 0x80);
            value >>= 7;
        }
        bytes
    }

    fn chunk(id: u32, payload: &[u8]) -> Vec<u8> {
        let mut result = varint(id);
        result.extend(varint(payload.len() as u32));
        result.extend(payload);
        result
    }

    fn object(chunks: &[Vec<u8>]) -> Vec<u8> {
        let mut result = chunks.concat();
        result.push(0);
        result
    }

    fn file(header: &str, payload: &[u8]) -> Vec<u8> {
        let mut result = varint(header.len() as u32);
        result.extend(header.as_bytes());
        result.extend(payload);
        result
    }

    fn unknown<'a>(report: &'a AuditReport, path: &str) -> &'a ChunkRecord {
        report
            .chunks
            .iter()
            .find(|chunk| chunk.logical_path == path && !chunk.recognized)
            .unwrap()
    }

    #[test]
    fn detects_unknown_root_and_nested_database_chunks_with_hashes() {
        let mut actor_chunks = vec![chunk(1, b"Hero")];
        actor_chunks.push(chunk(0x7e, b"private-extension"));
        let actor = object(&actor_chunks);
        let mut actor_array = varint(1);
        actor_array.extend(varint(1));
        actor_array.extend(actor);
        let mut database = chunk(0x0b, &actor_array);
        database.extend(chunk(0x7f, b"root-extension"));
        let bytes = file("LcfDataBase", &database);

        let report = audit_bytes(&bytes);

        assert_eq!(report.status, "ok");
        assert_eq!(report.format.as_deref(), Some("ldb"));
        assert_eq!(report.unknown_chunks, 2);
        assert_eq!(
            unknown(&report, "Database.actors[id=1].Actor.unknown_0x7e").payload_sha256,
            sha256_hex(b"private-extension")
        );
        let root_unknown = unknown(&report, "Database.unknown_0x7f");
        assert_eq!(root_unknown.size, b"root-extension".len());
        assert!(root_unknown.offset < root_unknown.payload_offset);
    }

    #[test]
    fn audits_nested_map_events_and_page_conditions() {
        let condition = object(&[chunk(0x7d, b"nested-extension")]);
        let page = object(&[chunk(0x02, &condition)]);
        let mut pages = varint(1);
        pages.extend(varint(1));
        pages.extend(page);
        let event = object(&[chunk(0x05, &pages)]);
        let mut events = varint(1);
        events.extend(varint(5));
        events.extend(event);
        let map = object(&[chunk(0x51, &events)]);
        let bytes = file("LcfMapUnit", &map);

        let report = audit_bytes(&bytes);

        assert_eq!(report.status, "ok");
        assert_eq!(report.format.as_deref(), Some("lmu"));
        assert_eq!(
            unknown(
                &report,
                "Map.events[id=5].Event.pages[id=1].EventPage.condition.EventPageCondition.unknown_0x7d"
            )
            .payload_sha256,
            sha256_hex(b"nested-extension")
        );
    }

    #[test]
    fn audits_lmt_map_info_records_without_guessing_at_bytes() {
        let map_info = object(&[
            chunk(0x01, b"Map"),
            chunk(0x04, &[1]),
            chunk(0x7c, b"extension"),
        ]);
        let mut payload = varint(1);
        payload.extend(varint(0));
        payload.extend(map_info);
        payload.extend(varint(1));
        payload.extend(varint(0));
        payload.extend(varint(0));
        payload.push(0);
        let bytes = file("LcfMapTree", &payload);

        let report = audit_bytes(&bytes);

        assert_eq!(report.status, "ok");
        assert_eq!(report.format.as_deref(), Some("lmt"));
        assert_eq!(report.unknown_chunks, 1);
        assert_eq!(
            unknown(&report, "TreeMap.maps[id=0].MapInfo.unknown_0x7c").size,
            b"extension".len()
        );
    }

    #[test]
    fn rejects_truncated_chunks_and_invalid_integer_encodings() {
        let truncated = file("LcfDataBase", &[0x0b, 0x7f, 0x01]);
        let truncated_report = audit_bytes(&truncated);
        assert_eq!(truncated_report.status, "error");
        assert_eq!(
            truncated_report.diagnostics[0].code,
            "chunk_size_out_of_bounds"
        );

        let too_long = file("LcfDataBase", &[0x81, 0x80, 0x80, 0x80, 0x80, 0]);
        let too_long_report = audit_bytes(&too_long);
        assert_eq!(too_long_report.status, "error");
        assert_eq!(too_long_report.diagnostics[0].code, "integer_too_long");
    }
}
