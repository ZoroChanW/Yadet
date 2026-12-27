pub mod api;
pub mod backup;
pub mod i18n;
pub mod share;
pub mod jalali;
pub mod model;
pub mod notify;
pub mod reminder;
pub mod store;
pub mod sync;

#[cfg(target_os = "android")]
mod android;
