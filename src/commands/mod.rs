pub mod app;
#[cfg(windows)]
pub mod build;
pub mod configure;
pub mod copy;
pub mod info;
pub mod inspect;
pub mod machine_setup;
pub mod new;
pub mod plugins;
pub mod project_composition;
pub mod project_template;
pub mod provision;
#[cfg(windows)]
pub(crate) mod serve;
pub mod setup;
pub mod test;
pub mod updates;
pub mod upgrade;
pub mod watch;
pub mod welcome;
