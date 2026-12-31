use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Alias::new("environment_readings"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .integer()
                            .not_null()
                            .auto_increment()
                            .primary_key(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("session_id"))
                            .integer()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("timestamp")).string().not_null())
                    .col(ColumnDef::new(Alias::new("temperature")).double().null())
                    .col(ColumnDef::new(Alias::new("humidity")).double().null())
                    .foreign_key(
                        ForeignKey::create()
                            .from(Alias::new("environment_readings"), Alias::new("session_id"))
                            .to(Alias::new("monitoring_sessions"), Alias::new("id")),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_environment_session_timestamp")
                    .table(Alias::new("environment_readings"))
                    .col(Alias::new("session_id"))
                    .col(Alias::new("timestamp"))
                    .unique()
                    .if_not_exists()
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("environment_readings"))
                    .to_owned(),
            )
            .await
    }
}
