//! Declarative schema migration validation shared across native and Web backends.

use tinto_app::services::sqlite::{SqlError, SqlMigration};

/// Validates that `migrations` are strictly monotonic (`version >= 1`, no duplicate or decreasing
/// versions, and non-empty SQL statements).
pub(crate) fn validate_migrations(migrations: &[SqlMigration]) -> Result<(), SqlError> {
    let mut previous: Option<u32> = None;
    for migration in migrations {
        if migration.version == 0 {
            return Err(SqlError::MigrationFailed {
                version: 0,
                name: migration.name.clone(),
                message: "migration version must be >= 1".into(),
            });
        }
        if let Some(prev) = previous {
            if migration.version == prev {
                return Err(SqlError::MigrationFailed {
                    version: migration.version,
                    name: migration.name.clone(),
                    message: format!("duplicate migration version {}", migration.version),
                });
            }
            if migration.version < prev {
                return Err(SqlError::MigrationFailed {
                    version: migration.version,
                    name: migration.name.clone(),
                    message: format!(
                        "migration versions must be strictly ascending ({} follows {prev})",
                        migration.version
                    ),
                });
            }
        }
        if migration.sql.trim().is_empty() {
            return Err(SqlError::MigrationFailed {
                version: migration.version,
                name: migration.name.clone(),
                message: "migration SQL cannot be empty".into(),
            });
        }
        previous = Some(migration.version);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mig(version: u32, name: &str, sql: &str) -> SqlMigration {
        SqlMigration {
            version,
            name: name.into(),
            sql: sql.into(),
        }
    }

    #[test]
    fn accepts_empty_and_strictly_ascending_migrations() {
        assert!(validate_migrations(&[]).is_ok());
        assert!(
            validate_migrations(&[
                mig(1, "init", "CREATE TABLE a (id INTEGER PRIMARY KEY);"),
                mig(2, "add_b", "CREATE TABLE b (id INTEGER PRIMARY KEY);"),
                mig(5, "skip_gap", "ALTER TABLE a ADD COLUMN x TEXT;"),
            ])
            .is_ok()
        );
    }

    #[test]
    fn rejects_zero_duplicate_decreasing_and_empty_sql() {
        assert!(matches!(
            validate_migrations(&[mig(0, "zero", "SELECT 1;")]),
            Err(SqlError::MigrationFailed { version: 0, .. })
        ));
        assert!(matches!(
            validate_migrations(&[mig(1, "first", "SELECT 1;"), mig(1, "dup", "SELECT 1;"),]),
            Err(SqlError::MigrationFailed { version: 1, .. })
        ));
        assert!(matches!(
            validate_migrations(&[mig(2, "two", "SELECT 1;"), mig(1, "one", "SELECT 1;"),]),
            Err(SqlError::MigrationFailed { version: 1, .. })
        ));
        assert!(matches!(
            validate_migrations(&[mig(1, "blank", "   ")]),
            Err(SqlError::MigrationFailed { version: 1, .. })
        ));
    }
}
