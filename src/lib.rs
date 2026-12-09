use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

const GENESIS_HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";
const HASH_DOMAIN: &[u8] = b"eco-agriculture-audit-registry:v1\0";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecordDraft {
    pub record_id: String,
    pub field_id: String,
    pub crop: String,
    pub operator: String,
    pub occurred_at: i64,
    pub operation: Operation,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Operation {
    Planting {
        seed_lot: String,
        area_hectares: f64,
    },
    Irrigation {
        source: String,
        volume_liters: f64,
    },
    Fertilization {
        product: String,
        amount_kg: f64,
        nitrogen_kg: f64,
    },
    CropProtection {
        product: String,
        active_ingredient: String,
        amount_liters: f64,
    },
    Harvest {
        amount_kg: f64,
        quality_grade: String,
    },
    SoilTest {
        ph: f64,
        organic_matter_pct: f64,
        nitrogen_ppm: f64,
    },
    FieldInspection {
        findings: Vec<String>,
        severity: InspectionSeverity,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InspectionSeverity {
    Informational,
    Low,
    Moderate,
    High,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub sequence: u64,
    pub previous_hash: String,
    pub record: RecordDraft,
    pub hash: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationError {
    InvalidText(&'static str),
    InvalidTimestamp,
    InvalidMeasurement(&'static str),
    MissingInspectionFinding,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IntegrityError {
    InvalidSequence {
        expected: u64,
        actual: u64,
    },
    PreviousHashMismatch {
        sequence: u64,
    },
    HashMismatch {
        sequence: u64,
    },
    DuplicateRecordId(String),
    InvalidRecord {
        sequence: u64,
        source: ValidationError,
    },
    Serialization(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistryError {
    InvalidRecord(ValidationError),
    DuplicateRecordId(String),
    SequenceOverflow,
    Serialization(String),
    Integrity(IntegrityError),
}

#[derive(Debug, Default, PartialEq)]
pub struct Registry {
    entries: Vec<Entry>,
    record_ids: BTreeSet<String>,
}

#[derive(Serialize, Deserialize)]
struct ExportEnvelope {
    schema_version: u32,
    entries: Vec<Entry>,
}

#[derive(Serialize)]
struct HashMaterial<'a> {
    sequence: u64,
    previous_hash: &'a str,
    record: &'a RecordDraft,
}

impl RecordDraft {
    pub fn validate(&self) -> Result<(), ValidationError> {
        validate_text("record_id", &self.record_id)?;
        validate_text("field_id", &self.field_id)?;
        validate_text("crop", &self.crop)?;
        validate_text("operator", &self.operator)?;

        if self.occurred_at < 0 {
            return Err(ValidationError::InvalidTimestamp);
        }

        match &self.operation {
            Operation::Planting {
                seed_lot,
                area_hectares,
            } => {
                validate_text("seed_lot", seed_lot)?;
                require_positive("area_hectares", *area_hectares)
            }
            Operation::Irrigation {
                source,
                volume_liters,
            } => {
                validate_text("irrigation_source", source)?;
                require_positive("volume_liters", *volume_liters)
            }
            Operation::Fertilization {
                product,
                amount_kg,
                nitrogen_kg,
            } => {
                validate_text("fertilizer_product", product)?;
                require_positive("amount_kg", *amount_kg)?;
                if !nitrogen_kg.is_finite() || *nitrogen_kg < 0.0 || nitrogen_kg > amount_kg {
                    return Err(ValidationError::InvalidMeasurement("nitrogen_kg"));
                }
                Ok(())
            }
            Operation::CropProtection {
                product,
                active_ingredient,
                amount_liters,
            } => {
                validate_text("crop_protection_product", product)?;
                validate_text("active_ingredient", active_ingredient)?;
                require_positive("amount_liters", *amount_liters)
            }
            Operation::Harvest {
                amount_kg,
                quality_grade,
            } => {
                validate_text("quality_grade", quality_grade)?;
                require_positive("harvest_amount_kg", *amount_kg)
            }
            Operation::SoilTest {
                ph,
                organic_matter_pct,
                nitrogen_ppm,
            } => {
                if !ph.is_finite() || !(0.0..=14.0).contains(ph) {
                    return Err(ValidationError::InvalidMeasurement("ph"));
                }
                if !organic_matter_pct.is_finite() || !(0.0..=100.0).contains(organic_matter_pct) {
                    return Err(ValidationError::InvalidMeasurement("organic_matter_pct"));
                }
                if !nitrogen_ppm.is_finite() || *nitrogen_ppm < 0.0 {
                    return Err(ValidationError::InvalidMeasurement("nitrogen_ppm"));
                }
                Ok(())
            }
            Operation::FieldInspection { findings, .. } => {
                if findings.is_empty() {
                    return Err(ValidationError::MissingInspectionFinding);
                }
                for finding in findings {
                    validate_text("inspection_finding", finding)?;
                }
                Ok(())
            }
        }
    }
}

impl Registry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn append(&mut self, record: RecordDraft) -> Result<&Entry, RegistryError> {
        record.validate().map_err(RegistryError::InvalidRecord)?;
        if self.record_ids.contains(&record.record_id) {
            return Err(RegistryError::DuplicateRecordId(record.record_id));
        }

        let sequence = u64::try_from(self.entries.len())
            .ok()
            .and_then(|length| length.checked_add(1))
            .ok_or(RegistryError::SequenceOverflow)?;
        let previous_hash = self
            .entries
            .last()
            .map_or(GENESIS_HASH, |entry| entry.hash.as_str())
            .to_owned();
        let hash = calculate_hash(sequence, &previous_hash, &record)
            .map_err(|error| RegistryError::Serialization(error.to_string()))?;
        self.record_ids.insert(record.record_id.clone());
        self.entries.push(Entry {
            sequence,
            previous_hash,
            record,
            hash,
        });
        Ok(self.entries.last().expect("entry was appended"))
    }

    pub fn verify(&self) -> Result<(), IntegrityError> {
        verify_entries(&self.entries)
    }

    pub fn from_entries(entries: Vec<Entry>) -> Result<Self, IntegrityError> {
        verify_entries(&entries)?;
        let record_ids = entries
            .iter()
            .map(|entry| entry.record.record_id.clone())
            .collect();
        Ok(Self {
            entries,
            record_ids,
        })
    }

    pub fn export_json(&self) -> Result<String, serde_json::Error> {
        let envelope = ExportEnvelope {
            schema_version: 1,
            entries: self.entries.clone(),
        };
        serde_json::to_string_pretty(&envelope).map(|json| format!("{json}\n"))
    }

    pub fn from_export(json: &str) -> Result<Self, ExportError> {
        let envelope: ExportEnvelope = serde_json::from_str(json)?;
        if envelope.schema_version != 1 {
            return Err(ExportError::UnsupportedSchema(envelope.schema_version));
        }
        Self::from_entries(envelope.entries).map_err(ExportError::Integrity)
    }
}

#[derive(Debug)]
pub enum ExportError {
    Json(serde_json::Error),
    UnsupportedSchema(u32),
    Integrity(IntegrityError),
}

impl From<serde_json::Error> for ExportError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

fn validate_text(field: &'static str, value: &str) -> Result<(), ValidationError> {
    let trimmed = value.trim();
    if trimmed.is_empty()
        || trimmed.len() > 128
        || value != trimmed
        || value.chars().any(char::is_control)
    {
        return Err(ValidationError::InvalidText(field));
    }
    Ok(())
}

fn require_positive(field: &'static str, value: f64) -> Result<(), ValidationError> {
    if !value.is_finite() || value <= 0.0 {
        return Err(ValidationError::InvalidMeasurement(field));
    }
    Ok(())
}

fn calculate_hash(
    sequence: u64,
    previous_hash: &str,
    record: &RecordDraft,
) -> Result<String, serde_json::Error> {
    let material = HashMaterial {
        sequence,
        previous_hash,
        record,
    };
    let bytes = serde_json::to_vec(&material)?;
    let mut digest = Sha256::new();
    digest.update(HASH_DOMAIN);
    digest.update(bytes);
    let hash = digest.finalize();
    let mut encoded = String::with_capacity(hash.len() * 2);
    for byte in hash {
        use std::fmt::Write as _;
        write!(&mut encoded, "{byte:02x}").expect("writing to a string cannot fail");
    }
    Ok(encoded)
}

fn verify_entries(entries: &[Entry]) -> Result<(), IntegrityError> {
    let mut record_ids = BTreeSet::new();
    let mut expected_previous_hash = GENESIS_HASH;

    for (index, entry) in entries.iter().enumerate() {
        let expected_sequence = u64::try_from(index)
            .ok()
            .and_then(|length| length.checked_add(1))
            .ok_or(IntegrityError::InvalidSequence {
                expected: u64::MAX,
                actual: entry.sequence,
            })?;
        if entry.sequence != expected_sequence {
            return Err(IntegrityError::InvalidSequence {
                expected: expected_sequence,
                actual: entry.sequence,
            });
        }
        if entry.previous_hash != expected_previous_hash {
            return Err(IntegrityError::PreviousHashMismatch {
                sequence: entry.sequence,
            });
        }
        entry
            .record
            .validate()
            .map_err(|source| IntegrityError::InvalidRecord {
                sequence: entry.sequence,
                source,
            })?;
        if !record_ids.insert(entry.record.record_id.clone()) {
            return Err(IntegrityError::DuplicateRecordId(
                entry.record.record_id.clone(),
            ));
        }
        let expected_hash = calculate_hash(entry.sequence, &entry.previous_hash, &entry.record)
            .map_err(|error| IntegrityError::Serialization(error.to_string()))?;
        if entry.hash != expected_hash {
            return Err(IntegrityError::HashMismatch {
                sequence: entry.sequence,
            });
        }
        expected_previous_hash = &entry.hash;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        Entry, ExportError, InspectionSeverity, IntegrityError, Operation, RecordDraft, Registry,
        RegistryError, ValidationError,
    };

    fn planting_record(record_id: &str) -> RecordDraft {
        RecordDraft {
            record_id: record_id.into(),
            field_id: "field-north-07".into(),
            crop: "spring-wheat".into(),
            operator: "A. Farmer".into(),
            occurred_at: 1_767_225_600,
            operation: Operation::Planting {
                seed_lot: "lot-2026-04".into(),
                area_hectares: 12.5,
            },
        }
    }

    #[test]
    fn appends_operations_to_a_verifiable_hash_chain() {
        let mut registry = Registry::new();
        let first = registry
            .append(planting_record("event-001"))
            .expect("valid planting record")
            .clone();
        let second = registry
            .append(RecordDraft {
                record_id: "event-002".into(),
                field_id: "field-north-07".into(),
                crop: "spring-wheat".into(),
                operator: "A. Farmer".into(),
                occurred_at: 1_767_311_200,
                operation: Operation::Irrigation {
                    source: "reservoir-east".into(),
                    volume_liters: 18_000.0,
                },
            })
            .expect("valid irrigation record")
            .clone();

        assert_eq!(first.sequence, 1);
        assert_eq!(
            first.previous_hash,
            "0000000000000000000000000000000000000000000000000000000000000000"
        );
        assert_eq!(second.sequence, 2);
        assert_eq!(second.previous_hash, first.hash);
        assert_ne!(first.hash, second.hash);
        assert!(registry.verify().is_ok());
    }

    #[test]
    fn rejects_invalid_measurements_and_duplicate_record_ids() {
        let mut registry = Registry::new();
        registry
            .append(planting_record("event-001"))
            .expect("valid planting record");
        assert_eq!(
            registry.append(planting_record("event-001")),
            Err(RegistryError::DuplicateRecordId("event-001".into()))
        );

        let mut invalid = planting_record("event-002");
        invalid.operation = Operation::Planting {
            seed_lot: "lot-2026-04".into(),
            area_hectares: f64::NAN,
        };
        assert_eq!(
            registry.append(invalid),
            Err(RegistryError::InvalidRecord(
                ValidationError::InvalidMeasurement("area_hectares")
            ))
        );
    }

    #[test]
    fn validates_agronomic_ranges_and_inspection_findings() {
        let mut record = planting_record("soil-001");
        record.operation = Operation::SoilTest {
            ph: 14.1,
            organic_matter_pct: 3.2,
            nitrogen_ppm: 15.0,
        };
        assert_eq!(
            record.validate(),
            Err(ValidationError::InvalidMeasurement("ph"))
        );

        record.operation = Operation::FieldInspection {
            findings: Vec::new(),
            severity: InspectionSeverity::Low,
        };
        assert_eq!(
            record.validate(),
            Err(ValidationError::MissingInspectionFinding)
        );
    }

    #[test]
    fn validates_each_supported_operation_shape() {
        let operations = [
            Operation::Fertilization {
                product: "compost blend".into(),
                amount_kg: 50.0,
                nitrogen_kg: 2.0,
            },
            Operation::CropProtection {
                product: "bio-control".into(),
                active_ingredient: "bacillus".into(),
                amount_liters: 1.5,
            },
            Operation::Harvest {
                amount_kg: 850.0,
                quality_grade: "grade-a".into(),
            },
            Operation::SoilTest {
                ph: 6.5,
                organic_matter_pct: 3.2,
                nitrogen_ppm: 15.0,
            },
            Operation::FieldInspection {
                findings: vec!["minor leaf discoloration".into()],
                severity: InspectionSeverity::Low,
            },
        ];

        for (index, operation) in operations.into_iter().enumerate() {
            let mut record = planting_record(&format!("operation-{index}"));
            record.operation = operation;
            assert!(
                record.validate().is_ok(),
                "operation {index} should validate"
            );
        }

        let mut invalid_fertilizer = planting_record("fertilizer-invalid");
        invalid_fertilizer.operation = Operation::Fertilization {
            product: "compost blend".into(),
            amount_kg: 10.0,
            nitrogen_kg: 11.0,
        };
        assert_eq!(
            invalid_fertilizer.validate(),
            Err(ValidationError::InvalidMeasurement("nitrogen_kg"))
        );
    }

    #[test]
    fn export_is_deterministic_and_round_trips_with_integrity() {
        let mut registry = Registry::new();
        registry
            .append(planting_record("event-001"))
            .expect("valid planting record");
        let first_export = registry.export_json().expect("JSON export");
        assert_eq!(first_export, registry.export_json().expect("repeat export"));

        let restored = Registry::from_export(&first_export).expect("valid exported ledger");
        assert_eq!(restored.entries(), registry.entries());
        assert!(restored.verify().is_ok());
    }

    #[test]
    fn rejects_tampered_entries_and_unknown_export_versions() {
        let mut registry = Registry::new();
        registry
            .append(planting_record("event-001"))
            .expect("valid planting record");
        let mut tampered_entries = registry.entries().to_vec();
        tampered_entries[0].record.operator = "Changed operator".into();
        assert_eq!(
            Registry::from_entries(tampered_entries),
            Err(IntegrityError::HashMismatch { sequence: 1 })
        );

        let unsupported = registry
            .export_json()
            .expect("JSON export")
            .replace("\"schema_version\": 1", "\"schema_version\": 2");
        assert!(matches!(
            Registry::from_export(&unsupported),
            Err(ExportError::UnsupportedSchema(2))
        ));
    }

    #[test]
    fn rejects_broken_sequence_and_link() {
        let mut registry = Registry::new();
        registry
            .append(planting_record("event-001"))
            .expect("valid planting record");
        registry
            .append(planting_record("event-002"))
            .expect("valid planting record");
        let mut entries: Vec<Entry> = registry.entries().to_vec();
        entries[1].previous_hash = "broken".into();
        assert_eq!(
            Registry::from_entries(entries),
            Err(IntegrityError::PreviousHashMismatch { sequence: 2 })
        );
    }

    #[test]
    fn rejects_whitespace_padded_identifiers() {
        let mut record = planting_record(" event-001");
        assert_eq!(
            record.validate(),
            Err(ValidationError::InvalidText("record_id"))
        );
        record.record_id = "event-001".into();
        record.field_id = "   ".into();
        assert_eq!(
            record.validate(),
            Err(ValidationError::InvalidText("field_id"))
        );
    }
}
