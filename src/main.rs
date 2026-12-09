use eco_agriculture_audit_registry::{Operation, RecordDraft, Registry};
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut registry = Registry::new();
    let records = [
        RecordDraft {
            record_id: "field-north-07-planting-2026-03-15".into(),
            field_id: "field-north-07".into(),
            crop: "spring-wheat".into(),
            operator: "A. Farmer".into(),
            occurred_at: 1_773_561_600,
            operation: Operation::Planting {
                seed_lot: "lot-2026-04".into(),
                area_hectares: 12.5,
            },
        },
        RecordDraft {
            record_id: "field-north-07-irrigation-2026-03-20".into(),
            field_id: "field-north-07".into(),
            crop: "spring-wheat".into(),
            operator: "A. Farmer".into(),
            occurred_at: 1_773_993_600,
            operation: Operation::Irrigation {
                source: "reservoir-east".into(),
                volume_liters: 18_000.0,
            },
        },
    ];

    for record in records {
        if let Err(error) = registry.append(record) {
            eprintln!("record rejected: {error:?}");
            return ExitCode::FAILURE;
        }
    }

    if let Err(error) = registry.verify() {
        eprintln!("ledger integrity check failed: {error:?}");
        return ExitCode::FAILURE;
    }

    match registry.export_json() {
        Ok(export) => {
            print!("{export}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("ledger export failed: {error}");
            ExitCode::FAILURE
        }
    }
}
