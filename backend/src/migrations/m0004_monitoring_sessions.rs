use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Alias::new("monitoring_sessions"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .integer()
                            .not_null()
                            .auto_increment()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("user_id")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("device_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("started_at")).string().not_null())
                    .col(ColumnDef::new(Alias::new("ended_at")).string().null())
                    .foreign_key(
                        ForeignKey::create()
                            .from(Alias::new("monitoring_sessions"), Alias::new("user_id"))
                            .to(Alias::new("users"), Alias::new("id")),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .from(Alias::new("monitoring_sessions"), Alias::new("device_id"))
                            .to(Alias::new("devices"), Alias::new("id")),
                    )
                    .to_owned(),
            )
            .await?;

        // Prevent multiple active sessions per user
        manager
            .create_index(
                Index::create()
                    .name("idx_one_active_session_per_user")
                    .table(Alias::new("monitoring_sessions"))
                    .col(Alias::new("user_id"))
                    .unique()
                    .if_not_exists()
                    .and_where(Expr::col(Alias::new("ended_at")).is_null())
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("monitoring_sessions"))
                    .to_owned(),
            )
            .await
    }
}
