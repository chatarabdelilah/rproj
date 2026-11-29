//! Shared, interface-independent services for the rproj CLI and desktop.

#![forbid(unsafe_code)]

pub mod catalog;
pub mod creation;
pub mod desktop_state;
pub mod inspection;
pub mod managed_install;
pub mod operations;
pub mod project_discovery;
#[cfg(feature = "template-editor")]
#[doc(hidden)]
pub mod project_template;
#[doc(hidden)]
pub mod project_tool_setup;
pub mod release_http;
#[doc(hidden)]
pub mod saved_setups;
#[cfg(windows)]
#[path = "managed_install/upgrade.rs"]
pub mod self_update;
pub mod source_copy;
#[doc(hidden)]
pub mod test_execution;
#[doc(hidden)]
pub mod tool_configuration;
pub mod updates;
#[doc(hidden)]
pub mod upgrade;

pub use inspection::{
    ActionAvailability, Diagnostic, DiagnosticSeverity, FileSnapshot, FileState, PackageDependency,
    PackagePresence, PresenceState, ProjectActions, ProjectFiles, ProjectKind, ProjectSnapshot,
    Realm, ResolutionState, ResolvedPackage, ToolPin, inspect,
};

#[doc(hidden)]
pub mod machine_setup;
