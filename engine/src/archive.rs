//! Inspect members without extracting files to disk. Ordinals identify nested archive members.
use super::{diagnostic_pack, inspect_with_pack, Finding, MemberHit, Pack};
use std::io::{Cursor, Read};

pub const ARCHIVE_LIMIT: usize = 8 * 1024 * 1024;
const EXPANDED_LIMIT: u64 = 16 * 1024 * 1024;
const ENTRY_LIMIT: usize = 256;

pub fn inspect_zip(bytes: &[u8]) -> std::io::Result<Finding> {
    inspect_zip_with_pack(bytes, diagnostic_pack())
}
pub fn inspect_zip_with_pack(bytes: &[u8], pack: &Pack) -> std::io::Result<Finding> {
    let mut result = inspect_with_pack(bytes, pack)?;
    let mut scan = ArchiveScan {
        pack,
        result: &mut result,
        remaining: EXPANDED_LIMIT,
        entries: 0,
        path: Vec::new(),
    };
    scan.visit(bytes);
    result.verdict = if !result.evidence.is_empty() {
        "match"
    } else if result.complete {
        "no_match"
    } else {
        "unknown"
    }
    .into();
    Ok(result)
}
struct ArchiveScan<'a> {
    pack: &'a Pack,
    result: &'a mut Finding,
    remaining: u64,
    entries: usize,
    path: Vec<u16>,
}
impl ArchiveScan<'_> {
    fn partial(&mut self, reason: &str) {
        self.result.complete = false;
        self.result.reason.get_or_insert_with(|| reason.into());
    }
    fn visit(&mut self, bytes: &[u8]) {
        if bytes.len() > ARCHIVE_LIMIT || self.path.len() > 2 {
            self.partial("archive_limit");
            return;
        }
        let Ok(mut archive) = zip::ZipArchive::new(Cursor::new(bytes)) else {
            self.partial("archive_unreadable");
            return;
        };
        if archive.len() > ENTRY_LIMIT - self.entries {
            self.partial("archive_limit");
            return;
        }
        if let Err(error) = archive.validate_header_consistency() {
            if matches!(&error,zip::result::ZipError::InvalidArchive(detail) if detail.starts_with("header inconsistency detected:"))
            {
                self.result.zip_header_mismatch = true;
                self.partial("archive_header_mismatch");
            } else {
                self.partial("archive_unreadable");
            }
            return;
        }
        for index in 0..archive.len() {
            if self.entries >= ENTRY_LIMIT {
                self.partial("archive_limit");
                break;
            }
            self.entries += 1;
            let Ok(file) = archive.by_index(index) else {
                self.partial("archive_unreadable");
                continue;
            };
            if file.is_dir() && file.size() == 0 {
                continue;
            }
            let limit = self.remaining.min(ARCHIVE_LIMIT as u64);
            if file.size() > limit {
                self.partial("archive_limit");
                continue;
            }
            let mut member = Vec::new();
            let read = file.take(limit + 1).read_to_end(&mut member);
            self.remaining = self.remaining.saturating_sub(member.len() as u64);
            if read.is_err() {
                self.partial("archive_unreadable");
                continue;
            }
            if member.len() as u64 > limit {
                self.partial("archive_limit");
                continue;
            }
            self.path.push(index as u16);
            self.inspect_member(&member);
            self.path.pop();
        }
    }
    fn inspect_member(&mut self, member: &[u8]) {
        let Ok(finding) = inspect_with_pack(member, self.pack) else {
            self.partial("archive_unreadable");
            return;
        };
        for id in finding.evidence {
            if self.result.members.len() < 32 {
                self.result.members.push(MemberHit {
                    rule_id: id.clone(),
                    member_indices: self.path.clone(),
                });
            }
            if !self.result.evidence.contains(&id) {
                self.result.evidence.push(id);
            }
        }
        if member.starts_with(b"PK\x03\x04") || member.starts_with(b"PK\x05\x06") {
            self.visit(member);
        } else if super::macho::recognized(member) && !super::macho::valid_command_tables(member) {
            self.partial("macho_invalid");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    fn zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, bytes) in entries {
            writer
                .start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            writer.write_all(bytes).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }
    #[test]
    fn header_disagreement_is_contextual_and_incomplete() {
        let result =
            inspect_zip(include_bytes!("../tests/fixtures/timestamp-mismatch.zip")).unwrap();
        assert!(result.zip_header_mismatch);
        assert_eq!(result.reason.as_deref(), Some("archive_header_mismatch"));
        assert!(!result.complete);
        assert!(result.evidence.is_empty());
        assert_eq!(result.verdict, "unknown");
        super::super::decode_diagnostic_response(&serde_json::to_vec(&result).unwrap()).unwrap();
    }
    #[test]
    fn malformed_member_preserves_later_evidence_and_partial_coverage() {
        let nested = zip(&[("file", crate::DIAGNOSTIC)]);
        let archive = zip(&[("broken", b"PK\x03\x04"), ("nested", &nested)]);
        let result = inspect_zip(&archive).unwrap();
        assert_eq!(result.verdict, "match");
        assert_eq!(result.reason.as_deref(), Some("archive_unreadable"));
        assert!(!result.complete);
        assert_eq!(result.members[0].member_indices, [1, 0]);
    }
}
