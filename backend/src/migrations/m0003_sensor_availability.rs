use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        for column in [
            "temperature_available",
            "humidity_available",
            "ecg_available",
        ] {
            if !manager.has_column("devices", column).await? {
                manager
                    .alter_table(
                        Table::alter()
                            .table(Alias::new("devices"))
                            .add_column(ColumnDef::new(Alias::new(column)).boolean().null())
                            .to_owned(),
                    )
                    .await?;
            }
        }

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        for column in [
            "ecg_available",
            "humidity_available",
            "temperature_available",
        ] {
            if manager.has_column("devices", column).await? {
                manager
                    .alter_table(
                        Table::alter()
                            .table(Alias::new("devices"))
                            .drop_column(Alias::new(column))
                            .to_owned(),
                    )
                    .await?;
            }
        }

        Ok(())
    }
}
