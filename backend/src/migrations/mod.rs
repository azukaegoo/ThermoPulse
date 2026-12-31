use sea_orm_migration::prelude::*;

mod m0001_initial;
mod m0002_device_heartbeat;
mod m0003_sensor_availability;
mod m0004_monitoring_sessions;
mod m0005_environment_readings;

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(m0001_initial::Migration),
            Box::new(m0002_device_heartbeat::Migration),
            Box::new(m0003_sensor_availability::Migration),
            Box::new(m0004_monitoring_sessions::Migration),
            Box::new(m0005_environment_readings::Migration),
        ]
    }
}
